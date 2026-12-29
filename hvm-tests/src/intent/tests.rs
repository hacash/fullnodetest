use super::*;
use crate::rt::SpaceCap;
use Value::*;

fn fixture() -> (IntentRuntime, ContractAddress, usize) {
    let owner =
        ContractAddress::from_addr(crate::testutil::contract(1), &crate::test_address_policy())
            .unwrap();
    let mut limits = IntentRuntimeLimits::from_space_cap(&SpaceCap::default());
    limits.keys_per_intent = 3;
    let mut rt = IntentRuntime::new(limits);
    let id = rt.create(owner, vec![1]).unwrap();
    rt.put_many(&owner, id, vec![(U8(3), U8(30)), (U16(1), U8(10))])
        .unwrap();
    (rt, owner, id)
}

#[test]
fn batch_preflight_keeps_error_order_and_never_partially_mutates() {
    let (mut rt, owner, id) = fixture();
    let keys = [U8(1), U8(2)];
    assert_eq!(
        rt.take_many(&owner, id, &keys).unwrap_err().0,
        ItrErrCode::IntentMissingKey
    );
    assert_eq!(
        rt.take_map(&owner, id, &keys).unwrap_err().0,
        ItrErrCode::IntentMissingKey
    );
    assert_eq!(
        rt.del_many(&owner, id, &keys).unwrap_err().0,
        ItrErrCode::IntentMissingKey
    );
    assert_eq!(
        rt.consume_many(&owner, id, &keys).unwrap_err().0,
        ItrErrCode::IntentMissingKey
    );
    let err = rt
        .take_many(&owner, id + 1, &[U8(2), U16(2), Nil])
        .unwrap_err();
    assert_eq!(err.0, ItrErrCode::IntentDuplicateKey);
    assert_eq!(err.1, "intent take_many duplicate key in batch");
    let err = rt
        .put_many(
            &owner,
            id,
            vec![(U8(1), U8(0)), (U8(2), U8(0)), (U8(4), U8(0))],
        )
        .unwrap_err();
    assert_eq!(err.0, ItrErrCode::IntentKeyLimit);
    let err = rt
        .put_many(&owner, id, vec![(U8(1), U8(0)), (U16(1), Nil)])
        .unwrap_err();
    assert_eq!(err.0, ItrErrCode::IntentBadValue);
    assert_eq!(rt.len(&owner, id).unwrap(), 2);
    let reversed = [Bytes(vec![3]), U32(1)];
    assert_eq!(
        rt.require_many(&owner, id, &reversed).unwrap(),
        vec![U8(30), U8(10)]
    );
    assert_eq!(
        rt.consume_many(&owner, id, &reversed).unwrap(),
        vec![U8(30), U8(10)]
    );
    assert!(!rt.exists(id));
}

#[test]
fn paging_is_byte_ordered_and_start_is_exclusive() {
    let (mut rt, owner, id) = fixture();
    rt.put(&owner, id, U16(256), U8(4)).unwrap();
    assert_eq!(
        rt.keys_page(&owner, id, 0, 2).unwrap(),
        (Some(2), vec![vec![1], vec![1, 0]])
    );
    assert_eq!(
        rt.keys_after(&owner, id, Some(&U8(1)), 1).unwrap(),
        (Some(vec![1, 0]), vec![vec![1, 0]])
    );
    assert_eq!(
        rt.keys_after(&owner, id, Some(&U8(2)), usize::MAX).unwrap(),
        (None, vec![vec![3]])
    );
    assert_eq!(rt.keys_page(&owner, id, 3, 1).unwrap(), (None, vec![]));
    assert_eq!(
        rt.keys_page(&owner, id, 4, 1).unwrap_err().0,
        ItrErrCode::IntentPageCursor
    );
    assert_eq!(
        rt.keys_page(&owner, id, 4, 0).unwrap_err().0,
        ItrErrCode::IntentPageLimit
    );
    assert_eq!(
        rt.keys_after(&owner, id, Some(&U8(3)), 1).unwrap(),
        (None, vec![])
    );
}

#[test]
fn append_keeps_original_on_size_error_and_replace_if_checks_the_expected_value() {
    let (mut rt, owner, id) = fixture();
    let original = Bytes(vec![1; SpaceCap::default().value_size]);
    rt.put(&owner, id, U8(2), original.clone()).unwrap();
    assert_eq!(
        rt.append(&owner, id, U8(2), &Bytes(vec![2])).unwrap_err().0,
        ItrErrCode::IntentSizeLimit
    );
    assert_eq!(
        rt.take_if(&owner, id, U8(2), Bytes(vec![0])).unwrap(),
        (false, original.clone())
    );
    assert!(rt
        .replace_if(&owner, id, U8(2), original, Bytes(vec![1]))
        .unwrap());
    assert_eq!(rt.append(&owner, id, U8(2), &Bytes(vec![2])).unwrap(), 2);
    assert_eq!(rt.take(&owner, id, &U8(2)).unwrap(), Bytes(vec![1, 2]));
}
