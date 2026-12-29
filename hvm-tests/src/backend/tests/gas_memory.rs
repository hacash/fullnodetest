use super::gas::*;
use super::*;

#[test]
fn global_map_gput_gget_gas_and_gates() {
    let bridge = FakeBridge::new(vec![]);

    // GPUT first key pays stack_write(k=1)+stack_write(v=3)+global_key_cost(32);
    // update pays only writes; GGET pays stack_copy(dup_size=3)=1.
    let ctx = &mut fresh_ctx(1_000_000);
    let mut codes = pbuf(b"g");
    codes.extend_from_slice(&pbuf(b"abc"));
    codes.push(0x70); // GPUT
    codes.extend_from_slice(&pbuf(b"g"));
    codes.extend_from_slice(&pbuf(b"def"));
    codes.push(0x70); // GPUT
    codes.extend_from_slice(&pbuf(b"g"));
    codes.extend_from_slice(&[0x71, 0xee]); // GGET RET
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
    assert_eq!(rv, Value::Bytes(b"def".to_vec()));
    assert_eq!(
        ctx.runtime.warm.gas.resource, 42,
        "5 PBUF copies=5 + GPUT1 34 + GPUT2 2 + GGET copy=1"
    );

    // Write gate: GPUT in View is InstDisabled.
    let ctx2 = &mut fresh_ctx(1_000_000);
    let mut view_codes = pbuf(b"g");
    view_codes.extend_from_slice(&pbuf(b"abc"));
    view_codes.extend_from_slice(&[0x70, 0xef]);
    let e = run_code(
        ctx2,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &view_codes,
        EffectMode::View,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstDisabled, "{}", e.1);

    // Read gate: GGET in Pure is InstDisabled.
    let ctx3 = &mut fresh_ctx(1_000_000);
    let e = run_code(
        ctx3,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &[0x22, 0x01, b'g', 0x71, 0xee],
        EffectMode::Pure,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstDisabled, "{}", e.1);
}

#[test]
fn memory_map_mput_mget_monce_mpatch_gas() {
    let bridge = FakeBridge::new(vec![]);
    let addr = gas_contract_addr();

    // MPUT first key pays memory_key_cost(20); update does not; MGET
    // pays stack_copy(3)=1.
    let ctx = &mut fresh_ctx(1_000_000);
    let mut codes = pbuf(b"m");
    codes.extend_from_slice(&pbuf(b"abc"));
    codes.push(0x72); // MPUT
    codes.extend_from_slice(&pbuf(b"m"));
    codes.extend_from_slice(&pbuf(b"def"));
    codes.push(0x72); // MPUT
    codes.extend_from_slice(&pbuf(b"m"));
    codes.extend_from_slice(&[0x73, 0xee]); // MGET RET
    let rv = run_code(
        ctx,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &codes,
        EffectMode::Edit,
        Some(addr),
    )
    .unwrap();
    assert_eq!(rv, Value::Bytes(b"def".to_vec()));
    assert_eq!(
        ctx.runtime.warm.gas.resource, 30,
        "5 PBUF copies + MPUT1 22 + MPUT2 2 + MGET copy 1"
    );

    // MONCE duplicate rejects before its own gas, but the arm's base
    // compute gas is still settled.
    let ctx2 = &mut fresh_ctx(1_000_000);
    let mut once = pbuf(b"o");
    once.extend_from_slice(&pbuf(b"abc"));
    once.push(0x74); // MONCE
    once.extend_from_slice(&pbuf(b"o"));
    once.extend_from_slice(&pbuf(b"z"));
    once.extend_from_slice(&[0x74, 0xef]); // MONCE END
    let e = run_code(
        ctx2,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &once,
        EffectMode::Edit,
        Some(addr),
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::MemoryKeyExists, "{}", e.1);
    assert!(
        e.1.contains("memory_once key already initialized"),
        "{}",
        e.1
    );
    assert_eq!(
        ctx2.runtime.warm.gas.resource, 26,
        "first MONCE 22 + four PBUF copies 4; failed MONCE charges no resource"
    );
    assert_eq!(
        ctx2.runtime.warm.gas.compute, 76,
        "body base 6+12+6+12? PBUF/PBUF/MONCE + PBUF/PBUF/failed MONCE + entry 48"
    );

    // MPATCH: write value, then patch hello -> hi. Charges klen(1) +
    // stack_copy(old len 5)=1 + 25 + patch_bytes(5+9+2=16)=26 +
    // stack_write(patched val_size 2)=1; no memory_key_cost.
    let ctx3 = &mut fresh_ctx(1_000_000);
    let patch = crate::state::encode_patch_set(&[(0, 5, b"hi")]).unwrap();
    let mut mcodes = pbuf(b"k");
    mcodes.extend_from_slice(&pbuf(b"hello"));
    mcodes.push(0x72); // MPUT
    mcodes.extend_from_slice(&pbuf(b"k"));
    mcodes.extend_from_slice(&pbuf(b"hello"));
    mcodes.extend_from_slice(&pbuf(&patch));
    mcodes.extend_from_slice(&[0x76, 0xee]); // MPATCH RET
    let rv = run_code(
        ctx3,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &mcodes,
        EffectMode::Edit,
        Some(addr),
    )
    .unwrap();
    assert_eq!(rv, Value::Bytes(sys::sha2_256(b"hi").to_vec()));
    assert_eq!(
        ctx3.runtime.warm.gas.resource, 56,
        "5 PBUF copies=5 + MPUT 22 + MPATCH 29"
    );
}

#[test]
fn heap_write_read_and_uint_gas() {
    let ctx = &mut fresh_ctx(1_000_000);
    let bridge = FakeBridge::new(vec![]);
    let mut codes = vec![0x8f, 0x01]; // HGROW 1 (resource 2)
    codes.push(0x24); // P0
    codes.extend_from_slice(&pbuf(b"abc"));
    codes.push(0x8e); // HWRITE (heap_write 3 =1)
    codes.push(0x24); // P0 start
    codes.push(0x27); // P3 len
    codes.push(0x8d); // HREAD (heap_read 3 =1)
    codes.push(0x42); // POP
    codes.extend_from_slice(&pbuf(b"XY"));
    codes.extend_from_slice(&[0x8c, 0x02]); // HWRITEX off 2 (heap_write 2=1)
    codes.extend_from_slice(&[0x8a, 0x00]); // HREADU mark 0 (heap_read 1=1)
    codes.extend_from_slice(&[0x89, 0x00, 0x00]); // HREADUL mark 0 (heap_read 1=1)
    codes.extend_from_slice(&[0x42, 0xee]); // POP RET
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
    assert_eq!(rv, Value::U8(b'a'));
    assert_eq!(
        ctx.runtime.warm.gas.resource, 9,
        "HGROW 2 + PBUF abc 1 + HWRITE 1 + HREAD 1 + PBUF XY 1 + HWRITEX 1 + HREADU 1 + HREADUL 1"
    );
}

#[test]
fn heap_read_cap_hgrow_limit_and_hwrite_error() {
    let bridge = FakeBridge::new(vec![]);

    // HREAD builds a 5-byte result under value_size 4 -> OutOfValueSize,
    // while still settling the step's heap_read resource gas.
    let ctx = &mut fresh_ctx(1_000_000);
    let mut cap = SpaceCap::new(0);
    cap.value_size = 4;
    let mut codes = vec![0x8f, 0x01]; // HGROW 1
    codes.extend_from_slice(&[0x24, 0x25, 0x8e]); // P0 P1 HWRITE
    codes.extend_from_slice(&[0x24, 0x20, 0x05]); // P0 PU8 5
    codes.extend_from_slice(&[0x8d, 0xef]); // HREAD END
    let e = run_code(
        ctx,
        &bridge,
        cap,
        GasExtra::default(),
        &codes,
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfValueSize, "{}", e.1);
    assert_eq!(
        ctx.runtime.warm.gas.resource, 4,
        "HGROW 2 + HWRITE 1 + failed HREAD's heap_read(5)=1"
    );
    assert_eq!(ctx.runtime.warm.gas.compute, 55);

    // HGROW uses cap.heap_segment as the cumulative limit, not 64.
    let ctx2 = &mut fresh_ctx(1_000_000);
    let mut cap2 = SpaceCap::new(0);
    cap2.heap_segment = 2;
    let e = run_code(
        ctx2,
        &bridge,
        cap2,
        GasExtra::default(),
        &[0x8f, 0x03, 0xef], // HGROW 3 END
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfHeap, "{}", e.1);
    assert!(e.1.contains("out of heap"), "{}", e.1);
    assert_eq!(ctx2.runtime.warm.gas.compute, 49);

    // HWRITE charges heap_write before validating the unallocated heap;
    // value is popped from the top, offset below it.
    let ctx3 = &mut fresh_ctx(1_000_000);
    let e = run_code(
        ctx3,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &[0x24, 0x25, 0x8e, 0xef], // P0 P1 HWRITE END
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::HeapError, "{}", e.1);
    assert!(e.1.contains("write overflow"), "{}", e.1);
    assert_eq!(ctx3.runtime.warm.gas.compute, 51);
    assert_eq!(ctx3.runtime.warm.gas.resource, 1);
}
