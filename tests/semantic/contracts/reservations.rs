//! D09. Measure each real RV64 call with an explicit available balance.
//! The alternative maximum settlement is a hypothetical debit between calls.
use super::*;

struct Program {
    image: ContractSto,
    calc: [CalcFnObj; 2],
    requests: [Action; 2],
    prefix: i64,
}

impl Program {
    fn new() -> Self {
        let code = [0x00000513u32, 0x01000593, 0x00000893, 0x00000073]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>();
        let typed = FuncArgvTypes::from_types(Some(ValueTy::Bytes), vec![ValueTy::Bytes]).unwrap();
        let mut users = vec![];
        let calc = [16u16, 17].map(|max| {
            let k = CalcContainer::from_code(0, 8, CODE_BASE as u32, code.clone(), 17, max);
            let mut func = untyped((max - 15) as u8, k.encode().unwrap(), false);
            func.pmdf = typed.clone();
            func.code_stuff.conf = 2.into();
            func.fncnf = [0].into();
            users.push(func);
            CalcFnObj::build_default(k).unwrap()
        });
        let mut prefix = 0;
        let requests = [1, 2].map(|target| {
            let body = bc![
                IRBYTECODE,
                0,
                4,
                ALLOC,
                1,
                PUT,
                0,
                RET,
                IRBLOCKR,
                0,
                2,
                IRLEAVE,
                0,
                CALLSELFPURE,
                0,
                0,
                0,
                target,
                GET0,
                PBUF,
                0
            ];
            let mut wrapper = untyped(target + 2, body.clone(), true);
            wrapper.pmdf = typed.clone();
            users.push(wrapper);
            let mut main = bc![RET, CALLEXT, 1, 0, 0, 0, target + 2];
            put_literal(&mut main, &[0; 17]);
            prefix = ir_overhead(&main) + 1 + 24 + ir_overhead(&body) + 2 + 1 + 10;
            ir_main(main)
        });
        Self {
            image: image(&[], &[], vec![], users),
            calc,
            requests,
            prefix,
        }
    }
}

#[derive(Debug, Default)]
struct Observation {
    third: i64,
    finished: i64,
    compute: i64,
    paid: i64,
}

impl Observation {
    fn decision(&self) -> &'static str {
        if self.finished == 3 {
            "ACCEPT"
        } else {
            "REJECT"
        }
    }
    fn detail(&self) -> String {
        format!(
            "Third has {}r. Completed {}, local {}c and {}r",
            self.third, self.finished, self.compute, self.paid
        )
    }
}

fn observe(p: &Program, caps: [u8; 3], resource: i64, declared: bool) -> Observation {
    let mut z = Observation::default();
    for (i, max) in caps.into_iter().enumerate() {
        let charge = 18 + i64::from(max.div_ceil(16));
        let avail = resource - z.paid;
        let calc = &p.calc[usize::from(max - 16)];
        let execute = |resource| {
            calc.run(
                &[0; 17],
                CalcRunLimits {
                    cycles: 56 * 200,
                    resource,
                    deadline: None,
                },
            )
        };
        // A one-unit shortage cannot start this kernel even when the actual
        // output would have fitted the smaller tier.
        let short = execute(charge - 1);
        assert_eq!(short.result, Err(CalcAbortKind::OutOfResource));
        assert_eq!((short.cycles_used, short.resource), (0, 0));
        let entry = execute(charge);
        assert_eq!(entry.result, Ok(vec![0; 16]));
        assert_eq!((entry.cycles_used, entry.resource), (196, 19));
        if i == 2 {
            z.third = avail;
        }
        let trial = execute(avail);
        let settled = if trial.result.is_err() {
            0
        } else if declared {
            charge
        } else {
            trial.resource
        };
        note(format!(
            "{} call={} cap={max} available={avail} reserve={charge} result={:?} cycles={} actual={} debit={settled}",
            if declared { "MODEL declared" } else { "actual" },
            i + 1,
            trial.result,
            trial.cycles_used,
            trial.resource
        ));
        if avail < charge {
            assert_eq!(i, 2);
            assert_eq!(trial.result, Err(CalcAbortKind::OutOfResource));
            assert_eq!((trial.cycles_used, trial.resource), (0, 0));
            break;
        }
        assert_eq!(trial.result, Ok(vec![0; 16]));
        assert_eq!((trial.cycles_used, trial.resource), (196, 19));
        z.finished += 1;
        z.compute += trial.cycles_used.div_ceil(56) as i64;
        z.paid += settled;
    }
    z
}

fn block_control(
    f: &Fixture,
    p: &Program,
    parent: &Snap,
    caps: [u8; 3],
    resource: i64,
    declared: bool,
    z: &Observation,
) {
    // The ordinary interpreter charges actual output on both runs. A
    // distinct control uses one explicit BURN(1) Main after each high cap.
    // These instructions model only the intervening debits. They have a
    // separate compute bill and cannot establish a new charging policy.
    let pad = 6100 - load(&p.image) - 3 * 8 - resource;
    let mut calls = vec![main_raw(bc![BURN, pad >> 8, pad, END])];
    let mut extra = 0;
    for (i, max) in caps.into_iter().enumerate() {
        calls.push(p.requests[usize::from(max - 16)].clone());
        if declared && max == 17 {
            calls.push(main_raw(bc![BURN, 0, 1, END]));
            if i < (z.finished as usize) {
                extra += 1;
            }
        }
    }
    let tx = f.tx(if declared { 913 } else { 912 }, 99, f.c(1), calls);
    let before = Bill(
        (1 + extra) * 50 + 3 * (48 + p.prefix) + 3 * z.finished,
        pad + load(&p.image) + 3 * 8,
    );
    let aggregate = Bill(before.0 + z.compute, before.1 + z.paid);
    let stop = if z.finished == 3 {
        "-"
    } else {
        "error:calc resource budget exhausted"
    };
    note(format!(
        "{} signed pad={pad} cold={} intervening=16 shims={extra} kernel pcost={}/{} overhead={}/{}",
        if declared {
            "Instrumented control"
        } else {
            "Production"
        },
        load(&p.image),
        z.compute,
        z.paid,
        before.0,
        before.1
    ));
    let result = run(
        f,
        parent,
        &[tx],
        "",
        &[Prediction::new(aggregate.price(0, 0), stop)],
        true,
    );
    let meter = &result.reports[0];
    assert_eq!(
        (meter.cost[0] - before.0, meter.cost[1] - before.1),
        (z.compute, z.paid)
    );
    assert_eq!(
        meter
            .frames
            .iter()
            .filter(|fr| fr.returned == Some(Value::Bytes(vec![0; 16])))
            .count(),
        2 * z.finished as usize
    );
    check_record(&result.snap, f.c(1), &p.image, &[], 0);
}

#[test]
fn three_kernel_reservations() {
    let f = Fixture::new();
    let p = Program::new();
    let data = rows(include_str!("../../../semantics/review/alternatives.tsv"));
    let cases = data.iter().filter(|r| r[1] == "D09").collect::<Vec<_>>();
    assert_eq!(cases.len(), 40);
    let mut totals = [0; 3];
    for (index, row) in cases.into_iter().enumerate() {
        verify(row[0], "MODEL", || {
            let caps = [2, 1, 0].map(|shift| 16 + (((index / 5) >> shift) & 1) as u8);
            let resource = 56 + (index % 5) as i64;
            assert_eq!(row[0], format!("FORK-{:03}", index + 34));
            assert_eq!(
                row[3],
                format!(
                    "caps ({}, {}, {}), R={resource}, third needs {}r",
                    caps[0],
                    caps[1],
                    caps[2],
                    caps[2] + 3
                )
            );
            let left = observe(&p, caps, resource, false);
            let right = observe(&p, caps, resource, true);
            assert_eq!((left.decision(), right.decision()), (row[6], row[7]));
            assert_eq!(left.detail(), row[8]);
            assert_eq!(right.detail(), row[9]);
            let distinction = if left.finished != right.finished {
                0
            } else if left.paid != right.paid {
                1
            } else {
                2
            };
            assert_eq!(row[10], ["admission", "charge", "control"][distinction]);
            totals[distinction] += 1;
            let parent = f.setup(std::slice::from_ref(&p.image), &[]);
            block_control(&f, &p, &parent, caps, resource, false, &left);
            block_control(&f, &p, &parent, caps, resource, true, &right);
        });
    }
    finish();
    assert_eq!(totals, [8, 25, 7]);
}
