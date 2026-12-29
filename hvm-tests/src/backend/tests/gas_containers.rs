use super::gas::*;
use super::*;

#[test]
fn container_and_map_byte_charges() {
    // CompoItem::val_size includes map key bytes.
    let mut direct = BTreeMap::new();
    direct.insert(vec![1u8; 20], Value::Bytes(vec![2u8; 21]));
    let c = CompoItem::from_map(direct).unwrap();
    assert_eq!(c.val_size().unwrap(), 41);
    assert_eq!(Value::Compo(c).val_size(), 41);

    let bridge = FakeBridge::new(vec![]);

    // Map INSERT charges key and value bytes separately (20 ->1, 21 ->1)
    // and CLEAR charges the map's full 41-byte size ->2.
    let ctx = &mut fresh_ctx(1_000_000);
    let mut codes = vec![0x59]; // NEWMAP
    codes.extend_from_slice(&pbuf(&[1u8; 20]));
    codes.extend_from_slice(&pbuf(&[2u8; 21]));
    codes.extend_from_slice(&[0x5c, 0x5e, 0xef]); // INSERT CLEAR END
    let rv = run_code(
        ctx,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &codes,
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Nil);
    assert_eq!(
        ctx.runtime.warm.gas.resource, 7,
        "PBUF 1+1 + INSERT bytes(20)+bytes(21)=2 + CLEAR edit(1)=1 + bytes(41)=2"
    );
    assert_eq!(ctx.runtime.warm.gas.compute, 66);

    // APPEND and INSERT on a list charge current container length.
    let ctx2 = &mut fresh_ctx(1_000_000);
    let mut codes2 = vec![0x58]; // NEWLIST
    for v in [0x25u8, 0x26, 0x27] {
        codes2.extend_from_slice(&[v, 0x67]); // P? APPEND
    }
    codes2.extend_from_slice(&[0x20, 0x01, 0x20, 0x04, 0x5c, 0xef]); // PU8 1 PU8 4 INSERT END
    let rv = run_code(
        ctx2,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &codes2,
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Nil);
    assert_eq!(
        ctx2.runtime.warm.gas.resource, 8,
        "APPENDs: edit0+1+1 and bytes1x3 =5; INSERT len3 edit2 + bytes(1)=3"
    );

    // HASKEY charges compo_items_read(container_len): list len 5 ->2.
    let ctx3 = &mut fresh_ctx(1_000_000);
    let mut codes3 = vec![0x58];
    for _ in 0..5 {
        codes3.extend_from_slice(&[0x25, 0x67]); // P1 APPEND
    }
    codes3.extend_from_slice(&[0x24, 0x61, 0xee]); // P0 HASKEY RET
    let rv = run_code(
        ctx3,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &codes3,
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Bool(true));
    assert_eq!(
        ctx3.runtime.warm.gas.resource, 13,
        "5 APPENDs: edits 0+1+1+2+2=6 + bytes5=11; HASKEY read(5)=2"
    );
}

#[test]
fn composite_construction_obeys_runtime_limit() {
    use vmwire::rt::Bytecode::*;

    let bridge = FakeBridge::new(vec![]);
    for (limit, count) in [
        (127, 127u16),
        (127, 128),
        (128, 128),
        (128, 129),
        (160, 128),
        (160, 129),
        (160, 160),
        (160, 161),
    ] {
        let mut cap = SpaceCap::new(0);
        cap.compo_length = limit;
        cap.tuple_length = 161;
        cap.stack_slot = 512;

        let mut append = vec![NEWLIST as u8];
        let mut pack_list = Vec::new();
        let mut pack_map = Vec::new();
        for key in 0..count {
            append.extend([P1 as u8, APPEND as u8]);
            pack_list.push(P1 as u8);
            let [hi, lo] = key.to_be_bytes();
            pack_map.extend([PU16 as u8, hi, lo, P1 as u8]);
        }
        let [hi, lo] = count.to_be_bytes();
        pack_list.extend([PU16 as u8, hi, lo]);
        let mut from_tuple = pack_list.clone();
        from_tuple.extend([PACKTUPLE as u8, TUPLE2LIST as u8]);
        pack_list.push(PACKLIST as u8);
        let [hi, lo] = (count * 2).to_be_bytes();
        pack_map.extend([PU16 as u8, hi, lo, PACKMAP as u8]);
        let mut keys = pack_map.clone();
        keys.push(KEYS as u8);
        let mut values = pack_map.clone();
        values.push(VALUES as u8);

        for (op, mut code) in [
            ("APPEND", append),
            ("PACKLIST", pack_list),
            ("PACKMAP", pack_map),
            ("KEYS", keys),
            ("VALUES", values),
            ("TUPLE2LIST", from_tuple),
        ] {
            code.extend([CLONE as u8, LENGTH as u8, RET as u8]);
            let result = run_code(
                &mut fresh_ctx(1_000_000),
                &bridge,
                cap.clone(),
                GasExtra::default(),
                &code,
                EffectMode::Edit,
                None,
            );
            if usize::from(count) <= limit {
                assert_eq!(
                    result.unwrap(),
                    Value::U32(u32::from(count)),
                    "{op}/{limit}"
                );
            } else {
                assert_eq!(
                    result.unwrap_err().0,
                    ItrErrCode::OutOfCompoLen,
                    "{op}/{limit}"
                );
            }
        }
    }
}

#[test]
fn packmap_charges_stack_items_not_pairs() {
    let ctx = &mut fresh_ctx(1_000_000);
    let bridge = FakeBridge::new(vec![]);
    // 6 stack items = 3 pairs; old CompoItem::pack_map returns m=6
    // (stack items), so compo_items_edit(6)=ceil(6/2)=3.
    let codes = [
        0x25u8, 0x25, 0x26, 0x26, 0x27, 0x27, // P1 P1 P2 P2 P3 P3
        0x20, 0x06, // PU8 6
        0x5b, 0xef, // PACKMAP END
    ];
    let rv = run_code(
        ctx,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &codes,
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Nil);
    assert_eq!(ctx.runtime.warm.gas.resource, 3);
}

#[test]
fn map_compare_fee_includes_keys_and_recursion() {
    let mut a = BTreeMap::new();
    a.insert(b"ab".to_vec(), Value::U8(1));
    let mut b = BTreeMap::new();
    b.insert(b"ab".to_vec(), Value::U8(2));
    let ca = CompoItem::from_map(a).unwrap();
    let cb = CompoItem::from_map(b).unwrap();
    let fee = crate::gas::value_compare_fee(&Value::Compo(ca.clone()), &Value::Compo(cb), 12);
    assert_eq!(fee, 16, "header 12 + key 2 + scalar 1+1");

    let mut c = BTreeMap::new();
    c.insert(b"ac".to_vec(), Value::U8(1));
    let cc = CompoItem::from_map(c).unwrap();
    let missing = crate::gas::value_compare_fee(&Value::Compo(ca.clone()), &Value::Compo(cc), 12);
    assert_eq!(
        missing, 14,
        "header 12 + compared key 2, missing right value"
    );

    assert_eq!(
        crate::gas::value_compare_fee(&Value::Compo(ca.clone()), &Value::Compo(ca), 12),
        12,
        "same object header only"
    );
}
