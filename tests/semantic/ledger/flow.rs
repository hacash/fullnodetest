//! All 336 rows of catalog/flow.tsv, including unvisited suffixes. The
//! expected entry order follows each party's status, never a VM trace.
use crate::{common::*, meter, s::*, validation::*};
use base::CoreStateRead;
use field::{Address, Amount as A, DiamondName, DiamondNameListMax200, SatoshiAuto};
use protocol::{
    guard::BalanceFloor,
    receipt::EventData,
    transfer::{TransferAssetFromTo, TransferHacdFromTo, TransferSatFromTo},
};
use vmwire::rt::{Bytecode::*, Value};
const HEIGHT: u64 = 810_001;
const NAMES: [[u8; 6]; 2] = [*b"WTYUIA", *b"WTYUIH"];
fn code(status: &str) -> Vec<u8> {
    let op = match status {
        "False" => PFALSE,
        "True" => PTRUE,
        "U8(1)" => P1,
        _ => unreachable!(),
    };
    vec![op as u8, RET as u8]
}
fn returns(status: &str) -> Value {
    match status {
        "False" => Value::Bool(false),
        "True" => Value::Bool(true),
        "U8(1)" => Value::U8(1),
        _ => unreachable!(),
    }
}
fn need(a: Address, asset_id: usize, n: u64) -> Act {
    let mut f = BalanceFloor::new(a.into(), A::zero(), 0u64.into(), 0u32.into());
    match asset_id {
        0 => f.hacash = A::mei(n),
        1 => f.satoshi = n.into(),
        2 => f.diamond = (n as u32).into(),
        3 => f.assets.push(asset(1025, n)).unwrap(),
        _ => unreachable!(),
    }
    Act::BalanceFloor(f)
}
fn check(s: &Snap, a: Address, i: usize, n: u64) {
    let b = bal(s, a);
    match i {
        0 => assert_eq!(b.hacash, A::mei(n)),
        1 => assert_eq!(b.satoshi.to_satoshi().uint(), n),
        2 => {
            assert_eq!(b.diamond.uint(), n);
            let r = reader(s);
            let v = CoreStateRead::wrap(&r);
            assert_eq!(
                v.diamond_owned(&a).unwrap().map(|d| d.readable()),
                (n == 2).then(|| "WTYUIAWTYUIH".to_owned())
            );
            for (j, d) in NAMES.iter().enumerate() {
                let name = DiamondName::from(*d);
                let item = v.diamond(&name).unwrap().unwrap();
                assert_eq!(item.address == a, n == 2);
                assert_eq!(item.status.uint(), 1);
                assert_eq!(
                    v.diamond_name(&((j as u32) + 1).into()).unwrap(),
                    Some(name)
                )
            }
        }
        3 => assert_eq!(holding(s, a, 1025), n),
        _ => unreachable!(),
    }
}
fn tail(i: usize) -> Vec<Value> {
    match i {
        0 => vec![Value::Bytes(vec![248, 1, 3])],
        1 => vec![Value::U64(3)],
        2 => vec![Value::U32(2), Value::Bytes(NAMES.concat())],
        3 => vec![Value::U64(1025), Value::U64(3)],
        _ => unreachable!(),
    }
}
fn body(i: usize, from: Address, to: Address) -> Act {
    match i {
        0 => move_hac(from, to, A::mei(3)),
        1 => Act::TransferSatFromTo(TransferSatFromTo::new(from.into(), to.into(), 3u64.into())),
        2 => Act::TransferHacdFromTo(TransferHacdFromTo::new(
            from.into(),
            to.into(),
            DiamondNameListMax200::from(NAMES.map(DiamondName::from).to_vec()).unwrap(),
        )),
        3 => Act::TransferAssetFromTo(TransferAssetFromTo::new(
            from.into(),
            to.into(),
            asset(1025, 3),
        )),
        _ => unreachable!(),
    }
}
struct Pair<'a> {
    b: &'a Book,
    g: &'a Gate,
    p: Snap,
    i: usize,
    s: Address,
    r: Address,
    f: Address,
    sp: &'a str,
    rp: &'a str,
    pre: Vec<Act>,
    es: bool,
    er: bool,
    deliver: bool,
    stop: bool,
    gas: [i64; 4],
}
impl<'a> Pair<'a> {
    fn bind(b: &'a Book, g: &'a Gate, base: &Snap, line: &'a str, cost: i64) -> Self {
        let parts = line.split(", ").collect::<Vec<_>>();
        let i = ["HAC", "SAT", "HACD", "Asset#1025"]
            .iter()
            .position(|&name| name == parts[1])
            .unwrap();
        let sp = &parts[2][2..];
        let rp = &parts[3][2..];
        let slot = |x: &str| match x.split('.').next_back().unwrap() {
            "False" => 0,
            "True" => 1,
            "U8(1)" => 2,
            _ => unreachable!(),
        };
        let mut pre = vec![];
        let s = if sp == "signature" {
            b.bb
        } else if sp.starts_with("P2SH") {
            let (who, w) = proof(code(&sp[5..]));
            pre.push(w);
            who
        } else {
            contract_id(b.ww, 10 + slot(sp)).to_addr()
        };
        let r = if rp == "ordinary" {
            b.cc
        } else {
            contract_id(b.ww, 20 + slot(rp)).to_addr()
        };
        let f = addr(&account("flow fallback"));
        let p = match i {
            0 => fund(base, s, 8 * ONE),
            1 => {
                let mut v = bal(base, s);
                v.satoshi = SatoshiAuto::from_satoshi(&8u64.into()).unwrap();
                put(base, s, v)
            }
            2 => title(base, s, &NAMES),
            3 => add_asset(base, 1025, b.ww, 8, &[(s, 8)]),
            _ => unreachable!(),
        };
        let es = sp != "signature";
        let er = (!es || sp.ends_with("False")) && rp != "ordinary";
        let deliver = (!es || sp.ends_with("False")) && (!er || rp.ends_with("False"));
        let stop = sp.ends_with("(1)") || er && rp.ends_with("(1)");
        let locks = i64::from(sp.starts_with("P2SH"));
        let hooks = i64::from(es) + i64::from(er) - locks;
        // Each executed body pushes one literal and returns. Entries pay
        // the fixed fee and cold loads apply only to contracts.
        let gas = [
            hooks * 82 + locks * 66,
            hooks * cost,
            0,
            if deliver && i == 3 {
                40 + 9 * 47
            } else if deliver || stop {
                40
            } else {
                80
            },
        ];
        Self {
            b,
            g,
            p,
            i,
            s,
            r,
            f,
            sp,
            rp,
            pre,
            es,
            er,
            deliver,
            stop,
            gas,
        }
    }
    fn run(&self, row: &[&str]) {
        let Self {
            b,
            g,
            p,
            i,
            s,
            r,
            f,
            sp,
            rp,
            pre,
            es,
            er,
            deliver,
            stop,
            gas,
        } = self;
        let i = *i;
        let (s, r, f) = (*s, *r, *f);
        let qty = if i == 2 { 2 } else { 3 };
        let start = if i == 2 { 2 } else { 8 };
        let suffix = if row[7].contains("Floor(R") {
            1
        } else if row[7].contains("Floor(F") {
            2
        } else {
            0
        };
        let accept = !*stop && (suffix == 0 || (suffix == 1) == *deliver);
        assert_eq!(if accept { "ACCEPT" } else { "REJECT" }, row[8]);
        assert_eq!(
            row[2],
            if *stop {
                "FLOW-R03"
            } else if suffix != 0 {
                "FLOW-R04"
            } else if *deliver {
                "FLOW-R01"
            } else {
                "FLOW-R02"
            }
        );
        let mut acts = pre.clone();
        acts.push(select(1, 1, vec![body(i, s, r), pay(f, zhu(11))]));
        if suffix == 1 {
            acts.push(need(r, i, qty))
        }
        if suffix == 2 {
            acts.push(floor(f, zhu(11), 0))
        }
        let mut signers = vec![&b.a];
        if !es {
            signers.push(&b.b)
        }
        let tx = signed(3, &signers, &[], zhu(10_000), 72, NOW - 1, acts);
        let out = g.admit(&b.chain, p, &g.build(b.mm, &[tx.clone()]));
        focal_block();
        let diag = meter::trace(&b.chain, p, &[tx.clone()], 0);
        note(format!(
            "{} > {} suffix={suffix} delivered={deliver} stop={stop}, gas {:?}, observed {:?}, diagnostic {:?}",
            sp, rp, gas, diag.cost, diag.error
        ));
        assert_eq!(diag.frames.len(), usize::from(*es) + usize::from(*er));
        let mut it = diag.frames.iter();
        for (entered, role, counterparty) in [(*es, *sp, r), (*er, *rp, s)] {
            if !entered {
                continue;
            }
            let frame = it.next().unwrap();
            let status = role.split('.').next_back().unwrap();
            assert_eq!(frame.code, code(status));
            assert_eq!(frame.returned, Some(returns(status)));
            let lock = role.starts_with("P2SH");
            let mut expected = if lock {
                vec![Value::Bytes(vec![0xaa]), Value::U16([14, 12, 6, 19][i])]
            } else {
                vec![]
            };
            expected.push(Value::Address(counterparty));
            expected.extend(tail(i));
            if lock {
                expected.resize(5, Value::Nil)
            }
            let [Value::Tuple(t)] = frame.initial.as_slice() else {
                panic!("missing hook arguments")
            };
            assert_eq!(t.as_slice(), expected);
        }
        assert_eq!(&diag.cost, gas);
        assert_eq!(diag.rebate, 0);
        if !accept {
            failure(
                out,
                if *stop {
                    "return|exit|non-zero"
                } else {
                    "floor"
                },
            );
            check(p, s, i, start);
            check(p, r, i, 0);
            assert_eq!(zbal(p, f), 0);
            assert_eq!(index(p, &tx), None);
            return;
        }
        let out = out.unwrap();
        let used = gas.iter().sum::<i64>();
        let receipt = &out.step.receipts().unwrap().transactions[1];
        assert_eq!((receipt.gas_used, receipt.gas_charged), (used, used));
        let ev = events(&out, 1);
        let path = [pre.len() as u32, u32::from(!*deliver)];
        assert!(ev.iter().any(
            |(_, e)| matches!(e,EventData::AstSelect{count:2,selected} if selected==&[1u8<<path[1]])
        ));
        let transfers: Vec<_> = ev
            .iter()
            .filter(|(_, e)| matches!(e, EventData::Transfer { .. }))
            .collect();
        assert_eq!(transfers.len(), 1);
        assert_eq!(transfers[0].0, path);
        let after = &out.snapshot;
        let credited = if *deliver { qty } else { 0 };
        check(after, s, i, start - credited);
        check(after, r, i, credited);
        let refund = if *deliver { 0 } else { 11 };
        let fee = 10_000;
        assert_eq!(zbal(after, f), refund);
        assert_eq!(
            zbal(after, b.aa),
            zbal(p, b.aa) - fee - refund - 500 * used as u64
        );
        assert_eq!(zbal(after, b.mm), zbal(p, b.mm) + 8 * ONE + fee);
        assert_eq!(
            recon(after).protocol_burn,
            recon(p)
                .protocol_burn
                .add_exact(&zhu(500 * used as u64))
                .unwrap()
        );
        let mut probes = vec![];
        for (a, n) in [(s, start - credited), (r, credited)] {
            if n > 0 {
                probes.push(need(a, i, n))
            }
            probes.push(branch(
                need(a, i, n + 1),
                interval(HEIGHT + 2, 0),
                select(0, 0, vec![]),
            ));
        }
        if refund > 0 {
            probes.push(floor(f, zhu(refund), 0))
        }
        probes.push(branch(
            floor(f, zhu(refund + 1), 0),
            interval(HEIGHT + 2, 0),
            select(0, 0, vec![]),
        ));
        probes.push(pay(b.ww, zhu(1)));
        let probe = signed(3, &[&b.witness], &[], zhu(1), 72, NOW - 2, probes);
        b.chain
            .block(after, &[probe])
            .expect("next-block exact asset witness");
    }
}
#[test]
fn authorization_and_delivery() {
    let b = Book::new();
    let gate = Gate::new(b.mm, HEIGHT, V - 301, V - 1, V);
    let mut deployments = vec![];
    let mut cost = 0;
    for side in [0, 1] {
        for (n, status) in ["False", "True", "U8(1)"].into_iter().enumerate() {
            let record = image(
                (55..=58)
                    .map(|id| hook(id + 10 * side, code(status)))
                    .collect(),
            );
            let v = 32 + record.size().div_ceil(64) as i64;
            if cost > 0 {
                assert_eq!(cost, v)
            }
            cost = v;
            let nonce = 10 + 10 * side as u32 + n as u32;
            deployments.push(signed(
                3,
                &[&b.witness],
                &[],
                zhu(10_000),
                99,
                NOW - 200 + nonce as u64,
                vec![deploy(nonce, &record)],
            ))
        }
    }
    let setup = Chain::new(addr(&account("flow setup")));
    let base = setup.block(&b.parent(HEIGHT - 1), &deployments).unwrap();
    let base = gate.bind(&base);
    let rows = include_str!("../../../semantics/catalog/flow.tsv")
        .lines()
        .skip(1)
        .map(|r| r.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 336);
    for group in rows.chunks_exact(3) {
        let pair = Pair::bind(&b, &gate, &base, group[0][6], cost);
        for r in group {
            assert_eq!(r[6], group[0][6]);
            verify(r[0], "BLOCK", || pair.run(r));
        }
    }
    finish()
}
