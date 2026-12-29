use crate::*;

#[test]
fn engine_rejects_shrinking_storage_fee_schedule_and_executes_expansion() {
    let store = MemStorage::new();
    let mut invalid = TestEngineConfig::new(AUTHOR);
    invalid.storage_fee.as_mut().unwrap().supplement_schedule = vec![(0, 10), (2, 5)];
    let error = Engine::open(invalid, store.clone()).err().unwrap();
    assert!(error.msg.contains("supplement rate decreases at height 2"));
    assert!(!store.initialized().unwrap());

    let mut valid = TestEngineConfig::new(AUTHOR);
    valid.storage_fee.as_mut().unwrap().supplement_schedule = vec![(0, 10), (2, 20)];
    let engine = Engine::open(valid, store.clone()).unwrap();
    assert!(store.initialized().unwrap());
    let mut parent = engine.durable_snapshot();
    for (height, capacity) in [(1, 100), (2, 200)] {
        let block = block(height, parent.bind().block_hash, []);
        let result = engine
            .execute_block(parent, &block, &engine.cap_strict())
            .unwrap();
        let bytes = result
            .snapshot
            .get(&[KEY_CONTRACT_STORAGE_BUDGET])
            .unwrap()
            .unwrap();
        let (record, _) = ContractStorageBudget::decode(&bytes, ()).unwrap();
        assert_eq!(record.applied_capacity_bytes.uint(), capacity);
        assert_eq!(record.remaining_bytes.uint(), capacity);
        parent = result.snapshot;
    }
}

#[test]
fn conflicting_transaction_size_caps_fail_before_initialization() {
    for (protocol_cap, mint_cap) in [(1024, 2048), (0, 2048), (1024, 0)] {
        let mut config = TestEngineConfig::new(AUTHOR);
        config.protocol.max_tx_size = protocol_cap;
        config.mint.max_tx_size = mint_cap;
        let storage = MemStorage::new();
        let error = Engine::open(config, storage.clone()).err().unwrap();
        assert!(
            error.msg.contains("differs from mint max_tx_size"),
            "{error}"
        );
        assert!(!storage.initialized().unwrap());
    }
}

#[test]
fn matching_transaction_size_caps_apply_at_the_encoded_boundary() {
    let account = Account::create_by_password("transaction size cap").unwrap();
    let tx = signed_tx(&account, 1, 0, 10, true);
    let size = tx.bytes().len();
    for limit in [size, size - 1] {
        let mut config = TestEngineConfig::new(Address::from(*account.address()));
        config.protocol.max_tx_size = limit as u64;
        config.mint.max_tx_size = limit;
        let engine = Engine::open(config, receipt_storage()).unwrap();
        let mut trial = engine
            .begin_trial(engine.durable_snapshot(), Some(AUTHOR), 10)
            .unwrap();
        assert_eq!(engine.precheck_tx(&tx, 1).is_ok(), size == limit);
        assert_eq!(
            matches!(trial.try_tx(&tx).unwrap(), TrialOutcome::Applied(_)),
            size == limit
        );
    }
}

#[test]
fn offered_fee_cap_agrees_in_precheck_trial_and_block() {
    let account = Account::create_by_password("transaction fee cap").unwrap();
    let mut config = TestEngineConfig::new(Address::from(*account.address()));
    config.protocol.max_fee = 2;
    let engine = Engine::open(config, receipt_storage()).unwrap();
    let parent = engine.durable_snapshot();
    // 1.9, 2.0 and 2.1 zhu exercise exact comparisons in the wire amount.
    for (amount, accepted) in [("19:239", true), ("2:240", true), ("21:239", false)] {
        let fee = Amount::from(amount).unwrap();
        let tx = signed_tx_with_fee(&account, 1, 0, 10, true, fee, 0);
        let block = block(1, parent.bind().block_hash, [tx.clone()]);
        let mut trial = engine
            .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
            .unwrap();
        let precheck = engine.precheck_tx(&tx, 1);
        let trial_result = trial.try_tx(&tx).unwrap();
        let block_result = engine.execute_block(Arc::clone(&parent), &block, &engine.cap_strict());
        if accepted {
            assert!(precheck.is_ok());
            assert_matches!(trial_result, TrialOutcome::Applied(_));
            assert!(block_result.is_ok());
        } else {
            let TrialOutcome::Rejected(trial_error) = trial_result else {
                panic!("trial accepted a fee above the cap");
            };
            let (chain_id, genesis_hash) = engine.identity();
            let coverage =
                TrustedLinearSource::covering(chain_id, genesis_hash, 1, [block.hash()].into())
                    .unwrap();
            let cap = engine
                .cap_trusted(TrustCred::LinearSource(coverage))
                .unwrap();
            let sync_result = engine.execute_block(Arc::clone(&parent), &block, &cap);
            for error in [
                precheck.unwrap_err(),
                trial_error,
                block_result.err().unwrap(),
                sync_result.err().unwrap(),
            ] {
                assert!(error.msg.contains("exceeds max 2 zhu"), "{error}");
            }
        }
    }
}

#[test]
fn only_funded_type3_transactions_can_charge_gas() {
    let account = Account::create_by_password("transaction gas initialization").unwrap();
    let main = Address::from(*account.address());
    let mut config = TestEngineConfig::new(main);
    config.protocol.type1_deprecated_after_height = 10;
    let engine = Engine::open(config, receipt_storage()).unwrap();
    let parent = engine.durable_snapshot();
    for (ty, gas_max) in [
        (TX_TYPE_1, 0),
        (TX_TYPE_2, 0),
        (TX_TYPE_1, 1),
        (TX_TYPE_2, 1),
        (TX_TYPE_3, 0),
        (TX_TYPE_3, 1),
    ] {
        let mut builder = TxBuilder::standard_by(ty, main, Amount::mei(1), 10).unwrap();
        builder.set_gas_max(gas_max).unwrap();
        builder
            .push_action(Probe {
                id: Uint1::from(CHECK_GAS_LIMIT),
                charge: Uint1::from(0),
            })
            .unwrap();
        builder
            .fill_sign_account(&account, &mainnet::params::address_policy())
            .unwrap();
        let tx = builder
            .finalize(mainnet::params::address_policy().context())
            .unwrap();
        let candidate = block(1, parent.bind().block_hash, [tx.clone()]);
        let mut trial = engine
            .begin_trial(parent.clone(), Some(AUTHOR), 10)
            .unwrap();
        let result = trial.try_tx(&tx).unwrap();
        let strict = engine.execute_block(parent.clone(), &candidate, &engine.cap_strict());
        if gas_max == 0 || ty != TX_TYPE_3 {
            let expected = if gas_max == 0 {
                "gas not initialized"
            } else {
                "gas_max must be zero"
            };
            assert_matches!(result, TrialOutcome::Rejected(e) if e.msg.contains(expected));
            let error = strict.err().unwrap();
            assert!(error.msg.contains(expected), "{error}");

            // Trusted sync skips the wire check but cannot grant a gas budget.
            let (chain_id, genesis_hash) = engine.identity();
            let coverage =
                TrustedLinearSource::covering(chain_id, genesis_hash, 1, [candidate.hash()].into())
                    .unwrap();
            let cap = engine
                .cap_trusted(TrustCred::LinearSource(coverage))
                .unwrap();
            let sync = engine.execute_block(parent.clone(), &candidate, &cap);
            let error = sync.err().unwrap();
            assert!(error.msg.contains("gas not initialized"), "{error}");
        } else {
            assert_matches!(result, TrialOutcome::Applied(out) if out.gas_used == 21);
            let product = strict.unwrap();
            let receipts = block_receipts(&product, &candidate);
            assert_eq!(receipts[0].gas_used, 0);
            assert_eq!(receipts[1].gas_used, 21);
        }
    }
}

#[test]
fn nonmonotonic_gas_table_uses_same_cap_in_raw_trial_and_block() {
    let account = Account::create_by_password("nonmonotonic gas table").unwrap();
    let mut config = TestEngineConfig::new(Address::from(*account.address()));
    config.protocol.gas_budget_lookup[99] = 20;
    config.protocol.gas_budget_lookup[70] = 100;
    config.protocol.gas_budget_lookup[200] = 3;
    let engine = Engine::open(config, receipt_storage()).unwrap();
    let parent = engine.durable_snapshot();
    // Byte 70 exercises the decoded cap, and byte 200 exercises the index cap.
    for byte in [70, 200] {
        let tx = signed_tx_with_fee(&account, CHECK_GAS_LIMIT, 0, 10, true, Amount::mei(1), byte);
        let block = block(1, parent.bind().block_hash, [tx.clone()]);
        let trial = engine
            .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
            .unwrap();
        let remaining = trial
            .with_draft(&tx, byte, None, |_, gas, _| Ok(gas.remaining()))
            .unwrap();
        assert_eq!(remaining, 20);
        let mut trial = engine
            .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
            .unwrap();
        let TrialOutcome::Rejected(trial_error) = trial.try_tx(&tx).unwrap() else {
            panic!("trial accepted a 21-gas charge on a 20-gas budget");
        };
        let block_error = engine
            .execute_block(Arc::clone(&parent), &block, &engine.cap_strict())
            .err()
            .unwrap();
        assert!(trial_error.msg.contains("gas"), "{trial_error}");
        assert!(block_error.msg.contains(&trial_error.msg), "{block_error}");
    }
}

fn apply_trusted(engine: &Arc<Engine<TestEngineConfig>>, block: TestBlock) -> Ret<usize> {
    use engine::fast_sync::{FastBody, FastCursor};
    let (chain, genesis) = engine.identity();
    let source = TrustedLinearSource::covering(chain, genesis, 1, [block.hash()].into())?;
    let frame = engine.decode_fast(1, block.hash(), FastBody::Import(block.bytes()))?;
    FastCursor::new(engine.clone(), source)?.apply(frame)
}

#[test]
fn trusted_cursor_requires_a_single_prelude() {
    let engine = Engine::open(TestEngineConfig::new(AUTHOR), MemStorage::new()).unwrap();
    let genesis = engine.identity().1;
    let valid = block(1, genesis, []);
    let second = valid.block().txs[0].clone();
    let error = apply_trusted(&engine, block(1, genesis, [second])).unwrap_err();
    assert!(
        error
            .msg
            .contains("prelude transaction cannot appear at index 1"),
        "{error}"
    );
    apply_trusted(&engine, valid).unwrap();
}

#[test]
fn trusted_cursor_caps_required_signers_even_without_attached_signatures() {
    let account = Account::create_by_password("trusted signer cap").unwrap();
    let tx = signed_tx_with_fee(&account, 1, 0, 10, false, Amount::mei(1), 99);
    for limit in [0, 1] {
        let mut config = TestEngineConfig::new(Address::from(*account.address()));
        config.protocol.max_type3_signers = limit;
        let engine = Engine::open(config, MemStorage::new()).unwrap();
        let result = apply_trusted(&engine, block(1, engine.identity().1, [tx.clone()]));
        if limit == 0 {
            let error = result.unwrap_err();
            assert!(
                error.msg.contains("signer count 1 exceeds maximum 0"),
                "{error}"
            );
        } else {
            result.unwrap();
        }
    }
}
