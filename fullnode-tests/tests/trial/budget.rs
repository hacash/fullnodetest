use crate::*;

use hvm::budget::{
    init_block_contract_storage_budget, settle_block_contract_storage_budget,
    verify_block_contract_storage_state,
};

#[test]
fn budget_is_a_legacy_noop_without_the_param_section() {
    let mut config = TestEngineConfig::new(AUTHOR);
    config.storage_fee = None;
    let engine = Engine::open(config, MemStorage::new()).unwrap();
    let parent = engine.durable_snapshot();
    let b = block(1, parent.bind().block_hash, []);
    let result = engine
        .execute_block(parent, &b, &engine.cap_strict())
        .unwrap();
    for key in [
        &[KEY_CONTRACT_STORAGE_BUDGET][..],
        BLOCK_BUDGET_START_KEY,
        BLOCK_BUDGET_USED_KEY,
    ] {
        assert_eq!(result.snapshot.get(key).unwrap(), None);
    }
}

#[test]
fn budget_settles_and_verifies_when_configured() {
    let engine = Engine::open(TestEngineConfig::new(AUTHOR), MemStorage::new()).unwrap();
    let mut parent = engine.durable_snapshot();
    for height in [1, 2] {
        let b = block(height, parent.bind().block_hash, []);
        let result = engine
            .execute_block(parent, &b, &engine.cap_strict())
            .unwrap();
        let bytes = result
            .snapshot
            .get(&[KEY_CONTRACT_STORAGE_BUDGET])
            .unwrap()
            .unwrap();
        let (record, used) = ContractStorageBudget::decode(&bytes, ()).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(
            (
                record.remaining_bytes.uint(),
                record.applied_capacity_bytes.uint()
            ),
            (100, 100)
        );
        for key in [BLOCK_BUDGET_START_KEY, BLOCK_BUDGET_USED_KEY] {
            assert_eq!(result.snapshot.get(key).unwrap(), None);
        }
        parent = result.snapshot;
    }
}

#[test]
fn budget_lifecycle_consume_quota_and_tx_rollback() {
    // Direct unit drive of the ported lifecycle over a base LayeredState
    // (old base/src/ledger/contract_storage.rs semantics).
    use base::state::{LayeredState, MemState, StateLayer as _, StateRead as BaseRead};
    let cfg = ContractStorageFeeConfig {
        rule_version: hvm::budget::CONTRACT_STORAGE_RULE_V1,
        target_capacity_blocks: 10,
        curve_steps: 1000,
        period_floor: 10,
        max_block_discount_bytes: 1024,
        store_perm_periods_max: 10_000,
        supplement_schedule: vec![(0, 10)],
    };
    let mut layer = LayeredState::new(Arc::new(MemState::new(
        hacash_params::address_policy().context(),
    )));
    let snap = init_block_contract_storage_budget(&mut layer, &cfg, 5)
        .unwrap()
        .expect("active at height 5");
    assert_eq!(
        snap.remaining_start, 100,
        "missing record starts full (B0 = C)"
    );
    assert_eq!(snap.quota, 100);

    // Consume inside a tx scope; reads see the usage.
    let token = layer.push();
    let snap_tx = read_block_contract_storage_snapshot(&layer, &cfg, 5)
        .unwrap()
        .unwrap();
    let consumed = consume_block_contract_storage_discount(&mut layer, &snap_tx, 60).unwrap();
    assert_eq!(consumed.used_discount, 60);
    // Rollback removes the usage with the scope (old section C2).
    layer.discard_to(token).unwrap();
    let after = read_block_contract_storage_snapshot(&layer, &cfg, 5)
        .unwrap()
        .unwrap();
    assert_eq!(after.used_discount, 0);

    // Quota cap: 60 + 50 > 100 rejects (all-or-nothing).
    let s = read_block_contract_storage_snapshot(&layer, &cfg, 5)
        .unwrap()
        .unwrap();
    consume_block_contract_storage_discount(&mut layer, &s, 60).unwrap();
    let s = read_block_contract_storage_snapshot(&layer, &cfg, 5)
        .unwrap()
        .unwrap();
    assert!(consume_block_contract_storage_discount(&mut layer, &s, 50).is_err());

    // Settlement: B_next = min(C, 100 - 60 + 10) = 50; transients deleted.
    let settlement = settle_block_contract_storage_budget(&mut layer, &cfg, 5)
        .unwrap()
        .expect("settled");
    assert_eq!(settlement.discount_used, 60);
    assert_eq!(settlement.b_next, 50);
    verify_block_contract_storage_state(&layer, &cfg, 5).expect("no leaks");
    assert_eq!(
        (
            BaseRead::get(&layer, BLOCK_BUDGET_START_KEY)
                .unwrap()
                .is_some(),
            BaseRead::get(&layer, BLOCK_BUDGET_USED_KEY)
                .unwrap()
                .is_some()
        ),
        (false, false)
    );

    // A re-installed start key is a leak the verifier must catch.
    layer.set(BLOCK_BUDGET_START_KEY, field::Uint12::from(1u128).encode());
    assert!(verify_block_contract_storage_state(&layer, &cfg, 5).is_err());
    layer.del(BLOCK_BUDGET_START_KEY);

    // Disabled profile: no lifecycle at all.
    let off = ContractStorageFeeConfig::disabled();
    let mut l2 = LayeredState::new(Arc::new(MemState::new(
        hacash_params::address_policy().context(),
    )));
    assert!(init_block_contract_storage_budget(&mut l2, &off, 5)
        .unwrap()
        .is_none());
    assert!(settle_block_contract_storage_budget(&mut l2, &off, 5)
        .unwrap()
        .is_none());
    verify_block_contract_storage_state(&l2, &off, 5).expect("disabled profile verifies");
}

#[test]
fn trusted_execution_rejects_leaked_budget_keys_even_when_settlement_is_disabled() {
    use base::state::{LayeredState, MemState, StateLayer as _};
    let mut config = TestEngineConfig::new(AUTHOR);
    config.storage_fee = Some(ContractStorageFeeConfig::disabled());
    let policy = config.address_policy();
    let shared = config
        .bind_execution(&config.params().unwrap(), &policy)
        .unwrap();
    let mut layer = LayeredState::new(Arc::new(MemState::new(policy.context())));
    shared.end_block(&mut layer, 1, true).unwrap();
    layer.set(BLOCK_BUDGET_START_KEY, field::Uint12::from(1u128).encode());
    for fast in [false, true] {
        let error = shared.end_block(&mut layer, 1, fast).unwrap_err();
        assert!(
            error.msg.contains("transient budget start key leaked"),
            "{error}"
        );
    }
}
