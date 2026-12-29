use crate::*;

// --- 1. the section-6.3 order: receipts, fee settlement, state effects ----

#[test]
fn block_execution_order_fee_settlement_and_receipts() {
    let rules = TestRules::new();
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();
    let parent_id = parent.id();
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let hooks = TestHooks::new();

    let ts = 10u64;
    let t1 = transfer_tx(&leaf_account(1), &bob(), 100, 2, ts).unwrap();
    let t2 = transfer_tx(&leaf_account(1), &carol(), 50, 3, ts).unwrap();
    let block = build_block(
        genesis_view.hash(),
        1,
        ts,
        prelude(miner(), ts),
        vec![t1, t2],
    );
    let hash = block.hash();

    let product = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent,
        &history,
        &rules,
        &hooks,
    )
    .expect("block 1 executes");

    let receipts = product.step.receipts().expect("block receipts enabled");
    assert_eq!(receipts.block_hash, hash);
    assert_eq!(receipts.transactions.len(), block.block().txs.len());
    assert!(
        !receipts.transactions[0].events.iter().any(|event| matches!(
            EventData::decode(event, eng.address_policy().context()).unwrap(),
            EventData::Fee { .. }
        ))
    );
    for (receipt, fee) in receipts.transactions[1..].iter().zip([2, 3]) {
        assert!(receipt.events.iter().any(|event| matches!(
            &EventData::decode(event,eng.address_policy().context()).unwrap(),
            EventData::Fee { payer, paid, .. }
                if *payer == alice() && paid.to_fin_string() == Amount::zhu(fee).to_fin_string()
        )));
    }

    // The deterministic rules ran EXACTLY once each (ASERT exactly once).
    assert_eq!(rules.calls(), (1, 1, 1));

    let balance = |snapshot: &Arc<dyn engine::state::StateSnapshot>, address: Address| {
        balance_at(snapshot, &address).unwrap().to_fin_string()
    };
    for features in [
        None,
        Some(Features::from_groups(DEFAULT_FEATURES.iter().copied())),
    ] {
        let comparison_store =
            leaf::TestStorage::with_receipts(features.clone().map(|features| ReceiptConfig {
                open_height: 1,
                keep_blocks: 0,
                features,
            }));
        let comparison_engine =
            engine::Engine::open(LeafEngineConfig::new(), comparison_store).unwrap();
        let comparison = comparison_engine
            .execute_block(
                comparison_engine.durable_snapshot(),
                &block,
                &comparison_engine.cap_strict(),
            )
            .unwrap();
        assert_eq!(
            comparison
                .step
                .receipts()
                .map(|receipts| receipts.features.clone()),
            features
        );
        assert_eq!(
            comparison.step.delta().delta_bytes(),
            product.step.delta().delta_bytes()
        );
        assert_eq!(comparison.child_id, product.child_id);
        // Sender debit includes the two transfer amounts and both fees.
        // The miner credit includes the reward and the two credited fees.
        for address in [alice(), miner()] {
            assert_eq!(
                balance(&comparison.snapshot, address),
                balance(&product.snapshot, address)
            );
        }
    }

    // Child bind + version identity.
    assert_eq!(product.height, 1);
    assert_eq!(product.block_hash, hash);
    assert_eq!(product.snapshot.bind().height, 1);
    assert_eq!(product.snapshot.bind().block_hash, hash);
    assert_eq!(product.child_id, product.step.child());
    assert_eq!(product.step.parent(), parent_id);
    product.step.verify_child().expect("version step verifies");

    // Commit and check the settled balances (fee_got -> the prelude's
    // fee receiver, the miner).
    let child = commit_product(&storage, product).expect("commit block 1");
    assert_eq!(child.bind().height, 1);
    let total_fees = Amount::zhu(2 + 3);
    // Balances compare by fin string: a computed Amount and a constructed
    // literal can carry different (equivalent) encodings.
    let amt = |a: Amount| a.to_fin_string();
    assert_eq!(
        amt(balance_at(&child, &alice()).unwrap()),
        amt(Amount::zhu(10_000_000 - 100 - 2 - 50 - 3)),
        "alice pays two transfers plus fees"
    );
    assert_eq!(
        amt(balance_at(&child, &bob()).unwrap()),
        amt(Amount::zhu(5_000_000 + 100))
    );
    // Carol is an unfunded recipient: she holds exactly what she received.
    assert_eq!(
        amt(balance_at(&child, &carol()).unwrap()),
        amt(Amount::zhu(50))
    );
    assert_eq!(
        amt(balance_at(&child, &miner()).unwrap()),
        amt(Amount::mei(1).add_mode_u128(&total_fees).unwrap()),
        "miner receives the reward plus the fee_got sum"
    );

    // The prelude reward rode the §8.7 TxExec leg (counted above: 1 mei
    // for the miner) and the tx-existence keys are marked at the OLD
    // mainnet layout `0x0a ‖ hash` (E-T3 deleted the provisional 0xB5 keys).
    for tx in &block.block().txs[1..] {
        let key = base::corestate::numeric_state_key(0x0a, &tx.id());
        assert!(
            read_at(&child, &key).unwrap().is_some(),
            "tx existence key marked"
        );
    }
}

#[test]
fn replay_protection_rejects_the_same_block_twice() {
    let rules = TestRules::new();
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let hooks = TestHooks::new();

    let ts = 10u64;
    let t1 = transfer_tx(&leaf_account(1), &bob(), 1, 1, ts).unwrap();
    let duplicate_block = build_block(
        genesis_view.hash(),
        1,
        ts,
        prelude(miner(), ts),
        vec![t1.clone(), t1.clone()],
    );
    let checkpoint = storage.checkpoint();
    let Err(err) = eng.execute_block(Arc::clone(&parent), &duplicate_block, &eng.cap_strict())
    else {
        panic!("same-block duplicate must fail the block");
    };
    assert!(
        err.msg.contains("already exists in height 1"),
        "{}",
        err.msg
    );
    let seen_key = base::corestate::numeric_state_key(0x0a, &t1.id());
    assert_eq!(read_at(&parent, &seen_key).unwrap(), None);
    assert_eq!(storage.checkpoint(), checkpoint);

    let (chain_id, genesis_hash) = eng.identity();
    let cred =
        HostReplayCredential::from_pairs(chain_id, genesis_hash, [(1, duplicate_block.hash())])
            .unwrap();
    let cap = eng.cap_trusted(TrustCred::HostReplay(cred)).unwrap();
    let trusted = eng
        .execute_block(Arc::clone(&parent), &duplicate_block, &cap)
        .unwrap();
    assert_eq!(trusted.mode, ExecMode::Sync);
    assert_eq!(trusted.step.receipts().unwrap().transactions.len(), 3);

    let block = build_block(genesis_view.hash(), 1, ts, prelude(miner(), ts), vec![t1]);
    let product = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent,
        &history,
        &rules,
        &hooks,
    )
    .expect("first execution succeeds");
    let child = commit_product(&storage, product).expect("commit");

    // Re-executing the same transactions in the next block hits the
    // tx-existence replay gate (prepare stage, old mark_tx_exist). The
    // prelude credit of the failed block vanishes with its overlay.
    let t2 = transfer_tx(&leaf_account(1), &bob(), 1, 1, ts).unwrap();
    assert_eq!(
        t2.id(),
        block.block().txs[1].id(),
        "identical tx bytes produce the identity hash"
    );
    let block2 = build_block(
        child.bind().block_hash,
        2,
        ts + 10,
        prelude(miner(), ts + 10),
        vec![t2],
    );
    let Err(dup_err) = eng.execute_block(child, &block2, &eng.cap_strict()) else {
        panic!("duplicate tx must fail the block");
    };
    assert!(
        dup_err.msg.contains("already exists"),
        "got {}",
        dup_err.msg
    );
}

#[test]
fn unit_extension_drafts_are_isolated_on_both_exit_paths() {
    let (engine, storage, _) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();
    let caller = leaf_account(91);
    let address = Address::from(*caller.address());
    let tx = transfer_tx(&caller, &bob(), 100, 2, 10).unwrap();
    let credit = Amount::zhu(500);
    let trial = engine
        .begin_trial(parent.clone(), Some(miner()), 10)
        .unwrap();
    let result = trial.with_draft(&tx, 0, Some(credit.clone()), |_, _, _| -> sys::Ret<()> {
        panic!("a zero budget must be rejected before invoking the extension")
    });
    assert_eq!(result.unwrap_err().msg, "simulation gas_max is zero");
    for fail in [false, true] {
        let trial = engine
            .begin_trial(parent.clone(), Some(miner()), 10)
            .unwrap();
        let outcome = trial.with_draft(&tx, 99, Some(credit.clone()), |ledger, gas, ext| {
            let _: &mut () = ext;
            assert!(gas.remaining() > 0);
            assert_eq!(
                base::corestate::hac_check(ledger.layer(), &address, &credit)?,
                credit
            );
            assert!(ledger.layer().get(b"draft-only")?.is_none());
            ledger.layer().set(b"draft-only", vec![1]);
            if fail {
                return Err(sys::err("isolated failure"));
            }
            Ok(())
        });
        assert_eq!(outcome.is_err(), fail);
        assert!(parent.get(b"draft-only").unwrap().is_none());
        assert_eq!(balance_at(&parent, &address).unwrap(), Amount::zero());
    }
}
