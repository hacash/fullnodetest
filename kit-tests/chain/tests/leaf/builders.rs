use super::*;

/// The injected "now" of the test host (seconds; far above every block).
pub const VALIDATION_TIME: u64 = 1_000_000;

/// Build a signed type-2 HAC transfer tx.
pub fn transfer_tx(
    main: &Account,
    to: &Address,
    zhu: u64,
    fee_zhu: u64,
    ts: u64,
) -> Ret<TxRef<Action, DefaultPreludeTx>> {
    transfer_with_policy(
        main,
        to,
        zhu,
        fee_zhu,
        ts,
        &LeafEngineConfig::new().address_policy,
    )
}

pub fn transfer_with_policy(
    main: &Account,
    to: &Address,
    zhu: u64,
    fee_zhu: u64,
    ts: u64,
    policy: &chain_policy::ChainPolicy,
) -> Ret<TxRef<Action, DefaultPreludeTx>> {
    let mut b = TxBuilder::<Action, DefaultPreludeTx>::standard(
        base::types::TX_TYPE_2,
        Address::from(*main.address()),
        Amount::zhu(fee_zhu),
    )?;
    b.push_action(Action::TransferHacTo(TransferHacTo::new(
        AddrOrPtr::Addr(*to),
        Amount::zhu(zhu),
    )))?;
    b.set_timestamp(ts)?;
    b.fill_sign_account(main, policy)?;
    let tx = b.build();
    match tx {
        Transaction::Standard(_) => TxRef::from_transaction(tx, policy.context()),
        _ => unreachable!("standard builder yields a standard tx"),
    }
}

/// Build a signed type-3 `Note` tx (the second-chain's NEW kind).
pub fn note_tx(
    main: &Account,
    marker: u8,
    fee_zhu: u64,
    ts: u64,
) -> Ret<TxRef<Action, DefaultPreludeTx>> {
    let mut b = TxBuilder::<Action, DefaultPreludeTx>::standard(
        base::types::TX_TYPE_3,
        Address::from(*main.address()),
        Amount::zhu(fee_zhu),
    )?;
    b.push_action(Action::Note(Note {
        marker: Uint1::from(marker),
    }))?;
    b.set_gas_max(1)?;
    b.set_timestamp(ts)?;
    b.fill_sign_account(
        main,
        &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
    )?;
    let tx = b.build();
    match tx {
        Transaction::Standard(_) => {
            TxRef::from_transaction(tx, LeafEngineConfig::new().address_policy.context())
        }
        _ => unreachable!("standard builder yields a standard tx"),
    }
}

/// Build a signed type-3 `SkipProbe` tx.
pub fn skip_probe_tx(
    main: &Account,
    fee_zhu: u64,
    ts: u64,
) -> Ret<TxRef<Action, DefaultPreludeTx>> {
    let mut b = TxBuilder::<Action, DefaultPreludeTx>::standard(
        base::types::TX_TYPE_3,
        Address::from(*main.address()),
        Amount::zhu(fee_zhu),
    )?;
    b.push_action(Action::SkipProbe(SkipProbe {
        reserved: Uint1::from(0),
    }))?;
    b.set_gas_max(1)?;
    b.set_timestamp(ts)?;
    b.fill_sign_account(
        main,
        &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
    )?;
    let tx = b.build();
    match tx {
        Transaction::Standard(_) => {
            TxRef::from_transaction(tx, LeafEngineConfig::new().address_policy.context())
        }
        _ => unreachable!("standard builder yields a standard tx"),
    }
}

/// Build a guards-only tx (the all-GUARD topology probe).
pub fn guards_tx(main: &Account, ts: u64) -> Ret<TxRef<Action, DefaultPreludeTx>> {
    let mut b = TxBuilder::<Action, DefaultPreludeTx>::standard(
        base::types::TX_TYPE_2,
        Address::from(*main.address()),
        Amount::zhu(1),
    )?;
    b.push_action(Action::Message(Message {
        data: BytesW1::from(b"m".to_vec()).expect("message bytes"),
    }))?;
    b.push_action(Action::Blob(Blob {
        data: BytesW2::from(b"b".to_vec()).expect("blob bytes"),
    }))?;
    b.set_timestamp(ts)?;
    b.fill_sign_account(
        main,
        &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
    )?;
    let tx = b.build();
    match tx {
        Transaction::Standard(_) => {
            TxRef::from_transaction(tx, LeafEngineConfig::new().address_policy.context())
        }
        _ => unreachable!("standard builder yields a standard tx"),
    }
}

/// Assemble a block over `txs` (prelude first) with the given header
/// facts; the merkle root is recomputed here (the builder discipline).
pub fn build_block(
    prev_hash: Hash,
    height: u64,
    timestamp: u64,
    prelude_body: DefaultPreludeTx,
    txs: Vec<TxRef<Action, DefaultPreludeTx>>,
) -> BlockRef<Action, DefaultPreludeTx> {
    block_with_policy(
        prev_hash,
        height,
        timestamp,
        prelude_body,
        txs,
        &LeafEngineConfig::new().address_policy,
    )
}

pub fn block_with_policy(
    prev_hash: Hash,
    height: u64,
    timestamp: u64,
    prelude_body: DefaultPreludeTx,
    txs: Vec<TxRef<Action, DefaultPreludeTx>>,
    policy: &chain_policy::ChainPolicy,
) -> BlockRef<Action, DefaultPreludeTx> {
    let prelude_tx: TxRef<Action, DefaultPreludeTx> =
        TxRef::from_transaction(Transaction::Prelude(prelude_body), policy.context()).unwrap();
    let mut all = vec![prelude_tx];
    all.extend(txs);
    let hashes: Vec<Hash> = all.iter().map(|t| t.hash()).collect();
    let mut header = BlockHeader::default();
    header.height = height;
    header.timestamp = Timestamp::from(timestamp);
    header.prev_hash = prev_hash;
    header.tx_count = all.len() as u32;
    header.mrkl_root = calculate_mrklroot(&hashes);
    let block = Block { header, txs: all };
    BlockRef::from_block(block, sys_block_hasher, policy.context()).unwrap()
}

/// A prelude body for `author` (reward 1 mei, per-block deterministic nonce).
pub fn prelude(author: Address, timestamp: u64) -> DefaultPreludeTx {
    DefaultPreludeTx::new(
        author,
        Amount::mei(1),
        Fixed16::DEFAULT,
        Hash::from(sys::calculate_hash(&timestamp.to_be_bytes())),
    )
}

/// Balance of `addr` as seen through `snapshot` (durable or in-memory): the
/// HAC segment of the composite corestate record.
pub fn balance_at(snapshot: &Arc<dyn StateSnapshot>, addr: &Address) -> Ret<Amount> {
    let key = base::corestate::numeric_state_key(0x0b, addr);
    match snapshot.get(&key)? {
        None => Ok(Amount::zero()),
        Some(raw) => {
            let (balance, used) = field::Balance::decode(&raw, ())?;
            debug_assert_eq!(used, raw.len());
            Ok(balance.hacash)
        }
    }
}

/// Read one key through `snapshot`.
pub fn read_at(snapshot: &Arc<dyn StateSnapshot>, key: &[u8]) -> Ret<Option<Vec<u8>>> {
    snapshot.get(key)
}

/// Evaluate a candidate through the chain's full live path.
pub fn host_strict_sequence(
    eng: &Arc<engine::Engine<LeafEngineConfig>>,
    block: &BlockRef<Action, DefaultPreludeTx>,
    parent_pkg: &Arc<dyn BlockPkgView>,
    parent_snapshot: Arc<dyn StateSnapshot>,
    history: &dyn BlockHistory,
    rules: &Arc<TestRules>,
    hooks: &TestHooks,
) -> Ret<engine::receipts::ExecuteProduct> {
    let mut chain = configured_chain(eng, Arc::clone(rules), hooks.clone());
    let score = ForkChoiceKey::from_height(parent_pkg.header().height);
    let branch = Branch {
        parent: parent_pkg.as_ref(),
        snapshot: parent_snapshot,
        history,
        score: &score,
    };
    Ok(chain
        .evaluate_block(block, branch, VALIDATION_TIME)?
        .outcome)
}

/// Submit one executed product to storage (host commit decision) and
/// return the NEW durable snapshot.
pub fn commit_product(
    storage: &Arc<dyn Storage>,
    product: engine::receipts::ExecuteProduct,
) -> Ret<Arc<dyn StateSnapshot>> {
    let base = storage.durable_snapshot();
    let batch = StorageBatch {
        steps: vec![product.step],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta {
            height: product.height,
            hash: product.block_hash,
            marker: b"block".to_vec(),
        }),
    };
    storage.commit_batch(base.as_ref(), batch)
}

/// Full-state scan of a snapshot through the store (sorted by key).
pub fn scan_sorted(
    storage: &Arc<dyn Storage>,
    snapshot: &Arc<dyn StateSnapshot>,
) -> Ret<Vec<(Vec<u8>, Vec<u8>)>> {
    let mut rows: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    storage.scan_state(snapshot.as_ref(), &mut |k, v| {
        rows.push((k.to_vec(), v.to_vec()));
    })?;
    rows.sort();
    Ok(rows)
}

/// The leaf's sealed block hasher (test assembly).
pub fn leaf_hasher() -> base::BlockHashFn {
    sys_block_hasher
}

/// Assemble a block from a RAW transaction list (order kept verbatim; the
/// merkle root recomputed). Layout probes use this to place preludes in
/// illegal positions.
pub fn build_block_raw(
    prev_hash: Hash,
    height: u64,
    timestamp: u64,
    txs: Vec<TxRef<Action, DefaultPreludeTx>>,
) -> BlockRef<Action, DefaultPreludeTx> {
    let hashes: Vec<Hash> = txs.iter().map(|t| t.hash()).collect();
    let mut header = BlockHeader::default();
    header.height = height;
    header.timestamp = Timestamp::from(timestamp);
    header.prev_hash = prev_hash;
    header.tx_count = txs.len() as u32;
    header.mrkl_root = calculate_mrklroot(&hashes);
    let block = Block { header, txs };
    BlockRef::from_block(
        block,
        sys_block_hasher,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .unwrap()
}
