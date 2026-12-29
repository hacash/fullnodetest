use super::*;
use field::{
    Address, AssetSmelt, Decode, DiamondName, DiamondNumber, Encode, Satoshi, Uint12, Uint8,
};

use base::state::StateLayer;

use base::corestate::{diamond_owned_key, total_add_u12, BaseTotal, CoreStateRead};

use base::corestate::{
    asset_key, balance_key, base_total_key, diamond_key, diamond_name_key, diamond_smelt_key,
    latest_diamond_key, total_add_diamond_number, total_add_u8, total_sub_u12, total_sub_u8,
    BLACKHOLE_ADDR,
};
use base::state::{LayeredState, MemState};
use field::Fold64;
use std::sync::Arc;

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 0;
    bytes[20] = n;
    Address::from(bytes)
}

/// The numeric key layout is byte-exact: prefix byte then the encoded
/// suffix; pinned hex images for each table.
#[test]
fn key_layout_is_byte_exact() {
    let name = DiamondName::from_readable("WTYUIA").unwrap();
    // 0x0D || "WTYUIA"
    assert_eq!(diamond_key(&name)[0], 0x0D);
    assert_eq!(&diamond_key(&name)[1..], b"WTYUIA");
    // 0x0E || number 1 as u32 BE
    assert_eq!(diamond_name_key(DiamondNumber::from(1)), [0x0E, 0, 0, 1]);
    // 0x0F || name
    assert_eq!(diamond_smelt_key(&name)[0], 0x0F);
    // 0x10 || address
    assert_eq!(diamond_owned_key(&addr(7))[0], 0x10);
    assert_eq!(diamond_owned_key(&addr(7)).len(), 22);
    // 0x0C || channel id
    assert_eq!(channel_key(&field::ChannelId::from([9u8; 16]))[0], 0x0C);
    // latest-diamond record: bare 0x02
    assert_eq!(latest_diamond_key(), [0x02]);

    // Asset: 0x11 || the FOLD-ENCODED serial (the fold width depends on
    // the value; 1025 folds into 3 bytes).
    let serial = field::Fold64::from(1025).unwrap();
    let key = asset_key(&serial);
    assert_eq!(key[0], 0x11);
    assert_eq!(key.len(), 1 + serial.encode().len());
    assert_eq!(&key[1..], serial.encode().as_slice());
}

/// SINGLE-SOURCE SANITY (E-I1): the mint public key builders and the
/// base generic primitive encode the SAME bytes — a drift in either the
/// prefix constants or the suffix encodings breaks this equality.
#[test]
fn shared_key_builders_match_the_base_primitive_byte_for_byte() {
    let name = DiamondName::from_readable("HYXYHY").unwrap();
    let num = DiamondNumber::from(4321);
    let a = addr(9);
    let serial = field::Fold64::from(1025).unwrap();

    assert_eq!(
        balance_key(&a).as_slice(),
        base::corestate::numeric_state_key(0x0b, &a),
        "balance 0x0B || addr"
    );
    assert_eq!(
        base_total_key().as_slice(),
        base::corestate::numeric_state_empty_key(0x01),
        "base total bare 0x01"
    );
    assert_eq!(
        latest_diamond_key().as_slice(),
        base::corestate::numeric_state_empty_key(0x02),
        "latest diamond bare 0x02"
    );
    assert_eq!(
        diamond_key(&name).as_slice(),
        base::corestate::numeric_state_key(0x0d, &name),
        "diamond 0x0D || name"
    );
    assert_eq!(
        diamond_name_key(num).as_slice(),
        base::corestate::numeric_state_key(0x0e, &num),
        "diamond name 0x0E || Uint3(number)"
    );
    assert_eq!(
        diamond_smelt_key(&name).as_slice(),
        base::corestate::numeric_state_key(0x0f, &name),
        "smelt 0x0F || name"
    );
    assert_eq!(
        diamond_owned_key(&a).as_slice(),
        base::corestate::numeric_state_key(0x10, &a),
        "owned 0x10 || addr"
    );
    assert_eq!(
        asset_key(&serial),
        base::corestate::numeric_state_key(0x11, &serial),
        "asset 0x11 || Fold64(serial)"
    );
    // The BaseTotal codec is the SAME type after the dedupe.
    let bytes = Encode::encode(&BaseTotal::default());
    let (back, used) = <BaseTotal as Decode<()>>::decode(&bytes, ()).unwrap();
    assert_eq!(back, BaseTotal::default());
    assert_eq!(used, bytes.len());
}

/// MintTotal codec roundtrip; the 19 fields keep the append-only order
/// (values chosen so every field carries a distinct image).
#[test]
fn mint_total_codec_roundtrip() {
    let total = MintTotal {
        minted_diamond: DiamondNumber::from(1234),
        hacd_bid_burn_238: Uint12::from_checked(7).unwrap(),
        opening_channel: Uint8::from(1),
        channel_deposit_238: Uint12::from_checked(9).unwrap(),
        channel_deposit_sat: Uint8::from(2),
        channel_interest_238: Uint8::from(3),
        created_asset: Uint8::from(4),
        asset_issue_burn_238: Uint12::from_checked(11).unwrap(),
        diamond_engraved: Uint8::from(5),
        diamond_insc_burn_238: Uint12::from_checked(13).unwrap(),
        dia_insc_push: Uint8::from(6),
        dia_insc_clean: Uint8::from(7),
        dia_insc_edit: Uint8::from(8),
        dia_insc_move: Uint8::from(9),
        dia_insc_drop: Uint8::from(10),
        dia_insc_live_diamond: Uint8::from(11),
        channel_open_total: Uint8::from(12),
        channel_close_total: Uint8::from(13),
        channel_closed_hac_volume_238: Uint12::from_checked(15).unwrap(),
    };
    let bytes = Encode::encode(&total);
    assert_eq!(total.size(), bytes.len());
    let (back, used) = MintTotal::decode(&bytes, ()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, total);
    // Default encodes to the default (missing reads as default).
    let (dflt, used) = MintTotal::decode(&Encode::encode(&MintTotal::default()), ()).unwrap();
    assert_eq!(dflt, MintTotal::default());
    assert_eq!(used, Encode::encode(&MintTotal::default()).len());
}

/// Set/get roundtrips across every table on a layered state; the
/// accumulator ignores zero additions (key stays absent).
#[test]
fn tables_roundtrip_through_the_layer() {
    let mut st = LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())));
    let name = DiamondName::from_readable("HYXYHY").unwrap();

    let mut mint = MintState::wrap(&mut st);
    // Accumulator: zero add is a no-op.
    let acc = mint.add_hacd_bid_burn(0).unwrap();
    assert_eq!(acc.uint(), 0);
    assert!(mint.read().get_hacd_bid_burn_238().unwrap().uint() == 0);
    let acc = mint.add_hacd_bid_burn(42).unwrap();
    assert_eq!(acc.uint(), 42);
    assert_eq!(mint.read().get_hacd_bid_burn_238().unwrap().uint(), 42);

    let sto = field::DiamondSto {
        status: field::Uint1::from(1),
        address: addr(3),
        prev_engraved_height: field::BlockHeight::from(500),
        inscripts: Default::default(),
    };
    mint.diamond_set(&name, &sto);
    mint.diamond_name_set(DiamondNumber::from(9), &name);
    let smelt = field::DiamondSmelt {
        diamond: name,
        number: DiamondNumber::from(9),
        born_height: field::BlockHeight::from(500),
        born_hash: field::Hash::from([1u8; 32]),
        prev_hash: field::Hash::from([2u8; 32]),
        miner_address: addr(3),
        bid_fee: field::Amount::mei(5),
        nonce: field::Fixed8::from([3u8; 8]),
        average_bid_burn: field::Uint2::from(10),
        life_gene: field::Hash::from([4u8; 32]),
    };
    mint.diamond_smelt_set(&name, &smelt);
    mint.latest_diamond_set(&smelt);
    let mut owned = field::DiamondOwnedForm::default();
    owned.push_one(&name).unwrap();
    mint.diamond_owned_set(&addr(3), &owned);
    let serial = field::Fold64::from(1025).unwrap();
    let smelt_asset = AssetSmelt {
        serial,
        supply: field::Fold64::from(1000).unwrap(),
        decimal: field::Uint1::from(2),
        issuer: addr(3),
        ticket: field::BytesW1::from(b"SAT".to_vec()).unwrap(),
        name: field::BytesW1::from(b"Satoshi".to_vec()).unwrap(),
    };
    mint.asset_set(&serial, &smelt_asset);

    let read = mint.read();
    assert_eq!(read.diamond(&name).unwrap(), Some(sto));
    assert_eq!(
        read.diamond_name(DiamondNumber::from(9)).unwrap(),
        Some(name)
    );
    assert_eq!(read.diamond_smelt(&name).unwrap(), Some(smelt.clone()));
    assert_eq!(read.latest_diamond().unwrap(), Some(smelt));
    assert!(read.diamond_owned_exist(&addr(3)).unwrap());
    assert_eq!(
        read.diamond_owned(&addr(3)).unwrap().unwrap().readable(),
        "HYXYHY"
    );
    assert_eq!(read.asset(&serial).unwrap(), Some(smelt_asset));
    assert!(read
        .asset(&field::Fold64::from(1026).unwrap())
        .unwrap()
        .is_none());
}

/// The balance legs move the composite record through the shared
/// base::corestate implementations: hac add/sub, sat, hacd and asset
/// all land on `0x0B ‖ address`, insufficient hac/sat reverts, and a
/// blackhole credit engulfs the record into the burn totals.
#[test]
fn balance_legs_ride_the_shared_composite_store() {
    let mut st = LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())));
    let a = addr(3);

    let mut mint = MintState::wrap(&mut st);
    balance_hac_add(&mut mint, &a, &field::Amount::zhu(100)).unwrap();
    base::corestate::hac_sub(&mut *mint.0, &a, &field::Amount::zhu(40)).unwrap();
    balance_sat_add(&mut mint, &a, &Satoshi::from(50)).unwrap();
    balance_hacd_add(&mut mint, &a, &DiamondNumber::from(5)).unwrap();
    let asset = field::AssetAmt {
        serial: field::Fold64::from(11).unwrap(),
        amount: Fold64::from(9).unwrap(),
    };
    base::corestate::asset_add(&mut *mint.0, &a, &asset).unwrap();

    let read = mint.read();
    let bal = read.balance(&a).unwrap().unwrap();
    assert_eq!(bal.hacash, field::Amount::zhu(60));
    assert_eq!(bal.satoshi.uint(), 50);
    assert_eq!(bal.diamond.uint(), 5);
    assert_eq!(
        bal.asset(field::Fold64::from(11).unwrap())
            .unwrap()
            .amount
            .uint(),
        9
    );

    // Insufficient hac is a REVERT (same class as the protocol legs).
    let e = base::corestate::hac_sub(&mut *mint.0, &a, &field::Amount::zhu(61)).unwrap_err();
    assert!(e.is_revert(), "got {:?}", e);
    assert!(e.msg.contains("is insufficient"), "{}", e.msg);

    // A blackhole credit engulfs the record and books the burn total.
    balance_hac_add(&mut mint, &BLACKHOLE_ADDR, &field::Amount::zhu(7)).unwrap();
    let read = mint.read();
    assert_eq!(
        read.get_base_total().unwrap().blackhole_hac_burn_238.uint(),
        field::Amount::zhu(7).to_238_u64().unwrap() as u128
    );
    assert_eq!(
        read.balance(&BLACKHOLE_ADDR).unwrap().unwrap().hacash,
        field::Amount::zero()
    );

    // Cross-check against the base facade over the SAME layer bytes.
    let hac = CoreStateRead::wrap(&st).balance_hac(&a).unwrap();
    assert_eq!(hac, field::Amount::zhu(60));
}

/// Corrupted stored bytes surface as `state_decode_failed`, never as a
/// missing record.
#[test]
fn corrupted_records_are_state_decode_failed() {
    let mut st = LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())));
    let name = DiamondName::from_readable("WTYUIA").unwrap();
    st.set(&diamond_key(&name), vec![0xff, 0x01]);
    let e = MintStateRead::wrap(&st).diamond(&name).unwrap_err();
    assert!(e.is(sys::codes::STATE_DECODE_FAILED), "got {:?}", e);
}

/// `with_mint_total` loads, applies and stores; counter helpers are
/// checked (overflow faults).
#[test]
fn with_mint_total_and_checked_counters() {
    let mut st = LayeredState::new(Arc::new(MemState::new(crate::test_policy().context())));
    let mut mint = MintState::wrap(&mut st);
    with_mint_total(&mut mint, |t| {
        total_add_diamond_number(&mut t.minted_diamond, 3, "minted_diamond")
    })
    .unwrap();
    with_mint_total(&mut mint, |t| {
        total_add_u8(&mut t.dia_insc_push, 5, "dia_insc_push")
    })
    .unwrap();
    let read = mint.read().get_mint_total().unwrap();
    assert_eq!(read.minted_diamond.uint(), 3);
    assert_eq!(read.dia_insc_push.uint(), 5);

    let mut nine = Uint8::from(9);
    assert!(total_add_u8(&mut nine, u64::MAX, "x").is_err());
    assert!(total_sub_u8(&mut nine, 10, "x").is_err());
    let mut twelve = Uint12::from_checked(12).unwrap();
    assert!(total_add_u12(&mut twelve, u128::MAX, "x").is_err());
    assert!(total_sub_u12(&mut twelve, 13, "x").is_err());
}
