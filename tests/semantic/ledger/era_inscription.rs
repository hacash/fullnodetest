//! ERA-R06. Two historical mint proofs pin the real names. A separately
//! signed bid at number 40001 exercises the running average on both sides
//! of the boundary. Earlier burn history and later custody are explicit
//! parent conditions. All 79 earlier pushes on each branch execute on chain.
use crate::{
    common::*,
    era::{CUT, T},
    s::*,
    validation::*,
};
use base::corestate::{
    HacReconciliation, balance_key, diamond_key, diamond_name_key, diamond_owned_key,
    diamond_smelt_key, latest_diamond_key,
};
use field::{
    Amount as A, BytesW1, BytesW4, Decode, DiamondName, DiamondNameListMax200, DiamondNumberAuto,
    DiamondOwnedForm, DiamondSmelt, DiamondSto, Encode, WireAmount,
};
use protocol::mainnet::{
    hacd::HacdMint,
    inscription::HacdInscPush,
    state::{MintStateRead as Read, MintTotal},
};
const X: DiamondName = DiamondName::from(*b"VMYIZI");
const Y: DiamondName = DiamondName::from(*b"HISXVZ");
const U: u128 = 10_000_000_000;
const BID: u128 = 99990 * U;
fn mint(s: &Snap) -> MintTotal {
    Read::wrap(&reader(s)).get_mint_total().unwrap()
}
fn birth(s: &Snap, name: DiamondName) -> DiamondSmelt {
    Read::wrap(&reader(s))
        .diamond_smelt(&name)
        .unwrap()
        .unwrap()
}
fn record(s: &Snap, name: DiamondName) -> DiamondSto {
    Read::wrap(&reader(s)).diamond(&name).unwrap().unwrap()
}
fn proof(n: u32) -> (HacdMint, DiamondSmelt, DiamondSmelt) {
    let rows = include_str!("../../../fullnode-tests/tests/fixtures/diamond_windows.tsv");
    let v = rows
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .find(|v| v[0] == n.to_string())
        .unwrap();
    let policy = mainnet::params::address_policy();
    let ctx = policy.context();
    let raw = hex::decode(v[3]).unwrap();
    let (action, len) = HacdMint::decode(&raw, ctx).unwrap();
    assert_eq!(len, raw.len());
    assert_eq!(action.encode(), raw);
    let smelt = |i: usize| {
        DiamondSmelt::decode(&hex::decode(v[i]).unwrap(), ctx)
            .unwrap()
            .0
    };
    let prev = smelt(4);
    let historical = smelt(5);
    assert_eq!(action.d.prev_hash, prev.born_hash);
    assert_eq!(action.d.diamond, historical.diamond);
    assert_eq!(action.d.number.uint(), n);
    (action, prev, historical)
}
fn auction(b: &Book, n: u32, hi: bool) -> (Snap, DiamondSmelt, DiamondSmelt) {
    let (action, prev, old) = proof(n);
    let bid = if n == 40000 {
        A::coin(1111, 246)
    } else {
        A::mei(if hi { 23 } else { 22 })
    };
    let h = old.born_height.uint();
    let g = Gate::new(b.mm, h, V - 302, V - 2, V);
    let seed = g.bind(&b.parent(h));
    let prior = if n == 40000 {
        BID - 99_990_000_000
    } else {
        BID
    };
    let total = MintTotal {
        minted_diamond: prev.number,
        hacd_bid_burn_238: prior.into(),
        ..Default::default()
    };
    let mut r = recon(&seed);
    r.protocol_burn = A::unit238(prior as u64);
    let mut f = seed.fork();
    f.set(HacReconciliation::KEY, r.encode());
    f.set(Read::TOTAL_KEY, total.encode());
    f.set(Read::HACD_BID_BURN_KEY, total.hacd_bid_burn_238.encode());
    f.set(&diamond_name_key(prev.number), prev.diamond.encode());
    f.set(&diamond_smelt_key(&prev.diamond), prev.encode());
    f.set(&latest_diamond_key(), prev.encode());
    let p = f.freeze().unwrap().0;
    let tx = signed(
        2,
        &[&b.witness],
        &[],
        bid.clone(),
        0,
        T - 500,
        vec![Act::HacdMint(action.clone())],
    );
    let block = g.build(b.mm, &[tx]);
    let s = g.admit(&b.chain, &p, &block).unwrap().snapshot;
    let current = birth(&s, old.diamond);
    let sum = match n {
        40000 => BID,
        _ if hi => 100010 * U + 7 * U / 10,
        _ => 100009 * U + 8 * U / 10,
    };
    assert_eq!(current.born_hash, block.hash());
    assert_eq!(current.prev_hash, prev.born_hash);
    assert_eq!(current.miner_address, action.d.address);
    assert_eq!(current.bid_fee, bid);
    assert_eq!(
        current.average_bid_burn.uint(),
        if n == 40000 {
            10
        } else {
            (sum / (10001 * U) + 1) as u16
        }
    );
    assert_eq!(mint(&s).hacd_bid_burn_238.uint(), sum);
    assert_eq!(
        Read::wrap(&reader(&s))
            .get_hacd_bid_burn_238()
            .unwrap()
            .uint(),
        sum
    );
    assert_eq!(recon(&s).protocol_burn, A::unit238(sum as u64));
    let rd = mainnet::diamond::DiamondRound {
        number: action.d.number,
        prev_hash: action.d.prev_hash,
    };
    let (_, q) = rd.hashes(action.d.address, action.d.nonce, action.d.custom_message);
    let gene = |hash: field::Hash| {
        if n == 40000 {
            field::Hash::from(q)
        } else {
            field::Hash::from(sys::calculate_hash([q.as_slice(), hash.as_ref()].concat()))
        }
    };
    assert_eq!(old.life_gene, gene(old.born_hash));
    assert_eq!(current.life_gene, gene(current.born_hash));
    (s, prev, current)
}
fn initial(b: &Book, hi: bool) -> Snap {
    let (p, x, y) = auction(b, 40001, hi);
    assert_eq!([x.diamond, y.diamond], [X, Y]);
    assert_eq!(x.average_bid_burn.uint(), 10);
    assert_eq!(y.average_bid_burn.uint(), 10 + u16::from(hi));
    // Bind the later custody premise explicitly. The archived proof pays
    // its original recipient. No private key of that recipient is used.
    let mut f = p.fork();
    let owner = y.miner_address;
    assert_ne!(owner, b.aa);
    assert_eq!(bal(&p, owner).diamond.uint(), 1);
    let mut old = bal(&p, owner);
    old.diamond = Default::default();
    f.set(&balance_key(&owner), old.encode());
    f.del(&diamond_owned_key(&owner));
    let mut purchaser = bal(&p, b.aa);
    purchaser.diamond = DiamondNumberAuto::from_diamond(&2u32.into());
    f.set(&balance_key(&b.aa), purchaser.encode());
    let frame = DiamondOwnedForm {
        names: BytesW4::from(b"VMYIZIHISXVZ".to_vec()).unwrap(),
    };
    f.set(&diamond_owned_key(&b.aa), frame.encode());
    for name in [X, Y] {
        f.set(
            &diamond_key(&name),
            DiamondSto {
                address: b.aa,
                status: 1u8.into(),
                ..Default::default()
            }
            .encode(),
        );
    }
    note(
        "Parent conditions: 10000 bid burns of 9.999 HAC, archived predecessor #40000, later joint custody assigned to A. No synthetic ownership transfer claimed.",
    );
    f.freeze().unwrap().0
}
fn push(b: &Book, names: &[DiamondName], q: u64, fee: u64, text: &str, ts: u64) -> Tx {
    let body = HacdInscPush {
        diamonds: DiamondNameListMax200::from(names.to_vec()).unwrap(),
        protocol_cost: WireAmount::from_amount(A::coin(q, 246)),
        engraved_type: 1u8.into(),
        engraved_content: BytesW1::from(text.as_bytes().to_vec()).unwrap(),
    };
    signed(
        2,
        &[&b.a],
        &[],
        A::coin(fee, 246),
        0,
        ts,
        vec![Act::HacdInscPush(body)],
    )
}
fn history(b: &Book, hi: bool, shift: bool) -> Snap {
    let mut p = initial(b, hi);
    let mut plan = vec![];
    for (d, n, last, rate) in [
        (X, 39, CUT - 201, 20),
        (
            Y,
            40,
            CUT - 200 - u64::from(shift),
            if hi { 22 } else { 20 },
        ),
    ] {
        for i in 0..n {
            let h = last - (n - 1 - i) * 200;
            let q = if i < 10 { 0 } else { rate };
            plan.push((h, push(b, &[d], q, 1, &i.to_string(), T - 200 + i)))
        }
    }
    plan.sort_by_key(|(h, _)| *h);
    let mut previous = None::<mainnet::BlockRef>;
    for group in plan.chunk_by(|x, y| x.0 == y.0) {
        let h = group[0].0;
        let t = V - (CUT - h) * 300;
        let mut g = Gate::new(b.mm, h, t - 300, t, V);
        if let Some(prev) = previous.take().filter(|x| x.block().header.height == h - 1) {
            g.parent = prev
        }
        p = g.bind(&advance(&p, h));
        let current = g.build(
            b.mm,
            &group.iter().map(|it| it.1.clone()).collect::<Vec<_>>(),
        );
        p = g.admit(&b.chain, &p, &current).unwrap().snapshot;
        previous = Some(current)
    }
    let t = mint(&p);
    assert_eq!(
        [
            t.diamond_engraved.uint(),
            t.dia_insc_push.uint(),
            t.dia_insc_live_diamond.uint()
        ],
        [79, 79, 2]
    );
    let cost = if hi { 1240 } else { 1180 };
    assert_eq!(t.diamond_insc_burn_238.uint(), cost * U / 100);
    assert_eq!(zbal(&p, b.aa), START - (cost as u64 + 79) * 1_000_000);
    for (d, last, n) in [(X, CUT - 201, 39), (Y, CUT - 200 - u64::from(shift), 40)] {
        let record = record(&p, d);
        assert_eq!(record.prev_engraved_height.uint(), last);
        assert_eq!(record.inscripts.length(), n);
        for (i, v) in record.inscripts.as_list().iter().enumerate() {
            assert_eq!(v.engraved_type.uint(), 1);
            assert_eq!(v.content.as_ref(), i.to_string().as_bytes());
        }
    }
    // Drain only by a signed ordinary transfer, with no test-only balance edit.
    let top = signed(
        2,
        &[&b.a],
        &[],
        zhu(1),
        0,
        T - 1,
        vec![pay(b.bb, zhu(zbal(&p, b.aa) - 1))],
    );
    let s = b.chain.block(&p, &[top]).unwrap();
    assert_eq!(zbal(&s, b.aa), 0);
    s
}
fn branch(k: usize) -> (bool, bool, u64, u64, u64, u64) {
    match k {
        44 | 45 => (true, k == 45, CUT - 1, 75, 430, T),
        46 | 47 => (k == 47, false, CUT, 70, 430, T),
        48 | 49 => (true, false, CUT, 75, if k == 49 { 425 } else { 430 }, T),
        50 => (true, false, CUT + 199, 105, 425, T),
        51 | 52 => (true, false, CUT + 200, 75, 430, T + u64::from(k == 52)),
        53 | 54 => (k == 53, false, CUT + 200, 105, 425, T),
        _ => unreachable!(),
    }
}
fn apply(
    b: &Book,
    p: &Snap,
    h: u64,
    q: u64,
    fee: u64,
    ts: u64,
) -> (Snap, Tx, Result<Snap, String>) {
    let g = Gate::new(b.aa, h, V - 302, V - 2, V);
    let p = g.bind(&advance(p, h));
    let tx = push(b, &[X, Y], q, fee, "n", ts);
    let result = g
        .admit(&b.chain, &p, &g.build(b.aa, &[tx.clone()]))
        .map(|o| o.snapshot);
    (p, tx, result)
}
fn prior(b: &Book, p: &Snap, hi: bool) -> (Tx, Snap) {
    let (_, tx, ok) = apply(
        b,
        p,
        CUT,
        if hi { 75 } else { 70 },
        if hi { 425 } else { 430 },
        T,
    );
    let s = ok.unwrap();
    assert_eq!(zbal(&s, b.aa), if hi { 42500000 } else { 43000000 });
    (tx, s)
}
fn check(b: &Book, parents: &[Snap], k: usize) {
    let (hi, shift, h, q, fee, stamp) = branch(k);
    let origin = &parents[usize::from(hi) + usize::from(shift)];
    let prefix = (k >= 50).then(|| prior(b, origin, hi));
    let parent = prefix.as_ref().map(|v| &v.1).unwrap_or(origin);
    let (p, tx, result) = apply(b, parent, h, q, fee, stamp);
    focal_block();
    let total = mint(&p);
    let nx = record(&p, X).inscripts.length();
    let ny = record(&p, Y).inscripts.length();
    assert_eq!([nx, ny], if k >= 50 { [40, 41] } else { [39, 40] });
    let average = [birth(&p, X), birth(&p, Y)].map(|v| v.average_bid_burn.uint());
    assert_eq!(average, [10, 10 + u16::from(hi)]);
    let need = if nx >= 40 { 50 } else { 20 } + 5 * average[1];
    note(format!(
        "R06 hi={hi}, y shifted={shift}, h={h}, averages {average:?}, price {need}/100, signed {q}/100, fee {fee}/100"
    ));
    if let Some((previous, _)) = &prefix {
        assert_eq!(index(&p, previous), Some(CUT));
        assert_eq!(tx.id() == previous.id(), k == 51);
        if k == 51 {
            assert_ne!(tx.hash(), previous.hash())
        }
    }
    let refusal = match k {
        44 | 50 => "cooldown",
        47 | 52 => "cost expected",
        48 => "insufficient",
        51 => "already exists",
        _ => "",
    };
    if !refusal.is_empty() {
        let msg = failure(result, refusal);
        if k == 44 {
            assert!(msg.contains("HISXVZ"), "{msg}")
        }
        if k == 50 {
            assert!(msg.contains("VMYIZI"), "{msg}")
        }
        assert_eq!(index(&p, &tx), if k == 51 { Some(CUT) } else { None });
        assert_eq!(zbal(&p, b.aa), if k >= 50 { 42500000 } else { 0 });
        assert_eq!(mint(&p), total);
        if k == 52 {
            let yes = apply(b, parent, h, 105, 430, stamp).2.unwrap();
            assert_eq!(zbal(&yes, b.aa), 50500000)
        }
        return;
    }
    let s = result.unwrap();
    let before = totals(&p);
    let mut after = total.clone();
    after.diamond_engraved = (after.diamond_engraved.uint() + 1).into();
    after.dia_insc_push = (after.dia_insc_push.uint() + 2).into();
    after.diamond_insc_burn_238 = (after.diamond_insc_burn_238.uint() + U * q as u128 / 100).into();
    assert_eq!(mint(&s), after);
    let end = totals(&s);
    assert_eq!(
        [
            end.tx_fee_pay_total_238.uint() - before.tx_fee_pay_total_238.uint(),
            end.tx_fee_got_total_238.uint() - before.tx_fee_got_total_238.uint(),
            end.tx_fee_burn90_238.uint() - before.tx_fee_burn90_238.uint()
        ],
        [10, 1, 9].map(|v| v * fee as u128 * U / 1000)
    );
    assert_eq!(
        recon(&s).protocol_burn,
        recon(&p)
            .protocol_burn
            .add_exact(&A::coin(q * 10 + 9 * fee, 245))
            .unwrap()
    );
    assert_eq!(
        zbal(&s, b.aa),
        match k {
            45 => 338000000,
            46 => 43000000,
            49 => 42500000,
            53 => 55000000,
            54 => 55500000,
            _ => unreachable!(),
        }
    );
    assert_eq!(index(&s, &tx), Some(h));
    for name in [X, Y] {
        let a = record(&p, name);
        let z = record(&s, name);
        assert_eq!(z.address, b.aa);
        assert_eq!(z.status.uint(), 1);
        assert_eq!(z.prev_engraved_height.uint(), h);
        assert_eq!(birth(&s, name).encode(), birth(&p, name).encode());
        let entry = z.inscripts.as_list().last().unwrap();
        assert_eq!(entry.content.as_ref(), b"n");
        assert_eq!(entry.engraved_type.uint(), 1);
        assert_eq!(z.inscripts.length(), a.inscripts.length() + 1);
        assert_eq!(
            &z.inscripts.as_list()[..a.inscripts.length()],
            a.inscripts.as_list().as_slice()
        );
    }
    assert_eq!(
        Read::wrap(&reader(&s))
            .diamond_owned(&b.aa)
            .unwrap()
            .unwrap()
            .readable(),
        "VMYIZIHISXVZ"
    );
    assert_eq!(bal(&s, b.aa).diamond.uint(), 2);
    assert_eq!(
        s.get(&latest_diamond_key()).unwrap(),
        p.get(&latest_diamond_key()).unwrap()
    );
    assert_eq!(
        s.get(Read::HACD_BID_BURN_KEY).unwrap(),
        p.get(Read::HACD_BID_BURN_KEY).unwrap()
    );
    b.exact(&s, &[(b.aa, zbal(&s, b.aa))]);
    let quote = if hi { 105 } else { 100 };
    failure(apply(b, &s, h + 199, quote, 100, T + 10).2, "cooldown");
    apply(b, &s, h + 200, quote, 100, T + 10).2.unwrap();
    if k >= 53 {
        let sibling = apply(b, parent, h, 100, 425, T).2;
        if hi {
            failure(sibling, "cost expected");
        } else {
            assert_eq!(zbal(&sibling.unwrap(), b.aa), 60500000)
        }
    }
}
#[test]
fn two_historical_bids_and_79_inscriptions() {
    let b = Book::new();
    let mut parents = vec![];
    verify("ERA.R06.40000", "BLOCK", || {
        let (_, _, x) = auction(&b, 40000, false);
        assert_eq!(x.diamond, X);
        note(
            "First proof run independently. Number 40001 requires the archived block hash, so its predecessor is the archived #40000 smelt.",
        );
    });
    for (label, hi, shift) in [
        ("lo", false, false),
        ("hi", true, false),
        ("shift", true, true),
    ] {
        verify(&format!("ERA.R06.{label}"), "BLOCK", || {
            parents.push(history(&b, hi, shift))
        });
    }
    if parents.len() == 3 {
        assert_eq!(
            birth(&parents[0], Y).prev_hash,
            birth(&parents[1], Y).prev_hash
        );
        assert_ne!(
            birth(&parents[0], Y).born_hash,
            birth(&parents[1], Y).born_hash
        );
        assert_ne!(
            birth(&parents[0], Y).life_gene,
            birth(&parents[1], Y).life_gene
        );
    }
    for k in 44..=54 {
        verify(&format!("ERA-{k:03}"), "BLOCK", || {
            if parents.len() != 3 {
                return blocked("Prior signed inscription histories unavailable");
            }
            check(&b, &parents, k)
        })
    }
    finish()
}
