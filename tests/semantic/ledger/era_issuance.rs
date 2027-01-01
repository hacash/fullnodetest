//! ERA-R05. A signs as issuer, final fee payer and miner. The opening
//! transaction is sponsored and actually locks both principals.
use crate::{
    common::*,
    era::{CUT, T, carry},
    s::*,
    validation::*,
};
use base::types::TxProtocol;
use field::{
    Address, Amount as A, AssetSmelt, BytesW1, ChannelId, ChannelSto, ClosedDistributionData,
    ClosedDistributionDataOptional, Encode,
};
use protocol::{
    mainnet::{asset::AssetCreate, state::MintStateRead},
    transfer::{TransferAssetFromTo, TransferAssetTo},
};
use sys::Account;
const LO: u64 = 1101;
const HI: u64 = 835593;
const UNIT: u128 = 10000000000;
fn key() -> ChannelId {
    [1u8; 16].into()
}
fn channel(p: &Snap) -> ChannelSto {
    MintStateRead::wrap(&reader(p))
        .channel(&key())
        .unwrap()
        .unwrap()
}
pub(super) fn metadata(i: u64, issuer: Address) -> AssetSmelt {
    AssetSmelt {
        issuer,
        serial: fold(i),
        supply: fold(100),
        decimal: 2u8.into(),
        ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
        name: BytesW1::from(b"Token".to_vec()).unwrap(),
    }
}
fn create(b: &Book, i: u64, price: u64) -> Act {
    Act::AssetCreate(AssetCreate {
        metadata: metadata(i, b.aa),
        protocol_cost: A::small(price as u8, 248),
    })
}
fn open(b: &Book) -> Snap {
    let h = CUT - 10000;
    let g = Gate::new(b.mm, h, V - 302, V - 2, V);
    let p = g.bind(&fund(&fund(&b.parent(h), b.aa, ONE), b.bb, ONE));
    let begin = signed(
        2,
        &[&b.witness, &b.a, &b.b],
        &[],
        zhu(10000),
        0,
        T - 1,
        vec![channel_open(key(), b.aa, 1, b.bb, 1)],
    );
    let s = g
        .admit(&b.chain, &p, &g.build(b.mm, &[begin]))
        .unwrap()
        .snapshot;
    let k = channel(&s);
    assert_eq!(k.open_height.uint(), h);
    assert_eq!(k.status.uint(), 0);
    assert_eq!(k.reuse_version.uint(), 1);
    assert_eq!(k.arbitration_lock_block.uint(), 5000);
    for (party, side) in [(b.aa, k.left_bill), (b.bb, k.right_bill)] {
        assert_eq!(side.address, party);
        assert_eq!(zbal(&s, party), 0);
        assert_eq!(side.balance, field::Balance::hac(A::mei(1)))
    }
    let t = MintStateRead::wrap(&reader(&s)).get_mint_total().unwrap();
    assert_eq!(
        (
            t.opening_channel.uint(),
            t.channel_deposit_238.uint(),
            t.channel_open_total.uint()
        ),
        (1, 2 * UNIT, 1)
    );
    s
}
fn signed_issue(b: &Book, d: Address, k: usize) -> Vec<Tx> {
    let i = if k < 40 { LO } else { HI };
    let p = if k < 38 { 8 } else { 5 };
    let fee = if matches!(k, 36..=38) {
        ONE
    } else {
        ONE + 100000
    };
    let body = |price, split: bool| {
        let mut v = vec![
            create(b, i, price),
            Act::TransferAssetTo(TransferAssetTo::new(d.into(), asset(i, 40))),
        ];
        if !split {
            v.push(channel_close(key()))
        }
        v
    };
    let two = [&b.a, &b.b];
    let tx = signed(
        2,
        if k == 42 || k == 38 {
            &two[..1]
        } else {
            &two[..]
        },
        &[],
        zhu(fee),
        0,
        T,
        body(p, k == 42),
    );
    match k {
        36 => {
            let old = signed_issue(b, d, 35).remove(0);
            assert_eq!(old.id(), tx.id());
            assert_eq!(old.tx().signs()[1], tx.tx().signs()[1]);
            vec![tx]
        }
        38 => {
            let old = signed_issue(b, d, 36).remove(0);
            assert_ne!(old.id(), tx.id());
            vec![carry(tx, &old)]
        }
        42 => vec![
            tx,
            signed(
                2,
                &[&b.c, &b.a, &b.b],
                &[],
                zhu(1000000),
                0,
                T,
                vec![channel_close(key())],
            ),
        ],
        _ => vec![tx],
    }
}
fn run(b: &Book, d: &Account, k: usize) {
    let h = if matches!(k, 35 | 36 | 40) {
        CUT - 1
    } else {
        CUT
    };
    let mut p = open(b);
    if k == 42 {
        p = fund(&p, b.cc, ONE)
    }
    let mut gate = Gate::new(b.aa, h, V - 302, V - 2, V);
    let dd = addr(d);
    if k == 43 {
        let old = Gate::new(b.aa, CUT - 1, V - 602, V - 302, V);
        p = old.bind(&advance(&p, CUT - 1));
        let success = old.build(b.aa, &signed_issue(b, dd, 36));
        p = old.admit(&b.chain, &p, &success).unwrap().snapshot;
        gate.parent = success;
        assert_eq!(index(&p, &signed_issue(b, dd, 36)[0]), Some(CUT - 1));
        assert_eq!(recon(&p).protocol_burn, zhu(890_000_000));
        assert_eq!([b.aa, dd].map(|a| holding(&p, a, LO)), [60, 40]);
    }
    p = gate.bind(&advance(&p, h));
    let old = channel(&p);
    let txs = signed_issue(b, dd, k);
    let result = gate.admit(&b.chain, &p, &gate.build(b.aa, &txs));
    focal_block();
    let i = if k < 40 { LO } else { HI };
    let reason = match k {
        35 | 42 => "insufficient",
        37 => "protocol fee must be 5",
        38 => "sign",
        40 => "serial overflow",
        43 => "channel is not open",
        _ => "",
    };
    if !reason.is_empty() {
        let error = failure(result, reason);
        note(format!("Focal h={h} serial={i} first refusal {error}"));
        assert_eq!(channel(&p), old);
        assert_eq!(
            MintStateRead::wrap(&reader(&p)).asset(&fold(i)).unwrap(),
            None
        );
        for t in &txs {
            assert!(index(&p, t).is_none())
        }
        match k {
            43 => {
                let close = signed(
                    2,
                    &[&b.witness, &b.a, &b.b],
                    &[],
                    zhu(10000),
                    0,
                    T + 3,
                    vec![channel_close(key())],
                );
                failure(b.chain.block(&p, &[close]), reason);
            }
            40 => {
                let next = Gate::new(b.aa, CUT, V - 302, V - 2, V);
                let parent = next.bind(&advance(&p, CUT));
                next.admit(&b.chain, &parent, &next.build(b.aa, &txs))
                    .unwrap();
            }
            _ => {
                let alt = signed_issue(
                    b,
                    dd,
                    match k {
                        35 => 36,
                        42 => 41,
                        _ => 39,
                    },
                );
                let good = gate
                    .admit(&b.chain, &p, &gate.build(b.aa, &alt))
                    .unwrap()
                    .snapshot;
                assert_eq!(holding(&good, dd, i), 40)
            }
        }
        return;
    }
    let out = result.unwrap();
    let s = &out.snapshot;
    let mut end = old;
    end.status = 2u8.into();
    end.close_height = h.into();
    end.if_distribution = ClosedDistributionDataOptional::must(ClosedDistributionData {
        left_bill: end.left_bill.balance.clone(),
        right_bill: end.right_bill.balance.clone(),
    });
    assert_eq!(channel(s).encode(), end.encode());
    let r = reader(s);
    let view = MintStateRead::wrap(&r);
    assert_eq!(view.asset(&fold(i)).unwrap(), Some(metadata(i, b.aa)));
    assert_eq!([b.aa, dd].map(|who| holding(s, who, i)), [60, 40]);
    let interest = u64::from(h == CUT) * 100000;
    let w = ONE + interest;
    assert_eq!([b.aa, b.bb].map(|who| zbal(s, who)), [w / 10, w]);
    let cost = reward(h) * ONE;
    assert_eq!(recon(s).channel_interest, zhu(2 * interest));
    assert_eq!(recon(s).protocol_burn, zhu(cost + 9 * w / 10));
    let t = view.get_mint_total().unwrap();
    assert_eq!(
        [
            t.opening_channel.uint(),
            t.channel_open_total.uint(),
            t.channel_close_total.uint(),
            t.created_asset.uint(),
            t.channel_interest_238.uint()
        ],
        [0, 1, 1, 1, 200 * interest]
    );
    assert_eq!(
        [
            t.channel_deposit_238.uint(),
            t.channel_closed_hac_volume_238.uint(),
            t.asset_issue_burn_238.uint()
        ],
        [0, 2 * UNIT, cost as u128 * 100]
    );
    let old = totals(&p);
    let total = totals(s);
    assert_eq!(
        [
            total.tx_fee_pay_total_238.uint() - old.tx_fee_pay_total_238.uint(),
            total.tx_fee_got_total_238.uint() - old.tx_fee_got_total_238.uint(),
            total.tx_fee_burn90_238.uint() - old.tx_fee_burn90_238.uint()
        ],
        [100, 10, 90].map(|j| j * w as u128)
    );
    b.exact(s, &[(b.aa, w / 10), (b.bb, w)]);
    let sweep = |amount| {
        signed(
            2,
            &[&b.witness, &b.b],
            &[],
            zhu(100),
            0,
            T + 9,
            vec![from(b.bb, zhu(amount))],
        )
    };
    assert_eq!(zbal(&b.chain.block(s, &[sweep(w)]).unwrap(), b.bb), 0);
    failure(b.chain.block(s, &[sweep(w + 1)]), "insufficient");
    let give = Act::TransferAssetFromTo(TransferAssetFromTo::new(
        dd.into(),
        b.bb.into(),
        asset(i, 40),
    ));
    let transfer = signed(2, &[&b.witness, d], &[], zhu(100), 0, T + 10, vec![give]);
    let after = b.chain.block(s, &[transfer]).unwrap();
    assert_eq!(holding(&after, dd, i), 0);
    assert_eq!(holding(&after, b.bb, i), 40);
    let duplicate = signed(
        2,
        &[&b.witness],
        &[],
        zhu(100),
        0,
        T + 11,
        vec![create(b, i, 5)],
    );
    failure(b.chain.block(s, &[duplicate]), "already exists");
}
#[test]
fn same_reward_issue_and_close() {
    let b = Book::new();
    let d = account("era-party-D");
    for family in [&[36, 37][..], &[40, 41, 43]] {
        for &i in &family[1..] {
            assert_eq!(
                signed_issue(&b, addr(&d), i)[0].bytes(),
                signed_issue(&b, addr(&d), family[0])[0].bytes()
            );
        }
    }
    for k in 35..=43 {
        verify(&format!("ERA-{k:03}"), "BLOCK", || run(&b, &d, k))
    }
    finish()
}

#[test]
fn paired_issuance_control() {
    let b = Book::new();
    let d = addr(&account("ERA-R05 recipient"));
    verify("CONTROL.ERA-040", "BLOCK", || {
        let h = CUT - 1;
        let g = Gate::new(b.aa, h, V - 302, V - 2, V);
        let p = g.bind(&advance(&open(&b), h));
        assert_eq!(h - channel(&p).open_height.uint(), 9999);
        for (i, price, why) in [
            (HI, 8, "serial overflow"),
            (LO, 5, "protocol fee must be 8"),
            (LO, 8, ""),
        ] {
            let tx = signed(
                2,
                &[&b.a, &b.b],
                &[],
                A::mei(1),
                0,
                T,
                vec![
                    create(&b, i, price),
                    Act::TransferAssetTo(TransferAssetTo::new(d.into(), asset(i, 40))),
                    channel_close(key()),
                ],
            );
            let out = g.admit(&b.chain, &p, &g.build(b.aa, std::slice::from_ref(&tx)));
            if !why.is_empty() {
                let e = failure(out, why);
                note(format!("serial={i} price={price} {e}"));
                assert_eq!(channel(&p).status.uint(), 0);
                assert!(
                    MintStateRead::wrap(&reader(&p))
                        .asset(&fold(i))
                        .unwrap()
                        .is_none()
                );
                assert_eq!(index(&p, &tx), None);
            } else {
                let s = out.unwrap().snapshot;
                assert_eq!(index(&s, &tx), Some(h));
                assert_eq!([b.aa, d].map(|a| holding(&s, a, i)), [60, 40]);
                assert_eq!(recon(&s).protocol_burn, zhu(890_000_000));
                assert_eq!([b.aa, b.bb].map(|a| zbal(&s, a)), [10_000_000, ONE]);
                assert_ne!(channel(&s).status.uint(), 0);
                assert_eq!(
                    MintStateRead::wrap(&reader(&s))
                        .asset(&fold(i))
                        .unwrap()
                        .unwrap(),
                    metadata(i, b.aa)
                );
            }
        }
    });
    finish()
}
