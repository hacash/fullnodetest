use super::*;
use crate::state::{LayeredState, MemState};
use field::{Amount, AssetAmt, Satoshi};
use std::sync::Arc;

fn privkey(n: u8) -> Address {
    let mut b = [0u8; 21];
    b[0] = 0u8;
    b[1] = n;
    Address::from(b)
}

fn state() -> LayeredState {
    LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())))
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
    CoreState::wrap(&mut st).balance_set(&a, &bal);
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

/// Insufficient funds are REVERT-grade on hac/sat/asset sub; the HAC
/// self-transfer uses the policy selected by the chain.
#[test]
fn insufficient_legs_revert() {
    let mut st = state();
    let a = privkey(5);
    let b = privkey(6);
    hac_add(&mut st, &a, &Amount::zhu(5)).unwrap();
    let e = hac_transfer(&mut st, &a, &b, &Amount::zhu(6), true).unwrap_err();
    assert!(e.is_revert(), "got {:?}", e);
    assert!(e.msg.contains("is insufficient"), "{}", e.msg);
    sat_add(&mut st, &a, &Satoshi::from(1)).unwrap();
    let e = sat_transfer(&mut st, &a, &b, &Satoshi::from(2)).unwrap_err();
    assert!(e.is_revert(), "sat sub must revert, got {:?}", e);
    let e = hac_transfer(&mut st, &a, &a, &Amount::zhu(6), false).unwrap_err();
    assert!(e.is_revert(), "got {:?}", e);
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

/// The hacd count legs move the diamond counter segment; a count under
/// the balance reverts.
#[test]
fn hacd_count_legs() {
    let mut st = state();
    let a = privkey(7);
    let b = privkey(8);
    hacd_add(&mut st, &a, &DiamondNumber::from(5)).unwrap();
    hacd_add(&mut st, &a, &DiamondNumber::from(2)).unwrap();
    let read = CoreStateRead::wrap(&st);
    assert_eq!(read.balance(&a).unwrap().unwrap().diamond.uint(), 7);
    let e = hacd_sub(&mut st, &a, &DiamondNumber::from(8)).unwrap_err();
    assert!(e.is_revert(), "got {:?}", e);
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
    CoreState::wrap(&mut st).balance_set(&a, &Balance::default());
    st.set(&numeric_state_key(0x0b, &a), vec![0xff, 0x01, 0x02]);
    let read = CoreStateRead::wrap(&st);
    let e = read.balance(&a).unwrap_err();
    assert!(e.is_fatal(), "state decode failure must be fatal: {:?}", e);
}
