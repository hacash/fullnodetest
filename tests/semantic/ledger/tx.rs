//! Identity and admission. Independent digests are derived from wire offsets.
//! Builder failures do not stand in for block rejections.
use crate::{common::*, s::*, validation::*};
use base::types::{TxBuilder, TxProtocol};
use field::{AddrOrList, AddrOrPtr as R, Address, Amount as A, ChannelId, Decode, Encode, Hash};
use protocol::{
    guard::RequiredSigners,
    mainnet::state::MintStateRead,
    transfer::{TransferHacFrom, TransferHacFromTo, TransferHacTo},
};
use sys::Account;
const F: u64 = 10_000;
const T: u64 = V - 3;
fn identity(tx: &Tx) {
    let wire = tx.bytes();
    let a = if wire[6] < 20 {
        27
    } else {
        7 + (wire[6] as usize - 20) * 21
    };
    let f = a + 2 + usize::from(wire[a + 1]);
    let end = wire.len() - 4 - tx.tx().signs().len() * 97;
    let tail = if wire[0] == 3 {
        &wire[wire.len() - 2..]
    } else {
        &[]
    };
    let digest = |parts: &[&[u8]]| Hash::from(sys::calculate_hash(parts.concat()));
    assert_eq!(tx.id(), digest(&[&wire[..a], &wire[f..end], tail]));
    assert_eq!(tx.hash(), digest(&[&wire[..end], tail]));
}
fn fee_leg(tx: &Tx, amount: u64, who: Option<&Account>) -> Tx {
    let mut b = TxBuilder::from_tx_ref(tx);
    let policy = mainnet::params::address_policy();
    b.set_fee(zhu(amount)).unwrap();
    if let Some(who) = who {
        b.fill_sign_account(who, &policy).unwrap();
    }
    let v = b.finalize(policy.context()).unwrap();
    assert_eq!(tx.id(), v.id());
    assert_ne!(tx.hash(), v.hash());
    identity(&v);
    v
}
fn sig(
    ty: u8,
    main: Address,
    signers: &[&Account],
    list: &[Address],
    fee: A,
    tail: (u8, u8),
    t: u64,
    acts: Vec<Act>,
) -> Tx {
    let mut b = TxBuilder::standard_by(ty, main, fee, t).unwrap();
    if !list.is_empty() {
        b.set_addrlist(AddrOrList::from_list(list.to_vec()).unwrap())
            .unwrap()
    }
    b.set_gas_max(tail.0).unwrap();
    b.set_ano_mark(tail.1).unwrap();
    for act in acts {
        b.push_action(act).unwrap()
    }
    let policy = mainnet::params::address_policy();
    for a in signers {
        b.fill_sign_account(a, &policy).unwrap();
    }
    let tx = b.finalize(policy.context()).unwrap();
    identity(&tx);
    tx
}
fn height(k: usize) -> u64 {
    match k {
        9 | 11 => 33033,
        10 => 33034,
        12 => 200000,
        13 | 14 => 200001,
        69 | 70 | 72 => 63449,
        71 => 63448,
        _ => H,
    }
}
fn payer(b: &Book) -> Address {
    b.aa
}
fn p1(b: &Book) -> Act {
    pay(b.cc, A::mei(1))
}
fn q(b: &Book) -> Act {
    move_hac(b.bb, b.cc, A::mei(1))
}
fn e(i: u8) -> Act {
    Act::RequiredSigners(RequiredSigners::create_by(vec![R::from_ptr(i)]).unwrap())
}
fn id() -> ChannelId {
    ChannelId::from([17; 16])
}
fn table(b: &Book, n: usize) -> Vec<Address> {
    let mut list = vec![payer(b)];
    for i in 1..n - 1 {
        let mut z = [0x66u8; 21];
        z[0] = 0;
        z[20] = i as u8;
        list.push(Address::from(z))
    }
    list.push(b.bb);
    list
}
fn prep(b: &Book, k: usize) -> Snap {
    let h = height(k);
    let start = |h| {
        let p = b.parent(h);
        let p = fund(&p, b.bb, START);
        fund(&fund(&p, b.cc, START), b.ww, START)
    };
    let mut p = start(h);
    if matches!(k, 34..=37) {
        let tx = signed(
            2,
            &[&b.witness, &b.b, &b.c],
            &[],
            zhu(F),
            0,
            NOW - 10,
            vec![channel_open(id(), b.bb, 2, b.cc, 3)],
        );
        p = b.chain.block(&start(h - 1), &[tx]).unwrap();
    }
    if matches!(k, 55 | 56) {
        p = fund(&p, b.aa, 300 * ONE)
    }
    if k == 53 {
        use vmwire::rt::Bytecode::*;
        (p, _) = b.install(
            &start(h - 1),
            53,
            &image(vec![
                hook(1, vec![P0 as u8, RET as u8]),
                hook(65, vec![P0 as u8, RET as u8]),
            ]),
        );
    }
    if matches!(k, 66 | 67 | 72) {
        let tx = if k == 72 {
            signed(2, &[&b.a], &[], zhu(F), 0, T, vec![p1(b)])
        } else {
            signed(2, &[&b.a, &b.b], &[], zhu(F), 0, T, vec![q(b)])
        };
        let g = Gate::new(b.mm, h - 1, V - 602, V - 302, V);
        p = g
            .admit(&b.chain, &g.bind(&start(h - 1)), &g.build(b.mm, &[tx]))
            .unwrap()
            .snapshot;
    }
    if matches!(k, 73 | 74) {
        p = fund(&p, b.aa, 0);
    }
    p
}
fn historical(b: &Book, k: usize, g: &Gate) {
    const J: &str = "f22deb27dd2893397c2bc203ddc9bc9034e455fe630d8ee310e8b5ecc6dc5628";
    let raw = hex::decode(include_str!("../fixtures/63448.hex").trim()).unwrap();
    let original = b
        .chain
        .engine
        .decode_block(sys::Bytes::from_vec(raw))
        .unwrap();
    let bodies = &original.block().txs;
    assert_eq!(original.block().header.height, 63448);
    assert_eq!(bodies.len(), 3);
    assert_eq!(bodies[1].bytes().as_ref(), bodies[2].bytes().as_ref());
    let tx = &bodies[1];
    identity(tx);
    assert_eq!(hex::encode(tx.id().as_ref()), J);
    let sender = tx.tx().main();
    let who = |start| Address::from(<[u8; 21]>::try_from(&tx.bytes()[start..start + 21]).unwrap());
    let p = tx_mark(
        &fund(&b.parent(height(k)), sender, 100 * ONE),
        tx,
        if k == 71 { 63447 } else { 63448 },
    );
    let p = g.bind(&p);
    let block = g.build(b.mm, &vec![tx.clone(); if k == 70 { 2 } else { 1 }]);
    let result = g.admit(&b.chain, &p, &block);
    focal_block();
    if k == 69 {
        let s = result.unwrap().snapshot;
        let x = 221_176_776;
        let y = 225_000_000;
        assert_eq!(zbal(&s, who(34)), x);
        assert_eq!(zbal(&s, who(63)), y);
        assert_eq!(zbal(&s, sender), 100 * ONE - x - y - 15_000);
        assert_eq!(zbal(&s, b.mm), ONE + 15_000);
        assert_eq!(index(&s, tx), Some(63449));
        b.exact(
            &s,
            &[
                (sender, 100 * ONE - x - y - 15_000),
                (who(34), x),
                (who(63), y),
            ],
        );
    } else {
        failure(result, "already exists");
        assert_eq!(index(&p, tx), Some(if k == 71 { 63447 } else { 63448 }));
        assert_eq!(zbal(&p, sender), 100 * ONE);
    }
    note("Historical 63448 body #1, independently checked identifier, two HAC credits and fee");
}
fn make(b: &Book, k: usize, extra: &[Account]) -> Vec<Tx> {
    let (m, a, bb, c) = (&b.a, &b.b, &b.c, &b.witness);
    let (ma, aa, ba, ca) = (b.aa, b.bb, b.cc, b.ww);
    let (mut ty, mut main, mut fee, mut time, mut gas, mut mark) = (2, ma, zhu(F), T, 0, 0);
    if matches!(k,4|16..=18|20|25..=27|29|31..=36|38..=44|48|50|53|54|57..=60|63|64) {
        ty = 3
    }
    if matches!(k,38..=40|50|57..=60|63|64) {
        gas = 32
    }
    let mut list = vec![];
    let mut keys = vec![m];
    let g = || interval(H, H);
    let p = || p1(b);
    let actual = || q(b);
    let sel = || select(1, 1, vec![p(), actual()]);
    let send = |i, to, n| {
        Act::TransferHacFromTo(TransferHacFromTo::new(
            R::from_ptr(i),
            R::Addr(to),
            A::mei(n),
        ))
    };
    let ptr = |i, n| Act::TransferHacTo(TransferHacTo::new(R::from_ptr(i), A::mei(n)));
    let tx = |acts| sig(2, ma, &[m, a], &[], zhu(F), (0, 0), T, acts);
    let acts = match k {
        1 | 2 | 65..=68 => {
            let first = tx(vec![actual()]);
            let next = fee_leg(
                &first,
                2 * F,
                if matches!(k, 2 | 67) { None } else { Some(m) },
            );
            assert_eq!(first.tx().signs()[1], next.tx().signs()[1]);
            return match k {
                65 => vec![first, next],
                68 => vec![first],
                _ => vec![next],
            };
        }
        3 => {
            let run = |action| sig(2, ma, &[m], &[ma, ba], zhu(F), (0, 0), T, vec![action]);
            return vec![run(p()), run(ptr(1, 1))];
        }
        4 => {
            return [99, 100]
                .map(|n| sig(3, ma, &[m], &[], zhu(F), (n, 0), T, vec![p()]))
                .to_vec();
        }
        5 => {
            fee = zhu(2 * F);
            vec![p()]
        }
        6 | 7 => {
            time = V + (k == 7) as u64;
            vec![p()]
        }
        8 | 72 => vec![p()],
        9 => {
            let old = sig(1, ma, &[m], &[], zhu(F), (0, 0), T, vec![p()]);
            return vec![fee_leg(&old, 2 * F, None)];
        }
        10 => {
            ty = 1;
            vec![p()]
        }
        11 => {
            ty = 1;
            vec![interval(1, 0), p()]
        }
        12..=14 => {
            fee = A::unit238((1u64 << 32) - u64::from(k == 14));
            assert_eq!(fee.size(), if k == 14 { 6 } else { 7 });
            vec![p()]
        }
        15 => {
            gas = 1;
            vec![p()]
        }
        16 => {
            mark = 1;
            vec![p()]
        }
        17 | 18 => {
            list = table(b, 235);
            keys.push(a);
            vec![send(if k == 17 { 234 } else { 235 }, ba, 1)]
        }
        19 => vec![p(), ptr(1, 2)],
        20 => {
            list = vec![ma, aa, aa];
            keys.push(a);
            vec![send(1, ba, 1), send(2, ca, 2)]
        }
        21 => {
            main = contract_id(ma, 21).to_addr();
            list = vec![main, ma];
            vec![send(1, ba, 1)]
        }
        22 => {
            main = Address::default();
            keys = vec![a];
            vec![actual()]
        }
        23 => {
            list = vec![ma, ca];
            vec![p()]
        }
        24 | 25 => {
            keys = vec![c, a, m];
            vec![actual()]
        }
        26 => {
            keys.push(c);
            vec![actual()]
        }
        27 => {
            keys.push(a);
            vec![actual()]
        }
        28 | 29 => {
            list = vec![ma, aa];
            keys.push(a);
            vec![e(1), actual()]
        }
        30 => {
            list = vec![ma, ca];
            keys.push(c);
            vec![
                p(),
                Act::RequiredSigners(
                    RequiredSigners::create_by(vec![R::Addr(ca), R::from_ptr(1)]).unwrap(),
                ),
            ]
        }
        31 => {
            let mut s = [9; 21];
            s[0] = 5;
            list = vec![ma, Address::from(s)];
            vec![e(1), p()]
        }
        32 => {
            let mut s = [0; 21];
            s[20] = 1;
            vec![require(&[Address::from(s)]), p()]
        }
        33 => vec![require(&[ca]), p()],
        34 => {
            keys = vec![bb, m, a];
            vec![require(&[ba]), actual(), channel_close(id())]
        }
        35..=37 => {
            keys.push(a);
            if k != 35 {
                keys.push(bb)
            }
            vec![actual(), channel_close(id())]
        }
        38 => {
            keys = vec![a, m];
            vec![sel()]
        }
        39 => vec![sel()],
        40 => {
            keys.push(a);
            vec![require(&[aa]), sel()]
        }
        41..=44 => {
            let n = [137, 138, 199, 200][k - 41];
            if k < 43 {
                keys.extend(extra.iter().take(n))
            }
            vec![
                require(&extra.iter().take(n).map(addr).collect::<Vec<_>>()),
                p(),
            ]
        }
        45 | 46 => vec![blob(if k == 45 { 16221 } else { 16222 }), p()],
        47 => {
            keys.extend([a, c]);
            vec![require(&[aa]), require(&[ca]), p()]
        }
        48 => {
            keys.push(a);
            vec![require(&[aa]), g()]
        }
        49 => {
            keys.push(a);
            vec![sel()]
        }
        50 => {
            keys.push(c);
            vec![select(1, 1, vec![p(), require(&[ca])])]
        }
        51 => vec![p(), Act::EnvHeight(vmwire::envfunc::EnvHeight {})],
        52 => {
            let bytes = include_str!("../../../fullnode-tests/tests/fixtures/diamond_windows.tsv")
                .lines()
                .nth(1)
                .unwrap()
                .split('\t')
                .nth(3)
                .unwrap();
            let proof = protocol::mainnet::hacd::HacdMint::decode(
                &hex::decode(bytes).unwrap(),
                mainnet::params::address_policy().context(),
            )
            .unwrap()
            .0;
            vec![g(), Act::HacdMint(proof)]
        }
        53 => {
            use vmwire::rt::{Bytecode::*, ContractAbstCallList, ContractEdit};
            let edit = ContractEdit {
                new_revision: 1u16.into(),
                abstcalls: ContractAbstCallList::from(vec![hook(
                    65,
                    vec![PFALSE as u8, RET as u8],
                )])
                .unwrap(),
                ..Default::default()
            };
            vec![
                Act::ContractUpdate(vmwire::contract::ContractUpdate {
                    address: contract_id(b.ww, 53).to_addr(),
                    marks: Default::default(),
                    protocol_cost: A::mei(10),
                    edit,
                }),
                s11(g()),
            ]
        }
        54 => vec![cond(a, 1), g(), cond(a, 1)],
        55 | 56 => vec![p(); if k == 55 { 200 } else { 201 }],
        57 | 58 => vec![wrap(p(), k - 51)],
        59 => vec![s11(g())],
        60 => vec![select(0, 0, vec![])],
        61 => vec![allow(&[7, 0]), p(), g()],
        62 => vec![allow(&[0]), p(), allow(&[1])],
        63 => vec![interval(H, 0), select(1, 1, vec![allow(&[1]), p()])],
        64 => vec![select(1, 1, vec![interval(H + 1, H), p()])],
        73 | 74 => {
            keys.push(a);
            vec![from(aa, zhu(F - u64::from(k == 74)))]
        }
        _ => unreachable!(),
    };
    let tx = sig(ty, main, &keys, &list, fee, (gas, mark), time, acts);
    if matches!(k, 41 | 42 | 45 | 46) {
        assert_eq!(
            tx.bytes().len(),
            match k {
                41 => 16329,
                42 => 16447,
                45 => 16384,
                _ => 16385,
            }
        )
    }
    if k == 8 {
        vec![tx, coin(b.mm, A::mei(8))]
    } else {
        vec![tx]
    }
}
fn refusal(k: usize) -> &'static str {
    match k {
        2 | 67 => "signature|verify sign",
        5 => "merkle root",
        7 => "future",
        8 => "prelude|coinbase",
        10 => "deprecated",
        11 | 49 => "requires tx type",
        13 => "fee",
        15 => "gas",
        16 => "ano_mark|mark|reserved",
        18 | 19 => "out of|pointer|index|addr ptr",
        21 => "fee address version must be PRIVAKEY",
        22 => "unknown|system",
        23 => "version|address",
        25 | 36 | 39 | 43 => "sign",
        26 => "undeclared|unexpected|not required|not in",
        27 => "duplicate|repeated",
        29 | 40 => "overlap",
        30 => "duplicate|repeated",
        31 => "private|signer|signable",
        32 => "system|unknown",
        33 => "empty|signer",
        35 => "sign",
        42 | 46 => "exceeds max",
        44 => "limit|max|exceed",
        47 => "unique|once|duplicate",
        48 | 59 => "guard",
        50 => "ast|scope|top",
        51 => "call|top",
        52 => "only|alone",
        53 => "only|guard",
        54 => "segment|contiguous|consecutive",
        56 => "count|200",
        58 => "depth",
        62 => "must belong",
        64 => "cannot exceed right",
        65 | 66 | 72 => "already exists",
        74 => "insufficient",
        _ => unreachable!(),
    }
}
fn observed(b: &Book, k: usize, extra: &[Account], decision: &str) {
    let h = height(k);
    let mut g = Gate::new(b.mm, h, V - 302, V - 2, V);
    if matches!(k, 69..=71) {
        return historical(b, k, &g);
    }
    let mut p = prep(b, k);
    // Keep a real immediately preceding block bound to the old marker.
    if matches!(k, 66 | 67 | 72) {
        let prior = Gate::new(b.mm, h - 1, V - 602, V - 302, V);
        let tx = if k == 72 {
            signed(2, &[&b.a], &[], zhu(F), 0, T, vec![p1(b)])
        } else {
            signed(2, &[&b.a, &b.b], &[], zhu(F), 0, T, vec![q(b)])
        };
        g.parent = prior.build(b.mm, &[tx]);
        assert_eq!(g.parent.hash(), p.bind().block_hash);
    } else {
        p = g.bind(&p);
    }
    let txs = make(b, k, extra);
    if k == 68 {
        let other = b.chain.block(&p, &txs).unwrap();
        assert_eq!(index(&other, &txs[0]), Some(h));
        assert_eq!(index(&p, &txs[0]), None);
    }
    let mut block = g.build(b.mm, &txs);
    if k == 5 {
        let prev = g.build(b.mm, &[fee_leg(&txs[0], F, Some(&b.a))]);
        assert_ne!(
            block.block().header.mrkl_root,
            prev.block().header.mrkl_root
        );
        block = build(
            h,
            g.parent.hash(),
            V - 2,
            &block.block().txs,
            Some(prev.block().header.mrkl_root),
        );
    }
    let mut bytes = block.bytes().to_vec();
    let off = 89 + 42;
    match k {
        23 => {
            assert_eq!(bytes[off + 6], 22);
            bytes[off + 7 + 21] = 2;
        }
        27 => {
            let end = bytes.len() - 2;
            bytes.copy_within(end - 194..end - 97, end - 97);
        }
        33 => {
            let count = off + 27 + 3 + 2 + 2;
            assert_eq!(&bytes[count..count + 2], &[0, 1]);
            bytes[count + 1] = 0;
            bytes.drain(count + 2..count + 23);
        }
        _ => {}
    }
    note(format!(
        "gate h={h}, lengths {:?}, signature counts {:?}",
        txs.iter().map(|t| t.bytes().len()).collect::<Vec<_>>(),
        txs.iter().map(|t| t.tx().signs().len()).collect::<Vec<_>>()
    ));
    let result = g.raw(&b.chain, &p, sys::Bytes::from_vec(bytes));
    focal_block();
    if decision == "REJECT" {
        let msg = failure(result, refusal(k));
        if matches!(k, 23 | 33) {
            assert!(msg.starts_with("decode"));
        }
        if matches!(k, 5 | 7 | 8 | 42 | 46) {
            assert!(msg.starts_with("layout"));
        }
        if matches!(k, 66 | 67 | 72) {
            assert_eq!(index(&p, &txs[0]), Some(h - 1));
        } else {
            assert_eq!(index(&p, &txs[0]), None);
        }
        if matches!(k, 35 | 36) {
            assert_eq!(
                MintStateRead::wrap(&reader(&p))
                    .get_mint_total()
                    .unwrap()
                    .opening_channel
                    .uint(),
                1
            );
        }
        if k == 65 {
            assert_eq!(txs[0].id(), txs[1].id());
        }
        if k == 74 {
            assert_eq!(zbal(&p, b.aa), 0);
            assert_eq!(zbal(&p, b.bb), START);
        }
        return;
    }
    if decision == "OPEN" {
        incomplete("D01 is unresolved. Observe whether the zero-leaf tree reaches fee settlement");
        if result.is_err() {
            failure(result, "guard|empty|leaf");
            return;
        }
    }
    let out = result.unwrap();
    let s = &out.snapshot;
    if k == 3 || k == 4 {
        assert_ne!(txs[0].id(), txs[1].id());
        assert_ne!(txs[0].hash(), txs[1].hash());
    }
    let (dm, da, db, dc): (i64, i64, i64, i64) = match k {
        1 | 17 | 24 | 28 | 68 => (0, -1, 1, 0),
        3 | 4 => (-2, 0, 2, 0),
        20 => (0, -3, 1, 2),
        34 | 37 => (0, 1, 4, 0),
        55 => (-200, 0, 200, 0),
        60 | 73 => (0, 0, 0, 0),
        _ => (-1, 0, 1, 0),
    };
    let usage = match k {
        38 => 40,
        57 => 240,
        63 => 80,
        _ => 0,
    };
    let fee = match k {
        1 | 3 | 4 | 9 => zhu(2 * F),
        12 => A::unit238(1 << 32),
        14 => A::unit238((1 << 32) - 1),
        _ => zhu(F),
    };
    let mut checks = vec![];
    for (who, delta) in [(b.aa, dm), (b.bb, da), (b.cc, db), (b.ww, dc)] {
        let mut v = zhu((zbal(&p, who) as i64 + delta * (ONE as i64)) as u64);
        if who == b.aa && k != 73 {
            v = v
                .sub_exact(&fee)
                .unwrap()
                .sub_exact(&zhu(usage * 500))
                .unwrap()
        }
        if who == b.bb && k == 73 {
            v = v.sub_exact(&fee).unwrap()
        }
        assert_eq!(hac(s, who), v, "{}", who.to_readable());
        if who != b.ww && v.is_exact_zhu().unwrap() {
            checks.push((who, v.to_zhu_u64_exact().unwrap()))
        }
    }
    let entitlement = hac(&p, b.mm)
        .add_exact(&A::mei(reward(h)))
        .unwrap()
        .add_exact(&fee)
        .unwrap();
    assert_eq!(hac(s, b.mm), entitlement);
    assert_eq!(
        out.step
            .receipts()
            .unwrap()
            .transactions
            .iter()
            .map(|r| r.gas_used)
            .sum::<i64>(),
        usage as i64
    );
    assert_eq!(
        recon(s).protocol_burn,
        recon(&p)
            .protocol_burn
            .add_exact(&zhu(usage * 500))
            .unwrap()
    );
    if matches!(k, 34 | 37) {
        let r = reader(s);
        let v = MintStateRead::wrap(&r);
        assert_eq!(v.get_mint_total().unwrap().opening_channel.uint(), 0);
        let d = v.channel(&id()).unwrap().unwrap();
        assert_eq!(d.close_height.uint(), h);
        assert_eq!(d.status, field::CHANNEL_STATUS_AGREEMENT_CLOSED);
    }
    b.exact(s, &checks);
}
#[test]
fn transaction_admission() {
    let b = Book::new();
    let extra: Vec<_> = (0..200)
        .map(|i| account(&format!("TX additional signer {i}")))
        .collect();
    let rows = cases("TX");
    assert_eq!(rows.len(), 77);
    for row in rows.iter().take(74) {
        let k = row[0][3..].parse::<usize>().unwrap();
        verify(row[0], "BLOCK", || observed(&b, k, &extra, row[8]));
    }
    finish()
}

// Enumerate every (n,k). Alternate permutations of the same authorized set
// across the grid. Arbitrary independent public keys are not a finite domain.
fn family75(b: &Book, extra: &[Account], p: &Snap, g: &Gate, n: usize, k: usize) {
    let issue = |overlap: bool| {
        let mut keys = vec![&b.a];
        keys.extend(&extra[..n + k]);
        let mut acts = vec![require(
            &extra[n..n + k].iter().map(addr).collect::<Vec<_>>(),
        )];
        for i in 0..n {
            let target = if overlap && i == 0 { n } else { i };
            acts.push(move_hac(addr(&extra[target]), b.cc, A::mei(1)))
        }
        keys.rotate_left((n * 7 + k) % (n + k + 1));
        if (n + k) % 2 == 0 {
            keys.reverse()
        }
        sig(3, b.aa, &keys, &[], zhu(F), (0, 0), T, acts)
    };
    note(format!("n={n} k={k}"));
    let tx = issue(false);
    assert!(tx.bytes().len() <= 16384);
    assert_eq!(tx.tx().signs().len(), 1 + n + k);
    let out = g
        .admit(&b.chain, p, &g.build(b.mm, &[tx]))
        .unwrap()
        .snapshot;
    focal_block();
    assert_eq!(zbal(&out, b.aa), START - F);
    assert_eq!(zbal(&out, b.cc), START + n as u64 * ONE);
    assert_eq!(zbal(&out, b.mm), 8 * ONE + F);
    for (i, a) in extra.iter().enumerate() {
        assert_eq!(zbal(&out, addr(a)), START - if i < n { ONE } else { 0 });
    }
    b.exact(
        &out,
        &[
            (b.cc, START + n as u64 * ONE),
            (addr(&extra[n - 1]), START - ONE),
            (addr(&extra[n]), START),
        ],
    );
    // All signatures are present. Isolate precheck precedence against the
    // otherwise subsequent exact-signer test.
    failure(
        g.admit(&b.chain, p, &g.build(b.mm, &[issue(true)])),
        "overlap",
    );
}
#[test]
fn tx_signer_grid() {
    let b = Book::new();
    let g = Gate::new(b.mm, H, V - 302, V - 2, V);
    let extra: Vec<_> = (0..100)
        .map(|i| account(&format!("TX family signer {i}")))
        .collect();
    let mut p = fund(&b.parent(H), b.cc, START);
    let mut f = p.fork();
    for a in &extra {
        f.set(
            &base::corestate::balance_key(&addr(a)),
            field::Balance::hac(A::mei(100)).encode(),
        );
    }
    p = g.bind(&f.freeze().unwrap().0);
    std::thread::scope(|scope| {
        let (b, extra, p, g) = (&b, &extra, &p, &g);
        for lane in 0..4 {
            scope.spawn(move || {
                for n in (lane + 1..=50).step_by(4) {
                    for k in 1..=50 {
                        let id = if n == 1 && k == 1 {
                            "TX-075".into()
                        } else {
                            format!("TX-075.{n:02}.{k:02}")
                        };
                        verify(&id, "BLOCK", || family75(b, extra, p, g, n, k))
                    }
                }
                finish();
            });
        }
    });
}
#[test]
fn tx_pairs_and_pointers() {
    let b = Book::new();
    let g = Gate::new(b.mm, H, V - 302, V - 2, V);
    let p = g.bind(&prep(&b, 76));
    for i in 1..20 {
        for j in i + 1..=20 {
            let name = if (i, j) == (1, 2) {
                "TX-076".into()
            } else {
                format!("TX-076.{i:02}.{j:02}")
            };
            verify(&name, "BLOCK", || {
                let x = pay(b.bb, A::mei(i));
                let y = pay(b.cc, A::mei(j));
                let txs = [vec![x.clone(), y.clone()], vec![y, x]]
                    .map(|a| sig(2, b.aa, &[&b.a], &[], zhu(F), (0, 0), T, a));
                assert_ne!(txs[0].id(), txs[1].id());
                assert_ne!(txs[0].hash(), txs[1].hash());
                let s = g
                    .admit(&b.chain, &p, &g.build(b.mm, &txs))
                    .unwrap()
                    .snapshot;
                focal_block();
                let expected = [
                    (b.aa, START - 2 * ((i + j) * ONE + F)),
                    (b.bb, START + 2 * i * ONE),
                    (b.cc, START + 2 * j * ONE),
                ];
                for (a, v) in expected {
                    assert_eq!(zbal(&s, a), v)
                }
                assert_eq!(zbal(&s, b.mm), 8 * ONE + 2 * F);
                b.exact(&s, &expected);
                for t in txs {
                    failure(b.chain.block(&s, &[t]), "already exists");
                }
            });
        }
    }
    for n in 2..=235 {
        let name = if n == 2 {
            "TX-077".into()
        } else {
            format!("TX-077.{n:03}")
        };
        verify(&name, "BLOCK", || {
            let tbl = table(&b, n);
            let make = |i| {
                sig(
                    2,
                    b.aa,
                    &[&b.a, &b.b],
                    &tbl,
                    zhu(F),
                    (0, 0),
                    T,
                    vec![Act::TransferHacFrom(TransferHacFrom::new(
                        R::from_ptr(i),
                        A::mei(1),
                    ))],
                )
            };
            let tx = make(n as u8 - 1);
            assert_eq!(tx.bytes()[6], 20 + n as u8);
            assert_eq!(tx.bytes()[7 + n * 21 + 3 + 2 + 2], 19 + n as u8);
            let s = g
                .admit(&b.chain, &p, &g.build(b.mm, &[tx]))
                .unwrap()
                .snapshot;
            focal_block();
            assert_eq!(zbal(&s, b.aa), START + ONE - F);
            assert_eq!(zbal(&s, b.bb), START - ONE);
            assert_eq!(zbal(&s, b.mm), 8 * ONE + F);
            b.exact(&s, &[(b.aa, START + ONE - F), (b.bb, START - ONE)]);
            failure(
                g.admit(&b.chain, &p, &g.build(b.mm, &[make(n as u8)])),
                "out of|pointer|index",
            );
        });
    }
    finish()
}

#[test]
fn paired_admission_controls() {
    let b = Book::new();
    let g = Gate::new(b.mm, H, V - 302, V - 2, V);
    for k in [23usize, 30, 59] {
        verify(&format!("CONTROL.TX-{k:03}"), "BLOCK", || {
            let p = g.bind(&prep(&b, k));
            let tx = make(&b, k, &[]).remove(0);
            let candidate = g.build(b.mm, std::slice::from_ref(&tx));
            let mut bytes = candidate.bytes().to_vec();
            let fixed = match k {
                23 => {
                    let off = 89 + 42;
                    assert_eq!(bytes[off + 6], 22);
                    bytes[off + 7 + 21] = 2;
                    // Bind the otherwise correct type-2 signature and Merkle
                    // root to these exact bytes, including the unused address.
                    let end = bytes.len() - 4 - 97;
                    let hash = sys::calculate_hash(&bytes[off..end]);
                    let sign = b.a.do_sign(&hash);
                    let key: &[u8; 33] = bytes[end + 2..end + 35].try_into().unwrap();
                    assert!(Account::verify_signature(&hash, key, &sign));
                    bytes[end + 35..end + 99].copy_from_slice(&sign);
                    let cb = candidate.block().txs[0].hash();
                    let root = sys::calculate_hash([cb.as_ref(), &hash].concat());
                    assert_eq!(&bytes[43..75], candidate.block().header.mrkl_root.as_ref());
                    bytes[43..75].copy_from_slice(&root);
                    tx.clone()
                }
                30 => sig(
                    2,
                    b.aa,
                    &[&b.a, &b.witness],
                    &[b.aa, b.ww],
                    zhu(F),
                    (0, 0),
                    T,
                    vec![p1(&b), e(1)],
                ),
                59 => sig(
                    3,
                    b.aa,
                    &[&b.a],
                    &[],
                    zhu(F),
                    (32, 0),
                    T,
                    vec![select(1, 1, vec![interval(H, H), p1(&b)])],
                ),
                _ => unreachable!(),
            };
            let left = g.raw(&b.chain, &p, sys::Bytes::from_vec(bytes));
            let reason = failure(left, refusal(k));
            if k == 23 {
                assert!(reason.starts_with("decode"))
            }
            if k == 59 {
                assert_eq!(
                    crate::meter::trace(&b.chain, &p, &[tx.clone()], 0).cost,
                    [0; 4]
                )
            }
            assert_eq!(index(&p, &tx), None);
            let out = g
                .admit(&b.chain, &p, &g.build(b.mm, std::slice::from_ref(&fixed)))
                .unwrap();
            let gas = i64::from(k == 59) * 40;
            let amount = if k == 59 { 0 } else { ONE };
            let head = &out.snapshot;
            assert_eq!(index(head, &fixed), Some(H));
            assert_eq!(out.step.receipts().unwrap().transactions[1].gas_used, gas);
            assert_eq!(zbal(head, b.mm), 8 * ONE + F);
            assert_eq!(zbal(head, b.cc), START + amount);
            assert_eq!(zbal(head, b.aa), START - amount - F - gas as u64 * 500);
            if k == 59 {
                assert!(events(&out,1).iter().any(|(_,event)|matches!(event,protocol::receipt::EventData::AstSelect{count:2,selected} if selected==&[1])));
            }
            note(format!(
                "left {reason}, right recipient increment {amount}, gas {gas}"
            ));
            b.exact(
                head,
                &[
                    (b.cc, START + amount),
                    (b.aa, START - amount - F - gas as u64 * 500),
                ],
            );
        })
    }
    verify("CONTROL.TX-071", "MODEL", || {
        let raw = hex::decode(include_str!("../fixtures/63448.hex").trim()).unwrap();
        let original = b
            .chain
            .engine
            .decode_block(sys::Bytes::from_vec(raw))
            .unwrap();
        let tx = &original.block().txs[1];
        let sender = tx.tx().main();
        let g = Gate::new(b.mm, 63448, V - 602, V - 302, V);
        let p = g.bind(&tx_mark(
            &fund(&b.parent(63448), sender, 100 * ONE),
            tx,
            63447,
        ));
        let unrelated = g.build(
            b.mm,
            &[signed(2, &[&b.a], &[], zhu(F), 0, V - 603, vec![p1(&b)])],
        );
        let after = g.admit(&b.chain, &p, &unrelated).unwrap().snapshot;
        assert_eq!(index(&after, tx), Some(63447));
        let mut next = Gate::new(b.mm, 63449, V - 302, V - 2, V);
        next.parent = unrelated;
        let one = next.build(b.mm, std::slice::from_ref(tx));
        failure(next.admit(&b.chain, &after, &one), "already exists");
        assert_eq!(index(&after, tx), Some(63447));
        let alt = tx_mark(&after, tx, 63448);
        assert_eq!(index(&alt, tx), Some(63448));
        let kept = next.admit(&b.chain, &alt, &one).unwrap().snapshot;
        assert_eq!(index(&kept, tx), Some(63449));
        assert_eq!(
            zbal(&kept, sender),
            100 * ONE - 221_176_776 - 225_000_000 - 15_000
        );
        let two = next.build(b.mm, &[tx.clone(), tx.clone()]);
        failure(next.admit(&b.chain, &alt, &two), "already exists");
        assert_eq!(index(&alt, tx), Some(63448));
        note(
            "Same J body at 63449 with a synthetic prior marker. 63447 survives the intervening transfer. Only 63448 qualifies, exactly once.",
        );
    });
    finish()
}
