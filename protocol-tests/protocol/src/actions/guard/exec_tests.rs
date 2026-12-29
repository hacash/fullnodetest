use base::ActionExec;

use super::*;
use base::context::TestContext;
use base::corestate::{asset_add, hac_add, hacd_add, sat_add};
use field::{Amount, DiamondNumber, Fold64};

fn privkey(n: u8) -> Address {
    let mut b = [0u8; 21];
    b[0] = 0u8;
    b[1] = n;
    Address::from(b)
}

fn ctx() -> TestContext {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut table = base::params::ParamTable::new();
    table.put(crate::params::ProtocolParams::default()).unwrap();
    ctx.params = table;
    ctx
}

/// The hac leg reverts under the floor; sat/dia/assets pass when
/// unchecked (zero floors impose no check).
#[test]
fn hac_floor_and_zero_floors() {
    let a = privkey(1);
    let mut ctx = ctx();
    hac_add(ctx.layer(), &a, &field::Amount::zhu(5)).unwrap();

    let floor = BalanceFloor::new(
        AddrOrPtr::Addr(a),
        Amount::zhu(6),
        field::Satoshi::from(0),
        DiamondNumber::from(0),
    );
    let e = floor.execute(&mut ctx).unwrap_err();
    assert!(e.is_revert(), "floor miss is a revert: {:?}", e);
    assert!(
        e.msg.contains("hacash 5:240 is lower than floor 6:240"),
        "{}",
        e.msg
    );

    // Zero sat/dia floors never check.
    let floor = BalanceFloor::new(
        AddrOrPtr::Addr(a),
        Amount::zhu(5),
        field::Satoshi::from(0),
        DiamondNumber::from(0),
    );
    floor.execute(&mut ctx).unwrap();
}

/// The satoshi and diamond segments compare against the composite
/// record; misses revert with the old texts.
#[test]
fn sat_and_dia_floors() {
    let a = privkey(2);
    let mut ctx = ctx();
    hac_add(ctx.layer(), &a, &field::Amount::zhu(1)).unwrap();
    sat_add(ctx.layer(), &a, &field::Satoshi::from(50)).unwrap();
    hacd_add(ctx.layer(), &a, &DiamondNumber::from(3)).unwrap();

    let floor = BalanceFloor::new(
        AddrOrPtr::Addr(a),
        Amount::zero(),
        field::Satoshi::from(51),
        DiamondNumber::from(0),
    );
    let e = floor.execute(&mut ctx).unwrap_err();
    assert!(
        e.msg.contains("satoshi 50 is lower than floor 51"),
        "{}",
        e.msg
    );

    let floor = BalanceFloor::new(
        AddrOrPtr::Addr(a),
        Amount::zero(),
        field::Satoshi::from(50),
        DiamondNumber::from(4),
    );
    let e = floor.execute(&mut ctx).unwrap_err();
    assert!(
        e.msg.contains("diamond 3 is lower than floor 4"),
        "{}",
        e.msg
    );

    let floor = BalanceFloor::new(
        AddrOrPtr::Addr(a),
        Amount::zero(),
        field::Satoshi::from(50),
        DiamondNumber::from(3),
    );
    floor.execute(&mut ctx).unwrap();
}

/// Asset floors: an absent serial reads a zero-amount bucket (fails any
/// positive floor); present atoms compare bucket by bucket.
#[test]
fn asset_floors() {
    let a = privkey(3);
    let mut ctx = ctx();
    hac_add(ctx.layer(), &a, &field::Amount::zhu(1)).unwrap();
    asset_add(
        ctx.layer(),
        &a,
        &field::AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(4).unwrap(),
        },
    )
    .unwrap();

    let pass = BalanceFloor {
        addr: AddrOrPtr::Addr(a),
        hacash: Amount::zero(),
        satoshi: field::Satoshi::from(0),
        diamond: DiamondNumber::from(0),
        assets: field::AssetAmtW1::from(vec![field::AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(4).unwrap(),
        }])
        .unwrap(),
    };
    pass.execute(&mut ctx).unwrap();

    let miss = BalanceFloor {
        addr: AddrOrPtr::Addr(a),
        hacash: Amount::zero(),
        satoshi: field::Satoshi::from(0),
        diamond: DiamondNumber::from(0),
        assets: field::AssetAmtW1::from(vec![field::AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(5).unwrap(),
        }])
        .unwrap(),
    };
    let e = miss.execute(&mut ctx).unwrap_err();
    assert!(
        e.msg.contains("asset 11:4 is lower than floor 11:5"),
        "{}",
        e.msg
    );

    // An absent serial reads zero: any positive floor misses.
    let absent = BalanceFloor {
        addr: AddrOrPtr::Addr(a),
        hacash: Amount::zero(),
        satoshi: field::Satoshi::from(0),
        diamond: DiamondNumber::from(0),
        assets: field::AssetAmtW1::from(vec![field::AssetAmt {
            serial: Fold64::from(12).unwrap(),
            amount: Fold64::from(1).unwrap(),
        }])
        .unwrap(),
    };
    let e = absent.execute(&mut ctx).unwrap_err();
    assert!(
        e.msg.contains("asset 12:0 is lower than floor 12:1"),
        "{}",
        e.msg
    );
}
