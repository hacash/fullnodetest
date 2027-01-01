//! Execute the *same* wire transaction at both sides of an activation.
//! Named prefixes are freshly executed. Empty height spans use detached
//! parents and a separate miner, leaving all focal accounts untouched.
use crate::{common::*, meter, s::*, validation::*};
use base::types::{TxBuilder, TxProtocol};
use field::{AddrOrPtr, Address, Amount as A};
use protocol::{
    receipt::EventData as E,
    tex::{TexCell, TexCellExecute, TexCellRepeat},
};
use vmwire::rt::Value;
const LOW: u64 = 799999;
const END: u64 = 802499;
pub const CUT: u64 = 1600000;
pub const T: u64 = NOW - 500;
const F: u64 = 10000;

fn wide() -> A {
    A::coin(4294967297, 234)
}
pub fn gate(b: &Book, h: u64) -> Gate {
    Gate::new(b.mm, h, V - 302, V - 2, V)
}
pub fn carry(tx: Tx, old: &Tx) -> Tx {
    let policy = mainnet::params::address_policy();
    let mut builder = TxBuilder::from_tx_ref(&tx);
    builder
        .push_sign(old.tx().signs()[1].clone(), &policy)
        .unwrap();
    let out = builder.finalize(policy.context()).unwrap();
    assert_eq!(out.tx().signs()[1], old.tx().signs()[1]);
    out
}
fn leg(b: &Book, i: u8) -> Tx {
    signed(
        i,
        &[&b.a, &b.b],
        &[],
        zhu(1_000_000),
        0,
        T,
        vec![from(b.bb, zhu(1_000_000)), move_hac(b.bb, b.cc, A::mei(1))],
    )
}
fn replace(b: &Book, t: &Tx, v: A, renew: bool) -> Tx {
    let policy = mainnet::params::address_policy();
    let mut builder = TxBuilder::from_tx_ref(t);
    builder.set_fee(v).unwrap();
    if renew {
        builder.fill_sign_account(&b.a, &policy).unwrap();
    }
    let out = builder.finalize(policy.context()).unwrap();
    assert_eq!(out.id(), t.id());
    assert_ne!(out.hash(), t.hash());
    assert_eq!(out.tx().signs()[1], t.tx().signs()[1]);
    assert_eq!(out.tx().signs()[0] == t.tx().signs()[0], !renew);
    out
}
fn self_branch(b: &Book, d: Address, fee: A, gas: u8) -> Tx {
    signed(
        3,
        &[&b.a, &b.b],
        &[],
        fee,
        gas,
        T,
        vec![select(
            1,
            1,
            vec![
                select(
                    2,
                    2,
                    vec![
                        move_hac(b.bb, b.bb, A::mei(3)),
                        move_hac(b.bb, b.cc, A::mei(2)),
                    ],
                ),
                pay(d, A::mei(3)),
            ],
        )],
    )
}
fn variant(k: usize) -> &'static str {
    match k {
        18 | 21 => "58256724246c65ee",
        19 | 22 => "5824676dee",
        23 | 29 => "e10525242452ee24ee",
        24 => "2aee",
        _ => "25242452ee",
    }
}
fn main(k: usize) -> Act {
    maincall(hex::decode(variant(k)).unwrap())
}
fn route(b: &Book, d: Address, k: usize) -> Tx {
    let mut keys = vec![&b.a];
    if k != 16 {
        keys.push(&b.b)
    }
    let end = if k == 25 { END } else { LOW };
    signed(
        3,
        &keys,
        &[],
        zhu(F),
        15,
        T,
        vec![select(
            1,
            1,
            vec![
                select(2, 2, vec![interval(1, end), pay(b.cc, A::mei(1))]),
                select(2, 2, vec![move_hac(b.bb, b.cc, A::mei(2)), main(k)]),
                pay(d, A::mei(3)),
            ],
        )],
    )
}
fn repeated(b: &Book, k: usize) -> Tx {
    let cells = |h: u64| {
        TexCellExecute::create_signed(
            b.bb,
            vec![
                TexCell::CondHeightAtMost { height: h.into() },
                TexCell::DirectedZhuPay {
                    to: AddrOrPtr::from_ptr(0),
                    haczhu: fold(1),
                },
            ],
            &b.b,
        )
        .unwrap()
    };
    let old = cells(END);
    let mut body = if matches!(k, 31 | 32 | 34) {
        cells(END + 1)
    } else {
        old.clone()
    };
    if k == 31 {
        assert_ne!(body.get_sign_stuff(), old.get_sign_stuff());
        body.sign = old.sign
    }
    let op = if k == 28 || k == 29 {
        Act::TexCellExecute(body)
    } else {
        Act::TexCellRepeat(TexCellRepeat::from_signed(&body, 2).unwrap())
    };
    let acts = if k >= 33 {
        vec![select(1, 1, vec![pay(b.cc, A::mei(1)), op])]
    } else {
        vec![main(k), op]
    };
    signed(3, &[&b.a], &[], zhu(F), 1, T, acts)
}
fn body(b: &Book, d: Address, k: usize) -> Vec<Tx> {
    let one = leg(b, 1);
    let two = leg(b, 2);
    assert_ne!(one.id(), two.id());
    match k {
        1 => vec![one, two],
        2 => vec![two, one],
        3 => vec![two],
        4 => vec![carry(two, &one)],
        5 | 6 => {
            let second = replace(b, &one, zhu(2_000_000), false);
            if k == 5 {
                vec![second]
            } else {
                vec![one, second]
            }
        }
        7..=14 => {
            let full = self_branch(b, d, wide(), 4);
            let same_id = replace(b, &full, zhu(F), true);
            assert_eq!(same_id.bytes(), self_branch(b, d, zhu(F), 4).bytes());
            let small = self_branch(b, d, zhu(F), 1);
            assert_ne!(full.id(), small.id());
            vec![match k {
                10 | 13 => same_id,
                11 | 12 => small,
                _ => full,
            }]
        }
        15..=25 => vec![route(b, d, k)],
        26..=34 => vec![repeated(b, k)],
        _ => unreachable!(),
    }
}
fn height(k: usize) -> u64 {
    match k {
        1 | 5 | 6 => 33033,
        2..=4 => 33034,
        7 | 11 => 199999,
        8 | 12 | 13 => 200000,
        9 | 10 | 14 => 200001,
        15 | 16 | 26 => LOW,
        17 | 27 | 33 => 800000,
        18 | 23..=25 | 28 | 29 => END,
        19 => 801250,
        20..=22 | 30..=32 | 34 => END + 1,
        _ => unreachable!(),
    }
}
fn setup(b: &Book, d: Address, k: usize, h: u64) -> (Gate, Snap) {
    let prefix = match k {
        3 | 4 => 1,
        13 => 7,
        14 => 8,
        _ => 0,
    };
    let mut g = gate(b, h);
    let earlier = h - u64::from(prefix > 0);
    let (a0, b0) = if k <= 6 {
        (0, 202000000)
    } else {
        (20 * ONE, 2 * ONE)
    };
    let mut p = fund(&fund(&b.parent(earlier), b.aa, a0), b.bb, b0);
    if prefix > 0 {
        let prior = Gate::new(b.mm, h - 1, V - 602, V - 302, V);
        p = prior.bind(&p);
        let old = body(b, d, prefix);
        let success = prior.build(b.mm, &old[..1]);
        p = prior.admit(&b.chain, &p, &success).unwrap().snapshot;
        g.parent = success;
        assert_eq!(index(&p, &old[0]), Some(h - 1));
    }
    p = g.bind(&p);
    (g, p)
}
fn price(k: usize) -> [i64; 4] {
    match k {
        7 | 11 | 12 | 15 | 25 => [0, 0, 0, 120],
        8 | 10 => [0, 0, 0, 160],
        17 => [52, 0, 0, 240],
        18 => [64, 1, 0, 240],
        19 => [59, 1, 0, 240],
        20 => [53, 1, 0, 240],
        21 => [69, 5, 0, 240],
        22 => [60, 3, 0, 240],
        23 => [51, 0, 0, 240],
        24 => [50, 0, 0, 280],
        26 | 30..=32 => [53, 1, 0, 10],
        28 => [52, 0, 0, 0],
        29 => [51, 0, 0, 0],
        _ => [0; 4],
    }
}
fn error(k: usize) -> Option<&'static str> {
    Some(match k {
        2 => "deprecated",
        4 | 16 | 31 => "sign",
        5 => "insufficient",
        6 | 13 => "already exists",
        9 | 14 => "fee",
        12 => "gas",
        17..=19 | 28 => "disabled|not enabled",
        27 => "disabled|not enabled",
        30 => "condition check failed",
        33 | 34 => "scope|top|level|ast",
        _ => return None,
    })
}
fn check(b: &Book, d: Address, k: usize) {
    let h = height(k);
    let (gate, parent) = setup(b, d, k, h);
    let t = body(b, d, k);
    let first = &t[0];
    if t.len() > 1 && k != 1 {
        let prefix = gate
            .admit(&b.chain, &parent, &gate.build(b.mm, &t[..1]))
            .unwrap()
            .snapshot;
        assert_eq!(zbal(&prefix, b.aa), 0);
        assert_eq!(zbal(&prefix, b.cc), ONE);
        assert_eq!(zbal(&prefix, b.bb), 101_000_000);
    }
    let out = gate.admit(&b.chain, &parent, &gate.build(b.mm, &t));
    focal_block();
    let costs = price(k);
    let used = costs.iter().sum::<i64>();
    if k >= 7 && !matches!(k, 16 | 27 | 33 | 34) {
        let r = meter::trace(&b.chain, &parent, &t, 0);
        note(format!(
            "height={h} observed C/R/S/J={:?} frames={:?} diagnostic={:?}",
            r.cost, r.frames, r.error
        ));
        assert_eq!(r.cost, costs);
        assert_eq!(r.rebate, 0);
        assert_eq!(r.error.is_some(), error(k).is_some());
        if costs[0] == 0 {
            assert!(r.frames.is_empty())
        } else {
            assert_eq!(r.frames.len(), 1);
            let f = &r.frames[0];
            assert_eq!(f.code, hex::decode(variant(k)).unwrap());
            let value = match k {
                17..=19 | 28 => None,
                21 | 23 | 29 => Some(Value::U8(0)),
                24 => Some(Value::Bool(true)),
                _ => Some(Value::Bytes(vec![0])),
            };
            assert_eq!(f.returned, value);
            if matches!(k, 17..=19 | 28) {
                assert_eq!(f.stopped_pc, if k == 18 { 6 } else { 4 });
                assert_eq!(r.error.unwrap().code, 222);
            }
        }
    }
    let (a, x, y, m) = (b.aa, b.bb, b.cc, b.mm);
    if let Some(reason) = error(k) {
        let msg = failure(out, reason);
        note(format!("Focal h={h} failed with {msg}"));
        if matches!(k, 13 | 14) {
            assert_eq!(index(&parent, first), Some(h - 1))
        } else {
            assert_eq!(index(&parent, first), None)
        }
        assert_eq!(
            zbal(&parent, x),
            match k {
                1..=6 if k == 4 => 101_000_000,
                1..=6 => 202_000_000,
                13 => 0,
                _ => 2 * ONE,
            }
        );
        assert_eq!(
            zbal(&parent, y),
            match k {
                4 => ONE,
                13 => 2 * ONE,
                _ => 0,
            }
        );
        assert_eq!(zbal(&parent, d), if k == 14 { 3 * ONE } else { 0 });
        if let Some(yes) = match k {
            4 => Some(3),
            5 | 6 => Some(1),
            9 => Some(10),
            12 => Some(8),
            16 => Some(15),
            28 => Some(29),
            30 | 31 | 34 => Some(32),
            _ => None,
        } {
            let good = body(b, d, yes);
            let child = gate
                .admit(&b.chain, &parent, &gate.build(m, &good))
                .unwrap()
                .snapshot;
            assert_eq!(index(&child, &good[0]), Some(h));
        }
        return;
    }
    let o = out.unwrap();
    let s = &o.snapshot;
    let before = totals(&parent);
    let after = totals(s);
    let mut fee = if k <= 6 {
        zhu(1_000_000)
    } else if k == 7 || k == 8 {
        wide()
    } else {
        zhu(F)
    };
    if k == 1 {
        fee = zhu(2_000_000)
    }
    let units = fee.to_238_u128().unwrap();
    if k == 7 || k == 8 {
        assert_eq!(units, 429496)
    }
    assert_eq!(
        after.tx_fee_pay_total_238.uint() - before.tx_fee_pay_total_238.uint(),
        units
    );
    assert_eq!(
        after.tx_fee_got_total_238.uint() - before.tx_fee_got_total_238.uint(),
        units
    );
    assert_eq!(
        after.ast_vm_gas_burn_238.uint() - before.ast_vm_gas_burn_238.uint(),
        used as u128 * 50000
    );
    let bill = A::unit238(used as u64 * 50000);
    assert_eq!(
        recon(s).protocol_burn,
        recon(&parent).protocol_burn.add_exact(&bill).unwrap()
    );
    assert_eq!(
        hac(s, m),
        hac(&parent, m)
            .add_exact(&A::mei(reward(h)))
            .unwrap()
            .add_exact(&fee)
            .unwrap()
    );
    if k <= 6 {
        assert_eq!([a, x, y].map(|v| zbal(s, v)), [0, 0, 2 * ONE]);
        assert_eq!(index(s, &leg(b, 1)), Some(33033));
        assert_eq!(index(s, &leg(b, 2)), Some(h));
        b.exact(s, &[(a, 0), (x, 0), (y, 2 * ONE)]);
        return;
    }
    let (pre, xh, yh, dh, mask, n) = match k {
        7 | 11 => (20 * ONE, 0, 2 * ONE, 0, 1, 0),
        8 | 10 | 24 => (
            17 * ONE,
            2 * ONE,
            0,
            3 * ONE,
            if k == 24 { 4 } else { 2 },
            0,
        ),
        15 | 25 => (19 * ONE, 2 * ONE, ONE, 0, 1, 0),
        20..=23 => (20 * ONE, 0, 2 * ONE, 0, 2, 0),
        26 | 32 => (20 * ONE + 2, 2 * ONE - 2, 0, 0, 0, 2),
        29 => (20 * ONE + 1, 2 * ONE - 1, 0, 0, 0, 1),
        _ => unreachable!(),
    };
    assert_eq!(
        hac(s, a),
        zhu(pre).sub_exact(&fee).unwrap().sub_exact(&bill).unwrap()
    );
    assert_eq!([x, y, d].map(|v| zbal(s, v)), [xh, yh, dh]);
    let ev = events(&o, 1);
    let receipt = &o.step.receipts().unwrap().transactions[1];
    assert_eq!((receipt.gas_used, receipt.gas_charged), (used, used));
    let book = match k {
        11 | 26..=32 => 147,
        7..=10 => 180,
        _ => 380,
    };
    assert!(ev.iter().any(
        |(_, event)| matches!(event,E::GasFee{payer,escrow,refund,burned}
        if *payer==a&&*escrow==zhu(book*500)&&*refund==zhu((book-used as u64)*500)&&*burned==bill)
    ));
    if mask > 0 {
        assert!(ev.iter().any(|(path, event)| path.as_slice() == [0]
            && matches!(event,E::AstSelect{selected,..} if selected==&[mask])));
        let moves = ev
            .iter()
            .filter_map(|(_, event)| match event {
                E::Transfer { transfer } => {
                    Some((transfer.from, transfer.to, transfer.action_kind))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            moves,
            vec![if dh != 0 {
                (a, d, 1)
            } else if yh == ONE {
                (a, y, 1)
            } else {
                (x, y, 14)
            }]
        );
    } else {
        let dirs = ev
            .iter()
            .filter_map(|(_, e)| match e {
                E::TexDirected {
                    kind,
                    repeat,
                    cell,
                    from,
                    to,
                    ..
                } => Some((*kind, *repeat, *cell, *from, *to)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            dirs,
            (0..n)
                .map(|i| (if n == 1 { 22 } else { 23 }, i, 1, x, a))
                .collect::<Vec<_>>()
        );
    }
    b.exact(s, &[(x, xh), (y, yh), (d, dh)]);
}
#[test]
fn historical_signing_and_dispatch() {
    let b = Book::new();
    let d = addr(&account("era-party-D"));
    for family in [
        &[7, 8, 9, 14][..],
        &[10, 13],
        &[11, 12],
        &[15, 17, 20],
        &[18, 21],
        &[19, 22],
        &[26, 27, 30],
    ] {
        for &i in &family[1..] {
            assert_eq!(body(&b, d, i)[0].bytes(), body(&b, d, family[0])[0].bytes());
        }
    }
    assert_ne!(body(&b, d, 31)[0].id(), body(&b, d, 32)[0].id());
    for k in 1..=34 {
        verify(&format!("ERA-{k:03}"), "BLOCK", || check(&b, d, k))
    }
    finish()
}

#[test]
fn paired_pause_controls() {
    let b = Book::new();
    let d = addr(&account("ERA route fallback"));
    verify("CONTROL.ERA-017", "BLOCK", || {
        let (g, p) = setup(&b, d, 17, 800000);
        for k in [17, 23] {
            let tx = route(&b, d, k);
            let out = g.admit(&b.chain, &p, &g.build(b.mm, std::slice::from_ref(&tx)));
            let tr = meter::trace(&b.chain, &p, std::slice::from_ref(&tx), 0);
            assert_eq!(tr.cost, price(k));
            assert_eq!(tr.frames.len(), 1);
            note(format!(
                "route={k}, paid {:?} frames {:?}",
                tr.cost, tr.frames
            ));
            if k == 17 {
                failure(out, error(k).unwrap());
                assert_eq!(tr.error.unwrap().code, 222);
                assert_eq!(tr.frames[0].stopped_pc, 4);
                assert_eq!(index(&p, &tx), None);
            } else {
                let out = out.unwrap();
                let s = &out.snapshot;
                assert_eq!(tr.frames[0].returned, Some(Value::U8(0)));
                assert!(events(&out, 1).iter().any(|(path, e)| path == &[0]
                    && matches!(e,E::AstSelect{selected,..} if selected==&[2])));
                assert_eq!(index(s, &tx), Some(800000));
                b.exact(s, &[(b.bb, 0), (b.cc, 2 * ONE), (d, 0)]);
            }
        }
    });
    verify("CONTROL.ERA-033", "BLOCK", || {
        let proof = TexCellExecute::create_signed(
            b.bb,
            vec![
                TexCell::CondHeightAtMost { height: END.into() },
                TexCell::DirectedZhuPay {
                    to: AddrOrPtr::from_ptr(0),
                    haczhu: fold(1),
                },
            ],
            &b.b,
        )
        .unwrap();
        let repeat = Act::TexCellRepeat(TexCellRepeat::from_signed(&proof, 2).unwrap());
        let direct = signed(3, &[&b.a], &[], zhu(F), 1, T, vec![main(29), repeat]);
        let hidden = repeated(&b, 33);
        for (h, tx, why) in [
            (LOW, &hidden, "scope|level|top|ast"),
            (LOW + 1, &direct, "disabled|not enabled"),
            (LOW, &direct, ""),
        ] {
            let (g, p) = setup(&b, d, 33, h);
            let out = g.admit(&b.chain, &p, &g.build(b.mm, std::slice::from_ref(tx)));
            let tr = meter::trace(&b.chain, &p, std::slice::from_ref(tx), 0);
            if why.is_empty() {
                let out = out.unwrap();
                let s = &out.snapshot;
                assert_eq!(tr.cost, [51, 0, 0, 10]);
                assert_eq!(index(s, tx), Some(h));
                assert_eq!(zbal(s, b.bb), 2 * ONE - 2);
                assert_eq!(zbal(s, b.aa), 20 * ONE + 2 - F - 500 * 61);
                assert_eq!(
                    events(&out, 1)
                        .iter()
                        .filter(|(_, e)| matches!(e, E::TexDirected { .. }))
                        .count(),
                    2
                );
            } else {
                let msg = failure(out, why);
                note(format!("h={h} {msg} no issued work, {:?}", tr.cost));
                assert!(tr.frames.is_empty());
                assert_eq!(tr.cost, [0; 4]);
                assert_eq!(index(&p, tx), None);
            }
        }
    });
    finish()
}
