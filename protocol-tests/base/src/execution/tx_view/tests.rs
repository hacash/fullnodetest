use super::*;
use sys::codes;

/// Soft meter: charges up to the limit, exhaustion is out_of_gas,
/// charges never shrink (the attempted over-charge is rejected whole).
#[test]
fn gas_meter_soft_exhaustion() {
    let mut g = GasMeter::new(10);
    assert!(g.running());
    assert!(!g.settled());
    assert_eq!(g.used(), 0);
    assert_eq!(g.remaining(), 10);
    g.charge(4).unwrap();
    assert_eq!(g.used(), 4);
    assert_eq!(g.remaining(), 6);
    let e = g.charge(7).unwrap_err();
    assert!(e.is(codes::OUT_OF_GAS), "got {:?}", e);
    assert_eq!(e.msg, "gas has run out");
    assert_eq!(g.used(), 4, "rejected charge leaves the meter untouched");
    assert_eq!(g.remaining(), 6);
    g.charge(6).unwrap();
    assert_eq!(g.remaining(), 0);
    assert_eq!(g.used(), 10);
    assert_eq!(g.used_net(), 10);
}

/// Old error strings: negative charge, uninitialized, settled.
#[test]
fn gas_meter_error_strings() {
    let mut g = GasMeter::unstarted();
    let e = g.charge(1).unwrap_err();
    assert_eq!(e.msg, "gas not initialized");
    let e = g.charge(-1).unwrap_err();
    assert_eq!(e.msg, "gas cost invalid");
    g.initialize(10).unwrap();
    let e = g.initialize(10).unwrap_err();
    assert_eq!(e.msg, "gas already initialized");
    g.charge(3).unwrap();
    g.rebate(2).unwrap();
    assert_eq!(g.used(), 3);
    assert_eq!(g.used_net(), 1);
    assert_eq!(g.settle().unwrap(), 1);
    assert!(g.settled());
    let e = g.charge(1).unwrap_err();
    assert_eq!(e.msg, "gas already settled");
    let e = g.settle().unwrap_err();
    assert_eq!(e.msg, "gas already settled");
    let e = g.rebate(-1).unwrap_err();
    assert_eq!(e.msg, "gas refund invalid");
}

/// Zero budget initialization is invalid; settle on an unstarted meter
/// is "gas not initialized"; rebate overflow is a fault-grade error.
#[test]
fn gas_meter_initialize_and_settle_edges() {
    let mut g = GasMeter::unstarted();
    let e = g.initialize(0).unwrap_err();
    assert_eq!(e.msg, "gas budget invalid");
    let e = g.settle().unwrap_err();
    assert_eq!(e.msg, "gas not initialized");
    g.initialize(5).unwrap();
    g.charge(5).unwrap();
    g.rebate(1).unwrap();
    g.rebate(i64::MAX).unwrap_err();
    assert_eq!(g.rebated(), 1, "failed rebate leaves the counter");
    assert_eq!(g.settle().unwrap(), 4);
}

/// AST revert law: restore_rebated rolls the rebate back and keeps
/// `used` charged.
#[test]
fn gas_meter_ast_revert_restores_rebates_only() {
    let mut g = GasMeter::new(100);
    g.charge(30).unwrap();
    g.rebate(10).unwrap();
    let cp = g.rebated_checkpoint();
    g.charge(20).unwrap();
    g.rebate(5).unwrap();
    assert_eq!(g.used_net(), 35);
    g.restore_rebated(cp);
    assert_eq!(g.used(), 50, "charged gas stays charged");
    assert_eq!(g.rebated(), 10);
    assert_eq!(g.used_net(), 40);
}

/// ExecMode defaults and Env/TxEnv default shapes.
#[test]
fn env_default_shape() {
    let env = Env::new(crate::test_policy());
    assert_eq!(env.mode, ExecMode::Rebuild);
    assert_eq!(env.tx.ty, 1);
    assert!(env.tx.fee.is_zero());
    assert_eq!(env.tx.addrs.len(), 0);
    assert!(crate::test_policy().is_signer(&env.tx.main));
    // D10: block-level facts default to an absent author and a zero
    // hash outside a block context.
    assert_eq!(env.block_hash, Hash::default());
    assert_eq!(env.block_author, None);
}
