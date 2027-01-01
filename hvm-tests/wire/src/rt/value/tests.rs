use super::*;
use crate::rt::{SpaceCap, REF_DUP_SIZE};
use field::{Decode, Encode};
use hvm_address::VmPolicyExt as _;

#[test]
fn source_and_wire_types_round_trip() {
    for value in (0..=u8::MAX).filter_map(|n| ValueTy::build(n).ok()) {
        assert_eq!(ValueTy::from_name(value.name()).unwrap(), value);
    }
    assert!(ValueTy::from_name("u256").is_err());
}

#[test]
fn call_argument_packing_limits() {
    use crate::rt::MAX_FUNC_PARAM_LEN;
    assert_eq!(classify_call_args_len(0).unwrap(), CallArgsPack::Nil);
    assert_eq!(classify_call_args_len(1).unwrap(), CallArgsPack::Raw);
    assert_eq!(
        classify_call_args_len(MAX_FUNC_PARAM_LEN).unwrap(),
        CallArgsPack::Tuple
    );
    let count = MAX_FUNC_PARAM_LEN + 1;
    let err = classify_call_args_len(count).unwrap_err();
    assert_eq!(err.0, ItrErrCode::CastBeFnArgvFail);
}

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; Address::SIZE];
    bytes[0] = 0u8;
    bytes[1] = n;
    Address::from(bytes)
}

/// Storage codec round-trips and matches the old byte layout exactly.
#[test]
fn storage_codec_byte_layout() {
    assert_eq!(Encode::encode(&Nil), vec![0]);
    assert_eq!(Encode::encode(&Bool(true)), vec![1, 1]);
    assert_eq!(Encode::encode(&Bool(false)), vec![1, 0]);
    assert_eq!(Encode::encode(&U8(7)), vec![2, 7]);
    assert_eq!(Encode::encode(&U64(7)), vec![5, 0, 0, 0, 0, 0, 0, 0, 7]);
    let big = U128(u128::MAX);
    assert_eq!(Encode::encode(&big), {
        let mut v = vec![6u8];
        v.extend_from_slice(&u128::MAX.to_be_bytes());
        v
    });
    let bs = Bytes(vec![0xde, 0xad]);
    assert_eq!(Encode::encode(&bs), vec![8, 0, 2, 0xde, 0xad]);
    let a = Address(addr(9));
    assert_eq!(Encode::encode(&a)[0], 9);

    for v in [
        Nil,
        Bool(true),
        U8(3),
        U16(300),
        U32(70_000),
        U64(7),
        U128(7),
        bs,
        a,
    ] {
        let (back, used) =
            Value::decode(&Encode::encode(&v), crate::test_address_policy().context()).unwrap();
        assert_eq!(used, Encode::size(&v));
        assert_eq!(back, v);
    }
}

#[test]
fn container_rendering_preserves_the_compo_prefix() {
    let list = Compo(CompoItem::from_list(vec![U8(7)]).unwrap());
    let map = Compo(CompoItem::from_map([(vec![1], U8(7))].into()).unwrap());
    assert_eq!(list.render(), "compo(1)[7u8]");
    assert_eq!(map.render(), "compo(1){0x01:7u8}");
}

/// Container faces never serialize.
#[test]
#[should_panic]
fn tuple_serialize_panics_like_old() {
    let _ = Encode::encode(&Tuple(TupleItem::new(vec![U8(1)]).unwrap()));
}

/// extract_key_bytes: canonical uint keys are width-independent.
#[test]
fn uint_key_bytes_width_independent() {
    assert_eq!(U8(1).extract_key_bytes().unwrap(), vec![1]);
    assert_eq!(U64(1).extract_key_bytes().unwrap(), vec![1]);
    assert_eq!(U8(0).extract_key_bytes().unwrap(), vec![0]);
    assert_eq!(U64(0).extract_key_bytes().unwrap(), vec![0]);
    assert_eq!(U16(258).extract_key_bytes().unwrap(), vec![1, 2]);
}

/// Truthiness rules (old `extract_bool`).
#[test]
fn truthiness_rules() {
    assert!(Bool(true).extract_bool().unwrap());
    assert!(!Nil.extract_bool().unwrap());
    assert!(U8(2).extract_bool().unwrap());
    assert!(!U64(0).extract_bool().unwrap());
    assert!(Bytes(vec![0, 1]).extract_bool().unwrap());
    assert!(!Bytes(vec![0, 0]).extract_bool().unwrap());
    assert!(Compo(CompoItem::new_list()).extract_bool().is_err());
}

/// Handle runtime semantics match the old `Value::Handle` face: pointer
/// identity equality, no scalar/storage view, and never comparable.
#[test]
fn handle_runtime_semantics() {
    let h1 = Value::handle(IntentId(1));
    let h1_alias = h1.clone();
    let h2 = Value::handle(IntentId(1));
    assert_eq!(h1, h1_alias, "same allocation compares equal");
    assert_ne!(h1, h2, "distinct allocations compare unequal");
    assert_eq!(h1.ty(), ValueTy::Handle);
    assert_eq!(h1.render(), "handle");
    assert_eq!(h1.val_size(), REF_DUP_SIZE);
    assert_eq!(h1.dup_size(), REF_DUP_SIZE);
    let err = h1.can_get_size().unwrap_err();
    assert_eq!(err.0, ItrErrCode::ItemNoSize);
    assert!(h1.valid_with_cap(&SpaceCap::new(0)).is_ok());
    assert!(h1.check_tuple_item().is_ok());
    assert!(h1.check_scalar().is_err());
    assert!(h1.extract_bytes().is_err());

    let err = h1.extract_call_data(&SpaceCap::new(0)).unwrap_err();
    assert_eq!(err.0, ItrErrCode::CastBeCallDataFail);
    let err = value_content_eq(&h1, &h1_alias).unwrap_err();
    assert_eq!(err.0, ItrErrCode::Arithmetic);
    let err = h1.encode_storage().unwrap_err();
    assert_eq!(err.0, ItrErrCode::CompoToSerialize);

    let handle = h1.match_handle().expect("handle face");
    assert_eq!(handle.downcast_ref::<IntentId>(), Some(&IntentId(1)));
    assert!(h1.match_handle().unwrap().downcast_ref::<u8>().is_none());
    let same = h1.match_handle().unwrap().clone();
    assert!(h1.match_handle().unwrap().ptr_eq(&same));
}

/// Contract address derivation is deterministic and version-tagged.
#[test]
fn contract_address_calculate() {
    let a = ContractAddress::calculate(
        &addr(1),
        &field::Uint4::from(1),
        &crate::test_address_policy(),
    )
    .unwrap();
    let b = ContractAddress::calculate(
        &addr(1),
        &field::Uint4::from(1),
        &crate::test_address_policy(),
    )
    .unwrap();
    let c = ContractAddress::calculate(
        &addr(2),
        &field::Uint4::from(1),
        &crate::test_address_policy(),
    )
    .unwrap();
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert!(crate::test_address_policy().is_contract(&a.to_addr()));
    let (back, used) =
        ContractAddress::decode(&Encode::encode(&a), crate::test_address_policy().context())
            .unwrap();
    assert_eq!(used, Address::SIZE);
    assert_eq!(back, a);
}

// Bound the wait so a regression cannot hang a test process. Run the
// comparison itself on a separate thread and propagate any assertion panic.
fn check_shared_container(comparison: impl FnOnce() + Send + 'static) {
    let (send, recv) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(comparison));
        let _ = send.send(result);
    });
    let result = recv
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("container comparison did not finish");
    worker.join().unwrap();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

#[test]
fn list_aliases_compare_equal() {
    check_shared_container(|| {
        let list = Compo(CompoItem::from_list(vec![U8(7)]).unwrap());
        assert!(list.content_eq(&list.clone()).unwrap());
    });
}

#[test]
fn map_aliases_compare_equal() {
    check_shared_container(|| {
        let map = Compo(CompoItem::from_map([(vec![1], U8(7))].into()).unwrap());
        assert!(map.content_eq(&map.clone()).unwrap());
    });
}

#[test]
fn distinct_tuples_can_share_a_container() {
    check_shared_container(|| {
        let item = Compo(CompoItem::new_list());
        let lhs = TupleItem::new(vec![item.clone()]).unwrap();
        let rhs = TupleItem::new(vec![item]).unwrap();
        assert!(!lhs.ptr_eq(&rhs));
        assert!(lhs.content_eq(&rhs).unwrap());
    });
}

#[test]
fn distinct_containers_propagate_item_comparison_errors() {
    let item = Value::handle(7u32);
    let lhs = CompoItem::from_list(vec![item.clone()]).unwrap();
    let rhs = CompoItem::from_list(vec![item]).unwrap();
    assert_eq!(lhs.content_eq(&rhs).unwrap_err().0, ItrErrCode::Arithmetic);
}

#[test]
fn comparing_aliases_keeps_the_poisoned_lock_error() {
    let list = CompoItem::new_list();
    let alias = list.clone();
    assert!(std::thread::spawn(move || {
        alias.with_list_mut::<()>(|_| panic!("poison the list mutex"))
    })
    .join()
    .is_err());
    assert_eq!(
        list.content_eq(&list).unwrap_err().0,
        ItrErrCode::CompoOpInvalid
    );
}

#[test]
fn implicit_parameter_cast_domain_keeps_value_checks() {
    let values = [
        Nil,
        Bool(false),
        U8(1),
        U16(1),
        U32(1),
        U64(1),
        U128(1),
        Address(addr(1)),
        Bytes(vec![0; Address::SIZE]),
    ];
    for source in &values {
        for target in values.iter().map(Value::ty) {
            let ty = source.ty();
            let allowed = ty == target
                || (ty.is_uint() && target.is_uint())
                || matches!(
                    (ty, target),
                    (ValueTy::Address, ValueTy::Bytes) | (ValueTy::Bytes, ValueTy::Address)
                );
            assert_eq!(ty.can_cast_param_to(target), allowed);
            let mut value = source.clone();
            assert_eq!(
                value
                    .cast_param(target, &crate::test_address_policy())
                    .is_ok(),
                allowed,
                "{ty:?} -> {target:?}"
            );
            if allowed {
                assert_eq!(value.ty(), target);
            }
        }
    }
    assert!(U16(256)
        .cast_param(ValueTy::U8, &crate::test_address_policy())
        .is_err());
    assert!(Bytes(vec![0; 20])
        .cast_param(ValueTy::Address, &crate::test_address_policy())
        .is_err());
}

#[test]
fn borrowed_and_owned_values_observe_the_same_cap_and_field_limit() {
    let mut cap = SpaceCap {
        value_size: 2,
        ..SpaceCap::default()
    };
    let bytes = Bytes(vec![4, 5]);
    let ptr = bytes.bytes_view(ItrErrCode::BytesHandle).unwrap().as_ptr();
    assert_eq!(
        ptr,
        bytes.key_view(ItrErrCode::MemoryError).unwrap().as_ptr()
    );
    let moved = bytes.into_valid_with_cap(&cap).unwrap();
    assert_eq!(
        ptr,
        moved.bytes_view(ItrErrCode::BytesHandle).unwrap().as_ptr()
    );
    let tuple = Tuple(TupleItem::new(vec![Bytes(vec![0; 3])]).unwrap());
    assert_eq!(tuple.can_get_size().unwrap_err().0, ItrErrCode::ItemNoSize);
    tuple.check_value_cap(&cap).unwrap();
    for (max, size) in [(2, 3), (usize::MAX, u16::MAX as usize)] {
        cap.value_size = max;
        let val = Bytes(vec![0; size]);
        let err = ItrErrCode::OutOfValueSize;
        assert_eq!(val.check_value_cap(&cap).unwrap_err().0, err);
        assert_eq!(val.valid_with_cap(&cap).unwrap_err().0, err);
        assert_eq!(val.into_valid_with_cap(&cap).unwrap_err().0, err);
    }
}

#[test]
fn call_data_checks_item_types_before_total_size_and_keeps_scalar_width() {
    let cap = SpaceCap {
        call_data_size: 3,
        ..SpaceCap::default()
    };
    let list = |items| Compo(CompoItem::from_list(items).unwrap());
    let ec = ItrErrCode::CastBeCallDataFail;
    assert_eq!(
        list(vec![U16(1), Bytes(vec![2])])
            .extract_call_data(&cap)
            .unwrap(),
        vec![0, 1, 2]
    );
    assert_eq!(U16(1).key_view(ec).unwrap().as_ref(), &[1]);
    assert_eq!(
        list(vec![U32(1)]).extract_call_data(&cap).unwrap_err().0,
        ItrErrCode::OutOfValueSize
    );
    for invalid in [
        Nil,
        list(vec![U8(1)]),
        Tuple(TupleItem::new(vec![U8(1)]).unwrap()),
    ] {
        assert_eq!(
            list(vec![U32(1), invalid])
                .extract_call_data(&cap)
                .unwrap_err()
                .0,
            ec
        );
    }
    let map = Compo(CompoItem::from_map(Default::default()).unwrap());
    assert_eq!(map.extract_call_data(&cap).unwrap_err().0, ec);
}

#[test]
fn handle_tuple_only_short_circuits_for_shared_identity() {
    let handle = Value::handle(7u32);
    let tuple = TupleItem::new(vec![handle.clone()]).unwrap();
    let distinct = TupleItem::new(vec![handle]).unwrap();
    assert!(tuple.content_eq(&tuple.clone()).unwrap());
    assert_eq!(
        tuple.content_eq(&distinct).unwrap_err().0,
        ItrErrCode::Arithmetic
    );
}
