use super::keys::{SKEY_TAG_HASHED, SKEY_TAG_PLAIN};
use super::*;
use crate::gas::GasExtra;
use crate::rt::{
    ContractAddress, ContractEdition, ContractMeta, ContractSto, ItrErrCode, SpaceCap, Value,
};
use base::state::LayeredState;
use field::{Address, Fixed1};
use std::sync::Arc;

fn layer() -> LayeredState {
    LayeredState::new(Arc::new(base::state::MemState::new(
        crate::test_address_policy().context(),
    )))
}

fn contract_addr(n: u8) -> Address {
    let mut raw = [0u8; Address::SIZE];
    raw[0] = 1u8;
    raw[1] = n;
    Address::from(raw)
}

fn gst() -> GasExtra {
    GasExtra::default()
}

fn cap() -> SpaceCap {
    SpaceCap::new(0)
}

fn empty_sto() -> ContractSto {
    ContractSto {
        metas: ContractMeta {
            vrsn: Fixed1::default(),
            revision: field::Uint2::from(0),
            mark: field::Fixed3::default(),
            mext: field::Fixed4::default(),
        },
        inherit: crate::rt::ContractAddrListW1::from(vec![]).unwrap(),
        library: crate::rt::ContractAddrListW1::from(vec![]).unwrap(),
        abstcalls: crate::rt::ContractAbstCallList::from(vec![]).unwrap(),
        userfuncs: crate::rt::ContractUserFuncList::from(vec![]).unwrap(),
        calcfuncs: crate::rt::ContractCalcFuncList::from(vec![]).unwrap(),
        morextend: field::Uint8::from(0u64),
    }
}

/// State key layout: exact prefixes and slot tags, byte-for-byte with
/// the old chain state namespace.
#[test]
fn state_key_layout() {
    let addr = contract_addr(0x42);
    let sto = empty_sto();
    let mut st = layer();
    VMState::wrap(&mut st).contract_set_sync_edition(
        &ContractAddress::from_addr(addr, &crate::test_address_policy()).unwrap(),
        &sto,
    );

    let mut want = vec![KEY_CONTRACT];
    want.extend_from_slice(addr.as_bytes());
    assert_eq!(st.get(&want).unwrap(), Some(sto.encode()));

    let mut want_ed = vec![KEY_CONTRACT_EDITION];
    want_ed.extend_from_slice(addr.as_bytes());
    assert!(
        st.get(&want_ed).unwrap().is_some(),
        "edition stored beside the object"
    );
    let (ed, _) = ContractEdition::decode(&st.get(&want_ed).unwrap().unwrap(), ()).unwrap();
    assert_eq!(ed, sto.calc_edition());

    // KV slot tags: plain up to 32 bytes of addr||key, hashed beyond.
    let key11 = Value::Bytes(vec![0xab; 11]);
    let sk11 = VMState::skey(&addr, &key11, 128, &crate::test_address_policy()).unwrap();
    assert_eq!(sk11.encode()[0], SKEY_TAG_PLAIN);
    assert_eq!(sk11.encode().len(), 1 + Address::SIZE + 11);
    let key12 = Value::Bytes(vec![0xab; 12]);
    let sk12 = VMState::skey(&addr, &key12, 128, &crate::test_address_policy()).unwrap();
    assert_eq!(sk12.encode()[0], SKEY_TAG_HASHED);
    assert_eq!(
        sk12.encode()[1..],
        sys::calculate_hash(
            [
                addr.as_bytes(),
                key12.extract_key_bytes().unwrap().as_slice()
            ]
            .concat()
        )[..]
    );
    assert!(is_contract_state_key(&want));
    assert!(is_contract_state_key(&want_ed));
    assert!(!is_contract_state_key(b""));
}

/// snew/sload/sedit/sdel round trip with the rent accounting faces.
#[test]
fn snew_sload_sedit_sdel() {
    let cap = cap();
    let gst = gst();
    let addr = contract_addr(1);
    let key = Value::Bytes(b"k".to_vec());
    let mut st = layer();

    let gas = VMState::wrap(&mut st)
        .snew(
            &gst,
            &cap,
            100,
            &addr,
            key.clone(),
            Value::U64(7),
            Value::U8(10),
        )
        .unwrap();
    // key cost 1024 + unit(8+20=28) * 10 periods
    assert_eq!(gas, 1024 + 28 * 10);

    let v = VMState::wrap(&mut st)
        .sload(&gst, &cap, 100, &addr, &key)
        .unwrap();
    assert_eq!(v, Value::U64(7));

    // Double-create rejects.
    let e = VMState::wrap(&mut st)
        .snew(
            &gst,
            &cap,
            100,
            &addr,
            key.clone(),
            Value::U64(8),
            Value::U8(10),
        )
        .unwrap_err();
    assert_eq!(e.0, ItrErrCode::StorageKeyExists);

    // Edit replaces the value and charges unit * edit_mul.
    let (fee, rebate) = VMState::wrap(&mut st)
        .sedit(&gst, &cap, 110, &addr, key.clone(), Value::U64(9))
        .unwrap();
    assert_eq!(fee, 28 * 4);
    assert!(rebate >= 0, "decay may refund");

    // Delete refunds the key cost plus the remaining live credit
    // remainder in whole periods: credit 28000 burnt down to 27720,
    // 27720 / storage_period(100) = 277.
    let refund = VMState::wrap(&mut st)
        .sdel(&gst, &cap, 110, &addr, key)
        .unwrap();
    assert_eq!(refund, 1024 + 277);
}

/// Status namespace: sput/sget with the exact record bytes at 0xce.
#[test]
fn status_roundtrip() {
    let cap = cap();
    let addr = contract_addr(2);
    let mut st = layer();
    VMState::wrap(&mut st)
        .sput(&cap, &addr, Value::Bytes(b"kk".to_vec()), Value::U64(42))
        .unwrap();

    let caddr = ContractAddress::from_addr(addr, &crate::test_address_policy()).unwrap();
    let mut want = vec![KEY_CONTRACT_STATUS];
    want.extend_from_slice(addr.as_bytes());
    assert!(st.get(&want).unwrap().is_some());

    let got = VMState::wrap(&mut st)
        .sget(&cap, &addr, &Value::Bytes(b"kk".to_vec()))
        .unwrap();
    assert_eq!(got, Value::U64(42));
    assert_eq!(
        VMState::wrap(&mut st)
            .sget(&cap, &addr, &Value::Bytes(b"zz".to_vec()))
            .unwrap(),
        Value::Nil
    );

    // Removing (Nil value) deletes the record entirely.
    VMState::wrap(&mut st)
        .sput(&cap, &addr, Value::Bytes(b"kk".to_vec()), Value::Nil)
        .unwrap();
    assert!(st.get(&want).unwrap().is_none());
    let _ = caddr;
}

/// SPATCH digest/final length faces (already covered in patch.rs; here
/// the storage-level flow).
#[test]
fn spatch_flow() {
    let cap = cap();
    let gst = gst();
    let addr = contract_addr(3);
    let key = Value::Bytes(b"doc".to_vec());
    let mut st = layer();
    VMState::wrap(&mut st)
        .snew(
            &gst,
            &cap,
            1,
            &addr,
            key.clone(),
            Value::Bytes(b"hello".to_vec()),
            Value::U8(10),
        )
        .unwrap();
    let patch = Value::Bytes(encode_patch_set(&[(0, 1, b"H")]).unwrap());
    let (digest, _fee, _rebate, final_len) = VMState::wrap(&mut st)
        .spatch(
            &gst,
            &cap,
            1,
            &addr,
            key.clone(),
            Value::Bytes(b"hello".to_vec()),
            patch,
        )
        .unwrap();
    assert_eq!(final_len, 5);
    assert_eq!(digest, Value::Bytes(sys::sha2_256(b"Hello").to_vec()));
    let loaded = VMState::wrap(&mut st)
        .sload(&gst, &cap, 1, &addr, &key)
        .unwrap();
    assert_eq!(loaded, Value::Bytes(b"Hello".to_vec()));
}

/// The read-only verdict decides exactly like sload with no write-back.
#[test]
fn verdict_matches_sload_without_writeback() {
    let cap = cap();
    let addr = contract_addr(4);
    let key = Value::Bytes(b"k".to_vec());
    let mut st = layer();
    let base = 20u64;
    let _unit = 8 + base; // U64(7) is 8 bytes (unit 28 in the comment below)
    {
        let mut vs = VMState::wrap(&mut st);
        // period 1 = storage_period (100) blocks of credit = 2800.
        vs.snew(
            &GasExtra::default(),
            &cap,
            1000,
            &addr,
            key.clone(),
            Value::U64(7),
            Value::U8(1),
        )
        .unwrap();
    }
    // Credit 2800 = unit 28 x 100 blocks: live at 1099, Nil at 1100.
    let v = VMStateRead::wrap(&st)
        .contract_kv_verdict(base, &cap, 1099, &addr, &key)
        .unwrap();
    assert_eq!(v, ContractKvVerdict::Active(Value::U64(7)));
    let v = VMStateRead::wrap(&st)
        .contract_kv_verdict(base, &cap, 1100, &addr, &key)
        .unwrap();
    assert_eq!(v, ContractKvVerdict::Nil);
    // Reads never rewrite the raw slot (lazy decay).
    let sk = VMState::skey(&addr, &key, cap.kv_key_size, &crate::test_address_policy()).unwrap();
    let raw1 = st.get(&state_key(KEY_CONTRACT_KV, &sk)).unwrap().unwrap();
    let _ = VMStateRead::wrap(&st)
        .contract_kv_verdict(base, &cap, 1049, &addr, &key)
        .unwrap();
    let raw2 = st.get(&state_key(KEY_CONTRACT_KV, &sk)).unwrap().unwrap();
    assert_eq!(raw1, raw2);
}
