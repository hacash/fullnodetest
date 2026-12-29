use crate::*;
use node::network::{Notice, Status};

#[test]
fn extended_local_chain_uses_its_pool_and_handles_typed_messages() {
    let chain = Chain::open(
        Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
        Arc::new(TestRules::default()),
        TestHooks::new(),
        LongestHeightForkChoice,
    )
    .unwrap();
    let local = Arc::new(ExtendedChain::with_extensions(chain).unwrap());
    let head = local.head().unwrap();
    let pool = Arc::new(
        MemTxPool::new(vec![GroupConfig {
            id: GROUP,
            ordering: TxOrdering::Fifo,
            max_transactions: 4,
            max_bytes: 4096,
        }])
        .unwrap(),
    );
    let (node, transactions) = Node::open_with_pool(
        Config(local.codec().identity()),
        local.clone(),
        pool,
        Arc::new(Pool),
    )
    .unwrap();

    let (handled, received) = mpsc::channel();
    let policy = Arc::new(Policy {
        transactions: transactions.clone(),
        handled,
    });
    let mut worker = Arc::new(node)
        .attach_network_with_policy(Arc::new(Transport), NetworkOptions::default(), policy)
        .unwrap();
    let source = SourceId(1);
    let ingress = worker.ingress();
    ingress
        .on_connected(
            source,
            PeerCapabilities {
                accepts_transactions: true,
                extensions: Arc::from([EXTENSION]),
                ..Default::default()
            },
        )
        .unwrap();
    let deliver = |message| ingress.on_notice(source, Arc::new(message), None).unwrap();
    deliver(Notice::Status(Status {
        chain_id: local.codec().identity().0,
        genesis: head.block_hash,
        head,
    }));
    let tx = transfer_tx(
        &leaf_account(1),
        &Address::from(*leaf_account(2).address()),
        10,
        10,
        VALIDATION_TIME,
    )
    .unwrap();
    deliver(Notice::Tx(local.codec().bind_tx(tx.clone()).unwrap()));
    deliver(Notice::Ext(Counter(7)));

    assert_eq!(
        received.recv_timeout(Duration::from_secs(3)).unwrap(),
        (source, 7)
    );
    // The extension may overtake a lower-priority transaction.
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let stored = loop {
        if let Some(tx) = transactions.pool().get(&tx.id()).unwrap() {
            break tx;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    };
    assert_eq!(stored.hash(), tx.hash());
    worker.shutdown().unwrap();
}

#[test]
fn status_sampled_inside_a_canonical_read_rejects_a_head_change() {
    let chain = Chain::open_with_options(
        Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
        Arc::new(TestRules::default()),
        TestHooks::new(),
        LongestHeightForkChoice,
        chain::ChainOptions {
            height_max: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    let local = Arc::new(ExtendedChain::with_extensions(chain).unwrap());
    let node = Node::open(Config(local.codec().identity()), local.clone()).unwrap();
    let genesis = local.head().unwrap();
    let timestamp = VALIDATION_TIME;
    let block = leaf::build_block(
        genesis.block_hash,
        1,
        timestamp,
        leaf::prelude(leaf::leaf_miner_address(), timestamp),
        Vec::new(),
    );

    let read_status = |head: &chain::ForkRead<'_, LeafEngineConfig>| {
        let status = node.status()?;
        Ok((
            head.tip().height,
            head.stable_height(),
            status.sync,
            status.production_allowed,
        ))
    };
    let reader = node.reader();
    assert_eq!(
        reader.read_canonical(|head, _| read_status(head)).unwrap(),
        (0, 0, node::SyncStatus::LocalReady, true)
    );
    let err = reader
        .read_canonical(|head, _| {
            assert_eq!(head.tip().height, 0);
            assert!(matches!(
                node.submit_block(block.bytes(), timestamp)?,
                chain::SubmitOutcome::Connected(_)
            ));
            read_status(head)
        })
        .unwrap_err();
    assert!(err.is(chain::codes::READ_HEAD_CHANGED));
    let (height, stable, sync, production_allowed) =
        reader.read_canonical(|head, _| read_status(head)).unwrap();
    assert_eq!(height, 1);
    assert_eq!(stable, reader.stable().unwrap().height);
    assert_eq!(sync, node::SyncStatus::HeightLimited);
    assert!(!production_allowed);
}

#[test]
fn packer_can_spend_a_real_prelude_without_changing_pending_state() {
    use node::transactions::{PackOptions, PackingGroup};
    let chain = Chain::open(
        Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
        TestRules::new(),
        TestHooks::new(),
        LongestHeightForkChoice,
    )
    .unwrap();
    let local = Arc::new(ExtendedChain::with_extensions(chain).unwrap());
    let pool = Arc::new(
        MemTxPool::new(vec![GroupConfig {
            id: GROUP,
            ordering: TxOrdering::Fifo,
            max_transactions: 4,
            max_bytes: 4096,
        }])
        .unwrap(),
    );
    let (node, txs) = Node::open_with_pool(
        Config(local.codec().identity()),
        local.clone(),
        pool,
        Arc::new(Pool),
    )
    .unwrap();
    let genesis = local.head().unwrap();
    let author = leaf::leaf_miner_address();
    let spend = transfer_tx(
        &leaf_account(200),
        &Address::from(*leaf_account(1).address()),
        10,
        10,
        10,
    )
    .unwrap();
    txs.pool().insert(GROUP, spend.clone()).unwrap();
    let candidate = leaf::build_block(
        genesis.block_hash,
        1,
        10,
        leaf::prelude(author, 10),
        vec![spend.clone()],
    );
    let first = &candidate.block().txs[0];
    let opts = PackOptions {
        groups: &[PackingGroup {
            id: GROUP,
            max_candidates: 4,
            max_included: 4,
        }],
        max_transactions: 2,
        max_bytes: 4096,
        reserved_transactions: 1,
        reserved_bytes: first.bytes().len(),
        author: None,
        now: VALIDATION_TIME,
    };
    let pack = |prelude| txs.pack_with_prelude(opts, prelude, |_, _, _| Ok(()));
    assert!(txs.pack(opts).unwrap().transactions.is_empty());
    assert!(pack(&spend).is_err());
    let (_, packed) = pack(first).unwrap();
    assert_eq!(packed.transactions.len(), 1);
    assert_eq!(packed.transactions[0].id(), spend.id());
    assert!(txs.pack(opts).unwrap().transactions.is_empty());
    assert_eq!(local.head().unwrap(), genesis);
    node.submit_block(candidate.bytes(), VALIDATION_TIME)
        .unwrap();
    let confirmed = local.head().unwrap();
    assert_eq!(confirmed.block_hash, candidate.hash());
    assert_eq!(local.stable().unwrap(), genesis);
    assert!(node
        .confirm_external(chain::ParentBind {
            height: 1,
            ..genesis
        })
        .is_err());
    node.confirm_external(confirmed).unwrap();
    node.confirm_external(confirmed).unwrap();
    assert_eq!(local.stable().unwrap(), confirmed);
    assert!(node.confirm_external(genesis).is_err());
}
