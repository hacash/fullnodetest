use super::*;
use crate::testutil::{contract, dummy_sign, privkey};
use sys::codes;

#[test]
fn gas_meter_exhaustion() {
    let mut g = GasMeter::new(10);
    assert_eq!(g.used(), 0);
    assert_eq!(g.remaining(), 10);
    g.charge(4).unwrap();
    assert_eq!(g.used(), 4);
    assert_eq!(g.remaining(), 6);
    let e = g.charge(7).unwrap_err();
    assert!(e.is(codes::OUT_OF_GAS), "got {:?}", e);
    assert_eq!(g.used(), 4, "rejected charge is not applied");
}

#[test]
fn check_sign_toy_rule() {
    let mut ctx = TestContext::new(crate::test_policy());
    let addr = privkey(2);
    assert!(ctx.check_sign(&addr).is_err(), "no signature configured");
    ctx.sign = Some(dummy_sign());
    assert!(
        ctx.check_sign(&addr).is_ok(),
        "a configured record is accepted"
    );
    assert!(
        ctx.check_sign_data(&addr).is_ok(),
        "check_sign_data defaults to check_sign"
    );
    ctx.sign = None;
    assert!(ctx.check_sign_data(&addr).is_err());
}

/// TEX side table: Top-only write entry.
#[test]
fn tex_table_top_only() {
    let mut ctx = TestContext::new(crate::test_policy());
    // Default origin is Top: writable.
    ctx.tex_ledger_mut_top().unwrap().zhu = 7;
    assert_eq!(ctx.tex.zhu, 7);
    // Non-Top origins are rejected.
    for from in [ExecFrom::Ast, ExecFrom::Call] {
        ctx.set_exec_from(from);
        let e = ctx.tex_ledger_mut_top().unwrap_err();
        assert!(e.is(codes::LEDGER_RULE), "got {:?}", e);
        assert!(e.msg.contains("only allowed in TOP"), "got {}", e.msg);
    }
    ctx.set_exec_from(ExecFrom::Top);
    assert_eq!(ctx.tex_ledger_mut_top().unwrap().zhu, 7);
}

/// Real ECDSA bundle-signature roundtrip through the trait default:
/// the derived address must match and the ECDSA must verify; a foreign
/// address or tampered signature fails; Sync mode skips.
#[test]
fn check_bundle_sign_real_roundtrip() {
    use crate::testutil::account_sign;

    let mut ctx = TestContext::new(crate::test_policy());
    let msg = field::Hash::from(sys::calculate_hash(b"bundle message"));
    let (account, sign) = account_sign([7u8; 32], &msg);
    let addr = Address::from(*account.address());

    ctx.check_bundle_sign(&msg, &addr, &sign).unwrap();

    // Foreign address fails.
    let e = ctx.check_bundle_sign(&msg, &privkey(9), &sign).unwrap_err();
    assert!(e.is(codes::LEDGER_RULE), "got {:?}", e);
    assert!(e.msg.contains("signature verification failed"));

    // Tampered signature fails.
    let mut bad = sign.clone();
    let mut sig = bad.signature.into_array();
    sig[0] ^= 0xFF;
    bad.signature = field::Fixed::from(sig);
    assert!(ctx.check_bundle_sign(&msg, &addr, &bad).is_err());

    // A different message fails.
    let other_msg = field::Hash::from(sys::calculate_hash(b"other"));
    assert!(ctx.check_bundle_sign(&other_msg, &addr, &sign).is_err());

    // Sync mode skips (fast-sync trusts the chain).
    ctx.env.mode = ExecMode::Sync;
    ctx.check_bundle_sign(&other_msg, &privkey(9), &sign)
        .unwrap();
    ctx.env.mode = ExecMode::Replay;
    assert!(ctx.check_bundle_sign(&other_msg, &addr, &sign).is_err());
}

/// ExecMode rides the env; defaults keep the strict path.
#[test]
fn env_mode_field() {
    let mut ctx = TestContext::new(crate::test_policy());
    assert_eq!(ctx.env.mode, ExecMode::Rebuild);
    ctx.env.mode = ExecMode::Sync;
    assert_eq!(ctx.env().mode, ExecMode::Sync);
}

#[test]
fn context_state_and_misc() {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.env.tx.addrs.push(contract(7));
    ctx.emit_log("topic.a", &[1, 2]);
    assert_eq!(ctx.logs().len(), 1);
    assert_eq!(ctx.logs()[0].topic, "topic.a");
    assert_eq!(
        ctx.resolve(&field::AddrOrPtr::from_ptr(0)).unwrap(),
        contract(7)
    );
    let e = ctx.resolve(&field::AddrOrPtr::from_ptr(1)).unwrap_err();
    assert!(e.is(codes::NOT_FOUND), "got {:?}", e);
    assert_eq!(ctx.exec_from(), ExecFrom::Top);
    ctx.set_exec_from(ExecFrom::Call);
    assert_eq!(ctx.exec_from(), ExecFrom::Call);

    ctx.layer().set(b"k", vec![1]);
    let cp = ctx.checkpoint();
    ctx.layer().set(b"k", vec![2]);
    ctx.rollback_to(cp).unwrap();
    let v = ctx.layer().get(b"k").unwrap();
    assert_eq!(
        v,
        Some(vec![1]),
        "rollback restores the pre-checkpoint value"
    );
    let _ = TxEnv::new(crate::test_policy());
}
