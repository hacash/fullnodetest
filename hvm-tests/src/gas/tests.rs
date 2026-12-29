use super::*;

/// Fixed constants survive the port (the patch divisor pins the
/// shared SPATCH/MPATCH byte pricing).
#[test]
fn constants_and_patch_divisor() {
    let gst = GasExtra::default();
    assert_eq!(gst.storege_value_base_size, 20);
    assert_eq!(gst.storage_key_cost, 1024);
    assert_eq!(gst.main_call_base, 48);
    assert_eq!(gst.p2sh_call_base, 64);
    assert_eq!(gst.abst_call_base, 80);
    assert_eq!(gst.patch_bytes(0), 0);
    assert_eq!(gst.patch_bytes(1), 1);
    assert_eq!(gst.patch_bytes(32), 1);
    assert_eq!(gst.patch_bytes(33), 2);
    assert_eq!(gst.status_write(1, 1), 64);
    assert_eq!(gst.storage_read(8), 28);
}

/// Heap grow pricing: exponential head, linear tail.
#[test]
fn heap_grow_pricing() {
    let gst = GasExtra::default();
    assert_eq!(gst.heap_grow_gas(0, 1, 64).unwrap(), 2);
    assert_eq!(gst.heap_grow_gas(0, 3, 64).unwrap(), 2 + 4 + 8);
    assert_eq!(gst.heap_grow_gas(8, 1, 64).unwrap(), 256);
    assert!(
        gst.heap_grow_gas(60, 8, 64).is_err(),
        "over the segment limit"
    );
}

#[test]
fn comparison_fee_preserves_aliases_lengths_and_recursion() {
    use vmwire::rt::{CompoItem, TupleItem, Value, REF_DUP_SIZE};
    let list = |xs| Value::Compo(CompoItem::from_list(xs).unwrap());
    let bytes = || Value::Bytes(vec![7; 1024]);
    let left = list(vec![bytes(), Value::U16(0)]);
    let right = list(vec![Value::Bool(true), bytes()]);
    assert_eq!(value_compare_fee(&left, &left.clone(), 12), 12);
    assert_eq!(value_compare_fee(&left, &list(vec![bytes()]), 12), 12);
    assert_eq!(value_compare_fee(&left, &right, 12), 12 + 2051);
    assert_eq!(value_compare_fee(&left, &right, usize::MAX - 1), usize::MAX);

    let tuple = |a| Value::Tuple(TupleItem::new(vec![a]).unwrap());
    let mixed = list(vec![left.clone(), tuple(bytes())]);
    let other = list(vec![left.clone(), tuple(Value::U8(5))]);
    assert_eq!(value_compare_fee(&mixed, &other, 12), 3 * 12 + 1025);
    assert_eq!(
        value_compare_fee(&mixed, &left, 12),
        12 + 2 * REF_DUP_SIZE + 1026
    );

    let map = |a, b| {
        Value::Compo(
            CompoItem::from_map(
                [(vec![a], left.clone()), (vec![b], bytes())]
                    .into_iter()
                    .collect(),
            )
            .unwrap(),
        )
    };
    // The right side has an extra smaller key. The first left key is still matched.
    assert_eq!(
        value_compare_fee(&map(2, 3), &map(1, 2), 12),
        12 + 2 + REF_DUP_SIZE + 1024
    );
    assert_eq!(value_compare_fee(&map(1, 2), &map(2, 3), 12), 13);
    assert_eq!(
        value_compare_fee(&map(1, 2), &map(1, 2), 12),
        2 * 12 + 2 + 2048
    );
}
