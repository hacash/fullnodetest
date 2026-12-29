use crate::*;

#[test]
fn scoped_trial_preserves_successes_and_discards_rejections_and_the_draft() {
    let storage = MemStorage::new();
    let chain = open(storage.clone(), TestHooks::new());
    let reader = chain.reader();
    let position = reader.head_position().unwrap();
    let codec = reader.codec();
    let author = Some(leaf_miner_address());
    let account = leaf_account(1);
    let tx = codec
        .bind_tx(note_tx(&account, 70, 1, 20).unwrap())
        .unwrap();
    let mut broken = TxBuilder::<Action, DefaultPreludeTx>::standard_by(
        TX_TYPE_3,
        Address::from(*account.address()),
        Amount::zhu(1),
        20,
    )
    .unwrap();
    broken
        .push_action(Action::Note(Note {
            marker: Uint1::from(71),
        }))
        .unwrap();
    broken
        .push_action(Action::SkipProbe(SkipProbe {
            reserved: Uint1::from(0),
        }))
        .unwrap();
    broken.set_gas_max(1).unwrap();
    broken
        .fill_sign_account(
            &account,
            &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
        )
        .unwrap();
    let broken = codec
        .bind_tx(
            broken
                .finalize(
                    chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                        .unwrap()
                        .context(),
                )
                .unwrap(),
        )
        .unwrap();
    let before = storage.checkpoint();

    let result = reader
        .with_head_trial(author, VALIDATION_TIME, |trial| {
            assert_eq!(trial.parent(), position.parent);
            assert_eq!(trial.height(), 1);
            for _ in 0..2 {
                let TrialOutcome::Rejected(reason) = trial.try_tx(&broken)? else {
                    panic!("strict-only failure must reject the whole transaction");
                };
                assert!(reason.to_string().contains("skip-probe"), "{reason}");
            }
            assert!(matches!(trial.try_tx(&tx)?, TrialOutcome::Applied(_)));
            let TrialOutcome::Rejected(reason) = trial.try_tx(&tx)? else {
                panic!("successful transactions must remain visible in this draft");
            };
            assert!(reason.to_string().contains("already exists"), "{reason}");
            Ok(())
        })
        .unwrap();

    assert_eq!(result.position(), position);
    assert_eq!(reader.head_position().unwrap(), position);
    assert_eq!(storage.checkpoint(), before);
    assert!(reader
        .confirmed_transactions(&[tx.id(), broken.id()])
        .unwrap()
        .result
        .is_empty());
    for marker in [70, 71] {
        assert_eq!(
            chain
                .tree()
                .unwrap()
                .read_head(|head| head.get(&note_key(marker)))
                .unwrap(),
            None
        );
    }
    assert!(matches!(
        reader
            .with_head_trial(author, VALIDATION_TIME, |trial| trial.try_tx(&tx))
            .unwrap()
            .result,
        TrialOutcome::Applied(_)
    ));
}

#[test]
fn trial_loses_optimistic_result_on_head_aba_and_root_publication() {
    let mut chain = open(MemStorage::new(), TestHooks::new());
    let genesis = genesis_ref().unwrap();
    let left = block(&genesis, 10, 1);
    let right = block(&genesis, 20, 2);
    submit(&mut chain, &left);
    submit(&mut chain, &right);
    chain.select_head(&left.hash()).unwrap();
    let reader = chain.reader();
    let before = reader.head_position().unwrap();
    let signed = note_tx(&leaf_account(1), 3, 1, 30).unwrap();

    let run = |chain: &mut Chain<LiveChain>, change: fn(&mut Chain<LiveChain>, Hash, Hash)| {
        let reader = chain.reader();
        let tx = reader.codec().bind_tx(signed.clone()).unwrap();
        let (entered, wait_for_trial) = mpsc::channel();
        let (resume, wait_for_writer) = mpsc::channel();
        let task = std::thread::spawn(move || {
            reader.with_head_trial(Some(leaf_miner_address()), VALIDATION_TIME, |trial| {
                let result = trial.try_tx(&tx)?;
                entered.send(()).unwrap();
                wait_for_writer
                    .recv_timeout(Duration::from_secs(3))
                    .unwrap();
                Ok(result)
            })
        });
        wait_for_trial.recv_timeout(Duration::from_secs(3)).unwrap();
        change(chain, left.hash(), right.hash());
        resume.send(()).unwrap();
        task.join().unwrap().unwrap_err()
    };
    let changed = run(&mut chain, |chain, left, right| {
        chain.select_head(&right).unwrap();
        chain.select_head(&left).unwrap();
    });
    assert!(changed.is(chain::codes::READ_HEAD_CHANGED));
    let after_aba = reader.head_position().unwrap();
    assert_eq!(before.parent, after_aba.parent);
    assert!(before.head_epoch < after_aba.head_epoch);
    let changed = run(&mut chain, |chain, left, _| {
        chain.advance_stable(&left).unwrap()
    });
    assert!(changed.is(chain::codes::READ_ROOT_CHANGED));
    assert_eq!(reader.head_position().unwrap(), after_aba);
}

#[test]
fn confirmations_follow_canonical_selection_and_trials_reject_foreign_objects() {
    let mut chain = open(MemStorage::new(), TestHooks::new());
    let genesis = genesis_ref().unwrap();
    let left = block(&genesis, 10, 1);
    let right = block(&genesis, 20, 2);
    let left_tx = left.block().txs[1].id();
    let right_tx = right.block().txs[1].id();
    let reader = chain.reader();
    submit(&mut chain, &left);
    chain.select_head(&left.hash()).unwrap();
    let left_only = reader.confirmed_transactions(&[left_tx, right_tx]).unwrap();
    assert_eq!(left_only.result, vec![left_tx]);
    submit(&mut chain, &right);
    let side_connected = reader.confirmed_transactions(&[left_tx, right_tx]).unwrap();
    assert_eq!(side_connected.position(), left_only.position());
    assert_eq!(side_connected.result, vec![left_tx]);
    chain.select_head(&right.hash()).unwrap();
    let right_only = reader.confirmed_transactions(&[left_tx, right_tx]).unwrap();
    assert!(right_only.head_epoch > left_only.head_epoch);
    assert_eq!(right_only.result, vec![right_tx]);

    let foreign = open(MemStorage::new(), TestHooks::new())
        .codec()
        .bind_tx(note_tx(&leaf_account(1), 3, 1, 30).unwrap())
        .unwrap();
    let failed = reader
        .with_head_trial(Some(leaf_miner_address()), VALIDATION_TIME, |trial| {
            let error = trial.try_tx(&foreign).unwrap_err();
            assert!(error.is("chain_foreign_codec"));
            Ok(())
        })
        .unwrap_err();
    assert!(failed.is("chain_foreign_codec"));
}
