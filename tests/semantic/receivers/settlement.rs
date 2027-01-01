//! SET. A mutable quote between a script-funded token deposit and a release.
use super::*;
use field::{AssetAmt, AssetSmelt, Fold64};
use protocol::mainnet::{asset::AssetCreate, state::MintStateRead};
use vmwire::rt::Bytecode::*;

fn fold(n: u64) -> Fold64 {
    Fold64::from(n).unwrap()
}
fn atoms(amount: u64) -> AssetAmt {
    AssetAmt {
        serial: fold(1025),
        amount: fold(amount),
    }
}
fn balance(a: Address) -> Vec<u8> {
    [
        literal(&[a.encode(), fold(1025).encode()].concat()),
        bc![ACTVIEW, 3],
    ]
    .concat()
}
fn movement(a: Address, b: Address, n: u64) -> Vec<u8> {
    [
        literal(&[a.encode(), b.encode(), atoms(n).encode()].concat()),
        bc![ACTION, 19, END],
    ]
    .concat()
}
fn quote(n: u8) -> ContractUserFunc {
    user(1, vec![], Some(ValueTy::U8), bc![PU8, n, RET])
}
fn check_input(a: Address, b: Address, amount: u64, remaining: u64) -> Vec<u8> {
    [
        require_item(0, address_literal(a)),
        require_item(1, u64_literal(1025)),
        require_item(2, u64_literal(amount)),
        balance(b),
        u64_literal(remaining),
        bc![EQ, AST],
    ]
    .concat()
}
const Q: u8 = b'q';
const D: u8 = b'd';
const R: u8 = b'r';
struct Assets {
    start: Snap,
    s: Address,
    c: Address,
    g: Address,
    issue: Act,
    tx: [Tx; 4],
    metadata: AssetSmelt,
    lib: ContractSto,
}
impl Assets {
    fn new(w: &World, r: &Row) -> Self {
        let g = addr(&account("receivers/settle/G"));
        let c = addr(&w.i);
        let b = w.a(2);
        let mut lock = require_item(0, literal(&[0xaa]));
        lock.extend(require_item(1, bc![PU16, 0, 19]));
        lock.extend(require_item(2, address_literal(b)));
        lock.extend(require_item(3, u64_literal(1025)));
        lock.extend(require_item(4, u64_literal(4)));
        lock.extend(bc![
            PNIL,
            CALLEXTVIEW,
            0,
            0,
            0,
            0,
            1,
            PU8,
            num(r[3]),
            GT,
            RET
        ]);
        let (s, proof) = proof_with(&lock, &[w.c(1)], 0xaa);
        let lib = functions(
            image(vec![(
                1,
                if r[5] == "update" {
                    bc![PTRUE, RET]
                } else {
                    bc![END]
                },
            )]),
            vec![quote(1)],
        );
        let mut pay_code = check_input(s, b, 4, 4);
        pay_code.extend(bc![
            PU8,
            Q,
            PNIL,
            CALLUSEVIEW,
            0,
            0,
            0,
            0,
            1,
            SPUT,
            PNIL,
            NTCTL,
            1,
            POP,
            END
        ]);
        let mut d = bc![PU8, D, PU8, Q, SGET, SPUT];
        d.extend(if r[5] == "cleanup" {
            bc![PTRUE, RET]
        } else {
            bc![END]
        });
        let mut permit = check_input(c, b, 3, 1);
        permit.extend(bc![
            PU8,
            D,
            SGET,
            PNIL,
            CALLUSEVIEW,
            0,
            0,
            0,
            0,
            1,
            DUP,
            PU8,
            R,
            SWAP,
            SPUT
        ]);
        if r[5] == "permit" {
            permit.extend(bc![P1, RET]);
        } else {
            // Keep d and w to compare after validating the receipt.
            permit.extend(bc![
                ALLOC, 2, PUT, 1, PUT, 0, GET0, P1, EQ, GET0, P2, EQ, OR, NOT
            ]);
            if r[4] == "live" {
                permit.extend(bc![GET0, GET1, NEQ, OR]);
            }
            permit.extend(bc![RET]);
        }
        let mut venue = image(vec![(50, d), (58, permit), (68, pay_code)]);
        venue.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
        let start = fund(&w.setup(&[lib.clone(), venue], &[]), w.p, 1000 * HAC);
        let metadata = AssetSmelt {
            serial: fold(1025),
            supply: fold(6),
            issuer: s,
            decimal: 0u8.into(),
            ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
            name: BytesW1::from(b"Token".to_vec()).unwrap(),
        };
        let issue = Act::AssetCreate(AssetCreate {
            metadata: metadata.clone(),
            protocol_cost: zhu(8 * HAC),
        });
        let i = signed(
            2,
            &[&w.sponsor],
            &[],
            zhu(FEE),
            0,
            NOW - 30,
            vec![issue.clone()],
        );
        let u = w.tx(99, 1, None, vec![edit(w.v, 1, vec![], vec![quote(2)])]);
        let t = w.tx(
            99,
            2,
            None,
            vec![proof, one(vec![maincall(movement(s, b, 4)), pay(w.o, 11)])],
        );
        let mut release = balance(b);
        release.extend(u64_literal(4));
        release.extend(bc![GE, BRS, 2, PTRUE, RET]);
        release.extend(movement(b, c, 3));
        let withdraw = w.tx(99, 3, None, vec![one(vec![maincall(release), pay(g, 13)])]);
        Self {
            start,
            s,
            c,
            g,
            issue,
            tx: [i, u, t, withdraw],
            metadata,
            lib,
        }
    }
    fn run(&self, w: &World, r: &Row, primary: bool) {
        match r[0] {
            "SETTLE-028" | "SETTLE-020" => controls::side("SET-R01", r[0] == "SETTLE-020"),
            "SETTLE-132" | "SETTLE-148" => controls::side("SET-R04", r[0] == "SETTLE-148"),
            _ => (),
        }
        let (order, cuts) = (r[1].as_bytes(), r[2].as_bytes());
        let txs: Vec<_> = order
            .iter()
            .map(|x| self.tx[b"IUTW".iter().position(|a| a == x).unwrap()].clone())
            .collect();
        let mut head = self.start.clone();
        let mut lo = 0;
        let mut entry = 0;
        let mut edges = 0;
        let mut storage = 0;
        let mut kept = String::new();
        for hi in 1..=4 {
            if hi < 4 && cuts[hi - 1] == b'0' {
                continue;
            }
            let mut bills = vec![];
            for op in &order[lo..hi] {
                let fail = r[10].as_bytes()[0] == *op;
                let b = match op {
                    b'I' => Bill::subtotal("-", 0),
                    b'U' => Bill::subtotal(if fail { "Change.true" } else { "-" }, 0),
                    b'T' => Bill::subtotal(
                        if fail { "D.true" } else { "-" },
                        if r[8] == "pay F" { -11 } else { 0 },
                    )
                    .selected(if r[8] == "pay F" { "02" } else { "01" }),
                    b'W' => Bill::subtotal(
                        if fail { "PermitAsset.1" } else { "-" },
                        if r[9].ends_with("pay G") { -13 } else { 0 },
                    )
                    .selected(if r[9] == "release" { "01" } else { "02" }),
                    _ => unreachable!(),
                };
                bills.push(b);
                if fail {
                    break;
                }
            }
            let (now, logs) = w.run(&head, &txs[lo..hi], &bills);
            for (op, t) in order[lo..hi].iter().zip(logs.iter()) {
                let width = |n| {
                    t.frames
                        .iter()
                        .filter(|f| matches!(f.initial.as_slice(),[Value::Tuple(v)] if v.len()==n))
                        .count() as u64
                };
                let calls = |opcode| {
                    sites(t, opcode as u8)
                        .map(|(_, s)| reply(s).cloned())
                        .collect::<Vec<_>>()
                };
                entry += match op {
                    b'I' => {
                        assert!(t.frames.is_empty());
                        0
                    }
                    b'U' => 80,
                    b'T' => {
                        assert_eq!(width(5), 1);
                        assert_eq!(calls(CALLEXTVIEW), vec![Some(Value::U8(num(r[6]) as u8))]);
                        let ds = puts(t).iter().filter(|(k, _)| *k == D).count() as u64;
                        assert_eq!(ds, width(3));
                        if ds == 1 {
                            let quote = Value::U8(num(r[6]) as u8);
                            assert_eq!(puts(t), [(Q, quote.clone()), (D, quote.clone())]);
                            assert_eq!(reads(t), [(Q, quote)]);
                            assert_eq!(ctl(t, 1).count(), 1);
                        } else {
                            assert!(puts(t).is_empty());
                            assert_eq!(ctl(t, 1).count(), 0);
                        }
                        112 + 80 * width(3) + 80 * ds
                    }
                    b'W' => {
                        if r[7] == "-" {
                            assert_eq!(width(3), 0);
                            assert!(puts(t).is_empty());
                        } else {
                            assert_eq!(width(3), 1);
                            let quote = Value::U8(num(r[7]) as u8);
                            assert_eq!(calls(CALLUSEVIEW), vec![Some(quote.clone())]);
                            assert_eq!(puts(t), [(R, quote)]);
                            assert_eq!(reads(t), [(D, Value::U8(num(r[6]) as u8))]);
                        }
                        note(format!(
                            "W Permit count {}, attempted writes {:?}",
                            width(3),
                            puts(t)
                        ));
                        48 + 80 * width(3)
                    }
                    _ => unreachable!(),
                };
                storage += puts(t).len() as u64 * 64;
                let reads = sites(t, SGET as u8)
                    .filter(|(_, s)| reply(s) != Some(&Value::Nil))
                    .count();
                assert_eq!(t.cost[2], (64 * puts(t).len() + 8 * reads) as i64);
                edges += t.cost[3] as u64;
            }
            head = now;
            if !bills.last().unwrap().accept() {
                break;
            }
            kept.push_str(&r[1][lo..hi]);
            lo = hi;
        }
        assert_eq!(kept, r[12].trim_matches('∅'));
        assert_eq!(head.bind().height, H - 1 + num(r[13]));
        assert_eq!(
            (entry, edges, storage),
            (num(r[25]), num(r[26]), num(r[27]))
        );
        let mut img = self.lib.clone();
        if num(r[14]) != 0 {
            merge(&mut img, &self.tx[1].tx().actions()[0]);
        }
        check_image(&head, w.c(1), &img);
        let info = MintStateRead::wrap(&reader(&head))
            .asset(&fold(1025))
            .unwrap();
        assert_eq!(info.as_ref(), (r[15] == "1").then_some(&self.metadata));
        for (a, k) in [(self.s, 16), (w.a(2), 17), (self.c, 18)] {
            let held = CoreStateRead::wrap(&reader(&head))
                .balance(&a)
                .unwrap()
                .unwrap_or_default();
            let expected = if num(r[k]) == 0 {
                vec![]
            } else {
                vec![atoms(num(r[k]))]
            };
            assert_eq!(held.assets.as_list(), &expected);
        }
        let mut keys = vec![];
        for (k, col) in [(Q, 19), (D, 20), (R, 21)] {
            if r[col] != "∅" {
                keys.push((k, Value::U8(num(r[col]) as u8)));
            }
        }
        state_is(&head, w.c(2), &keys);
        assert_eq!(zbal(&head, w.o), num(r[22]));
        assert_eq!(zbal(&head, self.g), num(r[23]));
        assert_eq!(kept.len() as u64 * FEE, num(r[24]));
        for (idx, tx) in txs.iter().enumerate() {
            let recorded = CoreStateRead::wrap(&reader(&head))
                .tx_exist(&tx.id())
                .unwrap()
                .map(|h| h.uint());
            let expected = (idx < kept.len())
                .then(|| H + cuts[..idx].iter().filter(|&&c| c == b'1').count() as u64);
            assert_eq!(recorded, expected);
        }
        if matches!(
            r[0],
            "SETTLE-028" | "SETTLE-020" | "SETTLE-132" | "SETTLE-148"
        ) {
            let Act::ContractUpdate(u) = &self.tx[1].tx().actions()[0] else {
                unreachable!()
            };
            note(format!(
                "Script {}, update {} bytes at {} zhu, kept {kept}, revision {}, status {keys:?}",
                hex::encode(self.s.encode()),
                u.edit.size(),
                u.protocol_cost.to_zhu_u64_exact().unwrap(),
                img.metas.revision.uint()
            ));
        }
        if primary {
            let tx = signed(
                2,
                &[&w.sponsor],
                &[],
                zhu(FEE),
                0,
                NOW - 1,
                vec![self.issue.clone()],
            );
            let out = w.chain.block(&head, &[tx]);
            if r[15] == "1" {
                assert!(out.err().unwrap().contains("already exists"));
            } else {
                let fresh = out.unwrap();
                assert_eq!(
                    MintStateRead::wrap(&reader(&fresh))
                        .asset(&fold(1025))
                        .unwrap(),
                    Some(self.metadata.clone())
                );
            }
        }
    }
}
#[test]
fn set_token_releases() {
    let w = World::new("settlement");
    let mut setups = std::collections::HashMap::new();
    placements(
        "SET",
        table(include_str!("../../../semantics/hvm/settlement.tsv")),
        |r, p| {
            setups
                .entry((r[3], r[4], r[5]))
                .or_insert_with(|| Assets::new(&w, r))
                .run(&w, r, p)
        },
    );
}
