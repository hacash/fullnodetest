//! Exact billed packets and revision-dependent old-code approval.
use super::{books::*, rent::*, store::*, *};
use base::state::StateRead;
use hvm::budget::*;
use std::{cell::RefCell, collections::HashMap};
use vmwire::rt::{
    Bytecode::*, ContractAddrListW1, ContractEdit, ContractSto, ContractUserFuncList,
};
macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }
pub fn replace(rev: u16, selector: u8, body: Vec<u8>) -> ContractEdit {
    ContractEdit {
        new_revision: rev.into(),
        userfuncs: ContractUserFuncList::from(vec![ext(selector, body)]).unwrap(),
        ..Default::default()
    }
}
pub fn padding_edit(rev: u16, selector: u8, size: usize, code: Vec<u8>) -> ContractEdit {
    let base = replace(rev, selector, code.clone()).size();
    let mut padded = vec![NOP as u8; size - base];
    padded.extend(code);
    let packet = replace(rev, selector, padded);
    assert_eq!(packet.encode().len(), size);
    packet
}
pub fn update(a: ContractAddress, edit: &ContractEdit, burn: u64) -> Act {
    Act::ContractUpdate(vmwire::contract::ContractUpdate {
        protocol_cost: zhu(burn),
        address: a.to_addr(),
        marks: Default::default(),
        edit: edit.clone(),
    })
}
pub fn version(mut o: ContractSto, edit: &ContractEdit) -> ContractSto {
    o.metas.revision = edit.new_revision;
    let mut list = o.userfuncs.as_list().to_vec();
    for e in edit.userfuncs.as_list() {
        if let Some(k) = list.iter().position(|x| x.sign == e.sign) {
            list[k] = e.clone()
        } else {
            list.push(e.clone())
        }
    }
    o.userfuncs = ContractUserFuncList::from(list).unwrap();
    o
}
pub fn check_image(p: &Snap, v: ContractAddress, want: &ContractSto) {
    let r = reader(p);
    let db = VMStateRead::wrap(&r);
    assert_eq!(db.contract(&v).unwrap().as_ref(), Some(want));
    let ed = db.contract_edition(&v).unwrap().unwrap();
    assert_eq!(ed.revision, want.metas.revision);
    assert_eq!(ed.raw_size.uint() as usize, want.size());
    assert_eq!(
        ed.hash,
        field::Hash::from(sys::calculate_hash(want.encode()))
    );
}
fn allowance(p: &Snap, remaining: u64, cap: u64) {
    let state = reader(p);
    let value = read_contract_storage_budget(&state).unwrap().unwrap();
    assert_eq!(value.state_version.uint(), 1);
    assert_eq!(value.remaining_bytes.uint(), remaining as u128);
    assert_eq!(value.applied_capacity_bytes.uint(), cap as u128);
    assert_eq!(state.get(BLOCK_BUDGET_START_KEY).unwrap(), None);
    assert_eq!(state.get(BLOCK_BUDGET_USED_KEY).unwrap(), None);
    note(format!("allowance={remaining}/{cap}"));
}
fn opening(p: &Snap) -> (u64, u64) {
    let cfg = mainnet_exec_params::contract_storage_fee_params();
    let header = preview_contract_storage_budget(&reader(p), &cfg, p.bind().height + 1)
        .unwrap()
        .unwrap();
    let rate = cfg
        .discount_periods(header.remaining_start, header.capacity, 10000)
        .unwrap();
    assert_eq!(header.used_discount, 0);
    assert_eq!(header.quota, 16384.min(header.remaining_start));
    (header.remaining_start as u64, rate)
}
pub fn totals(p: &Snap, out: &Snap, deploys: u64, updates: u64, len: u64, burn: u64) {
    let x = counters(p).contracts;
    let y = counters(out).contracts;
    assert_eq!(y.deploy_count.uint() - x.deploy_count.uint(), deploys);
    assert_eq!(y.update_count.uint() - x.update_count.uint(), updates);
    assert_eq!(
        y.charge_bytes_total.uint() - x.charge_bytes_total.uint(),
        len as u128
    );
    assert_eq!(
        y.protocol_cost_burn_238.uint() - x.protocol_cost_burn_238.uint(),
        burn as u128
    )
}
fn budget_images(mode: &str) -> [ContractSto; 2] {
    let mut change = bc![
        ALLOC,
        1,
        P1,
        CALLSELFVIEW,
        0,
        0,
        0,
        1,
        PUT,
        0,
        PU8,
        b'g',
        GET0,
        SPUT
    ];
    change.extend(if mode == "change" {
        bc![GET0, P1, EQ, RET]
    } else {
        bc![END]
    });
    let a = methods(image(vec![(1, change)]), vec![ext(1, bc![P0, RET])]);
    let mut pay = bc![
        PU8,
        b'q',
        P1,
        CALLUSEVIEW,
        0,
        0,
        0,
        0,
        1,
        NTENV,
        1,
        P1,
        CAT,
        ACTVIEW,
        3,
        CU64
    ];
    pay.extend(buf(&(3 * HAC).to_be_bytes()));
    pay.extend(bc![CU64, EQ, AST, SPUT, PNIL, NTCTL, 1, POP]);
    pay.extend(if mode == "sync" {
        bc![PTRUE, RET]
    } else {
        bc![END]
    });
    let mut due = bc![PU8, b'd', PU8, b'q', SGET, SPUT];
    due.extend(if mode == "late" {
        bc![PTRUE, RET]
    } else {
        bc![END]
    });
    let b = image(vec![(50, due), (65, pay)]);
    [a, b]
}
pub fn group_ranges(order: &str, cuts: &str) -> Vec<std::ops::Range<usize>> {
    let mut start = 0;
    let mut groups = vec![];
    for i in 0..order.len() {
        if i == order.len() - 1 || cuts.as_bytes()[i] == b'1' {
            groups.push(start..i + 1);
            start = i + 1;
        }
    }
    groups
}
#[test]
fn repricing() {
    let [a, w, m, f, prior] = ["BUD P", "BUD W", "BUD M", "BUD F", "prior M"].map(account);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let [v, b] = [1, 2].map(|n| contract(&w, n));
    let cache = RefCell::new(HashMap::new());
    project(
        "BUD",
        include_str!("../../../semantics/hvm/budget.tsv"),
        |x, _| {
            let (len, order, cuts, mode) = (n(x, 1), x[2], x[3], x[5]);
            let [old, mut receiver] = budget_images(mode);
            receiver.library = ContractAddrListW1::from(vec![v]).unwrap();
            let start = cache
                .borrow_mut()
                .entry(mode.to_string())
                .or_insert_with(|| {
                    let before = init(&earlier, H - 1, &[(&a, 100 * HAC), (&w, 100 * HAC)]);
                    decide(
                        &earlier,
                        &before,
                        &[
                            tx(3, &[&w], zhu(FEE), 99, 1, vec![deployment(1, &old)]),
                            tx(3, &[&w], zhu(FEE), 99, 2, vec![deployment(2, &receiver)]),
                        ],
                        "ACCEPT",
                        "",
                    )
                })
                .clone();
            allowance(&start, 1_000_000, 1_000_000);
            let d = padding_edit(1, 1, len as usize, bc![P1, RET]);
            let u = padding_edit(2, 1, 128, bc![P2, RET]);
            let offer = match x[4] {
                "LOW" => 640000,
                "HIGH" => 1280000,
                "NEAR" => 639999999,
                "FULL" => 640000000,
                _ => unreachable!(),
            };
            let actions = order
                .bytes()
                .map(|o| match o {
                    b'D' => update(v, &d, len * 5000),
                    b'U' => update(v, &u, offer),
                    b'T' => select(
                        1,
                        1,
                        vec![pay(b.to_addr(), zhu(3 * HAC)), pay(addr(&f), zhu(11))],
                    ),
                    _ => unreachable!(),
                })
                .collect::<Vec<_>>();
            let txs = actions
                .into_iter()
                .enumerate()
                .map(|(i, act)| tx(3, &[&a], zhu(FEE), 99, 9 + i as u64, vec![act]))
                .collect::<Vec<_>>();
            let end = match x[8] {
                "-" => 3,
                t => order.find(&t[..1]).unwrap() + 1,
            };
            let mut tip = start.clone();
            let mut walk = vec![1_000_000];
            let mut bills = vec![];
            let mut evidence = [0u64; 3];
            let mut confirmed = String::new();
            let mut discounted = 0;
            for range in group_ranges(&order[..end], cuts) {
                let group = &txs[range.clone()];
                let (opening, rate) = opening(&tip);
                let fail = range.end == end && x[9] == "REJECT";
                let reason = match x[8] {
                    "U price" => "below the storage fee",
                    "U approval" => "change|revert|approval",
                    _ => "deferred|revert",
                };
                let (out, rc) = verdict_with_receipts(
                    &c,
                    &tip,
                    group,
                    if fail { "REJECT" } else { "ACCEPT" },
                    reason,
                );
                let mut local = 0;
                for (i, pos) in range.clone().enumerate() {
                    let letter = order.as_bytes()[pos];
                    let rep = measured(&c, &tip, group, i);
                    let failed = fail && pos + 1 == end;
                    assert_eq!(rep.error.is_some(), failed);
                    if letter == b'U' {
                        assert_eq!(n(x, 6), rate)
                    }
                    match letter {
                        b'D' | b'U' => {
                            if failed && x[8] == "U price" {
                                assert!(rep.frames.is_empty());
                                continue;
                            }
                            assert_eq!(
                                site_results(&rep, CALLSELFVIEW),
                                vec![Value::U8(if letter == b'D' { 0 } else { 1 })]
                            );
                            evidence[0] += 80;
                            if letter == b'D' {
                                local += len
                            } else if x[4] != "FULL" {
                                local += 128
                            }
                        }
                        b'T' => {
                            let q = n(x, 7);
                            assert_eq!(site_results(&rep, CALLUSEVIEW), vec![Value::U8(q as u8)]);
                            let reads = site_results(&rep, SGET);
                            assert_eq!(
                                reads,
                                if mode == "sync" {
                                    vec![]
                                } else {
                                    vec![Value::U8(q as u8)]
                                }
                            );
                            evidence[0] += 80 * (1 + reads.len() as u64);
                        }
                        _ => unreachable!(),
                    }
                    evidence[1] += rep.cost[3] as u64;
                    evidence[2] += rep.cost[2] as u64;
                }
                if !fail {
                    confirmed.push_str(&order[range]);
                    discounted += local;
                    walk.push((opening - local + 1000).min(1_000_000));
                    bills.extend(rc)
                }
                allowance(&out, *walk.last().unwrap(), 1_000_000);
                tip = out;
            }
            assert_eq!(confirmed, if x[10] == "∅" { "" } else { x[10] });
            assert_eq!(evidence, [n(x, 25), n(x, 26), n(x, 29)]);
            assert_eq!(walk.len() as u64 - 1, n(x, 11));
            if walk.len() > 1 {
                assert_eq!(
                    counts(x[22]),
                    walk.windows(2).flatten().copied().collect::<Vec<_>>()
                )
            }
            assert_eq!(discounted, n(x, 19));
            let (rest, rate) = opening(&tip);
            assert_eq!(rest, n(x, 23));
            assert_eq!(rate * 50000 * 128, n(x, 24));
            // A fresh edit on the surviving edition pays at the current head.
            // The same packet one zhu short fails before the old-code hook.
            let revision = n(x, 12);
            let next_edit = padding_edit(revision as u16 + 1, 1, 128, bc![P3, RET]);
            let minimum = n(x, 24) / 100;
            let price_probe = |amount| {
                tx(
                    3,
                    &[&a],
                    zhu(FEE),
                    99,
                    72,
                    vec![update(v, &next_edit, amount)],
                )
            };
            let low = [price_probe(minimum - 1)];
            decide(&c, &tip, &low, "REJECT", "below the storage fee");
            assert!(measured(&c, &tip, &low, 0).frames.is_empty());
            let exact = [price_probe(minimum)];
            let veto = revision == 1 && mode == "change";
            let q = decide(
                &c,
                &tip,
                &exact,
                if veto { "REJECT" } else { "ACCEPT" },
                "change|revert|approval",
            );
            let report = measured(&c, &tip, &exact, 0);
            assert_eq!(report.error.is_some(), veto);
            assert!(!report.frames.is_empty());
            if !veto {
                let current = VMStateRead::wrap(&reader(&tip))
                    .contract(&v)
                    .unwrap()
                    .unwrap();
                check_image(&q, v, &version(current, &next_edit));
                totals(&tip, &q, 0, 1, 128, n(x, 24));
                assert_eq!(
                    check_fees(&tip, &q, FEE, FEE, minimum),
                    PRICE * report.used() as u64
                );
            }
            let first = version(old.clone(), &d);
            let next = version(first.clone(), &u);
            check_image(&tip, v, &[old, first, next][n(x, 12) as usize]);
            check_image(&tip, b, &receiver);
            status(&tip, v, &[("g", byte(x[13]))]);
            status(&tip, b, &[("q", byte(x[14])), ("d", byte(x[15]))]);
            assert_eq!(zbal(&tip, b.to_addr()), n(x, 16) * HAC);
            assert_eq!(zbal(&tip, addr(&f)), n(x, 17));
            assert_eq!(zbal(&tip, c.miner), n(x, 21));
            totals(&start, &tip, 0, n(x, 12), n(x, 18), n(x, 20));
            let fees = bills.len() as u64 * FEE;
            let burnt = n(x, 20) / 100;
            let gas = check_fees(&start, &tip, fees, fees, burnt);
            assert_eq!(
                gas,
                PRICE * bills.iter().map(|b| b.gas_charged as u64).sum::<u64>()
            );
            assert_eq!(
                zbal(&tip, addr(&a)),
                100 * HAC - fees - burnt - gas - n(x, 16) * HAC - n(x, 17)
            );
            let q = [caller(&a, &[v], 99, 27, vec![call(1)])];
            decide(&c, &tip, &q, "ACCEPT", "");
            assert_eq!(
                measured(&c, &tip, &q, 0).frames[1].returned,
                Some(Value::U8(n(x, 12) as u8))
            );
        },
    );
}

fn deploy_size(size: usize) -> ContractSto {
    let mut methods_list = vec![];
    let mut room = size - 64 - 25;
    while room > 0 {
        let n = if room > 4000 { 3000 } else { room };
        let mut body = vec![NOP as u8; n - 15];
        body.extend(bc![P0, RET]);
        methods_list.push(ext(methods_list.len() as u8 + 1, body));
        room -= n;
    }
    let o = methods(image(vec![]), methods_list);
    assert_eq!(o.size() + 64, size);
    o
}
fn priced(nonce: u32, n: usize, burn_238: u64) -> Act {
    let Act::ContractDeploy(mut d) = deploy(nonce, &deploy_size(n), 0) else {
        unreachable!()
    };
    d.protocol_cost = if burn_238 == 0 {
        Amount::zero()
    } else {
        Amount::coin(burn_238, 238)
    };
    Act::ContractDeploy(d)
}
fn deplete(c: &Chain, p: &Snap, a: &Account, nonce: u32, len: u64, periods: u64) -> Snap {
    let left = len / 2;
    let mut txs = vec![];
    for (i, n) in (if len >= 16000 {
        vec![left, len - left]
    } else {
        vec![len]
    })
    .into_iter()
    .enumerate()
    {
        txs.push(tx(
            3,
            &[a],
            zhu(FEE),
            99,
            i as u64,
            vec![priced(nonce + i as u32, n as usize, n * periods * 50000)],
        ))
    }
    decide(c, p, &txs, "ACCEPT", "")
}
#[test]
fn pricing_and_allowance() {
    let [a, w, m, prior] = ["STORE M", "STORE W", "STORE miner", "prior M"].map(account);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let ctr = contract(&w, 1);
    for r in cases("STORE").into_iter().skip(33) {
        let i = serial(r[0]);
        let model = i >= 41;
        verify(r[0], if model { "MODEL_BLOCK" } else { "BLOCK" }, || {
            let empty = |h| init(&earlier, h, &[(&a, 1000 * HAC), (&w, 1000000 * HAC)]);
            if i >= 41 {
                return model_budget(i, &c, &earlier, &a, &w);
            }
            if i <= 38 {
                let start = match i {
                    36 | 37 => deplete(
                        &earlier,
                        &empty(H - 1),
                        &w,
                        1,
                        if i == 36 { 2000 } else { 2001 },
                        10,
                    ),
                    38 => {
                        let mut p = empty(H - 65);
                        for step in 0..65 {
                            let b = 1_000_000 - 15384 * step;
                            let len = 16384.min(b);
                            let periods = 10 * ((1_000_000 - b + 999) / 1000).max(1);
                            assert_eq!(opening(&p), (b, periods));
                            p = deplete(&earlier, &p, &w, step as u32 * 2 + 1, len, periods);
                            allowance(&p, b - len + 1000, 1_000_000)
                        }
                        p
                    }
                    _ => empty(H),
                };
                let (periods, items, after) = match i {
                    34 => (
                        10,
                        vec![(8192, 4096000000), (8192, 4096000000), (128, 64000000000)],
                        984616,
                    ),
                    35 => (10, vec![(8192, 4096000000), (8193, 4096499999999)], 1000000),
                    36 => (10, vec![(128, 64000000)], 999872),
                    37 => (20, vec![(128, 64000000)], 998999),
                    _ => (9990, vec![(1000, 499500000000)], 1000),
                };
                assert_eq!(opening(&start).1, periods);
                let make = |items: &[(usize, u64)]| {
                    items
                        .iter()
                        .enumerate()
                        .map(|(j, &(len, burn))| {
                            tx(
                                3,
                                &[&a],
                                zhu(FEE),
                                99,
                                3 + j as u64,
                                vec![priced(1 + j as u32, len, burn)],
                            )
                        })
                        .collect::<Vec<_>>()
                };
                let (out, rc) = verdict_with_receipts(
                    &c,
                    &start,
                    &make(&items),
                    r[8],
                    if i == 35 {
                        "quota|8192"
                    } else {
                        "below the storage fee"
                    },
                );
                let live = &items[..rc.len()];
                let burn = live.iter().map(|x| x.1).sum::<u64>();
                let bytes = live.iter().map(|x| x.0 as u64).sum();
                totals(&start, &out, rc.len() as u64, 0, bytes, burn);
                assert_eq!(burns(&rc, 40).len(), live.len());
                for (j, &(len, _)) in live.iter().enumerate() {
                    check_image(&out, contract(&a, 1 + j as u32), &deploy_size(len))
                }
                let fees = FEE * rc.len() as u64;
                let gas = check_fees(&start, &out, fees, fees, burn / 100);
                assert_eq!(zbal(&out, addr(&a)), 1000 * HAC - fees - gas - burn / 100);
                assert_eq!(
                    zbal(&out, c.miner),
                    if fees != 0 { 8 * HAC + fees } else { 0 }
                );
                assert_eq!(opening(&out).0, after);
                if i != 35 {
                    allowance(&out, after, 1_000_000)
                }
                match i {
                    34 => assert_eq!(opening(&out).1, 160),
                    35 => {
                        let tip = decide(
                            &c,
                            &out,
                            &make(&[(8192, 4096000000), (8193, 4096500000000)]),
                            "ACCEPT",
                            "",
                        );
                        allowance(&tip, 992808, 1_000_000)
                    }
                    36 => allowance(&decide(&c, &out, &[], "ACCEPT", ""), 1_000_000, 1_000_000),
                    37 => {
                        decide(&c, &out, &make(&[(128, 128000000)]), "ACCEPT", "");
                    }
                    38 => assert_eq!(opening(&decide(&c, &out, &[], "ACCEPT", "")), (2000, 9980)),
                    _ => unreachable!(),
                }
                return;
            }
            let mut hook = bc![P1, P1, SRENT, P1, P1, SPUT];
            hook.extend(if i == 39 { bc![END] } else { bc![PTRUE, RET] });
            let bootstrap = [bc![P1], buf(b"ABCD"), bc![P1, SNEW, P1, P1, SRECV]].concat();
            let old = methods(
                image(vec![(1, hook)]),
                vec![ext(1, wrap(bc![P1, SSTAT, POP])), ext(2, wrap(bootstrap))],
            );
            let origin = decide(
                &earlier,
                &empty(H - 1),
                &[tx(3, &[&w], zhu(FEE), 99, 0, vec![deployment(1, &old)])],
                "ACCEPT",
                "",
            );
            let before = decide(
                &earlier,
                &origin,
                &[caller(&w, &[ctr], 99, 2, vec![call(2)])],
                "ACCEPT",
                "",
            );
            let start = advance(&before, H + 100);
            slot(&start, ctr.to_addr(), &[1], t());
            let edit = padding_edit(1, 1, 256, wrap(bc![P1, SLOAD, POP, P1, SGET, POP]));
            let mut txs = vec![tx(
                3,
                &[&a],
                zhu(FEE),
                99,
                3,
                vec![update(ctr, &edit, 1280000)],
            )];
            if i == 39 {
                txs.push(caller(&a, &[ctr], 99, 4, vec![call(1)]))
            }
            let (out, rc) = verdict_with_receipts(&c, &start, &txs, r[8], "change|revert");
            assert_eq!(measured(&c, &start, &txs, 0).cost[2], 88);
            allowance(&out, 1000000, 1000000);
            if i == 39 {
                let rep = measured(&c, &start, &txs, 1);
                assert_eq!(rep.cost[2], 32);
                assert_eq!(
                    site_results(&rep, SLOAD),
                    vec![Value::Bytes(b"ABCD".to_vec())]
                );
                assert_eq!(site_results(&rep, SGET), vec![Value::U8(1)]);
                slot(
                    &out,
                    ctr.to_addr(),
                    &[1],
                    record(H + 100, 2400, 2400, Value::Bytes(b"ABCD".to_vec())),
                );
                assert!(load(&out, ctr, 1, H + 200).is_err());
                check_image(&out, ctr, &version(old, &edit));
                simple(&out, ctr, &[(1, 1)]);
                totals(&start, &out, 0, 1, 256, 128000000);
                assert_eq!(burns(&rc, 41).len(), 1);
                let gas = check_fees(&start, &out, 2 * FEE, 2 * FEE, 1280000);
                assert_eq!(zbal(&out, addr(&a)), 1000 * HAC - 2 * FEE - gas - 1280000);
            } else {
                slot(&out, ctr.to_addr(), &[1], t());
                simple(&out, ctr, &[]);
                check_image(&out, ctr, &old);
                totals(&start, &out, 0, 0, 0, 0);
                let q = [caller(&a, &[ctr], 99, 9, vec![call(1)])];
                decide(&c, &out, &q, "ACCEPT", "");
                assert_eq!(
                    site_results(&measured(&c, &out, &q, 0), SSTAT),
                    vec![Value::pack_call_args(vec![Value::U64(0), Value::U64(100)]).unwrap()]
                );
            }
        });
    }
    finish()
}

// Only the two explicit STORE parameter models use this adapter. The wire,
// authentication, HVM binding and lifecycle delegate to the Mainnet engine.
use base::{params::ParamTable, state::StateLayer};
use engine::receipts::{ExecuteProduct, ReceiptConfig};
use engine::{Engine, EngineConfig, ExecutionConfig};
use mainnet::Mainnet;
#[path = "../publication.rs"]
mod model_publish;
fn compact_binary() -> bool {
    false
}
fn pack(bytes: &[u8]) -> serde_json::Value {
    serde_json::json!(hex::encode(bytes))
}
struct StorageModel(usize);
impl base::ProtocolTypes for StorageModel {
    type Action = Act;
    type Prelude = mainnet::CoinbaseTx;
}
impl EngineConfig for StorageModel {
    type Hasher = mainnet::X16rs;
    fn address_policy(&self) -> chain_policy::ChainPolicy {
        Mainnet.address_policy()
    }
    fn params(&self) -> sys::Ret<ParamTable> {
        let mut table = Mainnet.params()?;
        match self.0 {
            41 => {
                let mut cfg = mainnet_exec_params::contract_storage_fee_params();
                cfg.supplement_schedule.push((H, 2000));
                table.put_replace(cfg)
            }
            42 => table.put_replace(hvm::contract_vm::ContractStorageFreeBytes {
                deploy: 192,
                update: 128,
            }),
            _ => unreachable!(),
        }
        hvm::validate_params(&table)?;
        Ok(table)
    }
    fn chain_id(&self) -> u32 {
        Mainnet.chain_id()
    }
    fn mint_params(&self) -> base::consensus::MintParams {
        Mainnet.mint_params()
    }
    fn flags_at(&self, h: u64) -> base::upgrade::UpgradeFlags {
        Mainnet.flags_at(h)
    }
    fn protocol_rules_at(&self, h: u64) -> base::tx_view::ProtocolRules {
        Mainnet.protocol_rules_at(h)
    }
    fn genesis(&self) -> sys::Ret<mainnet::BlockRef> {
        Mainnet.genesis()
    }
    fn genesis_state_rows(&self) -> sys::Ret<Vec<(Vec<u8>, Vec<u8>)>> {
        Mainnet.genesis_state_rows()
    }
}
impl ExecutionConfig for StorageModel {
    type Shared = <Mainnet as ExecutionConfig>::Shared;
    type TxExt = hvm::HvmTx;
    fn bind_execution(
        &self,
        p: &ParamTable,
        a: &chain_policy::ChainPolicy,
    ) -> sys::Ret<Self::Shared> {
        Mainnet.bind_execution(p, a)
    }
    fn new_extension(s: &Self::Shared) -> Self::TxExt {
        Mainnet::new_extension(s)
    }
    fn begin_block(s: &Self::Shared, l: &mut dyn StateLayer, h: u64) -> sys::Rerr {
        Mainnet::begin_block(s, l, h)
    }
    fn end_block(s: &Self::Shared, l: &mut dyn StateLayer, h: u64, fast: bool) -> sys::Rerr {
        Mainnet::end_block(s, l, h, fast)
    }
    fn tx_rules(&self) -> &dyn protocol::exec::TxRules {
        Mainnet.tx_rules()
    }
}
fn model_budget(i: usize, c: &Chain, earlier: &Chain, a: &Account, w: &Account) {
    let setup = init(earlier, H - 1, &[(a, 1000 * HAC), (w, 1000 * HAC)]);
    let old = methods(image(vec![(2, bc![END])]), vec![ext(1, bc![P0, RET])]);
    let ctr = contract(w, 1);
    let start = if i == 41 {
        let prior = deplete(earlier, &setup, w, 1, 3001, 10);
        allowance(&prior, 997999, 1000000);
        prior
    } else {
        decide(
            earlier,
            &setup,
            &[tx(3, &[w], zhu(FEE), 99, 1, vec![deployment(1, &old)])],
            "ACCEPT",
            "",
        )
    };
    use engine::receipts::{DEFAULT_FEATURES, FEE as FEE_EVENTS, Features, GAS_FEE, REWARD};
    let features = Features::from_groups(DEFAULT_FEATURES.iter().copied().chain([
        FEE_EVENTS,
        GAS_FEE,
        REWARD,
        protocol::receipt::BURN,
    ]));
    let storage = engine::memstore::MemStorage::with_receipts(Some(ReceiptConfig {
        features,
        open_height: 0,
        keep_blocks: 4096,
    }));
    let cfg = Engine::open(StorageModel(i), storage).unwrap();
    let execute = |p: &Snap, txs: &[Tx]| {
        let block = c.candidate(p, txs);
        let decoded = cfg.decode_block(block.bytes()).unwrap();
        let out = cfg
            .execute_block(p.clone(), &decoded, &cfg.cap_strict())
            .unwrap();
        for t in txs {
            assert_eq!(
                CoreStateRead::wrap(&reader(&out.snapshot))
                    .tx_exist(&t.id())
                    .unwrap()
                    .unwrap()
                    .uint(),
                p.bind().height + 1
            )
        }
        assert_eq!(out.snapshot.bind().block_hash, block.hash());
        let events = out.step.receipts().unwrap();
        audit::base_bill(c.miner, p, &out.snapshot, txs, events);
        let published = model_publish::Branch::new(p).inspect(p, Some((&out, block.bytes())));
        note(format!(
            "model publication {published} receipts={}",
            hex::encode(events.encode())
        ));
        // Chain::run owns a concrete Engine<Mainnet>. This separate
        // parameter model uses the same publication schema and its own
        // explicit namespace, so an indexer can never treat it as Mainnet.
        use serde_json::json;
        let changes: Vec<_> = out
            .step
            .delta()
            .changes()
            .iter()
            .map(|(key, new)| {
                let old = p.get(key).unwrap();
                assert_eq!(&out.snapshot.get(key).unwrap(), new);
                json!([
                    hex::encode(key),
                    old.as_deref().map(pack),
                    new.as_deref().map(pack)
                ])
            })
            .collect();
        assert_eq!(out.step.parent(), p.id());
        assert_eq!(out.step.child(), out.snapshot.id());
        assert_eq!(out.height, p.bind().height + 1);
        assert_eq!(events.block_hash, block.hash());
        let gas: Vec<_> = events
            .transactions
            .iter()
            .map(|tx| [tx.gas_used, tx.gas_charged])
            .collect();
        assert_eq!(gas.len(), txs.len() + 1);
        let packet = json!({
            "configuration": "StorageModel",
            "model": i,
            "params_digest": hex::encode(cfg.params_digest()),
            "parent": hex::encode(p.id().as_bytes()),
            "child": hex::encode(out.child_id.as_bytes()),
            "height": out.height,
            "hash": hex::encode(block.hash().as_ref()),
            "wire": pack(&block.bytes()),
            "changes": changes,
            "publication": published,
            "gas": gas,
            "receipts": pack(&events.encode()),
            "outcome": "ACCEPT",
        });
        note(format!("STORE_MODEL {packet}"));
        out.snapshot
    };
    let (out, burn, fees) = if i == 41 {
        let p = execute(
            &start,
            &[tx(
                3,
                &[a],
                zhu(FEE),
                99,
                3,
                vec![priced(1, 2500, 2500000000)],
            )],
        );
        allowance(&p, 1997499, 2000000);
        allowance(&execute(&p, &[]), 1999499, 2000000);
        check_image(&p, contract(a, 1), &deploy_size(2500));
        totals(&start, &p, 1, 0, 2500, 2500000000);
        (p, 25000000, FEE)
    } else {
        let edit = padding_edit(1, 2, 192, bc![P1, RET]);

        // Identical signed pair under the unmodified rules with zero free
        // bytes. The first deployment cannot pay the 96,000,000 u238 quote.
        let pair = [
            tx(3, &[a], zhu(FEE), 99, 3, vec![priced(1, 192, 0)]),
            tx(3, &[a], zhu(FEE), 99, 4, vec![update(ctr, &edit, 320000)]),
        ];
        let declined = decide(c, &start, &pair, "REJECT", "below the storage fee");
        let rep = measured(c, &start, &pair, 0);
        assert!(rep.error.is_some() && rep.frames.is_empty());
        assert_eq!(declined.id(), start.id());
        let failed = tx(3, &[a], zhu(FEE), 99, 3, vec![priced(1, 192, 95999900)]);
        decide(c, &start, &[failed], "REJECT", "below the storage fee");
        let min = tx(3, &[a], zhu(FEE), 99, 3, vec![priced(1, 192, 96000000)]);
        let accepted = decide(c, &start, &[min], "ACCEPT", "");
        totals(&start, &accepted, 1, 0, 192, 96000000);
        check_image(&accepted, contract(a, 1), &deploy_size(192));
        note(
            "STORE-042 control, identical wire under strict zero free bytes rejected before update. Signed minimum verified.",
        );
        let p = execute(
            &start,
            &[
                tx(3, &[a], zhu(FEE), 99, 3, vec![priced(1, 192, 0)]),
                tx(3, &[a], zhu(FEE), 99, 4, vec![update(ctr, &edit, 320000)]),
            ],
        );
        allowance(&p, 1000000, 1000000);
        check_image(&p, contract(a, 1), &deploy_size(192));
        check_image(&p, ctr, &version(old, &edit));
        totals(&start, &p, 1, 1, 192, 32000000);
        (p, 320000, 2 * FEE)
    };
    let gas = check_fees(&start, &out, fees, fees, burn);
    assert_eq!(zbal(&out, addr(a)), 1000 * HAC - fees - burn - gas);
    assert_eq!(zbal(&out, c.miner), 8 * HAC + fees);
}

// Expanded signed origins.
#[test]
fn signed_origin_budget_tail() {
    let [a, w, m, f, prior] = ["BUD P", "BUD W", "BUD M", "BUD F", "prior M"].map(account);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let [v, b] = [1, 2].map(|n| contract(&w, n));
    let cache = RefCell::new(HashMap::new());

    let mut done = 0;
    for line in include_str!("../../../semantics/hvm/budget.tsv")
        .lines()
        .skip(1)
    {
        let row = line.split('\t').collect::<Vec<_>>();
        let x = row.as_slice();
        if x[9] != "REJECT" {
            continue;
        }
        let end = x[2].find(&x[8][..1]).unwrap() + 1;
        if end >= 3 || x[3].as_bytes()[end - 1] != b'0' {
            continue;
        }
        done += 1;
        verify(&format!("ORIGIN.{}", x[0]), "BLOCK", || {
            let (len, order, cuts, mode) = (n(x, 1), x[2], x[3], x[5]);
            let [old, mut receiver] = budget_images(mode);
            receiver.library = ContractAddrListW1::from(vec![v]).unwrap();
            let start = cache
                .borrow_mut()
                .entry(mode.to_string())
                .or_insert_with(|| {
                    let before = init(&earlier, H - 1, &[(&a, 100 * HAC), (&w, 100 * HAC)]);
                    decide(
                        &earlier,
                        &before,
                        &[
                            tx(3, &[&w], zhu(FEE), 99, 1, vec![deployment(1, &old)]),
                            tx(3, &[&w], zhu(FEE), 99, 2, vec![deployment(2, &receiver)]),
                        ],
                        "ACCEPT",
                        "",
                    )
                })
                .clone();
            allowance(&start, 1_000_000, 1_000_000);
            let d = padding_edit(1, 1, len as usize, bc![P1, RET]);
            let u = padding_edit(2, 1, 128, bc![P2, RET]);
            let offer = match x[4] {
                "LOW" => 640000,
                "HIGH" => 1280000,
                "NEAR" => 639999999,
                "FULL" => 640000000,
                _ => unreachable!(),
            };
            let actions = order
                .bytes()
                .map(|o| match o {
                    b'D' => update(v, &d, len * 5000),
                    b'U' => update(v, &u, offer),
                    b'T' => select(
                        1,
                        1,
                        vec![pay(b.to_addr(), zhu(3 * HAC)), pay(addr(&f), zhu(11))],
                    ),
                    _ => unreachable!(),
                })
                .collect::<Vec<_>>();
            let txs = actions
                .into_iter()
                .enumerate()
                .map(|(i, act)| tx(3, &[&a], zhu(FEE), 99, 9 + i as u64, vec![act]))
                .collect::<Vec<_>>();

            let reason = match x[8] {
                "U price" => "below the storage fee",
                "U approval" => "change|revert|approval",
                _ => "deferred|revert",
            };
            origin::expanded(&c, &start, &txs, order, cuts, end, reason);
        });
    }
    assert_eq!(done, 51);
    finish();
}
