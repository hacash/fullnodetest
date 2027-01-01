use super::gas::*;
use super::*;

#[test]
fn step_bucket_limits_and_error_paths() {
    let bridge = FakeBridge::new(vec![]);

    // Resource step limit: PBUF 33 bytes -> stack_copy(33)=2 > 1.
    let ctx = &mut fresh_ctx(1_000_000);
    let gst = GasExtra::new(0, i64::MAX, 1, i64::MAX);
    let mut codes = pbuf(&vec![0u8; 33]);
    codes.push(0xef);
    let e = run_code(
        ctx,
        &bridge,
        SpaceCap::new(0),
        gst,
        &codes,
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfGas, "{}", e.1);
    assert!(
        e.1.contains("resource gas limit exceeded: used 2 > limit 1"),
        "{}",
        e.1
    );
    // The failed step's buckets are not committed; entry base (compute)
    // still settles because the settle face succeeds.
    assert_eq!(ctx.runtime.warm.gas.compute, 48);
    assert_eq!(ctx.runtime.warm.gas.resource, 0);

    // Storage step limit: SPUT status_write(1,1)=64 > 1.
    let ctx2 = &mut fresh_ctx(1_000_000);
    let gst2 = GasExtra::new(0, i64::MAX, i64::MAX, 1);
    let addr = gas_contract_addr();
    let mut codes2 = pbuf(b"s");
    codes2.extend_from_slice(&[0x25, 0x96, 0xef]); // P1 SPUT END
    let e = run_code(
        ctx2,
        &bridge,
        SpaceCap::new(0),
        gst2,
        &codes2,
        EffectMode::Edit,
        Some(addr),
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfGas, "{}", e.1);
    assert!(
        e.1.contains("storage gas limit exceeded: used 64 > limit 1"),
        "{}",
        e.1
    );
    assert_eq!(
        ctx2.runtime.warm.gas.compute, 50,
        "PBUF+P1 steps + entry base"
    );
    assert_eq!(ctx2.runtime.warm.gas.resource, 1);
    assert_eq!(ctx2.runtime.warm.gas.storage, 0);

    // Compute limit at entry base: base 48 pushes body 1 to 49 > 40.
    let ctx3 = &mut fresh_ctx(1_000_000);
    let gst3 = GasExtra::new(0, 40, i64::MAX, i64::MAX);
    let e = run_code(
        ctx3,
        &bridge,
        SpaceCap::new(0),
        gst3,
        &[0xef],
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfGas, "{}", e.1);
    assert!(
        e.1.contains("compute gas limit exceeded: used 49 > limit 40"),
        "{}",
        e.1
    );
    assert_eq!(ctx3.runtime.warm.gas.compute, 1);

    // Step compute limit failure keeps the body error primary (fault +
    // fault merge) and appends the settle secondary.
    let ctx4 = &mut fresh_ctx(1_000_000);
    let gst4 = GasExtra::new(0, 3, i64::MAX, i64::MAX);
    let e = run_code(
        ctx4,
        &bridge,
        SpaceCap::new(0),
        gst4,
        &[0x25, 0x26, 0xb0, 0xee], // P1 P2 ADD RET
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfGas, "{}", e.1);
    assert!(
        e.1.contains("compute gas limit exceeded: used 4 > limit 3"),
        "{}",
        e.1
    );
    assert!(e.1.contains("secondary:"), "{}", e.1);
    assert_eq!(ctx4.runtime.warm.gas.compute, 2);
}

#[test]
fn entry_diagnostics_cover_settlement_and_preserve_primary_faults() {
    for (body, expected) in [
        (&[0xef][..], ItrErrCode::OutOfGas),
        (&[0x20, 0xff, 0x25, 0xb0, 0xee][..], ItrErrCode::Arithmetic),
        (&[0x20, 9, 0x24, 0xea, 0xee][..], ItrErrCode::UserAbort),
    ] {
        let ctx = &mut fresh_ctx(16);
        ctx.runtime.diag = Some(Box::default());
        let error = run_code(
            ctx,
            &FakeBridge::new(vec![]),
            SpaceCap::new(0),
            GasExtra::default(),
            body,
            EffectMode::Edit,
            None,
        )
        .unwrap_err();
        assert_eq!(error.0, expected);
        let obs = ctx.runtime.diag.as_mut().unwrap().exit.take().unwrap();
        assert_eq!(obs.code, expected.sys_code());
        assert_eq!(obs.chain.len(), 1);
        assert_eq!(obs.chain[0].code, obs.code);
        assert_eq!(obs.trap.is_some(), expected == ItrErrCode::UserAbort);
        assert!(obs.gas.is_none());
    }
}

#[test]
fn entry_merge_exec_settle_faces() {
    let revert = ItrErr::new(ItrErrCode::ActCallRevert, "biz fail");
    let settle = ItrErr::new(ItrErrCode::OutOfGas, "gas has run out");
    let merged = merge_entry_errors(revert, settle);
    assert_eq!(merged.0, ItrErrCode::OutOfGas);
    assert_eq!(
        merged.1,
        format!(
            "OutOfGas({}): gas has run out | secondary: [revert] ActCallRevert({}): biz fail",
            ItrErrCode::OutOfGas.sys_code(),
            ItrErrCode::ActCallRevert.sys_code()
        )
    );

    let body = ItrErr::new(ItrErrCode::Arithmetic, "bad body");
    let settle = ItrErr::new(ItrErrCode::OutOfGas, "gas has run out");
    let merged = merge_entry_errors(body, settle);
    assert_eq!(merged.0, ItrErrCode::Arithmetic);
    assert_eq!(
        merged.1,
        format!(
            "Arithmetic({}): bad body | secondary: OutOfGas({}): gas has run out",
            ItrErrCode::Arithmetic.sys_code(),
            ItrErrCode::OutOfGas.sys_code()
        )
    );

    let body = ItrErr::new(ItrErrCode::Arithmetic, "bad body");
    let settle = ItrErr::new(ItrErrCode::StateDecodeFailed, "bad state");
    let merged = merge_entry_errors(body, settle);
    assert_eq!(merged.0, ItrErrCode::StateDecodeFailed);
    assert_eq!(
        merged.1,
        format!(
            "StateDecodeFailed({}): bad state | secondary: Arithmetic({}): bad body",
            ItrErrCode::StateDecodeFailed.sys_code(),
            ItrErrCode::Arithmetic.sys_code()
        )
    );
}

#[test]
fn arm_error_step_gas_is_settled() {
    let ctx = &mut fresh_ctx(1_000_000);
    let bridge = FakeBridge::new(vec![]);
    let e = run_code(
        ctx,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &[0x20, 0xff, 0x25, 0xb0, 0xee], // PU8 255 P1 ADD RET
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::Arithmetic, "{}", e.1);
    // PU8(1) + P1(1) + failing ADD base(2) + entry base(48) = 52.
    assert_eq!(ctx.runtime.warm.gas.compute, 52);
    assert_eq!(ctx.gas.used(), 52);
}

#[test]
fn native_return_bytes_are_charged() {
    let bridge = FakeBridge::new(vec![]);

    // NTFUNC sha2: PBUF stack_copy(3)=1 + nt_bytes(raw 3)=1 +
    // nt_bytes(result 32)=2 + catalog gas.
    let ctx = &mut fresh_ctx(1_000_000);
    let sha = [0x22u8, 3, b'a', b'b', b'c', 0x0a, 0x01, 0xee];
    let rv = run_code(
        ctx,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &sha,
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Bytes(sys::sha2_256(b"abc").to_vec()));
    assert_eq!(
        ctx.runtime.warm.gas.resource,
        4 + NativeFunc::sha2.gas_of(),
        "PBUF + raw bytes + result bytes + catalog gas"
    );
    assert_eq!(ctx.runtime.warm.gas.compute, 66);

    // NTENV context_address: Address val_size 21 -> nt_bytes(21)=2.
    let ctx2 = &mut fresh_ctx(1_000_000);
    let main_addr = {
        let mut raw = [0u8; Address::SIZE];
        raw[0] = 1u8;
        raw[1] = 9;
        Address::from(raw)
    };
    ctx2.env.tx.main = main_addr;
    let rv = run_code(
        ctx2,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &[0x08, 0x01, 0xee],
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Address(main_addr));
    assert_eq!(
        ctx2.runtime.warm.gas.resource,
        NativeEnv::context_address.gas_of() + 2
    );
    assert_eq!(ctx2.runtime.warm.gas.compute, 65);

    // NTCTL memory_init: catalog + key write + value write + key cost,
    // then finish_ntcall adds nt_bytes(result Bool(true) val_size 1)=1.
    let ctx3 = &mut fresh_ctx(1_000_000);
    let rv = run_code(
        ctx3,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &[0x20, 0x01, 0x09, 0x51, 0xee],
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Bool(true));
    assert_eq!(
        ctx3.runtime.warm.gas.resource,
        NativeCtl::memory_init.gas_of() + 23,
        "catalog + stack_write(1) + stack_write(1) + memory_key_cost(20) + nt_bytes(1)"
    );
    assert_eq!(ctx3.runtime.warm.gas.compute, 66);
}

#[test]
fn direct_and_step_charges_preserve_distinct_failure_order() {
    use crate::gas::{charge_and_commit_buckets, settle_step, StepGas};

    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let gst = GasExtra::new(0, 1, i64::MAX, i64::MAX);
    host.gst = gst;
    host.runtime.warm.gas.resource = i64::MAX;
    let before = host.runtime.warm.gas;

    // Compute exceeds the limit and adding to resource overflows.
    let direct = charge_and_commit_buckets(&mut host.entry(), 2, 1, 0).unwrap_err();
    assert_eq!(direct.0, ItrErrCode::OutOfGas);
    assert_eq!(direct.1, "compute gas limit exceeded: used 2 > limit 1");
    let mut step = StepGas::new(2);
    step.resource(1);
    let error = settle_step(&mut host.entry(), &step, &gst).unwrap_err();
    assert_eq!(error.0, ItrErrCode::OutOfGas);
    assert_eq!(error.1, "gas use overflow");
    assert_eq!(host.runtime.warm.gas, before);
    assert_eq!(host.ctx.gas.used(), 0);
}

#[test]
fn only_steps_apply_rebates_and_buckets_commit_after_rebate() {
    use crate::gas::{charge_and_commit_buckets, settle_step, GasBuckets, StepGas};
    use base::context::GasMeter;

    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let gst = host.gst;
    host.ctx.gas = GasMeter::unstarted();
    charge_and_commit_buckets(&mut host.entry(), 0, 0, 0).unwrap();
    let err = settle_step(&mut host.entry(), &StepGas::new(0), &gst).unwrap_err();
    assert_eq!(err.0, ItrErrCode::GasError);
    assert_eq!(err.1, "gas not initialized");

    host.ctx.gas = GasMeter::new(10);
    host.ctx.gas.rebate(i64::MAX).unwrap();
    let mut step = StepGas::new(3);
    step.rebate_add(1).unwrap();
    let err = settle_step(&mut host.entry(), &step, &gst).unwrap_err();
    assert_eq!(err.0, ItrErrCode::GasError);
    assert_eq!(err.1, "gas refund overflow");
    assert_eq!(host.ctx.gas.used(), 3);
    assert_eq!(host.ctx.gas.rebated(), i64::MAX);
    assert_eq!(host.runtime.warm.gas, GasBuckets::default());
}
