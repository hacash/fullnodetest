use crate::params::ProtocolParams;
use base::ActionExec;

use super::*;
use base::context::TestContext;
use base::corestate::{asset_add, hac_add, hacd_add, sat_add, CoreState, DIAMOND_STATUS_NORMAL};
use base::upgrade::UpgradeFlags;
use field::{Address, BlockHeight, DiamondName, DiamondSto, Fold64, Inscripts};

fn privkey(n: u8) -> Address {
    let mut b = [0u8; 21];
    b[0] = 0u8;
    b[1] = n;
    Address::from(b)
}

fn hacd_name(i: usize) -> DiamondName {
    const ALPHA: &[u8; 16] = b"WTYUIAHXVMEKBSZN";
    let mut raw = [b'W'; 6];
    let mut n = i;
    for slot in (0..6).rev() {
        raw[slot] = ALPHA[n % 16];
        n /= 16;
    }
    DiamondName::from(raw)
}

fn seed_asset(ctx: &mut TestContext, owner: &Address, asset: &AssetAmt) {
    let record = field::AssetSmelt {
        serial: asset.serial,
        supply: asset.amount,
        decimal: Default::default(),
        issuer: *owner,
        ticket: Default::default(),
        name: Default::default(),
    };
    CoreState::wrap(ctx.layer()).asset_set(&asset.serial, &record);
    asset_add(ctx.layer(), owner, asset).unwrap();
}

fn seed_diamond(ctx: &mut TestContext, owner: &Address, name: &DiamondName) {
    let mut state = CoreState::wrap(ctx.layer());
    state.diamond_set(
        name,
        &DiamondSto {
            status: DIAMOND_STATUS_NORMAL,
            address: *owner,
            prev_engraved_height: BlockHeight::from(0),
            inscripts: Inscripts::default(),
        },
    );
}

fn ctx_with_params(flags: u64) -> TestContext {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut table = base::params::ParamTable::new();
    table.put(ProtocolParams::default()).unwrap();
    ctx.params = table;
    ctx.env.flags = UpgradeFlags(flags);
    ctx.env.tx.main = privkey(1);
    ctx
}

#[test]
fn hac_self_transfer_uses_chain_rules_at_any_height() {
    let main = privkey(1);
    let mut ctx = ctx_with_params(0);
    let action = TransferHacTo::new(AddrOrPtr::Addr(main), Amount::zhu(10));
    hac_add(ctx.layer(), &main, &Amount::zhu(1)).unwrap();
    for height in [1, 199_999, 200_000] {
        ctx.env.height = height;
        assert!(action.execute(&mut ctx).unwrap_err().is_revert());
    }
    ctx.env.protocol_rules.skip_hac_self_transfer_balance_check = true;
    action.execute(&mut ctx).unwrap();
    let balance = CoreState::wrap(ctx.layer())
        .balance(&main)
        .unwrap()
        .unwrap();
    assert_eq!(balance.hacash, Amount::zhu(1));
}

/// SAT leg: the satoshi segment of the composite record moves, the hac
/// segment stays put; insufficiency reverts.
#[test]
fn sat_transfer_leg_moves_the_satoshi_segment() {
    let main = privkey(1);
    let to = privkey(3);
    let mut ctx = ctx_with_params(0);
    hac_add(ctx.layer(), &main, &Amount::zhu(100)).unwrap();
    sat_add(ctx.layer(), &main, &Satoshi::from(50)).unwrap();

    TransferSatTo::new(AddrOrPtr::Addr(to), Satoshi::from(20))
        .execute(&mut ctx)
        .unwrap();
    let (b_from, b_to) = {
        let read = CoreState::wrap(ctx.layer());
        (
            read.balance(&main).unwrap().unwrap(),
            read.balance(&to).unwrap().unwrap(),
        )
    };
    assert_eq!(b_from.satoshi.uint(), 30);
    assert_eq!(b_to.satoshi.uint(), 20);
    assert_eq!(b_from.hacash, Amount::zhu(100), "hac segment untouched");
    assert_eq!(b_to.hacash, Amount::zero());

    let e = TransferSatTo::new(AddrOrPtr::Addr(to), Satoshi::from(31))
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.is_revert(), "insufficient sat leg reverts: {:?}", e);
}

/// Asset leg: atoms move between the composite records; zero amounts
/// are refused by the shared nonzero check.
#[test]
fn asset_transfer_leg_moves_atoms() {
    let main = privkey(1);
    let to = privkey(3);
    let mut ctx = ctx_with_params(0);
    let asset = AssetAmt {
        serial: Fold64::from(11).unwrap(),
        amount: Fold64::from(9).unwrap(),
    };
    let e = TransferAssetTo::new(AddrOrPtr::Addr(to), asset.clone())
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.is_fault() && e.msg.contains("does not exist"), "{e:?}");
    seed_asset(&mut ctx, &main, &asset);

    TransferAssetTo::new(AddrOrPtr::Addr(to), asset.clone())
        .execute(&mut ctx)
        .unwrap();
    let read = CoreState::wrap(ctx.layer());
    let from_amt = read
        .balance(&main)
        .unwrap()
        .unwrap()
        .asset(Fold64::from(11).unwrap())
        .map(|a| a.amount.uint())
        .unwrap_or(0);
    let to_amt = read
        .balance(&to)
        .unwrap()
        .unwrap()
        .asset(Fold64::from(11).unwrap())
        .map(|a| a.amount.uint())
        .unwrap_or(0);
    drop(read);
    assert_eq!(from_amt, 0, "zeroing a bucket removes it from the record");
    assert_eq!(to_amt, 9);

    let e = TransferAssetTo::new(AddrOrPtr::Addr(to), asset)
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.is_revert() && e.msg.contains("insufficient"), "{e:?}");
}

/// Diamond leg: records + owned list + count move together under the
/// diamond-form flag; the recipient guard rejects system addresses.
#[test]
fn diamond_transfer_leg_moves_records_counts_and_owned_list() {
    let from = privkey(2);
    let to = privkey(3);
    let names = vec![hacd_name(1), hacd_name(2)];
    let list = DiamondNameListMax200::from(names.clone()).unwrap();
    let mut ctx = ctx_with_params(1); // diamond-form flag ON (mainnet mask 1)
    for name in &names {
        seed_diamond(&mut ctx, &from, name);
    }
    hacd_add(ctx.layer(), &from, &field::DiamondNumber::from(2)).unwrap();
    // Owned record for `from` (old diamond_owned_move needs it).
    let mut owned = field::DiamondOwnedForm::default();
    for name in &names {
        owned.push_one(name).unwrap();
    }
    CoreState::wrap(ctx.layer()).diamond_owned_set(&from, &owned);

    TransferHacdFromTo::new(AddrOrPtr::Addr(from), AddrOrPtr::Addr(to), list.clone())
        .execute(&mut ctx)
        .unwrap();

    let read = CoreState::wrap(ctx.layer());
    for name in &names {
        assert_eq!(read.diamond(name).unwrap().unwrap().address, to);
    }
    assert_eq!(
        read.balance(&from).unwrap().unwrap().diamond.uint(),
        0,
        "count debited"
    );
    assert_eq!(read.balance(&to).unwrap().unwrap().diamond.uint(), 2);
    assert!(
        read.diamond_owned(&from).unwrap().is_none(),
        "emptied owned record is deleted"
    );
    assert_eq!(
        read.diamond_owned(&to)
            .unwrap()
            .unwrap()
            .names
            .as_ref()
            .len(),
        2 * DiamondName::SIZE,
        "two names (6 bytes each) joined the owned record"
    );
    drop(read);

    let e = TransferHacdFromTo::new(AddrOrPtr::Addr(from), AddrOrPtr::Addr(to), list.clone())
        .execute(&mut ctx)
        .unwrap_err();
    assert!(e.is_revert() && e.msg.contains("does not belong"), "{e:?}");

    // System-address recipients (settlement addr, blackhole) are refused.
    for system in [crate::params::SETTLEMENT_ADDR, Address::from([0u8; 21])] {
        let e = TransferHacdTo::new(AddrOrPtr::Addr(system), list.clone())
            .execute(&mut ctx)
            .unwrap_err();
        assert!(
            e.msg.contains("cannot transfer diamond to system address"),
            "{}",
            e.msg
        );
    }
}

/// With the diamond-form flag OFF the owned lists stay untouched (the
/// flag mask comes from the params, the flag set from the env).
#[test]
fn diamond_form_off_skips_the_owned_list() {
    let from = privkey(2);
    let to = privkey(3);
    let names = vec![hacd_name(4)];
    let list = DiamondNameListMax200::from(names.clone()).unwrap();
    let mut ctx = ctx_with_params(0); // flag OFF
    for name in &names {
        seed_diamond(&mut ctx, &from, name);
    }
    hacd_add(ctx.layer(), &from, &field::DiamondNumber::from(1)).unwrap();
    let mut owned = field::DiamondOwnedForm::default();
    owned.push_one(&names[0]).unwrap();
    CoreState::wrap(ctx.layer()).diamond_owned_set(&from, &owned);

    TransferHacdFromTo::new(AddrOrPtr::Addr(from), AddrOrPtr::Addr(to), list)
        .execute(&mut ctx)
        .unwrap();
    let read = CoreState::wrap(ctx.layer());
    // The named record still moves; the owned lists stay as they were.
    assert_eq!(read.diamond(&names[0]).unwrap().unwrap().address, to);
    assert_eq!(
        read.diamond_owned(&from)
            .unwrap()
            .unwrap()
            .names
            .as_ref()
            .len(),
        DiamondName::SIZE,
        "the owned record stays untouched (1 name)"
    );
    assert!(read.diamond_owned(&to).unwrap().is_none());
    drop(read);
}

/// HAC leg: composite movement, the recipient guard, and blackhole burn.
#[test]
fn hac_leg_moves_and_checks_the_recipient() {
    let main = privkey(1);
    let to = privkey(3);
    let mut ctx = ctx_with_params(0);
    hac_add(ctx.layer(), &main, &Amount::zhu(10)).unwrap();

    TransferHacTo::new(AddrOrPtr::Addr(to), Amount::zhu(4))
        .execute(&mut ctx)
        .unwrap();
    let read = CoreState::wrap(ctx.layer());
    let (a, b) = (
        read.balance(&main).unwrap().unwrap().hacash,
        read.balance(&to).unwrap().unwrap().hacash,
    );
    drop(read);
    assert_eq!(a, Amount::zhu(6));
    assert_eq!(b, Amount::zhu(4));

    // System recipient (not the blackhole) refused.
    let e = TransferHacTo::new(
        AddrOrPtr::Addr(crate::params::SETTLEMENT_ADDR),
        Amount::zhu(1),
    )
    .execute(&mut ctx)
    .unwrap_err();
    assert!(
        e.msg.contains("cannot transfer to system address"),
        "{}",
        e.msg
    );
    // The blackhole IS allowed: the credit burns.
    TransferHacTo::new(AddrOrPtr::Addr(Address::from([0u8; 21])), Amount::zhu(2))
        .execute(&mut ctx)
        .unwrap();
    let read = CoreState::wrap(ctx.layer());
    let burn = read.get_base_total().unwrap().blackhole_hac_burn_238.uint();
    drop(read);
    assert_eq!(burn, Amount::zhu(2).to_238_u64().unwrap() as u128);
}

#[test]
fn every_transfer_reports_the_actual_debit_and_credit_in_both_paths() {
    use base::{AccountOperation, ActionConf, ResolvedTransfer, TransferAsset};

    fn check<A: ActionExec + ActionConf>(a: A, kind: u16, main: Address, expected: TransferAsset) {
        let from = privkey(2);
        let to = privkey(3);
        let op = AccountOperation::Transfer(ResolvedTransfer {
            from,
            to,
            asset: expected,
            action_kind: kind,
        });
        for host in [false, true] {
            let mut ctx = ctx_with_params(0);
            ctx.env.tx.main = main;
            ctx.env.tx.ty = 3;
            ctx.env.tx.addrs = vec![main, from, to];
            ctx.sign = Some(field::Sign::default());
            hac_add(ctx.layer(), &from, &Amount::zhu(4)).unwrap();
            sat_add(ctx.layer(), &from, &Satoshi::from(4)).unwrap();
            seed_asset(&mut ctx, &from, &asset());
            seed_diamond(&mut ctx, &from, &hacd_name(1));
            hacd_add(ctx.layer(), &from, &field::DiamondNumber::from(1)).unwrap();
            let out = if host {
                base::action_runtime::host(&mut ctx, &a, A::execute).unwrap()
            } else {
                a.execute(&mut ctx).unwrap()
            };
            assert_eq!(out.op.as_ref(), Some(&op), "kind {kind}, host {host}");
        }
    }
    fn asset() -> AssetAmt {
        AssetAmt {
            serial: Fold64::from(11).unwrap(),
            amount: Fold64::from(9).unwrap(),
        }
    }
    let from = privkey(2);
    let to = privkey(3);
    let main = privkey(1);
    let f = || AddrOrPtr::Ptr(1);
    let t = || AddrOrPtr::Ptr(2);
    let hac = || Amount::zhu(4);
    let sat = || Satoshi::from(4);
    let list = || DiamondNameListMax200::from(vec![hacd_name(1)]).unwrap();
    check(
        TransferHacTo::new(t(), hac()),
        1,
        from,
        TransferAsset::Hac(hac()),
    );
    check(
        TransferHacFrom::new(f(), hac()),
        13,
        to,
        TransferAsset::Hac(hac()),
    );
    check(
        TransferHacFromTo::new(f(), t(), hac()),
        14,
        main,
        TransferAsset::Hac(hac()),
    );
    check(
        TransferSatTo::new(t(), sat()),
        10,
        from,
        TransferAsset::Sat(sat()),
    );
    check(
        TransferSatFrom::new(f(), sat()),
        11,
        to,
        TransferAsset::Sat(sat()),
    );
    check(
        TransferSatFromTo::new(f(), t(), sat()),
        12,
        main,
        TransferAsset::Sat(sat()),
    );
    check(
        TransferAssetTo::new(t(), asset()),
        17,
        from,
        TransferAsset::Asset(asset()),
    );
    check(
        TransferAssetFrom::new(f(), asset()),
        18,
        to,
        TransferAsset::Asset(asset()),
    );
    check(
        TransferAssetFromTo::new(f(), t(), asset()),
        19,
        main,
        TransferAsset::Asset(asset()),
    );
    check(
        TransferHacdSingleTo::new(hacd_name(1), t()),
        5,
        from,
        TransferAsset::Diamond(list()),
    );
    check(
        TransferHacdFromTo::new(f(), t(), list()),
        6,
        main,
        TransferAsset::Diamond(list()),
    );
    check(
        TransferHacdTo::new(t(), list()),
        7,
        from,
        TransferAsset::Diamond(list()),
    );
    check(
        TransferHacdFrom::new(f(), list()),
        8,
        to,
        TransferAsset::Diamond(list()),
    );
}
