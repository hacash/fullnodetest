struct PendingBlock {
    block: StdBlock,
    coinbase_tx: CoinbaseTx,
    coinbase_nonce: Hash,
    target_hash: Hash,
    mrkl_modify_list: Vec<Hash>,
}

impl TestnetConsensus {

    fn target_hash_for_difficulty(diff: u32) -> Hash {
        let mut target = u32_to_hash(diff);
        for i in (0..target.len()).rev() {
            if target[i] > 0 {
                target[i] -= 1;
                break;
            }
            target[i] = 255;
        }
        Hash::from(target)
    }

    fn increase_nonce(nonce: &mut Hash) -> Rerr {
        let mut bytes = nonce.into_array();
        for i in (0..bytes.len()).rev() {
            let (next, carry) = bytes[i].overflowing_add(1);
            bytes[i] = next;
            if !carry {
                *nonce = Hash::from(bytes);
                return Ok(());
            }
        }
        errf!("coinbase nonce overflow")
    }

    fn update_coinbase_nonce(
        block: &mut StdBlock,
        coinbase_tx: &mut CoinbaseTx,
        nonce: Hash,
        mrkl_modify_list: &[Hash],
    ) -> Rerr {
        coinbase_tx.set_mining_nonce(nonce);
        let cbhx = coinbase_tx.hash();
        let mrklroot = calculate_mrkl_prelude_update(cbhx, mrkl_modify_list);
        block.set_mrklroot(mrklroot);
        Ok(())
    }

    fn create_pending_block(&self, engine: &dyn Engine, txpool: &dyn TxPool) -> Rerr {
        const MAX_ATTEMPTS: usize = 4;
        let mut last_err = String::from("no attempt made");

        for _ in 0..MAX_ATTEMPTS {
            let Some(block_ref) = BlockProducer::build_next_block(&self.inner, engine, txpool)?
            else {

                return errf!("miner not enabled");
            };
            let Some(block) = block_ref.as_any().downcast_ref::<StdBlock>().cloned() else {
                return errf!("next block type is not standard block");
            };
            let Some(coinbase_tx) = block
                .transactions()
                .first()
                .and_then(|tx| tx.as_any().downcast_ref::<CoinbaseTx>())
                .cloned()
            else {
                return errf!("next block coinbase transaction missing");
            };

            let tip_ts = engine.latest_block().timestamp();
            if block.timestamp() < tip_ts {
                last_err = format!("tip timestamp {} not reached by {}", tip_ts, block.timestamp());
                continue;
            }

            let target_hash = Self::target_hash_for_difficulty(block.pow_difficulty());
            let mrkl_modify_list = calculate_mrkl_prelude_modify(&block.transaction_hash_list(true));

            let mut pending = self.miner_pending.lock().unwrap();
            pending.push_front(PendingBlock {
                block,
                coinbase_tx,
                coinbase_nonce: Hash::default(),
                target_hash,
                mrkl_modify_list,
            });
            while pending.len() > 3 {
                pending.pop_back();
            }
            return Ok(());
        }
        errf!("pending block not ready: {}", last_err)
    }

    fn pending_work(&self, engine: &dyn Engine, txpool: &dyn TxPool) -> Ret<MinerPendingWork> {
        let latest = engine.latest_block();
        let latest_height = latest.height();
        let parent_ts = latest.timestamp();
        let stale = |pending: &PendingBlock| {
            pending.block.height() <= latest_height || pending.block.timestamp() < parent_ts
        };

        let need_create = {
            let pending = self.miner_pending.lock().unwrap();
            pending.front().map_or(true, stale)
        };
        if need_create {
            let _guard = self.miner_packing.lock().unwrap();
            let still_need_create = {
                let pending = self.miner_pending.lock().unwrap();
                pending.front().map_or(true, stale)
            };
            if still_need_create {
                self.create_pending_block(engine, txpool)?;
            }
        }

        let mut pending = self.miner_pending.lock().unwrap();
        let Some(stuff) = pending.front_mut() else {
            return errf!("pending block not ready");
        };
        Self::increase_nonce(&mut stuff.coinbase_nonce)?;
        Self::update_coinbase_nonce(
            &mut stuff.block,
            &mut stuff.coinbase_tx,
            stuff.coinbase_nonce,
            &stuff.mrkl_modify_list,
        )?;
        stuff
            .block
            .replace_transaction(0, Arc::new(stuff.coinbase_tx.clone()))?;

        Ok(MinerPendingWork {
            height: stuff.block.height(),
            coinbase_nonce: stuff.coinbase_nonce,
            block_intro: stuff.block.encode_intro(),
            target_hash: stuff.target_hash,
            version: stuff.block.version(),
            prevhash: stuff.block.prev_hash(),
            timestamp: stuff.block.timestamp(),
            transaction_count: stuff.block.transaction_count().saturating_sub(1),
            reward_address: stuff.coinbase_tx.address,
            transaction_body_list: stuff
                .block
                .transactions()
                .iter()
                .map(|tx| tx.encode())
                .collect(),
            coinbase_body: stuff.coinbase_tx.encode(),
            mkrl_modify_list: stuff.mrkl_modify_list.clone(),
        })
    }

    fn success_block(
        &self,
        reg: &dyn base::BinaryCodecs,
        height: u64,
        block_nonce: u32,
        coinbase_nonce: Hash,
    ) -> Ret<BlkPkg> {
        if !mint::ConsensusApi::miner_enabled(&self.inner) {
            return errf!("miner not enabled");
        }
        let (mut block, mut coinbase_tx, target_hash, mrkl_modify_list) = {
            let pending = self.miner_pending.lock().unwrap();
            let Some(stuff) = pending.iter().find(|stuff| stuff.block.height() == height) else {
                return errf!("pending block height {} not found", height);
            };
            (
                stuff.block.clone(),
                stuff.coinbase_tx.clone(),
                stuff.target_hash,
                stuff.mrkl_modify_list.clone(),
            )
        };
        block.set_nonce(block_nonce);
        Self::update_coinbase_nonce(
            &mut block,
            &mut coinbase_tx,
            coinbase_nonce,
            &mrkl_modify_list,
        )?;
        block.replace_transaction(0, Arc::new(coinbase_tx))?;

        let block_hash = block.hash();
        if block_hash.as_ref() > target_hash.as_ref() {
            return errf!(
                "difficulty check failed: expected at most {} but got {}",
                target_hash,
                block_hash
            );
        }
        let data = block.encode();
        BlkPkg::from_bytes(reg, data, PkgSource::new(PkgOrigin::Mining))
    }

    fn mark_block_submitted(&self, height: u64) {
        self.miner_pending
            .lock()
            .unwrap()
            .retain(|stuff| stuff.block.height() != height);
    }
}
