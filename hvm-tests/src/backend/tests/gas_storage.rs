use super::gas::*;
use super::*;
use vmwire::receipt::VmLog;

#[test]
fn storage_sedit_and_sdel_rebates_do_not_fail() {
    // SEDIT: trim the huge old live credit when replacing a 1200-byte
    // value with U8(1): fee 21*4=84, trimmed 59_000_000/100=590_000.
    let ctx = &mut fresh_ctx(10_000_000);
    let bridge = FakeBridge::new(vec![]);
    put_slot(ctx, b"k", Value::Bytes(vec![7u8; 1200]), 1000);
    let addr = gas_contract_addr();
    let mut codes = pbuf(b"k");
    codes.extend_from_slice(&[0x25, 0x9b, 0xef]); // P1 SEDIT END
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
    assert_eq!(rv, Value::Nil);
    assert_eq!(ctx.runtime.warm.gas.storage, 84);
    assert_eq!(ctx.runtime.warm.gas.resource, 1, "PBUF key stack_copy");
    assert_eq!(ctx.gas.rebated(), 590_000);
    assert_eq!(ctx.gas.used_net(), 0);

    // SDEL: refund = live_credit/100 + storage_key_cost (1024).
    let ctx2 = &mut fresh_ctx(10_000_000);
    put_slot(ctx2, b"d", Value::U8(7), 100);
    let mut codes2 = pbuf(b"d");
    codes2.extend_from_slice(&[0x9c, 0xef]); // SDEL END
    let rv = run_code(
        ctx2,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &codes2,
        EffectMode::Edit,
        Some(addr),
    )
    .unwrap();
    assert_eq!(rv, Value::Nil);
    assert_eq!(ctx2.runtime.warm.gas.storage, 0);
    assert_eq!(ctx2.runtime.warm.gas.resource, 1);
    assert_eq!(ctx2.gas.rebated(), 3_124);
    assert_eq!(ctx2.gas.used_net(), 0);
}

#[test]
fn storage_spatch_charges_work_and_rebates() {
    let ctx = &mut fresh_ctx(10_000_000);
    let bridge = FakeBridge::new(vec![]);
    put_slot(ctx, b"p", Value::Bytes(b"hello".to_vec()), 30_000);
    let addr = gas_contract_addr();
    let patch = crate::state::encode_patch_set(&[(0, 5, b"hi")]).unwrap();
    let mut codes = pbuf(b"p");
    codes.extend_from_slice(&pbuf(b"hello"));
    codes.extend_from_slice(&pbuf(&patch));
    codes.extend_from_slice(&[0x9a, 0xee]); // SPATCH RET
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
    assert_eq!(rv, Value::Bytes(sys::sha2_256(b"hi").to_vec()));
    assert_eq!(
        ctx.runtime.warm.gas.resource, 29,
        "3 PBUF stack_copy + 25 + patch_bytes(5+9+2=16)"
    );
    assert_eq!(
        ctx.runtime.warm.gas.storage, 88,
        "new unit 22 * storage_edit_mul 4"
    );
    assert_eq!(ctx.runtime.warm.gas.compute, 116);
    assert_eq!(ctx.gas.rebated(), 90_000);
    assert_eq!(ctx.gas.used(), 233);
    assert_eq!(ctx.gas.used_net(), 0);
}

#[test]
fn storage_sstat_no_surcharge_and_sload_bucket() {
    let ctx = &mut fresh_ctx(1_000_000);
    let bridge = FakeBridge::new(vec![]);
    put_slot(ctx, b"k", Value::Bytes(b"0123456789".to_vec()), 1000);
    let addr = gas_contract_addr();
    let mut codes = pbuf(b"k");
    codes.extend_from_slice(&[0x98, 0x42]); // SSTAT POP
    codes.extend_from_slice(&pbuf(b"k"));
    codes.extend_from_slice(&[0x99, 0xee]); // SLOAD RET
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
    assert_eq!(rv, Value::Bytes(b"0123456789".to_vec()));
    assert_eq!(ctx.runtime.warm.gas.resource, 2, "two PBUF key copies");
    assert_eq!(
        ctx.runtime.warm.gas.storage, 30,
        "only SLOAD's storage_read(10) = 10 + 20; SSTAT adds no surcharge"
    );
}

#[test]
fn status_sput_sget_bucket() {
    let ctx = &mut fresh_ctx(1_000_000);
    let bridge = FakeBridge::new(vec![]);
    let addr = gas_contract_addr();
    let mut codes = pbuf(b"s");
    codes.extend_from_slice(&[0x25, 0x96]); // P1 SPUT
    codes.extend_from_slice(&pbuf(b"s"));
    codes.extend_from_slice(&[0x97, 0xee]); // SGET RET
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
    assert_eq!(rv, Value::U8(1));
    assert_eq!(ctx.runtime.warm.gas.resource, 2);
    assert_eq!(
        ctx.runtime.warm.gas.storage, 72,
        "SPUT status_write(1,1)=64 + SGET status_read(1)=8"
    );
}

#[test]
fn log_cap_cumulative_wire_and_gates() {
    let ctx = &mut fresh_ctx(1_000_000);
    let bridge = FakeBridge::new(vec![]);
    let mut cap = SpaceCap::new(0);
    cap.log_size = 3;
    let codes = [0x25u8, 0x26, 0x90, 0xef]; // P1 P2 LOG1 END
    let expected_addr = ctx.env.tx.main;
    let rv = run_code(
        ctx,
        &bridge,
        cap.clone(),
        GasExtra::default(),
        &codes,
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Nil);
    assert_eq!(ctx.runtime.warm.gas.compute, 71);
    assert_eq!(ctx.runtime.warm.gas.storage, 2, "log_bytes(1+1)");
    assert_eq!(ctx.runtime.warm.log_bytes_total, 2);
    assert_eq!(ctx.logs.len(), 1);
    assert_eq!(ctx.logs[0].topic, vmwire::receipt::LOG_TOPIC);
    let expected_log = field::Encode::encode(
        &VmLog::new(expected_addr, vec![Value::U8(1), Value::U8(2)]).unwrap(),
    );
    assert_eq!(ctx.logs[0].data, expected_log);

    // Same tx/context second entry: cumulative cap 2+2 > 3.
    let e = run_code(
        ctx,
        &bridge,
        cap.clone(),
        GasExtra::default(),
        &codes,
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfLogSize, "{}", e.1);
    assert!(e.1.contains("log bytes limit exceeded: 4 > 3"), "{}", e.1);
    assert_eq!(ctx.runtime.warm.log_bytes_total, 2);
    assert_eq!(ctx.logs.len(), 1);
    // Second entry: P1+P2+failed LOG1 base20 + entry base48 = 70 more;
    // first entry 71 -> 141.
    assert_eq!(ctx.runtime.warm.gas.compute, 141);
    assert_eq!(
        ctx.runtime.warm.gas.storage, 2,
        "failed LOG adds no storage gas"
    );

    // View gate: LOG1 is write-only (InstDisabled) and logs nothing.
    let ctx2 = &mut fresh_ctx(1_000_000);
    let e = run_code(
        ctx2,
        &bridge,
        cap.clone(),
        GasExtra::default(),
        &codes,
        EffectMode::View,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstDisabled, "{}", e.1);
    assert_eq!(ctx2.runtime.warm.log_bytes_total, 0);
    assert!(ctx2.logs.is_empty());
    assert_eq!(
        ctx2.runtime.warm.gas.compute, 70,
        "P1+P2+LOG1 base+entry base"
    );

    // log_size == 0 means logging disabled.
    let ctx3 = &mut fresh_ctx(1_000_000);
    let mut cap0 = SpaceCap::new(0);
    cap0.log_size = 0;
    let e = run_code(
        ctx3,
        &bridge,
        cap0,
        GasExtra::default(),
        &codes,
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfLogSize, "{}", e.1);
    assert!(e.1.contains("logging disabled"), "{}", e.1);
    assert_eq!(ctx3.runtime.warm.log_bytes_total, 0);
}

#[test]
fn sput_validates_before_charging_and_charges_before_address_and_record_checks() {
    use Bytecode::*;
    let bridge = FakeBridge::new(vec![]);
    let gst = GasExtra::default();
    for (key, addr, expected, storage) in [
        (PNIL, Address::default(), ItrErrCode::StorageKeyInvalid, 0),
        (
            P1,
            Address::default(),
            ItrErrCode::StorageError,
            gst.status_write(1, 1),
        ),
        (
            P1,
            gas_contract_addr(),
            ItrErrCode::StorageValSizeErr,
            gst.status_write(1, 1),
        ),
    ] {
        let ctx = &mut fresh_ctx(1_000_000);
        let cap = SpaceCap {
            status_pure_size: 1,
            ..SpaceCap::default()
        };
        let code = [key as u8, P1 as u8, SPUT as u8, END as u8];
        let err =
            run_code(ctx, &bridge, cap, gst, &code, EffectMode::Edit, Some(addr)).unwrap_err();
        assert_eq!(err.0, expected);
        assert_eq!(ctx.runtime.warm.gas.storage, storage);
    }
}
