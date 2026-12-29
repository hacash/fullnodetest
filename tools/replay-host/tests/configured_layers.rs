//! Exercise the three configurations over a block exported from the frozen
//! mainnet archive at height 1. No live node, filesystem DB or network needed.
use std::sync::Arc;

use base::consensus::ForkChoiceKey;
use chain::{Branch, ChainApi};
use engine::memstore::MemStorage;
use engine::storage::{CommitMeta, StorageBatch};
use engine::Engine;
use field::Hash;
use mainnet::{Mainnet, MainnetChain, MainnetHooks, MainnetRules};
use node::{Node, NodeConfig};
use sys::{Bytes, ToHex};

struct Network(u32, Hash);

impl NodeConfig for Network {
    type Chain = dyn ChainApi;

    fn identity(&self) -> (u32, Hash) {
        (self.0, self.1)
    }

    fn max_tx_bytes(&self) -> usize {
        1024
    }
}

#[test]
fn configured_node_and_chain_share_one_engine() {
    let storage = MemStorage::new();
    let engine = Engine::<Mainnet>::open(Mainnet, storage.clone()).unwrap();
    let genesis = engine::EngineConfig::genesis(&Mainnet).unwrap();
    struct Genesis(mainnet::BlockRef);
    impl base::consensus::BlockHistory for Genesis {
        fn stable_height(&self) -> sys::Ret<u64> {
            Ok(0)
        }
        fn block_at_height(&self, h: u64) -> sys::Ret<Option<Arc<dyn base::types::BlockPkgView>>> {
            Ok((h == 0).then(|| self.0.as_view()))
        }
    }
    let history = Arc::new(Genesis(genesis.clone()));
    let mut chain = mainnet::Chain::open(
        engine.clone(),
        MainnetRules::new(),
        MainnetHooks::live(engine.mint_params()),
        base::consensus::LongestHeightForkChoice,
    )
    .unwrap();
    assert!(Node::open(Network(1, genesis.hash()), chain.api()).is_err());
    assert!(Node::open(Network(0, Hash::default()), chain.api()).is_err());
    let node = Node::open(Network(0, genesis.hash()), chain.api()).unwrap();
    let tx = &fixtures::tx::STD_TX_VECTORS[1];
    let raw = Bytes::from_vec(fixtures::hex_decode(tx.signed_hex));
    let checked = node.precheck_transaction(raw).unwrap();
    assert_eq!(checked.id.as_ref().to_hex(), tx.id_hex);
    assert_eq!(checked.hash.as_ref().to_hex(), tx.hash_hex);
    assert!(node.precheck_transaction(genesis.block().txs[0].bytes()).is_err());
    assert!(node
        .precheck_transaction(Bytes::from_vec(vec![0; 1025]))
        .unwrap_err()
        .is("node_tx_limit"));

    let frame =
        Bytes::from_vec(fixtures::hex_decode(include_str!("../fixtures/mainnet-1.hex").trim()));
    let parent = engine.durable_snapshot();
    let score = ForkChoiceKey::from_height(0);
    let candidate = chain
        .evaluate(
            frame,
            Branch {
                parent: &genesis,
                snapshot: parent.clone(),
                score: &score,
                history: history.as_ref(),
            },
            u64::MAX,
        )
        .unwrap();
    assert_eq!(candidate.score, ForkChoiceKey::from_height(1));
    assert_eq!(candidate.block.tx_hashes().len(), 1);
    assert_eq!(engine.durable_snapshot().bind().height, 0);
    let hash = candidate.block.hash();
    let batch = StorageBatch {
        steps: vec![candidate.outcome.step],
        bodies: vec![(1, hash, candidate.block.bytes().as_ref().to_vec())],
        meta_puts: vec![],
        meta_dels: vec![],
        state_marker: Some(CommitMeta { height: 1, hash, marker: vec![] }),
    };
    engine.storage().commit_batch(parent.as_ref(), batch).unwrap();
    let reopened = Engine::<Mainnet>::open(Mainnet, storage).unwrap();
    assert_eq!(reopened.durable_snapshot().bind().block_hash, hash);
    assert_eq!(
        reopened.storage().read_body(&hash).unwrap().unwrap(),
        candidate.block.bytes().as_ref()
    );
}

#[test]
fn live_node_submits_and_prechecks_through_configured_chain() {
    use chain::{sync::SyncOptions, SubmitOutcome};
    use node::network::{
        Broadcast, Network, NetworkChain, NetworkOptions, NodeHandler, Notice, Pending, Query,
        SendError, SourceId, Status,
    };
    use node::LocalChain;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;
    use std::time::Duration;

    struct LiveNetwork(Hash);
    impl NodeConfig for LiveNetwork {
        type Chain = LocalChain<MainnetChain>;

        fn identity(&self) -> (u32, Hash) {
            (0, self.0)
        }

        fn max_tx_bytes(&self) -> usize {
            1024
        }
    }

    type Message = Notice<LocalChain<MainnetChain>>;
    struct Outbox(mpsc::SyncSender<Arc<Message>>);
    impl Network<LocalChain<MainnetChain>> for Outbox {
        fn request(
            &self,
            _: SourceId,
            _: Query,
        ) -> Result<Pending<LocalChain<MainnetChain>>, SendError> {
            Err(SendError::Unsupported)
        }
        fn disconnect(&self, _: SourceId) {}
        fn ban(&self, _: SourceId, _: Duration) {}
        fn broadcast(&self, notice: Broadcast<LocalChain<MainnetChain>>) {
            self.0.try_send(notice.into()).unwrap();
        }
        fn send(&self, _: SourceId, message: Arc<Message>) -> Result<(), SendError> {
            self.0.try_send(message).map_err(|_| SendError::Full)
        }
    }

    let engine = Engine::<Mainnet>::open(Mainnet, MemStorage::new()).unwrap();
    let hooks = MainnetHooks::live(engine.mint_params());
    let live = mainnet::Chain::open(
        engine.clone(),
        MainnetRules::new(),
        hooks,
        base::consensus::LongestHeightForkChoice,
    )
    .unwrap();
    let local = Arc::new(LocalChain::new(live).unwrap());
    let codec = local.codec();
    let node = Arc::new(Node::open(LiveNetwork(engine.identity().1), Arc::clone(&local)).unwrap());

    let tx = &fixtures::tx::STD_TX_VECTORS[1];
    let raw = Bytes::from_vec(fixtures::hex_decode(tx.signed_hex));
    assert_eq!(node.precheck_transaction(raw.clone()).unwrap().id.as_ref().to_hex(), tx.id_hex);
    assert!(node
        .precheck_transaction(Bytes::from_vec(vec![0; 1025]))
        .unwrap_err()
        .is("node_tx_limit"));

    let raw_block =
        Bytes::from_vec(fixtures::hex_decode(include_str!("../fixtures/mainnet-1.hex").trim()));
    let network_tx = codec.decode_tx(raw.clone()).unwrap();
    assert_eq!(network_tx.bytes().as_ptr(), raw.as_ptr());
    let network_block = codec.decode_block(raw_block.clone()).unwrap();
    assert_eq!(network_block.bytes().as_ptr(), raw_block.as_ptr());
    let foreign = LocalChain::new(
        mainnet::Chain::open(
            engine.clone(),
            MainnetRules::new(),
            MainnetHooks::live(engine.mint_params()),
            base::consensus::LongestHeightForkChoice,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(foreign.precheck_network_tx(&network_tx).unwrap_err().is("chain_foreign_codec"));
    assert!(foreign
        .submit_network_block(&network_block, u64::MAX)
        .unwrap_err()
        .is("chain_foreign_codec"));
    let (sent, outbox) = mpsc::sync_channel(4);
    let mut network =
        node.attach_network(Arc::new(Outbox(sent)), NetworkOptions::default()).unwrap();
    let ingress = network.ingress();
    ingress.on_connected(SourceId(1), Default::default()).unwrap();
    let source = SourceId(2);
    ingress.on_connected(source, Default::default()).unwrap();
    let next_sent = || outbox.recv_timeout(Duration::from_secs(2)).unwrap();
    for ready in [SourceId(1), source] {
        assert!(matches!(next_sent().as_ref(), Notice::Status(_)));
        let status = Status {
            chain_id: engine.identity().0,
            genesis: engine.identity().1,
            head: engine.durable_snapshot().bind(),
        };
        ingress
            .on_notice(ready, Arc::new(Notice::Status(status)), None)
            .unwrap();
    }
    let announced = Arc::new(Notice::Block(network_block));
    for message in [Arc::new(Notice::Tx(network_tx)), Arc::clone(&announced)] {
        ingress.on_notice(source, message, None).unwrap();
    }
    // The default network ingress screens transactions without a pool relay policy.
    assert!(Arc::ptr_eq(&next_sent(), &announced));
    network.shutdown().unwrap();

    let SubmitOutcome::AlreadyKnown(block) =
        node.submit_block(raw_block.clone(), u64::MAX).unwrap()
    else {
        panic!("mainnet block 1 should already be connected");
    };
    assert_eq!(node.precheck_transaction(raw).unwrap().id.as_ref().to_hex(), tx.id_hex);

    let mut frames = Some(raw_block);
    let report = node
        .sync_blocks(move |_: &AtomicBool| Ok(frames.take()), SyncOptions::default(), || u64::MAX)
        .unwrap();
    assert_eq!(report.already_known, 1);
    assert_eq!(report.checkpoint, block);
    assert_eq!(report.stable.height, 0);
    assert!(node.retry_deferred_blocks(u64::MAX).unwrap().is_none());
}
