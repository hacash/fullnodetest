use crate::*;

fn logs(receipt: &TxReceipt) -> Vec<base::tx_view::LogEntry> {
    receipt
        .events
        .iter()
        .filter_map(|event| {
            match EventData::decode(event, mainnet::params::address_policy().context()).unwrap() {
                EventData::Log(log) => Some(log),
                _ => None,
            }
        })
        .collect()
}

#[test]
fn sealed_trial_and_block_execution_do_not_reencode_actions_for_digests() {
    let account = Account::create_by_password("cached digest main signer").unwrap();
    let other = Account::create_by_password("cached digest second signer").unwrap();
    let main = Address::from(*account.address());
    let second = Address::from(*other.address());
    let engine = Engine::open(TestEngineConfig::new(main), receipt_storage()).unwrap();
    let parent = engine.durable_snapshot();
    let mut builder = TxBuilder::standard_by(TX_TYPE_2, main, Amount::mei(1), 10).unwrap();
    builder
        .set_addrlist(AddrOrList::from_list(vec![main, second]).unwrap())
        .unwrap();
    builder
        .push_action(Probe {
            id: Uint1::from(CHECK_SIGNERS),
            charge: Uint1::from(0),
        })
        .unwrap();
    builder
        .fill_sign_account(&account, &mainnet::params::address_policy())
        .unwrap();
    builder
        .fill_sign_account(&other, &mainnet::params::address_policy())
        .unwrap();
    let tx = builder
        .finalize(mainnet::params::address_policy().context())
        .unwrap();
    let block = block(1, parent.bind().block_hash, [tx.clone()]);
    assert!(ACTION_ENCODES.replace(0) > 0);

    let mut trial = engine
        .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
        .unwrap();
    let TrialOutcome::Applied(trial_outcome) = trial.try_tx(&tx).unwrap() else {
        panic!("trial must verify both signers and apply the transaction");
    };
    assert_eq!(ACTION_ENCODES.replace(0), 0, "trial encoded an action");
    drop(trial);

    let strict = engine
        .execute_block(Arc::clone(&parent), &block, &engine.cap_strict())
        .unwrap();
    assert_eq!(
        ACTION_ENCODES.replace(0),
        0,
        "strict block encoded an action"
    );
    assert_eq!(block.block().txs[1].id(), tx.id());
    let receipt = &block_receipts(&strict, &block)[1];
    assert!(logs(receipt) == trial_outcome.logs);

    let (chain_id, genesis_hash) = engine.identity();
    let coverage =
        TrustedLinearSource::covering(chain_id, genesis_hash, 1, [block.hash()].into()).unwrap();
    let cap = engine
        .cap_trusted(TrustCred::LinearSource(coverage))
        .unwrap();
    let sync = engine.execute_block(parent, &block, &cap).unwrap();
    assert_eq!(ACTION_ENCODES.get(), 0, "trusted block encoded an action");
    let receipt = &block_receipts(&sync, &block)[1];
    assert!(logs(receipt) == trial_outcome.logs);
    assert_eq!(sync.snapshot.id(), strict.snapshot.id());
}

#[test]
fn successful_transactions_accumulate_and_failed_writes_do_not_leak() {
    let account = Account::create_by_password("execution trial test").unwrap();
    let engine = Engine::open(
        TestEngineConfig::new(Address::from(*account.address())),
        receipt_storage(),
    )
    .unwrap();
    let parent = engine.durable_snapshot();
    let mut trial = engine
        .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
        .unwrap();
    assert_eq!(trial.height(), 1);

    let unsigned = signed_tx(&account, 1, 3, 10, false);
    assert_matches!(
        trial.try_tx(&unsigned).unwrap(),
        TrialOutcome::Rejected(error) if error.msg.contains("signature"),
    );
    let future = signed_tx(&account, 1, 3, 11, true);
    assert_matches!(
        trial.try_tx(&future).unwrap(),
        TrialOutcome::Rejected(error) if error.msg.contains("future"),
    );

    let first = signed_tx(&account, 1, 3, 10, true);
    let failed = signed_tx(&account, 2, 7, 10, true);
    let third = signed_tx(&account, 3, 7, 10, true);
    let TrialOutcome::Applied(first_out) = trial.try_tx(&first).unwrap() else {
        panic!("first transaction should execute");
    };
    assert_matches!(
        trial.try_tx(&first).unwrap(),
        TrialOutcome::Rejected(error) if error.msg.contains("already exists"),
    );
    assert_matches!(
        trial.try_tx(&failed).unwrap(),
        TrialOutcome::Rejected(error) if error.is_fault() && error.msg == "reject after writing state and spending quota",
    );
    let TrialOutcome::Applied(third_out) = trial.try_tx(&third).unwrap() else {
        panic!("failed transaction must leave room for the next candidate");
    };
    let extra = signed_tx(&account, 5, 1, 10, true);
    assert_matches!(
        trial.try_tx(&extra).unwrap(),
        TrialOutcome::Rejected(error) if !error.is_fatal() && error.msg.contains("quota exhausted"),
    );
    let no_charge = signed_tx(&account, 5, 0, 10, true);
    assert_matches!(trial.try_tx(&no_charge).unwrap(), TrialOutcome::Applied(_),);
    drop(trial);

    let block = block(1, parent.bind().block_hash, [first, third]);
    let product = engine
        .execute_block(Arc::clone(&parent), &block, &engine.cap_strict())
        .unwrap();
    for (outcome, receipt) in [first_out, third_out]
        .into_iter()
        .zip(&block_receipts(&product, &block)[1..])
    {
        assert_eq!(outcome.gas_used, 0);
        assert_eq!(outcome.gas_used, receipt.gas_used);
        assert!(logs(receipt) == outcome.logs);
    }
    assert_eq!(product.snapshot.get(&[0xf0, 1]).unwrap(), Some(vec![1]));
    assert_eq!(product.snapshot.get(&[0xf0, 3]).unwrap(), Some(vec![1]));
    assert!(product
        .snapshot
        .get(&[KEY_CONTRACT_STORAGE_BUDGET])
        .unwrap()
        .is_some());
    for key in [
        &[0xf0, 1][..],
        &[0xf0, 2],
        &[0xf0, 3],
        BLOCK_BUDGET_START_KEY,
    ] {
        assert_eq!(parent.get(key).unwrap(), None);
    }
    assert_eq!(engine.durable_snapshot().id(), parent.id());
}

#[test]
fn fatal_execution_invalidates_the_trial() {
    let account = Account::create_by_password("execution trial fatal test").unwrap();
    let engine = Engine::open(
        TestEngineConfig::new(Address::from(*account.address())),
        MemStorage::new(),
    )
    .unwrap();
    let parent = engine.durable_snapshot();
    let fatal = signed_tx(&account, 4, 1, 10, true);
    let regular = signed_tx(&account, 1, 10, 10, true);
    let mut trial = engine
        .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
        .unwrap();
    assert_matches!(trial.try_tx(&fatal), Err(error) if error.is_fatal());
    assert_matches!(
        trial.try_tx(&regular),
        Err(error) if error.is(engine::codes::TRIAL_UNAVAILABLE)
    );

    let mut new_trial = engine
        .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
        .unwrap();
    assert_matches!(new_trial.try_tx(&regular), Ok(TrialOutcome::Applied(_)));
    assert_eq!(parent.get(&[0xf0, 4]).unwrap(), None);
}

#[test]
fn budget_invariants_are_fatal_at_block_start_and_settlement() {
    let account = Account::create_by_password("execution budget invariant test").unwrap();
    let engine = Engine::open(
        TestEngineConfig::new(Address::from(*account.address())),
        MemStorage::new(),
    )
    .unwrap();
    let parent = engine.durable_snapshot();
    let assert_budget_fatal = |error: sys::Error, diagnostic: &str| {
        assert!(error.is_fatal(), "{error:?}");
        assert!(error.is(sys::codes::STATE_DECODE_FAILED), "{error:?}");
        assert!(error.is(hvm::budget::BUDGET_INVARIANT), "{error:?}");
        assert!(error.msg.contains(diagnostic), "{error:?}");
    };

    // A structurally valid record with an unsupported version is fatal at block start.
    let mut corrupt = parent.fork();
    corrupt.set(
        &[KEY_CONTRACT_STORAGE_BUDGET],
        ContractStorageBudget::default().encode(),
    );
    let (corrupt, _) = corrupt.freeze().unwrap();
    let Err(error) = engine.begin_trial(Arc::clone(&corrupt), Some(AUTHOR), 10) else {
        panic!("trial started with an unsupported budget record");
    };
    assert_budget_fatal(error, "unsupported budget state version");
    let cap = engine.cap_strict();
    let empty = block(1, parent.bind().block_hash, []);
    let Err(error) = engine.execute_block(corrupt, &empty, &cap) else {
        panic!("block executed with an unsupported budget record");
    };
    assert_budget_fatal(error, "unsupported budget state version");

    // The test action deletes a transient key after the last valid budget read.
    let broken = signed_tx(&account, 6, 1, 10, true);
    let candidate = block(1, parent.bind().block_hash, [broken]);
    let Err(error) = engine.execute_block(Arc::clone(&parent), &candidate, &cap) else {
        panic!("block settled without the budget usage key");
    };
    assert_budget_fatal(error, "budget used key missing");
    assert_eq!(engine.durable_snapshot().id(), parent.id());
}
