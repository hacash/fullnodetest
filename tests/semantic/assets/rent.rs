//! Byte-exact rental histories. Each dated parent is established by a signed
//! block mined by a setup address distinct from the observed beneficiary.
use super::{books::*, issuance::*, *};
use hvm::state::{KEY_CONTRACT_KV, ValueSto};
use std::{cell::RefCell, collections::HashMap};
use vmwire::rt::{CodeStuff, ContractAbstCall, ContractAbstCallList, ContractSto, ValueKey};
pub const H: u64 = 900000;
pub fn image(hooks: Vec<(u8, Vec<u8>)>) -> ContractSto {
    let entries = hooks
        .into_iter()
        .map(|(k, code)| ContractAbstCall {
            sign: [k].into(),
            code_stuff: CodeStuff {
                conf: Default::default(),
                data: field::BytesW2::from(code).unwrap(),
            },
            ..Default::default()
        })
        .collect();
    ContractSto {
        abstcalls: ContractAbstCallList::from(entries).unwrap(),
        ..Default::default()
    }
}
pub fn deploy(num: u32, s: &ContractSto, price: u64) -> Act {
    Act::ContractDeploy(vmwire::contract::ContractDeploy {
        protocol_cost: zhu(price),
        nonce: num.into(),
        contract: s.clone(),
        marks: Default::default(),
        construct_argv: Default::default(),
    })
}
pub fn deployment(num: u32, s: &ContractSto) -> Act {
    deploy(num, s, (s.size() as u64 + 64) * 5_000_000)
}
pub fn raw_slot(a: Address, k: &[u8]) -> ValueKey {
    let concat = [a.as_ref(), k].concat();
    if concat.len() <= 32 {
        ValueKey::from([&[0][..], &concat].concat())
    } else {
        ValueKey::from([&[1][..], &sys::calculate_hash(&concat)].concat())
    }
}
pub fn slot(p: &Snap, a: Address, k: &[u8], want: Option<ValueSto>) {
    use base::state::StateRead;
    let sk = raw_slot(a, k);
    let data = reader(p);
    let got = VMStateRead::wrap(&data).ctrtkvdb(&sk).unwrap();
    assert_eq!(
        data.get(&state_key(KEY_CONTRACT_KV, &sk)).unwrap(),
        want.as_ref().map(Encode::encode),
        "bytes for {k:?}"
    );
    assert_eq!(got, want);
    note(format!("physical {a:?} {k:?} = {got:?}"));
}
pub fn one(h: u64, v: u8) -> Option<ValueSto> {
    Some(ValueSto::new(h, Value::U8(v), 2100, 0).unwrap())
}
pub fn filler(n: u64) -> Act {
    let [a, b] = (n as u16).to_be_bytes();
    maincall(vec![0xfd, a, b, 0xef])
}
pub fn measured(c: &Chain, p: &Snap, txs: &[Tx], i: usize) -> meter::Report {
    let r = meter::trace(c, p, txs, i);
    meter_note(&r);
    r
}
pub fn exact(rep: &meter::Report, cost: [u64; 4]) {
    assert_eq!(rep.cost, cost.map(|x| x as i64))
}
pub fn paid(c: &Chain, p: &Snap, tip: &Snap, rc: &[TxReceipt], gas: u64) {
    let fees = FEE * rc.len() as u64;
    let burn = check_fees(p, tip, fees, fees, 0);
    assert_eq!(burn, PRICE * gas);
    assert_eq!(rc.iter().map(|x| x.gas_charged as u64).sum::<u64>(), gas);
    assert_eq!(
        zbal(tip, c.miner) - zbal(p, c.miner),
        if rc.is_empty() { 0 } else { 8 * HAC + fees }
    );
}
#[test]
fn restored_rebates() {
    let [a, b, d, e, m, old] =
        ["RBT A", "RBT B", "RBT D", "RBT E", "RBT M", "prior M"].map(account);
    let [aa, bb, dd, ee] = [&a, &b, &d, &e].map(addr);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&old));
    let cache = RefCell::new(HashMap::new());
    project(
        "RBT",
        include_str!("../../../semantics/hvm/rebates.tsv"),
        |x, _| {
            let (age, cash, keep) = (n(x, 1), n(x, 3), x[2] == "KEEP");
            let p = cache
                .borrow_mut()
                .entry((age, cash))
                .or_insert_with(|| {
                    let pre = reg(
                        &init(
                            &earlier,
                            H - age,
                            &[(&a, 525000 + cash + 1161 * PRICE + FEE)],
                        ),
                        1025,
                        aa,
                        100,
                        &[(aa, 100)],
                    );
                    let txs = [tx(
                        3,
                        &[&a],
                        zhu(FEE),
                        32,
                        0,
                        vec![maincall(vec![0x25, 0x26, 0x25, 0x9d, 0xef])],
                    )];
                    let out = decide(&earlier, &pre, &txs, "ACCEPT", "");
                    exact(&measured(&earlier, &pre, &txs, 0), [116, 0, 1045, 0]);
                    advance(&out, H)
                })
                .clone();
            assert_eq!(zbal(&p, aa), 525000 + cash);
            slot(&p, aa, &[1], one(H - age, 2));
            let del = |key: u8| maincall(vec![0x24 + key, 0x9c, 0x2b, 0xee]);
            let choose = select(
                1,
                1,
                vec![
                    select(
                        3,
                        3,
                        vec![
                            del(1),
                            pay(ee, zhu(3)),
                            maincall(vec![if keep { 0x2b } else { 0x2a }, 0xee]),
                        ],
                    ),
                    select(
                        2,
                        2,
                        vec![pay(dd, zhu(5)), del(if x[2] == "MISS" { 2 } else { 1 })],
                    ),
                ],
            );
            let txs = [tx(
                3,
                &[&a],
                zhu(FEE),
                30,
                1,
                vec![choose, filler(n(x, 4)), payment(aa, aa, bb, 1025, 31)],
            )];
            let (out, rc) = verdict_with_receipts(
                &c,
                &p,
                &txs,
                x[15],
                if x[14] == "fee" {
                    "balance|insufficient"
                } else {
                    "gas"
                },
            );
            let rep = measured(&c, &p, &txs, 0);
            exact(&rep, [n(x, 9), n(x, 10), 0, n(x, 11)]);
            assert_eq!(rep.used() as u64, n(x, 13));
            assert_eq!(rep.frames.len(), if keep { 3 } else { 4 });
            assert_eq!(rep.frames[1].returned, Some(Value::Bool(!keep)));
            assert_eq!(rep.rebate, n(x, 7) as i64);
            let retained = x[24] == "original";
            slot(
                &out,
                aa,
                &[1],
                if retained { one(H - age, 2) } else { None },
            );
            slot(&out, aa, &[2], None);
            for (a, i) in [(aa, 19), (dd, 20), (ee, 21), (addr(&m), 22)] {
                assert_eq!(zbal(&out, a), n(x, i))
            }
            assert_eq!(amount(&out, bb, 1025), n(x, 23));
            assert_eq!(amount(&out, aa, 1025), 100 - n(x, 23));
            paid(&c, &p, &out, &rc, n(x, 18) / PRICE);
            let probe = fund(&advance(&out, H + 1), aa, HAC);
            let q = [tx(
                3,
                &[&a],
                zhu(FEE),
                99,
                2,
                vec![maincall(vec![0x25, 0x98, 0x42, 0x26, 0x98, 0x42, 0xef])],
            )];
            decide(&c, &probe, &q, "ACCEPT", "");
            let probe = measured(&c, &probe, &q, 0);
            let sites = &probe.frames[0].sites;
            assert_eq!(sites.len(), 2);
            let live = n(x, 25) / 21;
            let expected = if live == 0 {
                Value::Nil
            } else {
                Value::pack_call_args(vec![Value::U64(live), Value::U64(0)]).unwrap()
            };
            assert_eq!(
                sites[0].resumed.as_ref().unwrap().last().unwrap(),
                &expected
            );
            assert_eq!(
                sites[1].resumed.as_ref().unwrap().last().unwrap(),
                &Value::Nil
            );
        },
    )
}

#[test]
fn redemption() {
    redemption_lane(None);
}

// Release runs all 128,121 signed points in addition to the per-row evidence.
// Debug still exercises each interval separately at both endpoints.
#[cfg(not(debug_assertions))]
#[test]
fn redemption_integer_domain() {
    let total = std::thread::scope(|scope| {
        (0..3)
            .map(|lane| scope.spawn(move || redemption_lane(Some(lane))))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|job| job.join().unwrap())
            .sum::<u64>()
    });
    assert_eq!(total, 7 * 3 * 6101);
}
fn redemption_lane(lane: Option<u64>) -> u64 {
    let [a, w, m, prior] = ["RDM P", "RDM I", "RDM M", "prior M"].map(account);
    let [aa, ww] = [&a, &w].map(addr);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let v = contract(&w, 1);
    let vv = v.to_addr();
    let cache = RefCell::new(HashMap::new());
    let table = include_str!("../../../semantics/hvm/redemption.tsv");
    let run = |x: &[&str], burn: Option<u64>| {
        let (profile, m, budget) = (x[1], n(x, 2), n(x, 3));
        let burn = burn.unwrap();
        note(format!("filler={burn}"));
        assert!(burn >= n(x, 4) && burn <= n(x, 5));
        let age = if matches!(profile, "REUSE" | "LAPSE") {
            100
        } else {
            99
        };
        let retry = !matches!(profile, "TOKEN" | "LAPSE");
        let pick2 = retry && profile != "CASH";
        let d2 = matches!(profile, "COPY" | "TOPUP");
        let q = if profile == "TOPUP" { 10000 } else { 9999 };
        let permit = |key, deny| {
            vec![
                key,
                0x9c,
                0x28,
                0x09,
                1,
                0x42,
                if deny { 0x2a } else { 0x2b },
                0xee,
            ]
        };
        let deferred = vec![if d2 { 0x26 } else { 0x25 }, 0x26, 0x25, 0x9d, 0xef];
        let ta = permit(0x25, retry);
        let ha = permit(if pick2 { 0x26 } else { 0x25 }, false);
        let vault = image(vec![
            (50, deferred.clone()),
            (55, ha.clone()),
            (58, ta.clone()),
            (65, vec![0xef]),
            (68, vec![0x25, 0x27, 0x25, 0x9d, 0xef]),
        ]);
        assert_eq!(vault.size(), 87);
        let seed = cache
            .borrow_mut()
            .entry(profile.to_string())
            .or_insert_with(|| {
                let pre = reg(
                    &init(&earlier, H - age, &[(&w, 100 * HAC)]),
                    1025,
                    ww,
                    5,
                    &[(ww, 5)],
                );
                let txs = [
                    tx(3, &[&w], zhu(FEE), 99, 0, vec![deployment(1, &vault)]),
                    tx(3, &[&w], zhu(FEE), 99, 1, vec![pay(vv, zhu(FEE))]),
                    tx(
                        3,
                        &[&w],
                        zhu(FEE),
                        99,
                        2,
                        vec![payment(ww, ww, vv, 1025, 5)],
                    ),
                ];
                let out = decide(&earlier, &pre, &txs, "ACCEPT", "");
                exact(&measured(&earlier, &pre, &txs, 1), [81, 34, 0, 0]);
                exact(&measured(&earlier, &pre, &txs, 2), [148, 34, 1045, 234]);
                advance(&out, H)
            })
            .clone();
        let p = fund(&seed, aa, budget * PRICE);
        slot(&p, vv, &[1], one(H - age, 3));
        let h = Act::TransferHacFrom(protocol::transfer::TransferHacFrom::new(vv.into(), zhu(q)));
        let txs = [tx(
            3,
            &[&a],
            zhu(FEE),
            m as u8,
            3,
            vec![
                filler(burn),
                select(1, 1, vec![payment(aa, vv, aa, 1025, 5), h]),
            ],
        )];
        let why = match x[7] {
            "LOGIC" => "exists|560",
            "FEE" => "balance|insufficient",
            "R" => "resource|gas",
            _ => "gas|401",
        };
        let (out, rc) = verdict_with_receipts(&c, &p, &txs, x[6], why);
        let rep = measured(&c, &p, &txs, 0);
        exact(&rep, [n(x, 9), n(x, 10) + burn, n(x, 11), n(x, 12)]);
        let codes = rep
            .frames
            .iter()
            .skip(1)
            .map(|f| f.code.clone())
            .collect::<Vec<_>>();
        let mut expect = vec![];
        if x[8] != "T.load" {
            expect.push(ta)
        }
        if x[16] == "1" {
            expect.push(ha)
        }
        if x[18] != "-" {
            expect.push(deferred)
        }
        assert_eq!(codes, expect);
        let ok = x[6] == "ACCEPT";
        let y = if ok && retry { q } else { 0 };
        let charged = if ok {
            assert_eq!(rep.rebate, n(x, 13) as i64);
            (rep.used() - rep.rebate).max(0) as u64
        } else {
            0
        };
        paid(&c, &p, &out, &rc, charged);
        assert_eq!(rep.error.is_none(), ok);
        let (lo, hi) = (n(x, 4), n(x, 5));
        if ok || x[7] == "FEE" {
            let net = n(x, 22) + burn - lo;
            let before_fee = n(x, 24) - (burn - lo) * PRICE;
            assert_eq!(net, n(x, 23) - (hi - burn));
            assert_eq!(before_fee, n(x, 25) + (hi - burn) * PRICE);
            assert_eq!(
                before_fee,
                (budget - net) * PRICE + if retry { q } else { 0 }
            );
            assert_eq!(ok, before_fee >= FEE);
            if ok {
                assert_eq!(charged, net);
                let bit = events(&rc)
                    .into_iter()
                    .filter_map(|e| match e {
                        EventData::AstSelect { selected, .. } => Some(hex::encode(selected)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(bit, vec![x[18]]);
            }
        }
        let offset = if ok { (burn - lo) * PRICE } else { 0 };
        assert_eq!(zbal(&out, aa), n(x, 28) - offset);
        if burn == hi {
            assert_eq!(zbal(&out, aa), n(x, 29));
        }
        assert_eq!(
            zbal(&out, aa),
            if !ok {
                budget * PRICE
            } else {
                (budget - charged) * PRICE + y - FEE
            }
        );
        assert_eq!(zbal(&out, vv), 10000 - y);
        assert_eq!(amount(&out, aa, 1025), n(x, 30));
        assert_eq!(amount(&out, vv, 1025), 5 - n(x, 30));
        for (key, i) in [(1, 31), (2, 32)] {
            let data = match x[i] {
                "OLD" => one(H - age, 3),
                "NEW" => one(H, 2),
                "-" => None,
                _ => unreachable!(),
            };
            slot(&out, vv, &[key], data);
            if lane.is_none() {
                let at = if ok { H + 1 } else { H };
                let want = match x[i] {
                    "OLD" if age == 99 && !ok => Some((21, 3)),
                    "NEW" => Some((2079, 2)),
                    _ => None,
                };
                let value = load(&out, v, key, at).unwrap();
                assert_eq!(value, want.map_or(Value::Nil, |(_, t)| Value::U8(t)));
                let fresh = projected(&out, v, key, at);
                assert_eq!(
                    fresh.map(|r| (r.live_credit.uint(), r.recover_credit.uint())),
                    want.map(|(l, _)| (l, 0))
                );
                note(format!("RDM key {key} at {at} reads {value:?}"));
            }
            if ok {
                let projected = VMStateRead::wrap(&reader(&out))
                    .storage_get(
                        &vmwire::rt::SpaceCap::new(0),
                        &hvm::gas::GasExtra::new(0, 18009, 6100, 111911),
                        H + 1,
                        &v,
                        &Value::U8(key),
                    )
                    .unwrap();
                assert_eq!(
                    projected.map(|s| s.live_credit.uint()),
                    (x[i] == "NEW").then_some(2079)
                );
            }
        }
    };
    let Some(lane) = lane else {
        project("RDM", table, run);
        return 0;
    };
    let mut expected = HashMap::new();
    let mut total = 0;
    for r in table.lines().skip(1) {
        let x = r.split('\t').collect::<Vec<_>>();
        let cursor = expected.entry((x[1], x[2])).or_insert(0);
        let (lo, hi) = (n(&x, 4), n(&x, 5));
        assert_eq!(*cursor, lo);
        *cursor = hi + 1;
        for b in (lo..=hi).filter(|b| b % 3 == lane) {
            let id = format!("{}.{b:04}", x[0]);
            verify(&id, "BLOCK", || run(&x, Some(b)));
            total += 1;
        }
    }
    assert_eq!(expected.len(), 21);
    assert!(expected.values().all(|v| *v == 6101));
    finish();
    total
}
use vmwire::rt::{ContractUserFunc, ContractUserFuncList, FuncArgvTypes, ValueTy};
pub fn ext(selector: u8, data: Vec<u8>) -> ContractUserFunc {
    ContractUserFunc {
        sign: [0, 0, 0, selector].into(),
        fncnf: [0x80].into(),
        pmdf: FuncArgvTypes::from_types(Some(ValueTy::U8), vec![ValueTy::U8]).unwrap(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: field::BytesW2::from(data).unwrap(),
        },
        ..Default::default()
    }
}
pub fn methods(mut img: ContractSto, fs: Vec<ContractUserFunc>) -> ContractSto {
    img.userfuncs = ContractUserFuncList::from(fs).unwrap();
    img
}
pub fn extcall(index: u8, selector: u8) -> Vec<u8> {
    vec![0x25, 0x14, index, 0, 0, 0, selector, 0x42]
}
pub fn call(sel: u8) -> Act {
    maincall([extcall(1, sel), vec![0xef]].concat())
}
pub fn caller(a: &Account, contracts: &[ContractAddress], m: u8, id: u64, acts: Vec<Act>) -> Tx {
    let list = std::iter::once(addr(a))
        .chain(contracts.iter().map(|v| v.to_addr()))
        .collect::<Vec<_>>();
    signed(3, &[a], &list, zhu(FEE), m, NOW - 200 + id, acts)
}
pub fn projected(p: &Snap, v: ContractAddress, k: u8, h: u64) -> Option<ValueSto> {
    VMStateRead::wrap(&reader(p))
        .storage_get(
            &vmwire::rt::SpaceCap::new(0),
            &hvm::gas::GasExtra::new(0, 18009, 6100, 111911),
            h,
            &v,
            &Value::U8(k),
        )
        .unwrap()
}
pub fn load(p: &Snap, v: ContractAddress, k: u8, h: u64) -> vmwire::rt::VmrtRes<Value> {
    VMStateRead::wrap(&reader(p))
        .contract_kv_verdict(
            20,
            &vmwire::rt::SpaceCap::new(0),
            h,
            &v.to_addr(),
            &Value::U8(k),
        )
        .unwrap()
        .into_sload_result()
}
pub fn fault(code: &str) -> &'static str {
    match code.trim_start_matches('F') {
        "553" => "553|notexist|not exist|notfound|not found",
        "559" => "559|notactive|not active",
        "560" => "560|exists",
        "561" => "561|valuetype",
        _ => "floor",
    }
}
fn records(p: &Snap, v: ContractAddress, token: &str) {
    let (slots, _) = token.split_once('~').unwrap();
    for (k, data) in slots.split('/').enumerate() {
        let val = if data == "-" {
            None
        } else {
            let d = counts(data);
            Some(ValueSto::new(d[0], Value::U8(d[3] as u8), d[1], d[2]).unwrap())
        };
        slot(p, v.to_addr(), &[k as u8 + 1], val)
    }
}
#[path = "cash_rxp.rs"]
mod cash_rxp;

fn rxp_parent(earlier: &Chain, w: &Account, a: &Account, profile: &str) -> Snap {
    let age = match profile {
        "RESCUE" => 199,
        "REOPEN" => 100,
        _ => 99,
    };
    let mut ctor = vec![0x25, 0x25, 0x25, 0x9d];
    if matches!(profile, "GRACE" | "RESCUE" | "PRIOR" | "HOLD") {
        ctor.extend([0x25, 0x25, 0x9e])
    }
    if matches!(profile, "PRIOR" | "HOLD") {
        ctor.extend([0x26, 0x26, 0x25, 0x9d])
    }
    if profile == "HOLD" {
        ctor.extend([0x26, 0x25, 0x9e])
    }
    ctor.resize(14, 0xfe);
    ctor.push(0xef);
    let model = methods(
        image(vec![(0, ctor)]),
        vec![
            ext(1, vec![0x25, 0x25, 0x9f, 0x24, 0xee]),
            ext(
                2,
                vec![
                    0x25, 0x9c, 0x25, 0x26, 0x25, 0x9d, 0x26, 0x26, 0x25, 0x9d, 0x24, 0xee,
                ],
            ),
            ext(3, vec![0x26, 0x26, 0x25, 0x9d, 0x24, 0xee]),
            ext(
                4,
                vec![
                    0x27, 0x26, 0x99, 0x25, 0x9d, 0x26, 0x9c, 0x25, 0x27, 0x9b, 0x24, 0xee,
                ],
            ),
        ],
    );
    assert_eq!(model.size(), 134);
    let out = decide(
        earlier,
        &init(earlier, H - age, &[(w, 100 * HAC), (a, 100 * HAC)]),
        &[tx(3, &[w], zhu(FEE), 99, 0, vec![deployment(1, &model)])],
        "ACCEPT",
        "",
    );
    advance(&out, H)
}

fn rxp_request(a: &Account, v: ContractAddress, x: &[&str], m: u8) -> Tx {
    let action = |sel, deny| {
        maincall([extcall(1, sel), vec![if deny { 0x2a } else { 0x2b }, 0xee]].concat())
    };
    let refuse = !matches!(x[1], "SWAP" | "REOPEN");
    let op = match x[6] {
        "A" => action(1, false),
        "B" => select(1, 1, vec![action(2, refuse), action(3, false)]),
        "C" => action(4, false),
        _ => unreachable!(),
    };
    caller(a, &[v], m, n(x, 4), vec![op])
}

#[test]
fn original_lease() {
    let [a, w, m, prior] = ["RXP P", "RXP I", "RXP M", "prior M"].map(account);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let v = contract(&w, 1);
    let cache = RefCell::new(HashMap::new());
    let table = include_str!("../../../semantics/hvm/rent-sequence.tsv")
        .lines()
        .map(|x| x.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let execute = |last: usize, primary: Option<&[&str]>| {
        let length = n(&table[last], 4) as usize;
        let steps = &table[last + 1 - length..=last];
        let profile = steps[0][1];
        if let Some(r) = primary {
            assert_eq!(r[8], steps.last().unwrap()[9]);
            assert_eq!(
                r[7].split(',').next().unwrap(),
                format!("{} {}", steps[0][2], steps[0][3])
            );
        }
        let refuse = !matches!(profile, "SWAP" | "REOPEN");
        let seed = cache
            .borrow_mut()
            .entry(profile)
            .or_insert_with(|| rxp_parent(&earlier, &w, &a, profile))
            .clone();
        let mut tip = seed.clone();
        let mut receipts = vec![];
        let mut blocks = 0;
        for group in steps.chunk_by(|x, y| x[5] == y[5]) {
            records(&tip, v, group[0][7]);
            assert_eq!(tip.bind().height + 1, n(&group[0], 5));
            let txs = group
                .iter()
                .map(|x| rxp_request(&a, v, x, 57))
                .collect::<Vec<_>>();
            let end = group.last().unwrap();
            let (out, rc) = verdict_with_receipts(
                &c,
                &tip,
                &txs,
                end[9],
                fault(end[10].rsplit('.').next().unwrap()),
            );
            for (i, x) in group.iter().enumerate() {
                note(format!("projection={}", x[0]));
                let rep = measured(&c, &tip, &txs, i);
                exact(&rep, [n(x, 11), n(x, 12), n(x, 13), n(x, 14)]);
                assert_eq!(rep.error.is_none(), x[9] == "ACCEPT");
                if x[9] == "ACCEPT" {
                    assert_eq!(rep.rebate, n(x, 15) as i64);
                    assert_eq!(rep.frames.len(), if x[18] == "IssueO" { 4 } else { 2 });
                    if x[6] == "B" {
                        assert_eq!(rep.frames[0].returned, Some(Value::Bool(refuse)))
                    }
                    if !rc.is_empty() {
                        assert_eq!(rc[i].gas_charged, rep.used() - rep.rebate)
                    }
                }
            }
            if !rc.is_empty() {
                records(&out, v, end[8]);
                blocks += 1;
                receipts.extend(rc)
            } else {
                records(&out, v, group[0][7])
            }
            tip = out;
        }
        histories::sponsor(&c, &seed, &tip, addr(&a), &receipts, blocks, 0, 0);
        let next = tip.bind().height + 1;
        let Some(r) = primary else { return };
        assert_eq!(next, counts(r[13])[0]);
        assert!(r[10].contains(&format!(
            "P {}, M {} zhu",
            zbal(&tip, addr(&a)),
            zbal(&tip, addr(&m))
        )));
        for (i, t) in r[13]
            .split_whitespace()
            .last()
            .unwrap()
            .split('/')
            .enumerate()
        {
            let key = (i + 1) as u8;
            let read = load(&tip, v, key, next);
            let data = projected(&tip, v, key, next);
            if t == "Nil" {
                assert!(data.is_none());
                assert_eq!(read.unwrap(), Value::Nil)
            } else {
                let d = counts(t);
                let s = data.unwrap();
                assert_eq!(
                    (s.live_credit.uint() as u64, s.recover_credit.uint() as u64),
                    (d[0] * 21, d[1] * 21)
                );
                if d[2] == 559 {
                    assert!(read.is_err())
                } else {
                    assert_eq!(read.unwrap(), Value::U8(d[2] as u8))
                }
            }
        }
    };
    for r in cases("RXP") {
        let last = serial(r[15].split(',').next().unwrap());
        verify(r[0], "BLOCK", || execute(last, Some(&r)));
    }
    for (last, x) in table.iter().enumerate().skip(1) {
        assert_eq!(serial(x[0]), last);
        verify(x[0], "BLOCK", || execute(last, None));
    }
    finish()
}
pub fn buf(data: &[u8]) -> Vec<u8> {
    let mut bytes = if data.len() > 255 {
        let [a, b] = (data.len() as u16).to_be_bytes();
        vec![0x23, a, b]
    } else {
        vec![0x22, data.len() as u8]
    };
    bytes.extend(data);
    bytes
}
pub fn wrap(mut body: Vec<u8>) -> Vec<u8> {
    body.extend([0x24, 0xee]);
    body
}
pub fn floor_hac(a: Address) -> Act {
    Act::BalanceFloor(protocol::guard::BalanceFloor::new(
        a.into(),
        zhu(1),
        Default::default(),
        Default::default(),
    ))
}
fn lease_data(profile: &str) -> Value {
    match profile {
        "W" => Value::Bytes(vec![0x63; 6]),
        "Z" => Value::Bytes(vec![0x62; 6]),
        "Y" => Value::Bytes(vec![0x5a; 12]),
        "Nil" => Value::Nil,
        t => {
            let v = counts(t);
            Value::pack_call_args(vec![Value::U64(v[0]), Value::U64(v[1])]).unwrap()
        }
    }
}
fn lease_state(token: &str) -> Option<ValueSto> {
    if token == "∅" {
        return None;
    }
    let t = counts(token);
    Some(ValueSto::new(H + 1 + t[0], lease_data(&token[..1]), t[1], t[2]).unwrap())
}
#[test]
fn lease_boundaries() {
    let [a, w, m, prior, f] = ["LSE M", "LSE I", "LSE miner", "prior M", "LSE F"].map(account);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let v = contract(&w, 1);
    let ops = ["K", "V", "L", "R", "E", "D", "N"];
    let selector = |op: &str| ops.iter().position(|&s| s == op).unwrap() as u8 + 1;
    let action = |op: &str| {
        [
            buf(&[1]),
            match op {
                "K" => vec![0x98, 0x42],
                "V" => vec![0x99, 0x42],
                "L" => vec![0x25, 0x9f],
                "R" => vec![0x25, 0x9e],
                "E" => [buf(&[0x62; 6]), vec![0x9b]].concat(),
                "D" => vec![0x9c],
                "N" => [buf(&[0x63; 6]), vec![0x25, 0x9d]].concat(),
                _ => unreachable!(),
            },
        ]
        .concat()
    };
    let mut functions = ops
        .iter()
        .map(|s| ext(selector(s), wrap(action(s))))
        .collect::<Vec<_>>();
    for i in ops {
        for j in ops {
            functions.push(ext(
                10 * selector(i) + selector(j),
                wrap([action(i), action(j)].concat()),
            ))
        }
    }
    functions.push(ext(
        8,
        wrap([buf(&[1]), buf(b"ABCD"), vec![0x25, 0x9d], action("R")].concat()),
    ));
    functions.push(ext(
        9,
        wrap([buf(&[1]), buf(&[0x5a; 12]), vec![0x9b]].concat()),
    ));
    let img = methods(image(vec![]), functions);
    let lib = methods(image(vec![]), vec![ext(1, wrap(vec![]))]);
    let pre = init(&earlier, H - 1, &[(&w, 1000 * HAC), (&a, 100 * HAC)]);
    let born = decide(
        &earlier,
        &pre,
        &[
            tx(3, &[&w], zhu(FEE), 99, 0, vec![deployment(1, &img)]),
            tx(3, &[&w], zhu(FEE), 99, 1, vec![deployment(2, &lib)]),
        ],
        "ACCEPT",
        "",
    );
    let created = decide(
        &earlier,
        &born,
        &[caller(&w, &[v], 99, 2, vec![call(8)])],
        "ACCEPT",
        "",
    );
    let parent = decide(
        &earlier,
        &created,
        &[caller(&w, &[v], 99, 3, vec![call(9)])],
        "ACCEPT",
        "",
    );
    project(
        "LSE",
        include_str!("../../../semantics/catalog/leases.tsv"),
        |x, _| {
            let start = advance(&parent, H + 1 + n(x, 1));
            slot(&start, v.to_addr(), &[1], lease_state("Y@0(2376,2400)"));
            let split = x[4] == "SPLIT";
            let pair = 10 * selector(x[2]) + selector(x[3]);
            let mut tip = start.clone();
            let mut receipts = vec![];
            for k in 0..if split && x[13] != "first" { 2 } else { 1 } {
                let acts = match x[4] {
                    "DROP" => vec![select(
                        1,
                        1,
                        vec![
                            maincall([extcall(1, pair), vec![0x2a, 0xee]].concat()),
                            pay(addr(&f), zhu(1)),
                        ],
                    )],
                    "LATE" => vec![call(pair), floor_hac(addr(&f))],
                    "SPLIT" => vec![call(selector(x[k + 2]))],
                    _ => vec![call(pair)],
                };
                let txs = [caller(&a, &[v], 99, 4 + k as u64, acts)];
                let expect = if split && k == 0 && x[13] != "first" {
                    "ACCEPT"
                } else {
                    x[14]
                };
                let why = match x[13] {
                    "first" => fault(x[5]),
                    "second" => fault(x[9]),
                    _ => "floor",
                };
                let (out, rc) = verdict_with_receipts(&c, &tip, &txs, expect, why);
                let rep = measured(&c, &tip, &txs, 0);
                let sto = if split {
                    n(x, 7 + 4 * k)
                } else {
                    n(x, 7) + n(x, 11)
                };
                assert_eq!(rep.cost[2], sto as i64);
                let edge = match x[4] {
                    "DROP" => {
                        if expect == "ACCEPT" {
                            80
                        } else {
                            40
                        }
                    }
                    _ => 0,
                };
                assert_eq!(rep.cost[3], edge);
                if expect == "ACCEPT" {
                    let rebate = if split {
                        n(x, 18 + k)
                    } else {
                        n(x, 18) + n(x, 19)
                    };
                    assert_eq!(rep.rebate, rebate as i64);
                    assert_eq!(rc[0].gas_charged, (rep.used() - rep.rebate).max(0));
                    if split {
                        slot(&out, v.to_addr(), &[1], lease_state(x[6 + 4 * k]))
                    }
                }
                let sites = &rep.frames[1].sites;
                for (j, s) in sites.iter().enumerate() {
                    let result = x[5 + 4 * (j + k)];
                    if result.starts_with('F') {
                        assert!(s.resumed.is_none());
                        continue;
                    }
                    if result != "ok" {
                        assert_eq!(
                            s.resumed.as_ref().unwrap().last().unwrap(),
                            &lease_data(result)
                        )
                    }
                }
                assert_eq!(sites.len(), if split || x[13] == "first" { 1 } else { 2 });
                tip = out;
                receipts.extend(rc)
            }
            assert_eq!(receipts.len() as u64, n(x, 16));
            assert_eq!(zbal(&tip, addr(&f)), n(x, 17));
            histories::sponsor(&c, &start, &tip, addr(&a), &receipts, n(x, 16), n(x, 17), 0);
            slot(&tip, v.to_addr(), &[1], lease_state(x[15]));
            assert_eq!(tip.bind().height, H + n(x, 20));
            let q = [caller(&a, &[v], 99, 7, vec![call(1)])];
            decide(&c, &tip, &q, "ACCEPT", "");
            let rep = measured(&c, &tip, &q, 0);
            assert_eq!(
                rep.frames[1].sites[0]
                    .resumed
                    .as_ref()
                    .unwrap()
                    .last()
                    .unwrap(),
                &lease_data(x[21])
            );
        },
    )
}

// Confirmed initial records.
#[test]
fn signed_origin_lease() {
    verify("ORIGIN.LSE", "BLOCK", || {
        let [a, w, prior] = ["LSE M", "LSE I", "prior M"].map(account);

        let earlier = Chain::new(addr(&prior));
        let v = contract(&w, 1);
        let ops = ["K", "V", "L", "R", "E", "D", "N"];
        let selector = |op: &str| ops.iter().position(|&s| s == op).unwrap() as u8 + 1;
        let action = |op: &str| {
            [
                buf(&[1]),
                match op {
                    "K" => vec![0x98, 0x42],
                    "V" => vec![0x99, 0x42],
                    "L" => vec![0x25, 0x9f],
                    "R" => vec![0x25, 0x9e],
                    "E" => [buf(&[0x62; 6]), vec![0x9b]].concat(),
                    "D" => vec![0x9c],
                    "N" => [buf(&[0x63; 6]), vec![0x25, 0x9d]].concat(),
                    _ => unreachable!(),
                },
            ]
            .concat()
        };
        let mut functions = ops
            .iter()
            .map(|s| ext(selector(s), wrap(action(s))))
            .collect::<Vec<_>>();
        for i in ops {
            for j in ops {
                functions.push(ext(
                    10 * selector(i) + selector(j),
                    wrap([action(i), action(j)].concat()),
                ))
            }
        }
        functions.push(ext(
            8,
            wrap([buf(&[1]), buf(b"ABCD"), vec![0x25, 0x9d], action("R")].concat()),
        ));
        functions.push(ext(
            9,
            wrap([buf(&[1]), buf(&[0x5a; 12]), vec![0x9b]].concat()),
        ));
        let img = methods(image(vec![]), functions);
        let lib = methods(image(vec![]), vec![ext(1, wrap(vec![]))]);
        let pre = init(&earlier, H - 1, &[(&w, 1000 * HAC), (&a, 100 * HAC)]);
        let born = decide(
            &earlier,
            &pre,
            &[
                tx(3, &[&w], zhu(FEE), 99, 0, vec![deployment(1, &img)]),
                tx(3, &[&w], zhu(FEE), 99, 1, vec![deployment(2, &lib)]),
            ],
            "ACCEPT",
            "",
        );
        let created = decide(
            &earlier,
            &born,
            &[caller(&w, &[v], 99, 2, vec![call(8)])],
            "ACCEPT",
            "",
        );
        let parent = decide(
            &earlier,
            &created,
            &[caller(&w, &[v], 99, 3, vec![call(9)])],
            "ACCEPT",
            "",
        );

        slot(
            &created,
            v.to_addr(),
            &[1],
            Some(ValueSto::new(H, Value::Bytes(b"ABCD".to_vec()), 2400, 2400).unwrap()),
        );
        slot(&parent, v.to_addr(), &[1], lease_state("Y@0(2376,2400)"));
        assert_eq!(zbal(&parent, addr(&a)), 100 * HAC);
    });
    finish();
}
