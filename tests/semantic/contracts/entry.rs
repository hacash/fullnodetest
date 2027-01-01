use super::*;
use vmwire::rt::verify::VerifyEntryStack::*;
fn invoke(f: &Fixture, r: &Row) {
    let b = f.c(1);
    let a = addr(&account("delivery recipient"));
    let body = hex::decode(r[4]).unwrap();
    assert_eq!(body.len(), num::<usize>(r[5]));
    let (s, proof) = if r[3] == "LOCK" {
        ir_script(body.clone(), &[])
    } else {
        script(bc![END], &[], 0xaa)
    };
    let start = fund(
        &fund(&f.chain.parent(900_000), s, 900_000_000),
        f.p,
        10_000_000_000,
    );
    let malformed = if r[1] == "carry" {
        "error:pending operands across structured exit"
    } else {
        "error:bytecode POP requires"
    };
    let mut actions = Vec::new();
    let mut txs = Vec::new();
    let mut pred = Vec::new();
    let mut cost = Bill(num(r[17]), 0);
    let stored = match r[3] {
        "PAY" => Some(image(&[], &[], vec![ir_hook(65, body.clone())], vec![])),
        "FINAL" => Some(image(
            &[],
            &[],
            vec![
                ir_hook(50, body.clone()),
                hook(65, bc![PNIL, NTCTL, 1, POP, END]),
            ],
            vec![],
        )),
        "DATA" | "TAIL" => Some(image(
            &[],
            &[],
            vec![],
            vec![untyped(1, body.clone(), true)],
        )),
        _ => None,
    };
    if let Some(record) = &stored {
        txs.push(f.deployment(1, record));
        pred.push(if r[11] == "deployment" {
            Prediction::new([0; 4], malformed)
        } else {
            Prediction::new([0; 4], "-").deployment(record)
        });
        cost.1 += load(record);
    }
    let grouped = |action| select(2, 2, vec![pay(f.p, a, 3), action]);
    let child = match r[3] {
        "MAIN" => {
            if r[12] == "1" {
                cost.0 += 48;
            }
            grouped(ir_main(body.clone()))
        }
        "LOCK" => {
            if r[12] == "1" {
                cost.0 += 64;
            }
            actions.push(proof);
            pay(s, a, 3)
        }
        "PAY" => {
            cost.0 += 80;
            pay(f.p, b.to_addr(), 3)
        }
        "FINAL" => {
            cost.0 += 160;
            cost.add(&bc![PNIL, NTCTL, 1, POP, END]);
            pay(f.p, b.to_addr(), 3)
        }
        "DATA" | "TAIL" => {
            let call = if r[3] == "DATA" {
                bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, POP, END]
            } else {
                bc![P1, PNIL, CODE_CALL, 1, 0, 0, 0, 1]
            };
            cost.0 += 48;
            cost.add(&call);
            grouped(main_raw(call))
        }
        _ => unreachable!(),
    };
    actions.push(s11(vec![child, fallback(f)]));
    txs.push(f.tx(801, 99, b, actions));
    if r[11] != "deployment" {
        let stop = if r[15] == "ACCEPT" {
            "-"
        } else if r[12] == "0" {
            malformed
        } else {
            match r[3] {
                "LOCK" => "Lock",
                "PAY" => "Payable",
                "FINAL" => "Deferred",
                _ => "Main",
            }
        };
        pred.push(
            Prediction::new(cost.price(0, 40 * num::<i64>(r[16])), stop)
                .movement(-num::<i64>(r[18])),
        );
    }
    let out = run(f, &start, &txs, "J", &pred, true);
    let entry = out.reports.last().unwrap();
    if r[12] == "1" {
        let frame = entry.frames.last().unwrap();
        let expected = match r[2] {
            "F" => Value::Bool(false),
            "T" => Value::Bool(true),
            "U1" => Value::U8(1),
            "U0" => Value::U8(0),
            _ => unreachable!(),
        };
        assert_eq!(frame.returned, Some(expected));
        let mut compiled = match r[1] {
            "bare" => vec![],
            "pop" => bc![POP],
            "own" => bc![P1, POP],
            _ => unreachable!(),
        };
        compiled.extend(bc![body[body.len() - 2], 0xe2, 0, 2, POP, P0, RET]);
        assert_eq!(frame.code, compiled);
    } else {
        assert!(entry.frames.is_empty());
    }
    for (i, entry) in [OptionalArgv, Empty, Argv, Shared(2)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            prepare(&body, entry).is_ok(),
            r[7 + i] == "1",
            "validation {entry:?}"
        );
    }
    assert_eq!(zbal(&out.snap, s), 100_000_000 * num::<u64>(r[19]));
    assert_eq!(zbal(&out.snap, a), 100_000_000 * num::<u64>(r[20]));
    assert_eq!(zbal(&out.snap, addr(&f.other)), num::<u64>(r[22]));
    if r[23] == "1" {
        check_record(
            &out.snap,
            b,
            stored.as_ref().unwrap(),
            &[],
            100_000_000 * num::<u64>(r[21]),
        );
    } else {
        assert!(
            VMStateRead::wrap(&reader(&out.snap))
                .contract(&b)
                .unwrap()
                .is_none()
        );
    }
}
#[test]
fn profile_04() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/entry-stack.tsv"));
    let main = cases("ENT");
    assert_eq!((main.len(), table.len()), (66, 168));
    for r in &table {
        let c = main.iter().find(|c| c[15].starts_with(r[0]));
        projection(c, r[0], || {
            if let Some(c) = c {
                assert_eq!(c[8], r[15]);
            }
            invoke(&f, r)
        });
    }
    finish();
}
