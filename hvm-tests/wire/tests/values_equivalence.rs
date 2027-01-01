use vmwire::rt::{
    packed_item_count, packed_payload_bytes,
    value::{CompoItem, TupleItem, Value},
};

use field::{Address, Decode, Encode};

#[test]
fn packed_counts_are_values_only_and_preserve_zero_cases() {
    let empty = Value::Compo(CompoItem::new_list());
    let zeros = Value::Compo(CompoItem::from_list(vec![Value::Nil, Value::Bytes(vec![])]).unwrap());
    let tup = Value::Tuple(TupleItem::new(vec![Value::U16(5), Value::Bool(true)]).unwrap());
    let list = Value::Compo(
        CompoItem::from_list(vec![
            Value::Bytes(vec![23; 4096]),
            tup.clone(),
            Value::handle(1u8),
        ])
        .unwrap(),
    );
    let map = Value::Compo(
        CompoItem::from_map([(vec![9; 31], tup), (vec![0], list.clone())].into()).unwrap(),
    );
    for (v, n, items) in [
        (empty, 0, 0),
        (zeros, 0, 2),
        (list, 4099, 3),
        (map, 4102, 1),
        (Value::Compo(CompoItem::default()), 0, 1),
    ] {
        assert_eq!(
            (packed_payload_bytes(&v), packed_item_count(&v)),
            (n, items)
        );
    }
}

fn address(n: u8) -> Address {
    let mut bytes = [n; Address::SIZE];
    bytes[0] = 0;
    Address::from(bytes)
}

#[test]
fn value_append_preserves_existing_prefix_and_storage_rules() {
    use Value::*;
    for value in [
        Nil,
        Bool(false),
        Bool(true),
        U8(7),
        U16(256),
        U32(65536),
        U64(81),
        U128(u128::MAX),
        Address(address(9)),
        Bytes(vec![]),
        Bytes(vec![9; 65534]),
    ] {
        let mut expected = vec![value.ty_num()];
        if let Bytes(b) = &value {
            expected.extend_from_slice(&(b.len() as u16).to_be_bytes());
        }
        expected.extend_from_slice(&value.scalar_bytes().unwrap());
        assert_eq!(value.size(), expected.len());
        assert_eq!(value.encode(), expected);
        assert_eq!(value.encode_storage().unwrap(), expected);
        let mut out = vec![0x11, 0x22];
        value.encode_to(&mut out);
        assert_eq!(&out[..2], &[0x11, 0x22]);
        assert_eq!(&out[2..], expected);
        assert_eq!(
            Value::decode(
                &expected,
                hvm_address::VmPolicy::bind_versions(
                    chain_policy::ChainPolicy::from_bits(
                        35,
                        chain_policy::Signer::ReservedLow32(0)
                    )
                    .unwrap(),
                    1,
                    5
                )
                .unwrap()
                .context()
            )
            .unwrap(),
            (value, expected.len())
        );
    }
    let too_long = Bytes(vec![0; 65535]);
    assert_eq!(too_long.size(), 65538);
    let handle = Value::handle(1u32);
    assert!(handle.encode_storage().is_err());
    for value in [too_long, handle] {
        let mut out = vec![42];
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || value.encode_to(&mut out)
        ))
        .is_err());
        assert_eq!(out, vec![42]);
    }
}

#[test]
fn role_derivation_nested_validation_and_casts_are_chain_local() {
    use vmwire::rt::{create_scriptmh_addr, ContractAddress};
    let a = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(0x380, chain_policy::Signer::ReservedLow32(7))
            .unwrap(),
        8,
        9,
    )
    .unwrap();
    let b = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(0x380, chain_policy::Signer::ReservedLow32(7))
            .unwrap(),
        9,
        8,
    )
    .unwrap();
    let c =
        ContractAddress::calculate(&Address::from([7; 21]), &field::Uint4::from(1), &a).unwrap();
    assert_eq!(c.version(), 8);
    assert_eq!(create_scriptmh_addr([7; 20], &a).unwrap().version(), 9);
    assert_eq!(create_scriptmh_addr([7; 20], &b).unwrap().version(), 8);
    assert!(c.validate(b.context()).is_err());
    assert!(ContractAddress::decode(&c.encode(), b.context()).is_err());
    assert!(Value::Bytes(vec![8; 21]).cast_addr(&a).is_ok());
    assert!(Value::Bytes(vec![0; 21]).cast_addr(&a).is_err());
    assert!(Value::Address(Address::default()).cast_addr(&a).is_err());
}

#[test]
fn type_from_address_requires_exact_length() {
    use vmwire::rt::{ItrErrCode, ValueTy};
    use vmwire::{ChainPolicy, Signer};

    let policy = ChainPolicy::from_bits(1, Signer::Version(0)).unwrap();
    let decode = |len| Value::type_from(ValueTy::Address, vec![0; len], &policy);
    assert!(matches!(decode(Address::SIZE), Ok(Value::Address(_))));
    for len in [Address::SIZE - 1, Address::SIZE + 1, Address::SIZE * 2] {
        assert_eq!(decode(len).unwrap_err().0, ItrErrCode::CastParamFail);
    }
}
