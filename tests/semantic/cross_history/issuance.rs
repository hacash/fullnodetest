use super::*;
use field::{
    AddrBalance, AddrHac, AssetAmt, AssetSmelt, BlockHeight, ChannelId, ChannelSto,
    ClosedDistributionData, ClosedDistributionDataOptional, Fold64, Uint2, Uint4,
};
use protocol::{
    guard::BalanceFloor,
    mainnet::{
        asset::AssetCreate,
        channel::{ChannelClose, ChannelOpen},
    },
    transfer::{TransferAssetFrom, TransferAssetTo},
};

fn folded(n: u64) -> Fold64 {
    Fold64::from(n).unwrap()
}
fn atom(n: u64) -> AssetAmt {
    AssetAmt {
        serial: folded(1101),
        amount: folded(n),
    }
}
fn meta(b: Address) -> AssetSmelt {
    AssetSmelt {
        serial: folded(1101),
        supply: folded(100),
        issuer: b,
        decimal: Uint1::from(2),
        ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
        name: BytesW1::from(b"Token".to_vec()).unwrap(),
    }
}
fn issue(b: Address, q: u64) -> Act {
    Act::AssetCreate(AssetCreate {
        metadata: meta(b),
        protocol_cost: Amount::mei(q),
    })
}
fn key() -> ChannelId {
    ChannelId::from([0x51; 16])
}
fn open(a: Address, b: Address) -> Act {
    Act::ChannelOpen(ChannelOpen {
        channel_id: key(),
        left_bill: AddrHac {
            address: a,
            amount: Amount::mei(3),
        },
        right_bill: AddrHac {
            address: b,
            amount: Amount::mei(1),
        },
    })
}
fn close() -> Act {
    Act::ChannelClose(ChannelClose { channel_id: key() })
}
fn floor(c: Address, n: u64) -> Act {
    let mut f = BalanceFloor::new(
        c.into(),
        Amount::zero(),
        Default::default(),
        Default::default(),
    );
    f.assets.push(atom(n)).unwrap();
    Act::BalanceFloor(f)
}
fn holdings(p: &Snap, a: Address, n: u64) {
    let expect = if n == 0 { vec![] } else { vec![atom(n)] };
    assert_eq!(balance(p, a).assets.as_list(), &expect);
}
fn positions(f: &Fixture, p: &Snap, h: u64, registered: bool, closed: bool, b_qty: u64) {
    let [a, b, c, m] = f.roles();
    let r = reader(p);
    let v = MintStateRead::wrap(&r);
    assert_eq!(v.asset(&folded(1101)).unwrap(), registered.then(|| meta(b)));
    let mut sums = MintTotal::default();
    let mut k = ChannelSto {
        reuse_version: Uint4::from(1),
        open_height: BlockHeight::from(h),
        arbitration_lock_block: Uint2::from(5000),
        left_bill: AddrBalance {
            address: a,
            balance: Balance::hac(Amount::mei(3)),
        },
        right_bill: AddrBalance {
            address: b,
            balance: Balance::hac(Amount::mei(1)),
        },
        ..Default::default()
    };
    if registered {
        sums.created_asset = Uint8::from(1);
        sums.asset_issue_burn_238 = Uint12::from(reward(h) as u128 * UNIT);
        sums.channel_open_total = Uint8::from(1);
        if closed {
            k.status = Uint1::from(2);
            k.close_height = BlockHeight::from(p.bind().height);
            k.if_distribution = ClosedDistributionDataOptional::must(ClosedDistributionData {
                left_bill: k.left_bill.balance.clone(),
                right_bill: k.right_bill.balance.clone(),
            });
            sums.channel_close_total = Uint8::from(1);
            sums.channel_closed_hac_volume_238 = Uint12::from(4 * UNIT);
        } else {
            sums.opening_channel = Uint8::from(1);
            sums.channel_deposit_238 = Uint12::from(4 * UNIT);
        }
    }
    assert_eq!(v.channel(&key()).unwrap(), registered.then_some(k));
    assert_eq!(sums, totals(p));
    assert!(
        HacReconciliation::read(&r)
            .unwrap()
            .channel_interest
            .is_zero()
    );
    holdings(p, b, b_qty);
    holdings(p, c, if registered { 100 - b_qty } else { 0 });
    holdings(p, a, 0);
    holdings(p, m, 0);
}
fn one(f: &Fixture, i: usize) {
    let [a, b, c, _] = f.roles();
    let h = if i == 1 { 1_599_999 } else { 1_600_000 };
    let start = match i {
        1 | 3 => 12 * HAC,
        4 => 9 * HAC - 1,
        _ => 9 * HAC,
    };
    let quote = if matches!(i, 1 | 3) { 8 } else { 5 };
    let p = f.opening(h, start, 4 * HAC);
    let initial = [start, 4 * HAC, 0, 10 * HAC];
    f.cash(&p, initial);
    positions(f, &p, h, false, false, 0);
    let mut plan = vec![issue(b, quote), open(a, b)];
    if i == 8 {
        plan.push(close());
    }
    let first = tx(&[&f.a, &f.b], 1, plan);
    let deliver = |minimum| {
        tx(
            &[&f.b, &f.a],
            2,
            vec![
                Act::TransferAssetTo(TransferAssetTo::new(c.into(), atom(40))),
                floor(c, minimum),
                close(),
            ],
        )
    };
    let j = deliver(if matches!(i, 5 | 7) { 41 } else { 40 });
    let out = if i == 7 {
        let out = f.accept(&p, &[first], &[HAC], 5 * HAC);
        f.reject(&out, &[j], "lower than floor");
        f.cash(&out, [0, 3 * HAC, 0, 16 * HAC]);
        positions(f, &out, h, true, false, 100);
        let recovered = f.accept(&out, &[deliver(40)], &[HAC / 10], 0);
        f.cash(&recovered, [3 * HAC, 3 * HAC, 0, 21 * HAC + HAC / 10]);
        positions(f, &recovered, h, true, true, 60);
        out
    } else if i <= 2 {
        let out = f.accept(&p, &[first, j], &[HAC, HAC / 10], quote * HAC);
        f.cash(&out, [3 * HAC, 3 * HAC, 0, (11 + quote) * HAC + HAC / 10]);
        positions(f, &out, h, true, true, 60);
        if i == 1 {
            // A has only three HAC. M can pay the new price and the fee.
            f.reject(&out, &[tx(&[&f.m], 3, vec![issue(b, 5)])], "already exists");
        } else {
            // C has no HAC. B sponsors, C signs and pays the atoms to B.
            let send = |n| {
                tx(
                    &[&f.b, &f.c],
                    4,
                    vec![Act::TransferAssetFrom(TransferAssetFrom::new(
                        c.into(),
                        atom(n),
                    ))],
                )
            };
            f.reject(&out, &[send(41)], "insufficient");
            let spent = f.accept(&out, &[send(40)], &[HAC / 10], 0);
            f.cash(&spent, [3 * HAC, 2 * HAC, 0, 21 * HAC + HAC / 5]);
            holdings(&spent, b, 100);
            holdings(&spent, c, 0);
        }
        out
    } else {
        let reason = match i {
            3 => "protocol fee",
            4 => "insufficient",
            5 => "lower than floor",
            6 => "asset <1101> does not exist",
            8 => "not open",
            _ => unreachable!(),
        };
        let txs = if i == 6 {
            vec![j, first]
        } else {
            vec![first, j]
        };
        f.reject(&p, &txs, reason);
        f.cash(&p, initial);
        positions(f, &p, h, false, false, 0);
        if i == 8 {
            let just_i = f.accept(&p, &txs[..1], &[HAC], 5 * HAC);
            f.cash(&just_i, [3 * HAC, 4 * HAC, 0, 16 * HAC]);
            positions(f, &just_i, h, true, true, 100);
        }
        p
    };
    let n = if i <= 2 {
        60
    } else if i == 7 {
        100
    } else {
        0
    };
    let other = if i <= 2 { 40 } else { 0 };
    let mut check = format!(
        "assert balance_fungible({},u64_to_fold64(1101)) == ({n} as u64)\nassert balance_fungible({},u64_to_fold64(1101)) == ({other} as u64)\n",
        b.to_readable(),
        c.to_readable()
    );
    if n != 0 {
        check += &format!(
            "assert asset_meta_require(asset_meta(u64_to_fold64(1101)),2 as u64,100 as u64,{})\n",
            b.to_readable()
        );
    }
    f.read(&out, &check)
}

#[test]
fn signed_cross_x() {
    let f = Fixture::new();
    for i in 1..=8 {
        s::verify(&format!("CONTROL.CROSS.X{i}"), "BLOCK", || one(&f, i));
    }
    finish()
}
