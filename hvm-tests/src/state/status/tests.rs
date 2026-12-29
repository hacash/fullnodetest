use super::*;

/// Wire layout: count(2) + per item `(W1 key, value)`; decode rebuilds
/// the sorted map.
#[test]
fn status_wire_layout() {
    let mut map = StatusMap::default();
    map.set_or_remove(b"beta".to_vec(), Value::U64(7)).unwrap();
    map.set_or_remove(b"alpha".to_vec(), Value::Bytes(vec![9]))
        .unwrap();
    let sto = StatusSto::from_status_map(&map).unwrap();
    let wire = sto.encode();
    // count 2 + ("beta": W1(1+4) + U64(9)) + ("alpha": W1(1+5) + Bytes(1+2+1))
    assert_eq!(wire.len(), 2 + (5 + 9) + (6 + 4));
    let (back, used) = StatusSto::decode(&wire, crate::test_address_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    let back_map = back.to_status_map().unwrap();
    assert_eq!(back_map, map);
    assert_eq!(back_map.get(b"beta"), Value::U64(7));
    assert_eq!(back_map.get(b"missing"), Value::Nil);
}

/// Nil removes; nil values rejected from storage maps.
#[test]
fn nil_semantics() {
    let mut map = StatusMap::default();
    map.set_or_remove(b"k".to_vec(), Value::U8(1)).unwrap();
    assert!(!map.is_empty());
    map.set_or_remove(b"k".to_vec(), Value::Nil).unwrap();
    assert!(map.is_empty());
    // `set_or_remove` accepts any scalar (size caps apply at save time).
    assert!(map
        .set_or_remove(b"x".to_vec(), Value::U128(u128::MAX))
        .is_ok());
}

/// Save bounds: payload over `status_pure_size` rejects.
#[test]
fn save_bounds() {
    let cap = SpaceCap::new(0);
    let mut map = StatusMap::default();
    map.set_or_remove(b"k".to_vec(), Value::Bytes(vec![7u8; 120]))
        .unwrap();
    assert!(
        map.ensure_save_bounds(&cap).is_ok(),
        "payload 1 + 120 fits the 128 budget"
    );
    map.set_or_remove(b"k".to_vec(), Value::Bytes(vec![7u8; 200]))
        .unwrap();
    assert!(
        map.ensure_save_bounds(&cap).is_err(),
        "payload over the 128 budget"
    );
}
