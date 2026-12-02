fn impl_packing_next_block(
    _this: &TestnetMinter,
    engine: &dyn EngineRead,
    txpool: &dyn TxPool,
) -> Box<dyn Any> {
    let engcnf = engine.config();

    let oldblk = engine.latest_block();
    let nexthei = oldblk.height().uint() + 1;
    let prevhash = oldblk.hash();
    let newdifn = Uint4::from(LOWEST_DIFFICULTY);

    let mut intro = BlockIntro {
        head: BlockHead {
            version: Uint1::from(1),
            height: BlockHeight::from(nexthei),
            timestamp: Timestamp::from(curtimes()),
            prevhash,
            mrklroot: Hash::default(),
            transaction_count: Uint4::default(),
        },
        meta: BlockMeta {
            nonce: Uint4::default(),
            difficulty: newdifn,
            witness_stage: Fixed2::default(),
        },
    };

    let cbtx = create_coinbase_tx(
        nexthei,
        engcnf.miner_message,
        engcnf.miner_reward_address,
    );

    let mut trslen: usize = 1;
    let mut trshxs: Vec<Hash> = vec![cbtx.hash()];

    let mut transactions = DynVecTransaction::default();
    transactions.push(Box::new(cbtx.clone())).unwrap();

    append_valid_tx_pick_from_txpool(
        nexthei,
        &mut trslen,
        &mut trshxs,
        &mut transactions,
        engine,
        txpool,
    );

    intro.head.mrklroot = calculate_mrklroot(&trshxs);
    intro.head.transaction_count = Uint4::from(trslen as u32);

    let block = BlockV1 {
        intro,
        transactions,
    };

    if trslen > 1 {
        let packed_tx_hashes: Vec<Hash> = block
            .transactions()
            .iter()
            .skip(1)
            .map(|tx| tx.hash())
            .collect();
        remove_packed_transactions_from_pool(txpool, &packed_tx_hashes);
    }

    Box::new(block)
}

pub fn create_coinbase_tx(_hei: u64, msg: Fixed16, adr: Address) -> TransactionCoinbase {
    TransactionCoinbase {
        ty: Uint1::from(0),
        address: adr,
        reward: Amount::mei(1),
        message: msg,
        extend: CoinbaseExtend::must(CoinbaseExtendDataV1 {
            miner_nonce: Hash::default(),
            witness_count: Uint1::from(0),
        }),
    }
}

fn append_valid_tx_pick_from_txpool(
    pending_hei: u64,
    trslen: &mut usize,
    trshxs: &mut Vec<Hash>,
    trs: &mut DynVecTransaction,
    engine: &dyn EngineRead,
    txpool: &dyn TxPool,
) {
    let engcnf = engine.config();
    let txmaxn = engcnf.max_block_txs;
    let mut allfee = Amount::zero();
    let mut invalidtxhxs = Vec::new();

    let mut sub_state = engine.fork_sub_state();

    macro_rules! ok_push_one_tx {
        ($a: expr) => {
            trs.push($a.tx_clone()).unwrap();
            trshxs.push($a.hash());
            *trslen += 1;
        };
    }

    macro_rules! check_pick_one_tx {
        ($a: expr) => {
            let txr = $a.tx_read();
            if let Err(..) = txr.verify_signature() {
                debug_println!("tx {} not sign", txr.hash());
                invalidtxhxs.push(txr.hash());
                return true
            }
            if let Err(_e) = engine.try_execute_tx_by(txr, pending_hei, &mut sub_state) {

                let err_str = format!("{:?}", _e);
                if !err_str.contains("already exists") {
                    debug_println!("tx {} try execute error: {:?}",  txr.hash(), _e);
                }
                invalidtxhxs.push(txr.hash());
                return true
            };
            let Ok(nf) = allfee.add_mode_u64(&$a.tx_read().fee_got()) else {
                invalidtxhxs.push(txr.hash());
                return true;
            };
            allfee = nf;
        }

    }

    let mut pick_normal_tx = |a: &TxPkg| {

        check_pick_one_tx!(a);

        if *trslen >= txmaxn {
            return false;
        }
        ok_push_one_tx!(a);
        true
    };
    txpool.iter_at(0, &mut pick_normal_tx).unwrap();

    if !invalidtxhxs.is_empty() {
        let _ = txpool.drain(&invalidtxhxs);
    }

}
