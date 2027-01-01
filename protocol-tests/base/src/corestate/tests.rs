use super::*;
use crate::state::{LayeredState, MemState};
use field::{Amount, AssetAmt, Satoshi};
use std::sync::Arc;

fn assert_rejection_pair<T: std::fmt::Debug>(default: sys::Ret<T>, explicit: sys::Ret<T>) {
    let fault = default.unwrap_err();
    let rejection = explicit.unwrap_err();
    assert!(
        fault.is_fault() && rejection.is_revert(),
        "{fault:?}, {rejection:?}"
    );
    assert_eq!(fault, rejection.into_fault());
}

fn privkey(n: u8) -> Address {
    let mut b = [0u8; 21];
    b[0] = 0u8;
    b[1] = n;
    Address::from(b)
}

fn state() -> LayeredState {
    LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())))
}

#[test]
fn negative_hac_is_rejected_on_write_and_fatal_on_read() {
    use crate::state::StateLayer;
    use field::Encode;
    let mut st = state();
    let addr = privkey(1);
    let invalid = Balance::hac(Amount::from("-1:240").unwrap());
    let mut core = CoreState::wrap(&mut st);
    assert!(core.balance_set(&addr, &invalid).unwrap_err().is_fault());
    assert_eq!(core.balance(&addr).unwrap(), None);

    // Simulate a corrupt persisted record, bypassing the typed setter.
    st.set(&balance_key(&addr), invalid.encode());
    let amount = Amount::zhu(1);
    for err in [
        hac_check_revertible(&mut st, &addr, &amount).unwrap_err(),
        hac_sub_revertible(&mut st, &addr, &amount).unwrap_err(),
    ] {
        assert!(err.is_fault() && err.is_fatal(), "{err:?}");
        assert!(err.is(sys::codes::STATE_DECODE_FAILED));
    }
}

/// The balance key is the old mainnet layout: `0x0b || address(21)`, and
/// the stored value is the composite field::Balance encode.
#[test]
fn balance_key_and_value_bytes_match_the_old_layout() {
    let mut st = state();
    let a = privkey(1);
    let bal = Balance {
        hacash: Amount::zhu(123),
        ..Default::default()
    };
    CoreState::wrap(&mut st).balance_set(&a, &bal).unwrap();
    let mut key = Vec::with_capacity(22);
    key.push(0x0b);
    key.extend_from_slice(a.as_bytes());
    let raw = st.get(&key).unwrap().unwrap();
    assert_eq!(raw, bal.encode(), "stored value is the composite encode");
    assert_eq!(key[0], 0x0b, "prefix byte is the old numeric index");
}

/// The other namespace prefixes keep the old numeric indexes.
#[test]
fn namespace_prefixes_match_the_old_indexes() {
    let mut st = state();
    let h = Hash::from(sys::calculate_hash(b"tx"));
    CoreState::wrap(&mut st).tx_exist_set(&h, &BlockHeight::from(7));
    let mut txk = vec![0x0a];
    h.encode_to(&mut txk);
    assert!(
        st.get(&txk).unwrap().is_some(),
        "tx exist lives at [0x0a]||hash"
    );

    CoreState::wrap(&mut st).set_base_total(&BaseTotal::default());
    assert_eq!(
        st.get(&[0x01]).unwrap(),
        Some(BaseTotal::default().encode())
    );
}

/// HAC transfer moves the composite record; sat and asset legs move
/// their own segments of the SAME record.
#[test]
fn transfer_legs_move_the_composite_record() {
    let mut st = state();
    let a = privkey(3);
    let b = privkey(4);
    hac_add(&mut st, &a, &Amount::zhu(100)).unwrap();
    hac_transfer(&mut st, &a, &b, &Amount::zhu(40), false).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(read.balance(&a).unwrap().unwrap().hacash, Amount::zhu(60));
    assert_eq!(read.balance(&b).unwrap().unwrap().hacash, Amount::zhu(40));

    sat_add(&mut st, &a, &Satoshi::from(50)).unwrap();
    sat_transfer(&mut st, &a, &b, &Satoshi::from(20)).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(read.balance(&a).unwrap().unwrap().satoshi.uint(), 30);
    assert_eq!(read.balance(&b).unwrap().unwrap().satoshi.uint(), 20);
    assert_eq!(
        read.balance(&a).unwrap().unwrap().hacash,
        Amount::zhu(60),
        "the sat leg leaves the hac segment intact"
    );

    let asset = AssetAmt {
        serial: Fold64::from(11).unwrap(),
        amount: Fold64::from(9).unwrap(),
    };
    asset_add(&mut st, &a, &asset).unwrap();
    let four = AssetAmt {
        serial: Fold64::from(11).unwrap(),
        amount: Fold64::from(4).unwrap(),
    };
    // A balance alone cannot substitute for issuance.
    assert!(asset_transfer(&mut st, &a, &b, &four)
        .unwrap_err()
        .is_fault());
    assert!(asset_check(&mut st, &b, &four).unwrap_err().is_fault());
    let mut issuance = field::AssetSmelt {
        serial: Fold64::from(12).unwrap(),
        supply: asset.amount,
        decimal: Default::default(),
        issuer: a,
        ticket: Default::default(),
        name: Default::default(),
    };
    CoreState::wrap(&mut st).asset_set(&asset.serial, &issuance);
    assert!(asset_sub(&mut st, &b, &four).unwrap_err().is_fault());
    issuance.serial = asset.serial;
    CoreState::wrap(&mut st).asset_set(&asset.serial, &issuance);
    assert_rejection_pair(
        asset_check(&mut st, &b, &four),
        asset_check_revertible(&mut st, &b, &four),
    );
    assert_rejection_pair(
        asset_sub(&mut st, &b, &four),
        asset_sub_revertible(&mut st, &b, &four),
    );
    assert_rejection_pair(
        asset_transfer(&mut st, &b, &a, &four),
        asset_transfer_revertible(&mut st, &b, &a, &four),
    );
    let zero = AssetAmt {
        serial: Default::default(),
        amount: four.amount,
    };
    assert!(asset_check(&mut st, &b, &zero).unwrap_err().is_fault());
    assert!(four.checked_sub(&asset).unwrap_err().is_fault());
    asset_transfer(&mut st, &a, &b, &four).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(
        read.balance(&a)
            .unwrap()
            .unwrap()
            .asset(Fold64::from(11).unwrap())
            .unwrap()
            .amount
            .uint(),
        5
    );
    assert_eq!(
        read.balance(&b)
            .unwrap()
            .unwrap()
            .asset(Fold64::from(11).unwrap())
            .unwrap()
            .amount
            .uint(),
        4
    );
}

#[test]
fn insufficient_legs_only_revert_when_requested() {
    let mut st = state();
    let a = privkey(5);
    let b = privkey(6);
    hac_add(&mut st, &a, &Amount::zhu(5)).unwrap();
    sat_add(&mut st, &a, &Satoshi::from(1)).unwrap();
    let amt = Amount::zhu(6);
    let sat = Satoshi::from(2);
    assert_rejection_pair(
        hac_check(&mut st, &a, &amt),
        hac_check_revertible(&mut st, &a, &amt),
    );
    assert_rejection_pair(
        hac_sub(&mut st, &a, &amt),
        hac_sub_revertible(&mut st, &a, &amt),
    );
    for to in [a, b] {
        assert_rejection_pair(
            hac_transfer(&mut st, &a, &to, &amt, false),
            hac_transfer_revertible(&mut st, &a, &to, &amt, false),
        );
    }
    assert_rejection_pair(
        sat_check(&mut st, &a, &sat),
        sat_check_revertible(&mut st, &a, &sat),
    );
    assert_rejection_pair(
        sat_sub(&mut st, &a, &sat),
        sat_sub_revertible(&mut st, &a, &sat),
    );
    assert_rejection_pair(
        sat_transfer(&mut st, &a, &b, &sat),
        sat_transfer_revertible(&mut st, &a, &b, &sat),
    );
    hac_transfer(&mut st, &a, &a, &Amount::zhu(6), true).unwrap();
    assert_eq!(
        CoreStateRead::wrap(&st)
            .balance(&a)
            .unwrap()
            .unwrap()
            .hacash,
        Amount::zhu(5)
    );
}

/// Crediting the blackhole wipes the record and books the hac burn
/// total; the zero-amount records stay untouched.
#[test]
fn blackhole_engulf_books_burn_totals() {
    let mut st = state();
    hac_add(&mut st, &BLACKHOLE_ADDR, &Amount::zhu(7)).unwrap();
    let read = CoreStateRead::wrap(&st);
    let total = read.get_base_total().unwrap();
    let burn = Amount::zhu(7).to_238_u64().unwrap() as u128;
    assert_eq!(total.blackhole_hac_burn_238.uint(), burn);
    assert_eq!(
        read.balance(&BLACKHOLE_ADDR).unwrap().unwrap().hacash,
        Amount::zero(),
        "engulf wipes the record"
    );

    sat_add(&mut st, &BLACKHOLE_ADDR, &Satoshi::from(3)).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(read.get_base_total().unwrap().blackhole_sat_burn.uint(), 3);

    let asset = AssetAmt {
        serial: Fold64::from(9).unwrap(),
        amount: Fold64::from(1).unwrap(),
    };
    asset_add(&mut st, &BLACKHOLE_ADDR, &asset).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(
        read.get_base_total()
            .unwrap()
            .blackhole_asset_burn_count
            .uint(),
        1
    );
}

/// The count legs only touch the diamond counter segment.
#[test]
fn hacd_count_legs() {
    let mut st = state();
    let a = privkey(7);
    let b = privkey(8);
    hacd_add(&mut st, &a, &DiamondNumber::from(5)).unwrap();
    hacd_add(&mut st, &a, &DiamondNumber::from(2)).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(read.balance(&a).unwrap().unwrap().diamond.uint(), 7);
    let too_many = DiamondNumber::from(8);
    assert_rejection_pair(
        hacd_sub(&mut st, &a, &too_many),
        hacd_sub_revertible(&mut st, &a, &too_many),
    );
    hacd_add(&mut st, &b, &DiamondNumber::from(1)).unwrap();
    hacd_sub(&mut st, &a, &DiamondNumber::from(7)).unwrap();
    hacd_add(&mut st, &a, &DiamondNumber::from(7)).unwrap();
    hacd_sub(&mut st, &a, &DiamondNumber::from(3)).unwrap();
    hacd_add(&mut st, &b, &DiamondNumber::from(3)).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(read.balance(&a).unwrap().unwrap().diamond.uint(), 4);
    assert_eq!(read.balance(&b).unwrap().unwrap().diamond.uint(), 4);
}

/// A corrupted persisted record reads as a fatal state-decode failure,
/// never as a missing key (old §3/§12.1 rule).
#[test]
fn corrupted_persisted_bytes_decode_as_fatal() {
    let mut st = state();
    let a = privkey(9);
    CoreState::wrap(&mut st)
        .balance_set(&a, &Balance::default())
        .unwrap();
    st.set(&numeric_state_key(0x0b, &a), vec![0xff, 0x01, 0x02]);
    let read = CoreStateRead::wrap(&st);
    let e = read.balance(&a).unwrap_err();
    assert!(e.is_fatal(), "state decode failure must be fatal: {:?}", e);
}

#[test]
fn miner_credit_preserves_existing_balance_and_rolls_back_exact_burn() {
    let mut st = state();
    let miner = privkey(3);
    let old = Amount::coin_u128((1u128 << 80) - 1, 224);
    let dust = Amount::small(1, 224);
    hac_add(&mut st, &miner, &old).unwrap();
    sat_add(&mut st, &miner, &Satoshi::from(12)).unwrap();
    assert!(hac_add(&mut st, &miner, &dust).is_err());
    let snapshot = st.push();
    assert_eq!(hac_miner_credit(&mut st, &miner, &dust).unwrap(), dust);
    assert_eq!(CoreStateRead::wrap(&st).balance_hac(&miner).unwrap(), old);
    let wide = Amount::mei(8).add_exact(&Amount::small(1, 0)).unwrap();
    let loss = hac_miner_credit(&mut st, &miner, &wide).unwrap();
    let balance = CoreStateRead::wrap(&st).balance(&miner).unwrap().unwrap();
    assert_eq!(balance.satoshi.uint(), 12);
    assert!(balance.hacash >= old);
    assert_eq!(
        balance.hacash.add_exact(&loss).unwrap(),
        old.add_exact(&wide).unwrap()
    );
    assert!(hac_miner_credit(&mut st, &BLACKHOLE_ADDR, &wide)
        .unwrap()
        .is_zero());
    hac_add(&mut st, &BLACKHOLE_ADDR, &dust).unwrap();
    let exact = HacReconciliation::read(&st).unwrap();
    assert_eq!(exact.miner_precision_burn, loss.add_exact(&dust).unwrap());
    assert_eq!(exact.blackhole_burn, wide.add_exact(&dust).unwrap());
    assert!(CoreStateRead::wrap(&st)
        .balance_hac(&BLACKHOLE_ADDR)
        .unwrap()
        .is_zero());
    st.discard_to(snapshot).unwrap();
    assert_eq!(
        HacReconciliation::read(&st).unwrap(),
        HacReconciliation::default()
    );
    assert_eq!(CoreStateRead::wrap(&st).balance_hac(&miner).unwrap(), old);
}

#[test]
fn aggregate_blackhole_fee_can_exceed_u64_at_unit_238() {
    let mut st = state();
    let amount = Amount::coin_u128(1u128 << 64, 238);
    assert!(hac_miner_credit(&mut st, &BLACKHOLE_ADDR, &amount)
        .unwrap()
        .is_zero());
    assert_eq!(HacReconciliation::read(&st).unwrap().blackhole_burn, amount);
    let total = CoreStateRead::wrap(&st).get_base_total().unwrap();
    assert_eq!(total.blackhole_hac_burn_238.uint(), 1u128 << 64);
}

#[test]
fn reward_and_fees_are_rounded_separately() {
    let mut st = state();
    let miner = privkey(4);
    let old = Amount::small(5, 224);
    let reward = Amount::mei(8);
    let fee_tail = Amount::small(95, 224);
    let fees = Amount::mei(25).add_exact(&fee_tail).unwrap();
    hac_add(&mut st, &miner, &old).unwrap();
    let reward_loss = hac_miner_credit(&mut st, &miner, &reward).unwrap();
    assert_eq!(reward_loss, old);
    assert_eq!(
        CoreStateRead::wrap(&st).balance_hac(&miner).unwrap(),
        reward
    );
    let fee_loss = hac_miner_credit(&mut st, &miner, &fees).unwrap();
    assert_eq!(fee_loss, fee_tail);
    let stored = CoreStateRead::wrap(&st).balance_hac(&miner).unwrap();
    assert_eq!(stored, Amount::mei(33));
    let burned = HacReconciliation::read(&st).unwrap().miner_precision_burn;
    assert_eq!(burned, Amount::small(1, 226));
    // One combined rounding would have kept both tails.
    let merged = old.add_exact(&reward).unwrap().add_exact(&fees).unwrap();
    assert_eq!(
        merged.floor_to_store().unwrap(),
        stored.add_exact(&burned).unwrap()
    );
}

#[test]
fn miner_spending_reward_changes_fee_precision() {
    let mut st = state();
    let miner = privkey(4);
    let dust = Amount::small(5, 224);
    hac_add(&mut st, &miner, &dust).unwrap();
    let reward = Amount::mei(8);
    assert_eq!(hac_miner_credit(&mut st, &miner, &reward).unwrap(), dust);
    hac_transfer(&mut st, &miner, &privkey(8), &Amount::mei(7), false).unwrap();
    hac_sub(&mut st, &miner, &Amount::mei(1)).unwrap();
    assert!(CoreStateRead::wrap(&st)
        .balance_hac(&miner)
        .unwrap()
        .is_zero());
    let fees = Amount::mei(1).add_exact(&dust).unwrap();
    assert!(hac_miner_credit(&mut st, &miner, &fees).unwrap().is_zero());
    assert_eq!(CoreStateRead::wrap(&st).balance_hac(&miner).unwrap(), fees);
    assert_eq!(
        HacReconciliation::read(&st).unwrap().miner_precision_burn,
        dust
    );
}

#[test]
fn protocol_burn_and_interest_ignore_statistical_tables_and_revert_together() {
    let mut st = state();
    let payer = privkey(7);
    let dust = Amount::small(1, 0);
    hac_add(&mut st, &payer, &dust).unwrap();
    let token = st.push();
    hac_protocol_burn(&mut st, &payer, &dust).unwrap();
    assert!(hac_protocol_burn(&mut st, &payer, &dust).is_err());
    HacReconciliation::record_protocol_burn(&mut st, &Amount::mei(2)).unwrap();
    HacReconciliation::record_interest(&mut st, &dust).unwrap();
    assert!(st.get(&base_total_key()).unwrap().is_none());
    let flows = HacReconciliation::read(&st).unwrap();
    assert_eq!(
        flows.protocol_burn,
        Amount::mei(2).add_exact(&dust).unwrap()
    );
    assert_eq!(flows.channel_interest, dust);
    st.discard_to(token).unwrap();
    assert_eq!(CoreStateRead::wrap(&st).balance_hac(&payer).unwrap(), dust);
    assert!(st.get(HacReconciliation::KEY).unwrap().is_none());
}

#[test]
fn wrong_owner_only_reverts_when_requested() {
    let mut st = state();
    let (owner, from, to) = (privkey(4), privkey(5), privkey(6));
    let name = field::DiamondName::from(*b"WTYUIA");
    let names = field::DiamondNameListMax200::one(name).unwrap();
    let item = field::DiamondSto {
        address: owner,
        status: DIAMOND_STATUS_NORMAL,
        ..Default::default()
    };
    CoreState::wrap(&mut st).diamond_set(&name, &item);
    assert_rejection_pair(
        check_diamond_owner(&item, &from, &name),
        check_diamond_owner_revertible(&item, &from, &name),
    );
    assert_rejection_pair(
        check_diamond_status(&mut st, &from, &name),
        check_diamond_status_revertible(&mut st, &from, &name),
    );
    assert_rejection_pair(
        check_diamonds_ownership(&mut st, &from, &names),
        check_diamonds_ownership_revertible(&mut st, &from, &names),
    );
    assert_rejection_pair(
        check_diamond_payment(&mut st, &from, &names, false),
        check_diamond_payment_revertible(&mut st, &from, &names, false),
    );
    for target in [from, to] {
        assert_rejection_pair(
            check_diamond_delivery(&mut st, &from, &target, &names, false),
            check_diamond_delivery_revertible(&mut st, &from, &target, &names, false),
        );
    }
    assert_rejection_pair(
        hacd_transfer(&mut st, &from, &to, &names, false),
        hacd_transfer_revertible(&mut st, &from, &to, &names, false),
    );
    assert_rejection_pair(
        hacd_move_one_diamond(&mut st, &from, &to, &name),
        hacd_move_one_diamond_revertible(&mut st, &from, &to, &name),
    );
    assert_eq!(load_diamond(&st, &name).unwrap().address, owner);
}
