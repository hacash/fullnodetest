//! Set the headroom with one independent ordinary Main, then call the frozen
//! IR wrapper unchanged in a second Main of the same signed transaction.
use super::*;
use protocol::receipt::{BURN_GAS_FEE_KIND, EventData};
use rv64::{
    CalcAbortKind, CalcFnObj, CalcRunLimits,
    container::{CODE_BASE, CalcContainer},
};

const TX: i64 = 25259;
const C: i64 = 18009;
const R: i64 = 6100;
const G: i64 = 500;
// The two IR bodies have 26 and 21 bytes. Their activation fees are two
// compute each, and the outer 48-unit entry base settles after the body.
const ENTER_C: i64 = 2 + 1 + 24 + 2 + 2 + 1 + 10;
const ENTER_R: i64 = 34 + 8;

#[derive(Clone, Copy)]
struct Case {
    c: i64,
    r: i64,
    output: u16,
}

fn target(output: u16) -> (ContractSto, Action, CalcFnObj) {
    let code = [0x00000513u32, 0x01000593, 0x00000893, 0x00000073]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    let kernel = CalcContainer::from_code(0, 8, CODE_BASE as u32, code, 17, output);
    let mut k = untyped(1, kernel.encode().unwrap(), false);
    k.code_stuff.conf = 2.into();
    k.fncnf = [0].into();
    let signature = FuncArgvTypes::from_types(Some(ValueTy::Bytes), vec![ValueTy::Bytes]).unwrap();
    k.pmdf = signature.clone();
    let wrap = bc![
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
        1,
        GET0,
        PBUF,
        0
    ];
    let mut main = bc![RET, CALLEXT, 1, 0, 0, 0, 2];
    put_literal(&mut main, &[0; 17]);
    assert_eq!((main.len(), wrap.len()), (26, 21));
    let mut wrapper = untyped(2, wrap, true);
    wrapper.pmdf = signature;
    let contract = image(&[], &[], vec![], vec![k, wrapper]);
    assert_eq!(load(&contract), 34);
    (
        contract,
        ir_main(main),
        CalcFnObj::build_default(kernel).unwrap(),
    )
}

// An integer compute pad with empty final stack costs exactly n. The
// remaining instruction prices are 1 for BURN, 22 for the log including
// both literals, 1 for END and 48 for entry settlement.
fn pad(case: Case) -> (Action, Cost) {
    let s = TX - G - (C - case.c) - (R - case.r);
    let n = (C - case.c - ENTER_C - (1 + 22 + 1 + 48)) as usize;
    let d = s - 1;
    let burn = R - case.r - ENTER_R - (d + 31) / 32;
    assert!((256..=1200).contains(&d));
    assert!((1..=65535).contains(&burn));
    let mut code = bc![P1, P1, P1, MULDIV, POP].repeat(n / 16);
    code.extend(vec![NOP as u8; n % 16]);
    code.extend(bc![BURN, burn >> 8, burn, P1, PBUFL, d >> 8, d]);
    code.extend(vec![0x5a; d as usize]);
    code.extend(bc![LOG1, END]);
    note(format!(
        "pad work={n} burn={burn} log={s} literal={d} code_bytes={}",
        code.len()
    ));
    (
        main_raw(code),
        [C - case.c - ENTER_C, R - case.r - ENTER_R, s, 0],
    )
}

fn publication(
    f: &Fixture,
    parent: &Snap,
    tx: &Tx,
    out: engine::receipts::ExecuteProduct,
    gas: i64,
) {
    let used = gas as u64 * 500;
    assert_eq!(indexed(&out.snapshot, tx), Some(900000));
    assert_eq!(zbal(&out.snapshot, f.p), zbal(parent, f.p) - 10000 - used);
    assert_eq!(zbal(&out.snapshot, f.chain.miner), 8 * 100_000_000 + 10000);
    let receipts = out.step.receipts().unwrap();
    let receipt = &receipts.transactions[1];
    assert_eq!((receipt.gas_used, receipt.gas_charged), (gas, gas));
    let mut seen = [0; 3];
    for event in receipt.events.iter() {
        match EventData::decode(event, mainnet::params::address_policy().context()).unwrap() {
            EventData::Fee {
                payer,
                paid,
                received,
            } => {
                assert_eq!((payer, paid, received), (f.p, zhu(10000), zhu(10000)));
                seen[0] += 1;
            }
            EventData::GasFee {
                payer,
                escrow,
                refund,
                burned,
            } => {
                assert_eq!(
                    (payer, escrow, refund, burned),
                    (
                        f.p,
                        zhu(TX as u64 * 500),
                        zhu(TX as u64 * 500 - used),
                        zhu(used)
                    )
                );
                seen[1] += 1;
            }
            EventData::Burn {
                owner,
                asset: base::TransferAsset::Hac(amount),
                kind: BURN_GAS_FEE_KIND,
            } => {
                assert_eq!((owner, amount), (f.p, zhu(used)));
                seen[2] += 1;
            }
            _ => (),
        }
    }
    assert_eq!(seen, [1, 1, 1]);
}

fn exercise(f: &Fixture, case: Case) {
    let Case { c, r, output } = case;
    let params = hacash_params::protocol_params();
    assert_eq!(
        mainnet_exec_params::LIMITS.map(|m| params.decode_gas_budget(m)),
        [C, R, 111911]
    );
    assert_eq!(params.effective_tx_gas_budget(77), TX);
    let (contract, request, calc) = target(output);
    let parent = f.setup(std::slice::from_ref(&contract), &[]);
    let who = f.c(1);
    check_record(&parent, who, &contract, &[], 0);
    let (prefix, expected) = pad(case);
    let calibration = f.tx(856, 77, who, vec![prefix.clone()]);
    let tx = f.tx(857, 77, who, vec![prefix, request]);
    let actions = std::slice::from_ref(&calibration);
    let out = f.chain.execute(&parent, actions).expect("calibration");
    let actual = meter::measure(&f.chain, &parent, actions, 0);
    note(format!(
        "calibration gas={:?} rebate={}",
        actual.cost, actual.rebate
    ));
    assert_eq!(actual.cost, expected);
    assert_eq!(actual.rebate, 0);
    assert!(actual.error.is_none());
    assert_eq!(indexed(&parent, &calibration), None);
    assert_eq!(indexed(&parent, &tx), None);
    check_record(&out.snapshot, who, &contract, &[], 0);
    publication(f, &parent, &calibration, out, expected.iter().sum());
    let pre = [
        actual.cost[0] + ENTER_C,
        actual.cost[1] + ENTER_R,
        actual.cost[2],
        0,
    ];
    let headroom = [TX - pre.iter().sum::<i64>(), C - pre[0], R - pre[1]];
    assert_eq!(headroom, [G, c, r]);
    note(format!(
        "call cost={pre:?} remaining g/c/r={headroom:?} output_max={output}"
    ));
    let reserve = 18 + (i64::from(output) + 15) / 16;
    let cycles = 56 * c.min(G - reserve);
    let local = calc.run(
        &[0; 17],
        CalcRunLimits {
            cycles: cycles as u64,
            resource: r,
            deadline: None,
        },
    );
    note(format!(
        "isolated K reserve={reserve} cycle_limit={cycles} result={local:?}"
    ));
    if r < reserve {
        assert_eq!(local.result, Err(CalcAbortKind::OutOfResource));
        assert_eq!((local.cycles_used, local.resource), (0, 0));
    } else if c < 4 {
        assert_eq!(local.result, Err(CalcAbortKind::OutOfGas));
        assert_eq!((local.cycles_used, local.resource), (192, 18));
    } else {
        assert_eq!(local.result, Ok(vec![0; 16]));
        assert_eq!((local.cycles_used, local.resource), (196, 19));
    }
    let actual = std::slice::from_ref(&tx);
    let result = f.chain.execute(&parent, actual);
    focal_block();
    let trace = meter::trace(&f.chain, &parent, actual, 0);
    let detail = trace.error.as_ref().map(|e| e.msg.as_str());
    note(format!(
        "candidate gas={:?} error={detail:?} frames={:?}",
        trace.cost,
        trace
            .frames
            .iter()
            .map(|fr| (fr.code.len(), fr.stopped_pc, &fr.returned))
            .collect::<Vec<_>>()
    ));
    let sites = sites(&trace, CALLSELFPURE);
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].operands.last(), Some(&Value::Bytes(vec![0; 17])));
    let completed = c >= 4 && r >= reserve;
    assert_eq!(sites[0].resumed.is_some(), completed);
    if completed {
        assert_eq!(
            sites[0].resumed.as_ref().unwrap().last(),
            Some(&Value::Bytes(vec![0; 16]))
        );
    }
    assert_eq!(trace.frames.len(), 3);
    let logs = super::sites(&trace, LOG1);
    assert_eq!(logs.len(), 1);
    assert_eq!(
        logs[0].operands,
        [
            Value::U8(1),
            Value::Bytes(vec![0x5a; expected[2] as usize - 1])
        ]
    );
    assert_eq!(trace.frames[0].returned, Some(Value::Nil));
    let outer = super::sites(&trace, CALLEXT);
    assert_eq!(outer.len(), 1);
    assert_eq!(outer[0].operands.last(), Some(&Value::Bytes(vec![0; 17])));
    // The kernel output traverses a jump, wrapper RET, Main RET and only
    // then the entry settlement. Observe each return separately.
    let output_bytes = Value::Bytes(vec![0; 16]);
    let wrapper_returned = completed && c >= 6;
    let main_returned = completed && c >= 7;
    assert_eq!(outer[0].resumed.is_some(), wrapper_returned);
    assert_eq!(
        trace.frames[2].returned,
        wrapper_returned.then_some(output_bytes.clone())
    );
    assert_eq!(
        trace.frames[1].returned,
        main_returned.then_some(output_bytes)
    );
    let success = completed && c >= 55;
    note(format!(
        "CALLEXT resumed={wrapper_returned} CALLSELFPURE resumed={completed} Main returned={main_returned} entry settled={}",
        success || !completed && c >= 48
    ));
    let mut measured = pre;
    if completed {
        measured[0] += 7.min(c);
        measured[1] += 19;
    }
    if success || !completed && c >= 48 {
        measured[0] += 48;
    }
    assert_eq!(trace.cost, measured);
    assert_eq!(trace.rebate, 0);
    if success {
        assert!(detail.is_none());
        let out = result.unwrap();
        check_record(&out.snapshot, who, &contract, &[], 0);
        publication(f, &parent, &tx, out, measured.iter().sum());
    } else {
        let diagnostic = if r < reserve {
            "calc resource budget exhausted"
        } else {
            "compute gas limit exceeded"
        };
        let error = result.err().expect("expected strict candidate refusal");
        assert!(
            error.contains(diagnostic) && error.contains("OutOfGas(401)"),
            "{error}"
        );
        assert_eq!(detail, Some(error.as_str()));
        if c < 55 {
            // At 3..=6 the first error is the four-compute kernel
            // settlement or a single return instruction. At 7..=54 the
            // body fits and the entire 48-compute entry base fails.
            let wanted = if c < 7 { C + 1 } else { C + 55 - c };
            assert!(error.contains(&format!("used {wanted} > limit {C}")));
            assert_eq!(error.contains("secondary:"), c < 7);
            if c < 7 {
                assert!(error.contains(&format!("used {} > limit 18009", measured[0] + 48)));
            }
        }
        assert_eq!(zbal(&parent, f.chain.miner), 0);
        assert_eq!(indexed(&parent, &tx), None);
        check_record(&parent, who, &contract, &[], 0);
    }
}

#[test]
fn kernel_limits() {
    let f = Fixture::new();
    for (id, c, r, output) in [
        ("KERNEL.IR-034", 200, 19, 17),
        ("KERNEL.IR-034.R20", 200, 20, 17),
        ("KERNEL.IR-034.CAP16", 200, 19, 16),
        ("KERNEL.IR-035", 3, 19, 16),
        ("KERNEL.IR-035.C4", 4, 19, 16),
        ("KERNEL.IR-035.C5", 5, 19, 16),
        ("KERNEL.IR-035.C6", 6, 19, 16),
        ("KERNEL.IR-035.C7", 7, 19, 16),
        ("KERNEL.IR-035.C54", 54, 19, 16),
        ("KERNEL.IR-035.C55", 55, 19, 16),
    ] {
        verify(id, "BLOCK", || exercise(&f, Case { c, r, output }));
    }
    finish()
}
