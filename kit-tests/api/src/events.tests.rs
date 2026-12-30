#[cfg(test)]
mod history_tests {
    use super::*;
    use api_service::HistoryIndex;
    use base::consensus::LongestHeightForkChoice;
    use engine::receipts::{Features, ReceiptConfig, FEE, LOG, REWARD};
    use leaf::*;

    fn events(index: &Arc<HistoryIndex<LeafChain>>, params: &server::Params) -> Ret<Value> {
        let query = Query(params.clone());
        index.read_history(false, |head, state| {
            let Output::Json(v) =
                scan(&query, head, state, EventProfile::default(), 1 << 20, index)?
            else {
                panic!()
            };
            Ok(v)
        })
    }

    #[test]
    fn event_resume_tracks_original_execution_across_reselection() -> Ret<()> {
        let cfg = ReceiptConfig {
            open_height: 1,
            keep_blocks: 0,
            features: Features::from_groups([FEE, LOG, REWARD]),
        };
        let storage = engine::memstore::MemStorage::with_receipts(Some(cfg));
        let mut c = chain::Chain::<LeafChain>::open(
            engine::Engine::open(LeafEngineConfig::new(), storage)?,
            TestRules::new(),
            TestHooks::new(),
            LongestHeightForkChoice,
        )?;
        let miner = leaf_miner_address();
        let note = |n: u64| note_tx(&leaf_account(1), n as u8, 2, n);
        let p = build_block(
            genesis_ref()?.hash(),
            1,
            10,
            prelude(miner, 10),
            vec![note(10)?],
        );
        c.submit_block(p.bytes(), VALIDATION_TIME)?;
        c.select_head(&p.hash())?;
        c.advance_stable(&p.hash())?;
        let tx = note(20)?;
        let a = build_block(p.hash(), 2, 20, prelude(miner, 20), vec![tx.clone()]);
        let b = build_block(p.hash(), 2, 30, prelude(miner, 30), vec![note(30)?]);
        let shifted = build_block(
            p.hash(),
            2,
            40,
            prelude(miner, 40),
            vec![note(32)?, tx.clone()],
        );
        let moved = build_block(b.hash(), 3, 50, prelude(miner, 50), vec![tx.clone()]);
        for block in [&a, &b, &shifted, &moved] {
            c.submit_block(block.bytes(), VALIDATION_TIME)?;
            c.select_head(&block.hash())?;
        }
        let idx = HistoryIndex::new(c.reader());
        c.select_head(&a.hash())?;
        let first = server::Params::from([
            ("id".into(), tx.id().as_ref().to_hex()),
            ("include".into(), "context".into()),
            ("limit".into(), "1".into()),
        ]);
        let page = events(&idx, &first)?;
        assert_eq!(page["list"][0]["type"], "log");
        let mut next = first.clone();
        next.insert(
            "cursor".into(),
            page["next_cursor"].as_str().unwrap().into(),
        );
        next.insert(
            "resume".into(),
            page["scan"]["resume"].as_str().unwrap().into(),
        );
        let second = events(&idx, &next)?;
        assert_eq!(second["list"][0]["type"], "fee");
        for block in [&moved, &b, &shifted, &p] {
            c.select_head(&block.hash())?;
            assert!(events(&idx, &next).unwrap_err().is("cursor_invalidated"));
        }
        assert!(events(&idx, &first)
            .unwrap_err()
            .is("transaction_not_found"));
        c.select_head(&a.hash())?;
        assert_eq!(events(&idx, &next)?, second);
        Ok(())
    }

    #[test]
    fn repeated_genesis_id_preserves_both_positions_and_confirmation_filter() -> Ret<()> {
        let mut chain = chain::Chain::<LeafChain>::open(
            engine::Engine::open(LeafEngineConfig::new(), engine::memstore::MemStorage::new())?,
            TestRules::new(),
            TestHooks::new(),
            LongestHeightForkChoice,
        )?;
        let genesis = genesis_ref()?;
        let reward = genesis.block().txs[0].clone();
        let id = reward.id().as_ref().to_hex();
        let block = build_block_raw(genesis.hash(), 1, 10, vec![reward]);
        chain.submit_block(block.bytes(), VALIDATION_TIME)?;
        chain.select_head(&block.hash())?;
        let idx = HistoryIndex::new(chain.reader());
        let mut q = server::Params::from([("id".into(), id)]);
        let both = events(&idx, &q)?;
        assert_eq!(both["code"], "ambiguous_transaction");
        assert_eq!(both["heights"], json!([0, 1]));
        q.insert("confirm".into(), "true".into());
        let stable = events(&idx, &q)?;
        assert_eq!(stable["start_height"], 0);
        assert_eq!(stable["available"], false);
        chain.advance_stable(&block.hash())?;
        assert_eq!(events(&idx, &q)?["heights"], json!([0, 1]));
        Ok(())
    }
}
