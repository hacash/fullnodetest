//! Date of filing versus date of collection. Never advance time by replacing
//! already-settled candidate blocks, even for the hundred-block gap.
use super::{books::*, issuance::*, rent::*, store::*, *};
use std::{cell::RefCell, collections::HashMap};
use vmwire::rt::{Bytecode::*, ContractSto};
const K: [u8; 4] = [1, 3, 5, 100];
fn escrow(policy: &str, p: Address, c: Address, d: Address) -> ContractSto {
    let (p, c, d) = (fit_addr(p), fit_addr(c), fit_addr(d));
    let decide = match policy {
        "STAMP" => "var deliver = mark == 10",
        "CLOCK" => "var deliver = block_height() <= 900100",
        "LOAD" => {
            "var present = storage_load(\"k\")
            var deliver = false
            if present is not nil { assert present == 0x01030564
                deliver = true }"
        }
        "LIVE" => {
            "var stat = storage_stat(\"k\")
            var deliver = false
            if stat is not nil {
                if item_get(stat,0) > 0 { assert storage_load(\"k\") == 0x01030564
                    deliver = true }
            }"
        }
        _ => unreachable!(),
    };
    let src = format!(
        "contract Filing {{
        abstract PayableAsset(sender:address,serial:u64,qty:u64) {{
            assert tx_main_addr() == {p}
            assert sender == {p}
            assert serial == 1025
            assert qty == 8
            status_put(\"r\",0 as u8)
            storage_new(\"k\",0x01030564,1)
            storage_recv(\"k\",1)
            return nil
        }}
        abstract PermitAsset(target:address,serial:u64,qty:u64) {{
            assert tx_main_addr() == {p}
            assert serial == 1025
            var mark = status_get(\"r\") as u8
            if qty == 3 {{
                assert target == {c}
                assert mark == 0
                var filing = tx_message_single()
                if filing == 0x0103056401 {{
                    var check = storage_stat(\"k\")
                    if check is nil {{ storage_new(\"k\",0x01030564,1) }}
                    else {{ storage_rent(\"k\",1) }}
                }} else {{
                    if filing == 0x0103056402 {{
                        var prior = storage_stat(\"k\")
                        if prior is not nil {{ storage_recv(\"k\",1) }}
                    }} else {{ assert filing == 0x0103056400 }}
                }}
                if block_height() <= 900100 {{ status_put(\"r\",10 as u8) }}
                else {{ status_put(\"r\",20 as u8) }}
                return nil
            }}
            assert qty == 5
            if mark != 10 {{ assert mark == 20 }}
            var delivery = target == {d}
            if delivery == false {{ assert target == {p} }}
            {decide}
            storage_del(\"k\")
            if delivery {{ status_put(\"r\",(mark + 1) as u8) }}
            else {{ status_put(\"r\",(mark + 2) as u8) }}
            defer(nil)
            if deliver != delivery {{ return true }}
            return nil
        }}
        abstract Deferred() {{
            var finalmark = status_get(\"r\") as u8
            if finalmark != 11 {{
                if finalmark != 12 {{ if finalmark != 21 {{ assert finalmark == 22 }} }}
            }}
            if tx_message_single() == 0x02 {{ return true }}
            return nil
        }}
    }}"
    );
    vm::fitshc::compiler::compile_with_names(&src, &[], &mainnet::params::address_policy())
        .unwrap()
        .0
        .into_sto()
}
fn payout(b: Address, to: Address) -> Act {
    let payload = [b.encode(), to.encode(), atom(1025, 5).encode()].concat();
    assert_eq!(payload.len(), 45);
    let mut code = buf(&payload);
    code.extend([
        ACTION as u8,
        19,
        PNIL as u8,
        ACTVIEW as u8,
        0x22,
        PBUF as u8,
        1,
        1,
        EQ as u8,
        BRS as u8,
        1,
        END as u8,
        PTRUE as u8,
        RET as u8,
    ]);
    maincall(code)
}
fn physical(s: &str) -> Option<hvm::state::ValueSto> {
    if s == "∅" {
        return None;
    }
    let nums = counts(s);
    record(nums[0], nums[1], nums[2], Value::Bytes(K.to_vec()))
}
fn posting(rep: &meter::Report) -> Vec<Value> {
    rep.frames
        .iter()
        .flat_map(|frame| {
            frame.sites.iter().filter_map(|site| {
                if frame.code[site.pc] == SPUT as u8 {
                    site.operands.last().cloned()
                } else {
                    None
                }
            })
        })
        .collect()
}
#[test]
fn rights_at_filing() {
    let [p, carrier, supplier, f, w, m, prior] = [
        "DUE P", "DUE C", "DUE D", "DUE F", "DUE I", "DUE M", "prior M",
    ]
    .map(account);
    let [pp, cc, dd, ff] = [&p, &carrier, &supplier, &f].map(addr);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let b = contract(&w, 1);
    let bb = b.to_addr();
    let cache = RefCell::new(HashMap::new());
    project(
        "DUE",
        include_str!("../../../semantics/hvm/due.tsv"),
        |x, _| {
            let mut cache = cache.borrow_mut();
            let base = cache
                .entry(x[4].to_string())
                .or_insert_with(|| {
                    let img = escrow(x[4], pp, cc, dd);
                    let before = init(&earlier, H - 1, &[(&p, 200 * HAC), (&w, 1000 * HAC)]);
                    let deploy = tx(3, &[&w], zhu(FEE), 99, 1, vec![deployment(1, &img)]);
                    let issue_tx = tx(
                        3,
                        &[&p],
                        zhu(FEE),
                        99,
                        2,
                        vec![issue(meta(1025, pp, 8), zhu(8 * HAC))],
                    );
                    let pre = decide(&earlier, &before, &[deploy, issue_tx], "ACCEPT", "");
                    let deposit = tx(
                        3,
                        &[&p],
                        zhu(FEE),
                        99,
                        3,
                        vec![payment(pp, pp, bb, 1025, 8)],
                    );
                    let used = measured(&earlier, &pre, std::slice::from_ref(&deposit), 0);
                    assert_eq!(used.cost[2], 64 + 1048 + 8);
                    let funded = fund(&pre, pp, 100 * HAC + FEE + PRICE * used.used() as u64);
                    decide(&earlier, &funded, &[deposit], "ACCEPT", "")
                })
                .clone();
            let start = advance(&base, H + n(x, 1));
            assert_eq!(zbal(&start, pp), 100 * HAC);
            slot(
                &start,
                bb,
                b"k",
                record(H, 2400, 2400, Value::Bytes(K.to_vec())),
            );
            simple(&start, b, &[(b'r', 0)]);
            assert_eq!(amount(&start, bb, 1025), 8);
            let care = match x[2] {
                "PASS" => 0,
                "RENT" => 1,
                "SAVE" => 2,
                _ => unreachable!(),
            };
            let signal = match x[5] {
                "go" => 0,
                "park" => 1,
                "late" => 2,
                _ => unreachable!(),
            };
            let filing = |id| {
                tx(
                    3,
                    &[&p],
                    zhu(FEE),
                    99,
                    id,
                    vec![msg(&[1, 3, 5, 100, care]), payment(pp, bb, cc, 1025, 3)],
                )
            };
            let settle = |id, s| {
                tx(
                    3,
                    &[&p],
                    zhu(FEE),
                    99,
                    id,
                    vec![
                        msg(&[s]),
                        select(1, 1, vec![payout(bb, dd), payout(bb, pp), pay(ff, zhu(1))]),
                    ],
                )
            };
            let x_tx = filing(5);
            let x_report = measured(&c, &start, std::slice::from_ref(&x_tx), 0);
            assert!(x_report.error.is_none());
            assert_eq!(x_report.cost[2], n(x, 48) as i64);
            assert_eq!(x_report.cost[3], 423);
            assert_eq!(posting(&x_report), vec![byte(x[10])]);
            let mut tip = start.clone();
            let mut receipts = vec![];
            let mut txs = vec![];
            let gap = n(x, 3);
            if gap == 0 {
                txs.push(x_tx)
            } else {
                let (out, rc) = verdict_with_receipts(&c, &tip, &[x_tx], "ACCEPT", "");
                receipts.extend(rc);
                tip = out;
                for _ in 1..gap {
                    tip = decide(&c, &tip, &[], "ACCEPT", "")
                }
                slot(&tip, bb, b"k", physical(x[9]));
                simple(&tip, b, &[(b'r', n(x, 10) as u8)]);
                assert_eq!(tip.bind().height + 1, n(x, 11))
            }
            txs.push(settle(6, signal));
            let why = match x[23] {
                "D.SLOAD.559" => fault("559"),
                _ => "deferred|revert",
            };
            let (out, rc) = verdict_with_receipts(&c, &tip, &txs, x[24], why);
            let report = measured(&c, &tip, &txs, txs.len() - 1);
            assert_eq!(report.cost[2], n(x, 49) as i64);
            assert_eq!(report.cost[3], n(x, 45) as i64);
            assert_eq!(
                posting(&report),
                counts(x[20])
                    .iter()
                    .map(|v| Value::U8(*v as u8))
                    .collect::<Vec<_>>()
            );
            let mut calls = 0;
            let mut resumed = 0;
            let mut registrations = 0;
            for frame in &report.frames {
                for site in &frame.sites {
                    if frame.code[site.pc] == ACTION as u8 {
                        calls += 1;
                        resumed += u64::from(site.resumed.is_some())
                    }
                    if frame.code[site.pc] == NTCTL as u8 {
                        registrations += 1
                    }
                }
            }
            assert_eq!(calls, n(x, 42));
            assert_eq!(registrations, n(x, 43));
            assert_eq!(
                128 * calls + 80 * (report.frames.len() as u64 - 2 * calls),
                n(x, 46)
            );
            assert_eq!(423 * resumed, n(x, 47));
            if !rc.is_empty() {
                assert_eq!(report.rebate, n(x, 53) as i64);
                assert_eq!(
                    rc.last().unwrap().gas_charged,
                    (report.used() - report.rebate).max(0)
                )
            }
            receipts.extend(rc);
            let retained_s = if receipts.is_empty() {
                0
            } else {
                x_report.cost[2]
                    + if receipts.len() == 2 {
                        report.cost[2]
                    } else {
                        0
                    }
            };
            assert_eq!(retained_s, n(x, 50) as i64);
            assert_eq!(out.bind().height, n(x, 36));
            assert_eq!(zbal(&out, ff), n(x, 31));
            histories::sponsor(&c, &start, &out, pp, &receipts, n(x, 26), n(x, 31), 0);
            for (j, who) in [bb, cc, dd, pp].into_iter().enumerate() {
                assert_eq!(amount(&out, who, 1025), n(x, 27 + j))
            }
            simple(&out, b, &[(b'r', n(x, 32) as u8)]);
            slot(&out, bb, b"k", physical(x[33]));
            let future = projected(&out, b, b'k', n(x, 37));
            assert_eq!(
                future
                    .map(|s| (s.live_credit.uint() as u64, s.recover_credit.uint() as u64))
                    .unwrap_or_default(),
                (n(x, 38), n(x, 39))
            );
            let mut probe = vec![];
            if x[41].starts_with("X>") {
                probe.push(filing(7))
            }
            probe.push(settle(8, 0));
            match x[41].trim_start_matches("X>") {
                "closed" => {
                    assert_eq!(amount(&out, bb, 1025), 0);
                    let retry = decide(&c, &out, &probe, "ACCEPT", "");
                    assert_eq!(zbal(&retry, ff), n(x, 31) + 1);
                    simple(&retry, b, &[(b'r', n(x, 32) as u8)]);
                    for who in [bb, cc, dd, pp] {
                        assert_eq!(amount(&retry, who, 1025), amount(&out, who, 1025))
                    }
                }
                "559" => {
                    decide(&c, &out, &probe, "REJECT", fault("559"));
                }
                target => {
                    let paid = decide(&c, &out, &probe, "ACCEPT", "");
                    let (who, bonus) = match target {
                        "P" => (pp, 2),
                        "D" => (dd, 1),
                        _ => unreachable!(),
                    };
                    assert_eq!(amount(&paid, who, 1025), 5);
                    simple(&paid, b, &[(b'r', n(x, 10) as u8 + bonus)]);
                    slot(&paid, bb, b"k", None)
                }
            }
        },
    );
}

// Confirmed initial records.
// The primary setup adjusts P before deposit. Here an ordinary signed
// transfer consumes that excess. B receives the same eight atoms.
#[test]
fn signed_origin_filing() {
    let [p, w, prior] = ["DUE P", "DUE I", "prior M"].map(account);
    let early = Chain::new(addr(&prior));
    let b = contract(&w, 1);
    let pp = addr(&p);
    for policy in ["STAMP", "LIVE", "CLOCK", "LOAD"] {
        verify(&format!("ORIGIN.DUE.{policy}"), "BLOCK", || {
            let img = escrow(policy, pp, addr(&account("DUE C")), addr(&account("DUE D")));
            let before = init(&early, H - 1, &[(&p, 200 * HAC), (&w, 1000 * HAC)]);
            let born = decide(
                &early,
                &before,
                &[
                    tx(3, &[&w], zhu(FEE), 99, 1, vec![deployment(1, &img)]),
                    tx(
                        3,
                        &[&p],
                        zhu(FEE),
                        99,
                        2,
                        vec![issue(meta(1025, pp, 8), zhu(8 * HAC))],
                    ),
                ],
                "ACCEPT",
                "",
            );
            let deposit = tx(
                3,
                &[&p],
                zhu(FEE),
                99,
                3,
                vec![payment(pp, pp, b.to_addr(), 1025, 8)],
            );
            let bill = measured(&early, &born, std::slice::from_ref(&deposit), 0);
            assert_eq!(bill.cost[2], 64 + 1048 + 8);
            let extra = zbal(&born, pp) - 100 * HAC - 2 * FEE - PRICE * bill.used() as u64;
            let drain = tx(
                2,
                &[&p],
                zhu(FEE),
                0,
                4,
                vec![pay(addr(&prior), zhu(extra))],
            );
            let out = decide(&early, &born, &[drain, deposit], "ACCEPT", "");
            slot(
                &out,
                b.to_addr(),
                b"k",
                record(H, 2400, 2400, Value::Bytes(K.to_vec())),
            );
            simple(&out, b, &[(b'r', 0)]);
            assert_eq!(zbal(&out, pp), 100 * HAC);
            assert_eq!(amount(&out, b.to_addr(), 1025), 8);
        });
    }
    finish();
}
