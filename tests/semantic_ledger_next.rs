//! Signed ledger continuations. Replay each journaled candidate under the
//! original synthetic header history before testing a sibling or a child.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
mod input;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;

use base::types::{TxBuilder, TxProtocol};
use common::*;
use field::{AddrOrPtr, Address, Amount, ChannelId};
use protocol::{mainnet::state::MintStateRead, transfer::TransferHacFromTo};
use s::*;
use serde_json::Value;
use std::collections::BTreeMap;
use sys::Account;
use validation::{Gate, V};

const T: u64 = V - 3;
const F: u64 = 10_000;

struct Fork<'a> {
    b: &'a Book,
    gate: Gate,
    root: Snap,
    parent: Snap,
    originals: Vec<Tx>,
}
impl<'a> Fork<'a> {
    fn restore(b: &'a Book, packet: &Value, k: usize) -> Self {
        let (topic, _) = packet["id"].as_str().unwrap().split_once('-').unwrap();
        let pos = packet["notes"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|v| v.as_str()?.strip_prefix("FOCAL ")?.parse::<usize>().ok())
            .unwrap_or_else(|| {
                assert!(topic == "AST" && k == 41);
                0
            });
        let item = &packet["blocks"][pos];
        let bytes = sys::Bytes::from_vec(input::bytes(&item["wire"]));
        let h = item["height"].as_u64().unwrap();
        let synthetic_author = if topic == "ERA" && k >= 44 {
            b.aa
        } else {
            b.mm
        };
        let mut gate = if topic == "BLK" {
            Gate::new(b.mm, h, V - 301, V - 1, V)
        } else {
            Gate::new(synthetic_author, h, V - 302, V - 2, V)
        };
        if (topic == "TX" && matches!(k, 66 | 67 | 72))
            || (topic == "ERA" && matches!(k, 3 | 4 | 13 | 14))
        {
            gate.parent = b
                .chain
                .engine
                .decode_block(sys::Bytes::from_vec(input::bytes(
                    &packet["blocks"][pos - 1]["wire"],
                )))
                .unwrap();
        }
        let bytes = if topic == "AST" {
            let original = b.chain.engine.decode_block(bytes).unwrap();
            let txs = &original.block().txs;
            let bound = gate.build(b.mm, &txs[1..]);
            assert_eq!(&bound.bytes()[89..], &original.bytes()[89..]);
            note("Rebound detached AST payload under strict history. Transaction bytes identical.");
            bound.bytes()
        } else {
            bytes
        };
        assert_eq!(&bytes[11..43], gate.parent.hash().as_ref());
        let (p, mut opening) = input::restore(&b.chain, item, gate.parent.hash(), None);
        let decoded = b.chain.engine.decode_block(bytes.clone()).ok();
        let originals = decoded
            .as_ref()
            .map(|x| x.block().txs[1..].to_vec())
            .unwrap_or_default();
        let result = gate.raw(&b.chain, &p, bytes);
        let mut branch = Self {
            b,
            gate,
            root: p.clone(),
            parent: p,
            originals,
        };
        if item["outcome"] == "ACCEPT" {
            let child = result.unwrap().snapshot;
            input::project(item, &mut opening);
            assert_eq!(s::publication::materialize(&child), opening);
            if topic == "AST" && k == 41 {
                note(
                    "Healthy AST control only. Read the unchanged opening of the isolated local experiment.",
                );
            } else {
                branch.move_tip(decoded.unwrap(), child);
            }
        } else {
            let e = result.err().expect("the primary refusal must repeat");
            let observed = item["error"].as_str().unwrap();
            if let Some(stage) = item["stage"].as_str() {
                assert_eq!(e, format!("{stage}: {observed}"));
            } else {
                assert!(
                    observed.contains(&format!("msg: {e:?},")),
                    "{observed} / {e}"
                );
            }
            assert_eq!(s::publication::materialize(&branch.parent), opening);
        }
        branch
    }

    fn move_tip(&mut self, block: mainnet::BlockRef, child: Snap) {
        assert_eq!(block.hash(), child.bind().block_hash);
        let h = child.bind().height;
        let timestamp = block.block().header.timestamp.value();
        self.gate = Gate::new(self.b.mm, h + 1, timestamp, timestamp + 1, V);
        self.gate.parent = block;
        self.parent = child;
    }

    fn empty(&mut self) {
        let block = self.gate.build(self.b.mm, &[]);
        let child = self
            .gate
            .admit(&self.b.chain, &self.parent, &block)
            .unwrap()
            .snapshot;
        self.move_tip(block, child);
    }

    fn admit(&self, tx: &Tx) -> Snap {
        let block = self.gate.build(self.b.mm, std::slice::from_ref(tx));
        let product = self
            .gate
            .admit(&self.b.chain, &self.parent, &block)
            .unwrap();
        assert_eq!(
            index(&product.snapshot, tx),
            Some(self.parent.bind().height + 1)
        );
        assert_eq!(index(&self.parent, tx), {
            let j = "f22deb27dd2893397c2bc203ddc9bc9034e455fe630d8ee310e8b5ecc6dc5628";
            (hex::encode(tx.id().as_ref()) == j).then_some(63448)
        });
        product.snapshot
    }

    fn reject(&self, tx: &Tx, reason: &str) {
        let block = self.gate.build(self.b.mm, std::slice::from_ref(tx));
        let old = index(&self.parent, tx);
        failure(self.gate.admit(&self.b.chain, &self.parent, &block), reason);
        assert_eq!(index(&self.parent, tx), old);
    }

    fn duplicates(&self) {
        for tx in &self.originals {
            assert_eq!(index(&self.parent, tx), Some(self.parent.bind().height));
            self.reject(tx, "already exists");
        }
    }
}

fn resign(tx: &Tx, who: &Account) -> Tx {
    let policy = mainnet::params::address_policy();
    let mut builder = TxBuilder::from_tx_ref(tx);
    builder.fill_sign_account(who, &policy).unwrap();
    let changed = builder.finalize(policy.context()).unwrap();
    assert_eq!(changed.id(), tx.id());
    assert_eq!(changed.hash(), tx.hash());
    changed
}

fn transactions(mut f: Fork<'_>, k: usize, extra: &[Account]) {
    let b = f.b;
    let (m, a, beneficiary, c) = (&b.a, &b.b, &b.c, &b.witness);
    let (ma, aa, ba, ca) = (b.aa, b.bb, b.cc, b.ww);
    let p = || pay(ba, Amount::mei(1));
    let q = || move_hac(aa, ba, Amount::mei(1));
    let id = || ChannelId::from([17; 16]);
    let orig = || &f.originals[0];
    let body = || orig().tx().actions().to_vec();
    let payment = |actions| signed(2, &[m], &[], zhu(F), 0, T, actions);
    let tx =
        |ty, signers: &[&Account], gas, actions| signed(ty, signers, &[], zhu(F), gas, T, actions);
    let fund_p1 = |tip: &Snap| assert_eq!(zbal(tip, ba), zbal(&f.parent, ba) + ONE);
    let fund_q = |tip: &Snap| {
        fund_p1(tip);
        assert_eq!(zbal(tip, aa) + ONE, zbal(&f.parent, aa));
    };
    let transfer = |i| {
        Act::TransferHacFromTo(TransferHacFromTo::new(
            AddrOrPtr::from_ptr(i),
            AddrOrPtr::Addr(ba),
            Amount::mei(1),
        ))
    };
    match k {
        1 => {
            let old = tx(2, &[m, a], 0, vec![q()]);
            assert_eq!(old.id(), orig().id());
            assert_ne!(old.hash(), orig().hash());
            f.reject(&old, "already exists");
        }
        2 | 67 => {
            let fixed = resign(orig(), m);
            assert_ne!(orig().tx().signs()[0], fixed.tx().signs()[0]);
            assert_eq!(orig().tx().signs()[1], fixed.tx().signs()[1]);
            if k == 2 {
                fund_q(&f.admit(&fixed));
            } else {
                f.reject(&fixed, "already exists");
            }
        }
        3 | 4 | 6 | 14 | 55 | 60 | 68 | 69 => f.duplicates(),
        5 | 8 => fund_p1(&f.admit(orig())),
        7 => {
            f.gate.clock = V + 1;
            fund_p1(&f.admit(orig()))
        }
        9 => {
            let fresh = signed(1, &[m], &[], zhu(2 * F), 0, T + 1, vec![p()]);
            f.reject(&fresh, "deprecated")
        }
        10 | 23 | 51 => fund_p1(&f.admit(&payment(vec![p()]))),
        11 => fund_p1(&f.admit(&tx(1, &[m], 0, vec![p()]))),
        12 => {
            let fresh = signed(2, &[m], &[], Amount::unit238(1 << 32), 0, T + 1, vec![p()]);
            f.reject(&fresh, "fee size")
        }
        13 => {
            let fixed = signed(
                2,
                &[m],
                &[],
                Amount::unit238((1 << 32) - 1),
                0,
                T,
                vec![p()],
            );
            assert_eq!(fixed.id(), orig().id());
            fund_p1(&f.admit(&fixed))
        }
        15 | 16 => {
            let policy = mainnet::params::address_policy();
            let mut builder = TxBuilder::from_tx_ref(orig());
            if k == 15 {
                builder.set_gas_max(0).unwrap();
            } else {
                builder.set_ano_mark(0).unwrap();
                builder.fill_sign_account(m, &policy).unwrap();
            }
            let fixed = builder.finalize(policy.context()).unwrap();
            assert_eq!(fixed.id() == orig().id(), k == 15);
            assert_eq!(fixed.tx().signs() == orig().tx().signs(), k == 15);
            fund_p1(&f.admit(&fixed));
        }
        17 | 18 => {
            let list = orig().tx().addrs();
            assert_eq!(list.len(), 235);
            let t = signed(
                3,
                &[m, a],
                &list,
                zhu(F),
                0,
                T,
                vec![transfer(if k == 17 { 235 } else { 234 })],
            );
            if k == 17 {
                f.reject(&t, "ptr index 235");
            } else {
                fund_q(&f.admit(&t))
            }
        }
        19 => {
            let t = payment(vec![p(), pay(aa, Amount::mei(2))]);
            let tip = f.admit(&t);
            fund_p1(&tip);
            assert_eq!(zbal(&tip, aa), START + 2 * ONE);
        }
        20 | 38 => {
            let n = if k == 20 { 97 } else { 100 };
            assert_eq!(zbal(&f.parent, aa), n * ONE);
            let exact = signed(
                2,
                &[c, a],
                &[],
                zhu(F),
                0,
                T + 1,
                vec![from(aa, Amount::mei(n))],
            );
            assert_eq!(zbal(&f.admit(&exact), aa), 0);
            let over = signed(
                2,
                &[c, a],
                &[],
                zhu(F),
                0,
                T + 1,
                vec![from(aa, zhu(n * ONE + 1))],
            );
            f.reject(&over, "insufficient");
        }
        21 => {
            let mut list = orig().tx().addrs().to_vec();
            list.swap(0, 1);
            fund_p1(&f.admit(&signed(2, &[m], &list, zhu(F), 0, T, vec![transfer(0)])))
        }
        22 => fund_q(&f.admit(&tx(2, &[m, a], 0, vec![q()]))),
        24..=27 => {
            let ty = if k == 24 { 2 } else { 3 };
            // Reorder to keep the principal fixed when collecting in a different order.
            let mut builder = TxBuilder::standard_by(ty, ma, zhu(F), T).unwrap();
            builder.push_action(q()).unwrap();
            let policy = mainnet::params::address_policy();
            for signer in [a, m] {
                builder.fill_sign_account(signer, &policy).unwrap();
            }
            let fixed = builder.finalize(policy.context()).unwrap();
            assert_eq!(orig().id(), fixed.id());
            assert_eq!(orig().hash(), fixed.hash());
            if k == 24 {
                f.reject(&fixed, "already exists");
            } else {
                fund_q(&f.admit(&fixed))
            }
        }
        28 | 29 => {
            let list = [ma, aa];
            let actions = if k == 28 { body() } else { vec![q()] };
            let t = signed(3, &[m, a], &list, zhu(F), 0, T, actions);
            if k == 28 {
                f.reject(&t, "overlap")
            } else {
                fund_q(&f.admit(&t))
            }
        }
        30 | 31 => {
            let list = orig().tx().addrs();
            let actions = if k == 30 {
                vec![p(), require(&[ca])]
            } else {
                vec![require(&[ca]), p()]
            };
            fund_p1(&f.admit(&signed(
                if k == 30 { 2 } else { 3 },
                &[m, c],
                &list,
                zhu(F),
                0,
                T,
                actions,
            )));
        }
        32 | 33 => fund_p1(&f.admit(&tx(3, &[m], 0, vec![p()]))),
        34 => {
            let open = signed(
                2,
                &[m, a, beneficiary],
                &[],
                zhu(F),
                0,
                T + 1,
                vec![channel_open(id(), aa, 2, ba, 3)],
            );
            let tip = f.admit(&open);
            let ch = MintStateRead::wrap(&reader(&tip))
                .channel(&id())
                .unwrap()
                .unwrap();
            assert_eq!(ch.reuse_version.uint(), 2);
            assert_eq!(ch.status, field::CHANNEL_STATUS_OPENING);
            assert_eq!(zbal(&tip, aa), zbal(&f.parent, aa) - 2 * ONE);
            assert_eq!(zbal(&tip, ba), zbal(&f.parent, ba) - 3 * ONE);
        }
        35 | 36 => {
            let t = tx(
                3,
                &[m, a, beneficiary],
                0,
                vec![require(&[ba]), q(), channel_close(id())],
            );
            let tip = f.admit(&t);
            let ch = MintStateRead::wrap(&reader(&tip))
                .channel(&id())
                .unwrap()
                .unwrap();
            assert_eq!(ch.status, field::CHANNEL_STATUS_AGREEMENT_CLOSED);
            assert_eq!(ch.close_height.uint(), H);
            assert_eq!(zbal(&tip, aa), zbal(&f.parent, aa) + ONE);
            assert_eq!(zbal(&tip, ba), zbal(&f.parent, ba) + 4 * ONE);
        }
        37 => {
            let retry = signed(
                2,
                &[m, a, beneficiary],
                &[],
                zhu(F),
                0,
                T + 1,
                vec![channel_close(id())],
            );
            f.reject(&retry, "not open");
        }
        39 | 40 | 49 => {
            let t = tx(3, &[m, a], 32, vec![select(1, 1, vec![p(), q()])]);
            if k == 39 {
                assert_eq!(orig().tx().signs()[0], t.tx().signs()[0]);
                assert_eq!(orig().id(), t.id());
            }
            let tip = f.admit(&t);
            fund_p1(&tip);
            assert_eq!(zbal(&tip, aa), START);
        }
        41..=44 => {
            let count = if k == 41 {
                138
            } else if k == 42 {
                137
            } else {
                199
            };
            let signers = std::iter::once(m)
                .chain(extra.iter().take(if k == 44 { 0 } else { count }))
                .collect::<Vec<_>>();
            let addresses = extra[..count].iter().map(addr).collect::<Vec<_>>();
            let t = tx(3, &signers, 0, vec![require(&addresses), p()]);
            assert_eq!(
                t.bytes().len(),
                159 + 4 + 21 * count + 97 * (signers.len() - 1)
            );
            match k {
                42 => fund_p1(&f.admit(&t)),
                44 => f.reject(&t, "signer count 200"),
                _ => f.reject(&t, "exceeds max 16384"),
            }
        }
        45 | 46 => {
            let t = payment(vec![
                validation::blob(if k == 45 { 16222 } else { 16221 }),
                p(),
            ]);
            assert_eq!(t.bytes().len(), if k == 45 { 16385 } else { 16384 });
            if k == 45 {
                f.reject(&t, "exceeds max 16384")
            } else {
                fund_p1(&f.admit(&t))
            }
        }
        47 => fund_p1(&f.admit(&tx(2, &[m, a, c], 0, vec![require(&[aa, ca]), p()]))),
        48 => fund_p1(&f.admit(&tx(
            3,
            &[m, a],
            0,
            vec![require(&[aa]), interval(H, H), p()],
        ))),
        50 => fund_p1(&f.admit(&tx(3, &[m, c], 32, vec![require(&[ca]), s11(p())]))),
        52 => {
            let t = payment(vec![body()[1].clone()]);
            f.reject(&t, "diamond number expected 1 but got 20000");
        }
        53 => {
            let t = tx(3, &[m], 0, vec![body()[0].clone(), interval(H, H)]);
            f.reject(&t, "gas not initialized");
        }
        54 => {
            let mut acts = body();
            acts.swap(0, 1);
            let t = tx(3, &[m], 0, acts);
            let tip = f.admit(&t);
            assert_eq!(zbal(&tip, ma), START - F);
            assert_eq!(zbal(&tip, aa), START);
        }
        56 => {
            let t = payment(vec![p(); 200]);
            assert_eq!(zbal(&f.admit(&t), ba), START + 200 * ONE);
        }
        57 | 58 => {
            let t = tx(3, &[m], 32, vec![wrap(p(), if k == 57 { 7 } else { 6 })]);
            if k == 57 {
                f.reject(&t, "depth 7")
            } else {
                fund_p1(&f.admit(&t))
            }
        }
        59 => fund_p1(&f.admit(&tx(3, &[m], 32, vec![s11(interval(H, H)), p()]))),
        61 => {
            let t = signed(2, &[m], &[], zhu(F), 0, T + 1, body());
            assert_ne!(orig().id(), t.id());
            assert_eq!(f.parent.bind().height, H);
            f.reject(&t, "height between 900000 and 900000");
        }
        62 => fund_p1(&f.admit(&payment(vec![allow(&[0]), p(), allow(&[1, 0])]))),
        63 => {
            f.duplicates();
            let fresh = signed(3, &[m], &[], zhu(F), 32, T + 1, body());
            assert_ne!(orig().id(), fresh.id());
            fund_p1(&f.admit(&fresh))
        }
        64 => fund_p1(&f.admit(&tx(
            3,
            &[m],
            32,
            vec![select(1, 1, vec![interval(H + 1, 0), p()])],
        ))),
        65 => fund_q(&f.admit(&f.originals[1])),
        66 => {
            let fresh = signed(2, &[m, a], &[], zhu(2 * F), 0, T + 1, body());
            assert_ne!(orig().id(), fresh.id());
            fund_q(&f.admit(&fresh));
        }
        70 => {
            let tip = f.admit(orig());
            assert_eq!(index(&tip, orig()), Some(63449));
            let sender = orig().tx().main();
            assert_eq!(zbal(&tip, sender), zbal(&f.parent, sender) - 446_191_776);
        }
        71 | 72 => {
            let t = orig().clone();
            f.empty();
            assert_eq!(
                index(&f.parent, &t),
                Some(if k == 71 { 63447 } else { 63448 })
            );
            f.reject(&t, "already exists");
        }
        73 => {
            let t = signed(2, &[m, a], &[], zhu(F), 0, T + 1, vec![q()]);
            assert_eq!(zbal(&f.parent, ma), 0);
            f.reject(&t, "balance 0:0 is insufficient");
        }
        74 => {
            let t = tx(2, &[m, a], 0, vec![from(aa, zhu(F))]);
            let tip = f.admit(&t);
            assert_eq!(zbal(&tip, ma), 0);
            assert_eq!(zbal(&tip, aa), START - F);
        }
        _ => unreachable!(),
    }
}

#[test]
fn ledger_continuations() {
    let b = Book::new();
    let extra: Vec<_> = (0..200)
        .map(|i| account(&format!("TX additional signer {i}")))
        .collect();
    let Some(journals) = std::env::var_os("SEMANTIC_JOURNALS") else {
        // Standalone check for an inline recipient repair when no archive was supplied.
        let gate = Gate::new(b.mm, H, V - 302, V - 2, V);
        let parent = gate.bind(&fund(&fund(&b.parent(H), b.bb, START), b.cc, START));
        verify("SAMPLE.LEDGER_NEXT", "BLOCK", || {
            transactions(
                Fork {
                    b: &b,
                    gate,
                    root: parent.clone(),
                    parent,
                    originals: vec![],
                },
                19,
                &extra,
            );
        });
        finish();
        return;
    };
    let mut rows = BTreeMap::new();
    for (topic, keys) in [
        ("TX", (1usize..=74).collect::<Vec<_>>()),
        ("AST", vec![3, 6, 9, 14, 15, 16, 19, 20, 21, 34, 35, 41, 42]),
        ("GAS", vec![6, 8, 13, 14, 15, 16, 19, 21, 23, 25, 27, 28]),
        ("BLK", vec![4, 6, 16, 19, 20, 21, 23, 26, 27, 31, 34, 35]),
        (
            "ERA",
            vec![
                1, 2, 3, 7, 8, 10, 11, 13, 14, 15, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 29,
                32, 33, 44, 47, 48, 50, 51,
            ],
        ),
    ] {
        let catalog = cases(topic);
        for k in keys {
            let row = &catalog[k - 1];
            rows.insert(row[0], (topic, k, row[13]));
        }
    }
    let mut packets = BTreeMap::new();
    for path in std::env::split_paths(&journals) {
        input::read(&path, |packet| {
            let id = packet["id"].as_str().unwrap().to_string();
            if rows.contains_key(id.as_str())
                || matches!(id.as_str(), "ERA-028" | "ERA-045" | "ERA-049" | "ERA-052")
            {
                assert!(packets.insert(id, packet).is_none());
            }
        });
    }
    for (id, (topic, k, request)) in rows {
        let packet = &packets[id];
        verify(&format!("NEXT.{id}"), "BLOCK", || {
            note(format!("Frozen next statement {request}"));
            let fork = Fork::restore(&b, packet, k);
            match topic {
                "TX" => transactions(fork, k, &extra),
                "AST" => ast(fork, k),
                "BLK" => blocks(fork, k),
                "GAS" => gas(fork, k),
                "ERA" => era(fork, k, &packets),
                _ => unreachable!(),
            }
        });
    }
    finish()
}

impl Fork<'_> {
    // Use a different miner when the original miner is itself under test.
    fn bounds(&self, a: Address, expected: Amount, quantum: Amount, sat: u64) {
        let b = self.b;
        let probe = |v, n| {
            signed(
                2,
                &[&b.witness],
                &[],
                zhu(F),
                0,
                T + 1,
                vec![floor(a, v, n), pay(b.ww, zhu(1))],
            )
        };
        if expected != Amount::zero() || sat != 0 {
            let t = probe(expected.clone(), sat);
            let block = self.gate.build(b.ww, &[t]);
            let out = self.gate.admit(&b.chain, &self.parent, &block).unwrap();
            assert_eq!(hac(&out.snapshot, a), expected);
        }
        let t = if sat != 0 {
            probe(Amount::zero(), sat + 1)
        } else {
            probe(expected.add_exact(&quantum).unwrap(), 0)
        };
        let block = self.gate.build(b.ww, &[t]);
        failure(self.gate.admit(&b.chain, &self.parent, &block), "floor");
    }

    fn sponsored(&self, who: &Account, amount: u64, ok: bool) {
        let b = self.b;
        let t = signed(
            2,
            &[&b.witness, who],
            &[],
            zhu(F),
            0,
            T + 1,
            vec![from(addr(who), zhu(amount))],
        );
        let block = self.gate.build(b.ww, &[t]);
        let result = self.gate.admit(&b.chain, &self.parent, &block);
        if ok {
            let tip = result.unwrap().snapshot;
            assert_eq!(
                zbal(&tip, addr(who)) + amount,
                zbal(&self.parent, addr(who))
            );
        } else {
            failure(result, "insufficient");
        }
    }
}

fn ast(f: Fork<'_>, k: usize) {
    let b = f.b;
    if matches!(k, 34 | 35) {
        let act = f.originals[0].tx().actions()[0].clone();
        let Act::AstSelect(group) = act else {
            panic!("expected selector")
        };
        use field::Encode;
        let raw = group.actions[0].encode();
        let who = Address::from(<[u8; 21]>::try_from(&raw[2..23]).unwrap());
        assert_eq!(who.as_ref()[0], 1);
        f.bounds(who, Amount::zero(), zhu(1), 0);
    } else if k == 21 {
        assert_eq!(bal(&f.parent, b.bb).satoshi.uint(), 4);
        f.bounds(b.bb, hac(&f.parent, b.bb), zhu(1), 4);
    } else {
        if matches!(k, 3 | 9 | 15 | 19 | 42) {
            f.bounds(b.bb, Amount::zero(), zhu(1), 0);
        }
        if matches!(k, 6 | 14 | 16 | 20 | 41 | 42) {
            f.bounds(b.cc, Amount::zero(), zhu(1), 0);
        }
    }
}

fn gas(f: Fork<'_>, k: usize) {
    use protocol::transfer::TransferAssetFrom;
    let b = f.b;
    match k {
        6 | 13 | 15 | 16 => {
            let v = match k {
                6 => 800_000_000_011,
                16 => 800_081_000_001,
                _ => 800_100_000_010,
            };
            f.bounds(b.mm, Amount::coin(v, 237), Amount::coin(1, 237), 0)
        }
        8 | 27 => f.bounds(
            b.bb,
            Amount::unit238(if k == 8 { 100 } else { 0 }),
            Amount::unit238(1),
            0,
        ),
        14 | 23 | 25 | 28 => {
            let available = match k {
                14 => 101,
                23 => 1,
                25 => 100,
                _ => 102,
            };
            let t = |n| {
                signed(
                    2,
                    &[&b.witness, &b.a],
                    &[],
                    zhu(F),
                    0,
                    T + 1,
                    vec![Act::TransferAssetFrom(TransferAssetFrom::new(
                        b.aa.into(),
                        asset(1025, n),
                    ))],
                )
            };
            assert_eq!(holding(&f.parent, b.aa, 1025), available);
            assert_eq!(holding(&f.admit(&t(available)), b.aa, 1025), 0);
            f.reject(&t(available + 1), "insufficient");
        }
        19 | 21 => {
            let amount = if k == 19 { 10_850_000 } else { 0 };
            f.bounds(b.aa, Amount::unit238(amount), Amount::unit238(1), 0);
            let t = |n| {
                signed(
                    2,
                    &[&b.a],
                    &[],
                    Amount::unit238(1_000_000),
                    0,
                    T + 1,
                    vec![pay(b.bb, Amount::unit238(n))],
                )
            };
            if k == 19 {
                assert_eq!(hac(&f.admit(&t(amount - 1_000_000)), b.aa), Amount::zero());
                f.reject(&t(amount - 999_999), "insufficient");
            } else {
                let t = signed(
                    2,
                    &[&b.a, &b.witness],
                    &[],
                    zhu(1),
                    0,
                    T + 1,
                    vec![move_hac(b.ww, b.bb, zhu(1))],
                );
                f.reject(&t, "insufficient");
            }
        }
        _ => unreachable!(),
    }
}

fn blocks(f: Fork<'_>, k: usize) {
    let b = f.b;
    let first = f.originals.first();
    match k {
        4 => f.reject(f.originals.last().unwrap(), "already exists"),
        6 => {
            let mut txs = f.originals.clone();
            let last = signed(
                2,
                &[&b.a],
                &[],
                zhu(1_000_000),
                0,
                V - 301 - 64,
                vec![validation::blob(16343 - 163), pay(b.bb, Amount::mei(1))],
            );
            *txs.last_mut().unwrap() = last;
            let gate = Gate::new(b.mm, H, V - 301, V - 1, V);
            let too_big = gate.build(b.mm, &txs);
            assert_eq!(too_big.bytes().len(), 89 + 1_048_577);
            failure(gate.admit(&b.chain, &f.root, &too_big), "payload 1048577");
        }
        16 => {
            let black = f.gate.build(Address::default(), &[]);
            failure(f.gate.admit(&b.chain, &f.parent, &black), "system address");
        }
        19 | 31 => {
            assert_eq!(zbal(&f.parent, b.mm), 2_000_000);
            f.sponsored(&b.miner, 2_000_000, true);
            f.sponsored(&b.miner, 2_000_001, false);
        }
        20 => {
            let block = f.gate.build(b.mm, &[]);
            let tip = f.gate.admit(&b.chain, &f.parent, &block).unwrap().snapshot;
            assert_eq!(tip.bind().height, 6_600_001);
            assert_eq!(zbal(&tip, b.mm), 2 * ONE)
        }
        21 | 23 => {
            let tx = signed(
                2,
                &[&b.a],
                &[],
                Amount::unit238((1 << 32) + 1),
                0,
                V - 300,
                first.unwrap().tx().actions().to_vec(),
            );
            f.reject(&tx, if k == 21 { "insufficient" } else { "fee size" });
        }
        26 => {
            let gate = Gate::new(b.mm, 802499, V - 301, V - 1, V);
            let t = signed(
                3,
                &[&b.a],
                &[],
                zhu(100_000),
                1,
                V - 301,
                vec![cond(&b.a, 2)],
            );
            let tried = gate.build(b.mm, &[first.unwrap().clone(), t]);
            failure(
                gate.admit(&b.chain, &f.root, &tried),
                "TexCellRepeat not enabled",
            );
        }
        27 => {
            let t = signed(
                3,
                &[&b.a],
                &[],
                zhu(100_000),
                1,
                V - 300,
                vec![cond(&b.a, 2)],
            );
            assert_ne!(t.id(), f.originals[1].id());
            let x = signed(
                2,
                &[&b.a],
                &[],
                zhu(1_000_000),
                0,
                V - 300,
                vec![pay(b.bb, Amount::mei(1))],
            );
            let block = f.gate.build(b.mm, &[x, t]);
            let out = f.gate.admit(&b.chain, &f.parent, &block).unwrap();
            assert_eq!(out.step.receipts().unwrap().transactions[2].gas_used, 6);
            assert_eq!(zbal(&out.snapshot, b.bb), 2 * ONE)
        }
        34 | 35 => {
            let q = Amount::coin(1, 224);
            let expected = if k == 34 {
                Amount::mei(8)
            } else {
                Amount::mei(8).add_exact(&Amount::coin(10, 224)).unwrap()
            };
            f.bounds(b.mm, expected, q, 0)
        }
        _ => unreachable!(),
    }
}

fn era(f: Fork<'_>, k: usize, packets: &BTreeMap<String, Value>) {
    use vmwire::rt::Value as VmValue;
    let b = f.b;
    let t = &f.originals[0];
    let peer = |n| {
        let packet = &packets[&format!("ERA-{n:03}")];
        let pos = packet["notes"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|v| v.as_str()?.strip_prefix("FOCAL ")?.parse::<usize>().ok())
            .unwrap();
        &packet["blocks"][pos]
    };
    let template = |n| {
        let item = peer(n);
        let block = b
            .chain
            .engine
            .decode_block(sys::Bytes::from_vec(input::bytes(&item["wire"])))
            .unwrap();
        block.block().txs[1].clone()
    };
    let rate = |amount| {
        let policy = mainnet::params::address_policy();
        let mut editor = TxBuilder::from_tx_ref(t);
        editor.set_fee(zhu(amount)).unwrap();
        editor.fill_sign_account(&b.a, &policy).unwrap();
        let out = editor.finalize(policy.context()).unwrap();
        assert_eq!(out.id(), t.id());
        assert_ne!(out.hash(), t.hash());
        assert_eq!(out.tx().signs()[1], t.tx().signs()[1]);
        out
    };
    let original = |h, author| {
        // The frozen alternatives prescribe no inclusion between these heights.
        // Keep the untouched business keys and bind a synthetic predecessor.
        let g = Gate::new(author, h, V - 302, V - 2, V);
        let parent = g.bind(&advance(&f.root, h));
        assert_eq!(
            s::publication::materialize(&parent),
            s::publication::materialize(&f.root)
        );
        if h != f.root.bind().height + 1 {
            note(format!(
                "Untouched opening rebound at {h}, intervening blocks are not claimed."
            ));
        }
        (g, parent)
    };
    match k {
        1 => f.reject(&f.originals[1], "already exists"),
        2 => {
            let tip = f.admit(t);
            assert_eq!(zbal(&tip, b.bb), 101_000_000);
            assert_eq!(zbal(&tip, b.cc), ONE)
        }
        3 | 10 | 14 => {
            let changed = rate(if k == 3 {
                2_000_000
            } else if k == 10 {
                20_000
            } else {
                F
            });
            f.reject(&changed, "already exists")
        }
        7 | 8 | 20 | 24 => {
            let d = account("era-party-D");
            if k == 24 {
                f.sponsored(&b.b, 2 * ONE, true);
                f.sponsored(&d, 3 * ONE, true);
            } else {
                f.sponsored(&b.c, 2 * ONE, k != 8);
                if k != 7 {
                    f.sponsored(&b.b, 2 * ONE, k == 8);
                }
            }
        }
        13 => {
            let tx = signed(
                3,
                &[&b.a, &b.b],
                &[],
                t.tx().fee().clone(),
                4,
                NOW - 499,
                t.tx().actions().to_vec(),
            );
            assert_ne!(tx.id(), t.id());
            let tip = f.admit(&tx);
            let d = addr(&account("era-party-D"));
            assert_eq!(zbal(&tip, d), 3 * ONE);
            assert_eq!(zbal(&tip, b.cc), 2 * ONE);
        }
        11 | 15 | 26 | 29 | 32 => {
            let mut trials = vec![(
                match k {
                    11 => 200000,
                    15 | 26 => 800000,
                    29 => 802500,
                    _ => 802501,
                },
                match k {
                    11 => "gas has run out",
                    15 => "InstDisabled",
                    26 => "TexCellRepeat not enabled",
                    _ => "cell condition",
                },
            )];
            if k == 26 {
                trials.push((802500, "cell condition"));
            }
            for (h, why) in trials {
                let (gate, parent) = original(h, b.mm);
                let block = gate.build(b.mm, std::slice::from_ref(t));
                failure(gate.admit(&b.chain, &parent, &block), why);
            }
        }
        17 | 18 | 19 | 21 | 22 | 23 | 25 | 27 | 33 => {
            let alt = match k {
                21 => template(20),
                22 => template(21),
                23 => template(17),
                27 => template(28),
                33 => template(26),
                _ => t.clone(),
            };
            let h = match k {
                23 => 802499,
                27 | 33 => 800000,
                _ => 802500,
            };
            let (gate, parent) = original(h, b.mm);
            let block = gate.build(b.mm, std::slice::from_ref(&alt));
            let answer = gate.admit(&b.chain, &parent, &block);
            if matches!(k, 23 | 27 | 33) {
                failure(
                    answer,
                    if k == 33 {
                        "TexCellRepeat not enabled"
                    } else {
                        "InstDisabled"
                    },
                );
            } else {
                let ok = answer.unwrap();
                assert_eq!(zbal(&ok.snapshot, b.bb), 0);
                assert_eq!(zbal(&ok.snapshot, b.cc), 2 * ONE);
                let used = match k {
                    18 | 22 => 314,
                    19 => 303,
                    _ => 294,
                };
                assert_eq!(ok.step.receipts().unwrap().transactions[1].gas_used, used);
                assert_eq!(zbal(&ok.snapshot, b.aa), 20 * ONE - F - 500 * used as u64);
                let rec = meter::trace(&b.chain, &parent, &[alt], 0);
                assert_eq!(rec.frames.len(), 1);
                let expected = if matches!(k, 18 | 22) {
                    VmValue::U8(0)
                } else {
                    VmValue::Bytes(vec![0])
                };
                assert_eq!(rec.frames[0].returned, Some(expected.clone()));
                note(format!(
                    "Continuation used {used} gas, typed return {expected:?}"
                ));
            }
        }
        44 | 47 | 48 | 50 | 51 => {
            let h = match k {
                44 => 1599999,
                47 | 48 => 1600000,
                _ => 1600200,
            };
            let (gate, mut parent) = original(h, b.aa);
            let alt = match k {
                44 => {
                    let sibling = peer(45);
                    parent = input::restore(&b.chain, sibling, gate.parent.hash(), None).0;
                    assert_eq!(template(45).bytes(), t.bytes());
                    for name in [b"VMYIZI", b"HISXVZ"] {
                        let mut key = vec![0x0d];
                        key.extend(name);
                        let current = f.root.get(&key).unwrap().unwrap();
                        let shifted = parent.get(&key).unwrap().unwrap();
                        assert_eq!(current[..22], shifted[..22]);
                        assert_eq!(current[27..], shifted[27..]);
                        assert_eq!(current[26] - shifted[26], u8::from(name == b"HISXVZ"));
                    }
                    note(
                        "Sibling prior inscription history from ERA-045, complete prior series shifted for y.",
                    );
                    t.clone()
                }
                47 => template(48),
                48 => template(49),
                51 => template(52),
                _ => t.clone(),
            };
            let block = gate.build(b.aa, &[alt]);
            let answer = gate.admit(&b.chain, &parent, &block);
            if matches!(k, 47 | 51) {
                failure(
                    answer,
                    if k == 47 {
                        "425:246 is insufficient"
                    } else {
                        "cost expected"
                    },
                );
            } else {
                let out = answer.unwrap().snapshot;
                assert_eq!(
                    zbal(&out, b.aa),
                    match k {
                        44 => 338_000_000,
                        48 => 42_500_000,
                        _ => 55_000_000,
                    }
                );
            }
        }
        _ => unreachable!(),
    }
}
