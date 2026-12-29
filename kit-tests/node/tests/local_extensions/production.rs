use crate::*;
use node::network::{Notice, Status};
use node::network::{Query, ReplyOnce};

#[test]
fn same_genesis_foreign_status_cannot_unlock_production() {
    struct Monitor(mpsc::Sender<SourceId>);
    impl Network<ExtendedChain> for Monitor {
        fn request(
            &self,
            _: SourceId,
            _: node::network::Query,
        ) -> Result<node::network::Pending<ExtendedChain>, SendError> {
            Err(SendError::Unsupported)
        }
        fn ban(&self, source: SourceId, _: Duration) {
            self.disconnect(source);
        }
        fn send(&self, _: SourceId, _: Arc<Notice<ExtendedChain>>) -> Result<(), SendError> {
            Ok(())
        }
        fn broadcast(&self, _: Broadcast<ExtendedChain>) {}
        fn disconnect(&self, peer: SourceId) {
            self.0.send(peer).unwrap();
        }
    }
    let chain = Chain::open(
        Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
        TestRules::new(),
        TestHooks::new(),
        LongestHeightForkChoice,
    )
    .unwrap();
    let local = Arc::new(ExtendedChain::with_extensions(chain).unwrap());
    let head = local.head().unwrap();
    let node = Arc::new(Node::open(Config(local.codec().identity()), local).unwrap());
    let (closed, rx) = mpsc::channel();
    let mut worker = node
        .attach_network(Arc::new(Monitor(closed)), NetworkOptions::default())
        .unwrap();
    let ingress = worker.ingress();
    for chain_id in [0, 82] {
        let source = SourceId(chain_id as u64 + 1);
        ingress.on_connected(source, Default::default()).unwrap();
        ingress
            .on_notice(
                source,
                Arc::new(Notice::Status(Status {
                    chain_id,
                    genesis: head.block_hash,
                    head,
                })),
                None,
            )
            .unwrap();
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), source);
        assert!(!node.status().unwrap().production_allowed);
    }
    worker.shutdown().unwrap();
}

#[test]
fn deferred_blocks_are_announced_only_after_becoming_head() {
    use std::sync::atomic::Ordering::SeqCst;

    use node::production::{Announcement, ProductionOutcome};

    struct Monitor(mpsc::Sender<Option<Hash>>);
    impl Network<ExtendedChain> for Monitor {
        fn request(
            &self,
            _: SourceId,
            _: node::network::Query,
        ) -> Result<node::network::Pending<ExtendedChain>, SendError> {
            Err(SendError::Unsupported)
        }
        fn ban(&self, source: SourceId, _: Duration) {
            self.disconnect(source);
        }
        fn disconnect(&self, _: SourceId) {}
        fn broadcast(&self, notice: Broadcast<ExtendedChain>) {
            self.send(SourceId(1), notice.into()).unwrap();
        }
        fn send(&self, _: SourceId, msg: Arc<Notice<ExtendedChain>>) -> Result<(), SendError> {
            if let Notice::Block(b) = msg.as_ref() {
                self.0.send(Some(b.bind().block_hash)).unwrap();
            }
            Ok(())
        }
    }

    for (external, reject) in [(true, false), (true, true), (false, false), (false, true)] {
        let hooks = TestHooks::new();
        hooks.probes.defer_after_height.store(1, SeqCst);
        let chain = Chain::open(
            Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
            TestRules::new(),
            hooks.clone(),
            LongestHeightForkChoice,
        )
        .unwrap();
        let local = Arc::new(ExtendedChain::with_extensions(chain).unwrap());
        let head = local.head().unwrap();
        let node = Arc::new(Node::open(Config(local.codec().identity()), local.clone()).unwrap());
        let (tx, rx) = mpsc::channel();
        let mut worker = node
            .attach_network(Arc::new(Monitor(tx.clone())), NetworkOptions::default())
            .unwrap();
        let network = worker.block_announcements();
        let source = SourceId(1);
        let ingress = worker.ingress();
        ingress.on_connected(source, Default::default()).unwrap();
        let deliver = |message| ingress.on_notice(source, Arc::new(message), None).unwrap();
        deliver(Notice::Status(Status {
            chain_id: local.codec().identity().0,
            genesis: head.block_hash,
            head,
        }));
        // A history reply follows an already queued block announcement.
        let check = |expected: Option<Hash>| {
            let tx = tx.clone();
            ingress
                .on_request(
                    source,
                    Query::Hashes { end: 1, limit: 1 },
                    ReplyOnce::new(move |_| {
                        tx.send(None).unwrap();
                        Ok(())
                    }),
                    None,
                )
                .unwrap();
            let next = || rx.recv_timeout(Duration::from_secs(3)).unwrap();
            if expected.is_some() {
                assert_eq!(next(), expected);
            }
            assert_eq!(next(), None);
        };
        check(None);
        let now = VALIDATION_TIME;
        let raw = leaf::build_block(
            head.block_hash,
            1,
            now,
            leaf::prelude(leaf::leaf_miner_address(), now),
            vec![],
        );
        let block = local.codec().decode_block(raw.bytes()).unwrap();
        let hash = block.bind().block_hash;
        let parent = node.production_parent().unwrap().unwrap();
        let hold = if external {
            let (outcome, relay) = node
                .submit_and_announce(block, now, Some(&network))
                .unwrap();
            assert_ne!(relay, Announcement::Queued);
            let chain::SubmitOutcome::Deferred(hold) = outcome else {
                panic!("expected deferred submission")
            };
            hold
        } else {
            let ProductionOutcome::Deferred(hold) = node
                .submit_produced_block(parent, block, now, Some(&network))
                .unwrap()
            else {
                panic!("expected deferred production")
            };
            hold
        };
        check(None);
        assert_eq!(local.head().unwrap(), head);
        let held = hooks.probes.held_blocks.lock().unwrap().clone();
        *hooks.probes.retry_batch.lock().unwrap() = Some(chain::DeferredBatch {
            id: hold.id,
            candidates: vec![held],
        });
        hooks.probes.reject_after.store(reject, SeqCst);
        let report = node.retry_deferred_blocks(hold.retry_at).unwrap().unwrap();
        assert_eq!(report.connected, u64::from(!reject));
        check((!reject).then_some(hash));
        assert_eq!(local.head().unwrap().height, u64::from(!reject));

        // Retry a rejected block with the gate open, then resubmit a known block.
        let submit = || {
            let block = local.codec().decode_block(raw.bytes()).unwrap();
            node.submit_and_announce(block, now, Some(&network))
                .unwrap()
        };
        if reject {
            hooks.probes.reject_after.store(false, SeqCst);
            let (outcome, relay) = submit();
            assert!(matches!(outcome, chain::SubmitOutcome::Connected(_)));
            assert_eq!(relay, Announcement::Queued);
            check(Some(hash));
        }
        let (outcome, relay) = submit();
        assert!(matches!(outcome, chain::SubmitOutcome::AlreadyKnown(_)));
        assert_ne!(relay, Announcement::Queued);
        check(None);

        // A second solution for that parent may attach, but is not a new head.
        let late = leaf::build_block(
            head.block_hash,
            1,
            now - 1,
            leaf::prelude(leaf::leaf_miner_address(), now - 1),
            vec![],
        );
        let block = local.codec().decode_block(late.bytes()).unwrap();
        assert!(matches!(
            node.submit_produced_block(parent, block, now, Some(&network))
                .unwrap(),
            ProductionOutcome::SideBranch { .. }
        ));
        check(None);
        worker.shutdown().unwrap();
    }
}

#[test]
fn late_production_is_strictly_validated_until_parent_is_pruned() {
    use node::production::ProductionOutcome;

    let rules = TestRules::new();
    let chain = Chain::open(
        Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
        rules.clone(),
        TestHooks::new(),
        LongestHeightForkChoice,
    )
    .unwrap();
    let local = Arc::new(ExtendedChain::with_extensions(chain).unwrap());
    let node = Node::open(Config(local.codec().identity()), local).unwrap();
    let parent = node.production_parent().unwrap().unwrap();
    let submit = |time| {
        let raw = leaf::build_block(
            parent.parent.block_hash,
            1,
            time,
            leaf::prelude(leaf::leaf_miner_address(), time),
            vec![],
        );
        let block = node.codec().decode_block(raw.bytes()).unwrap();
        node.submit_produced_block(parent, block, VALIDATION_TIME, None)
    };
    let ProductionOutcome::Canonical { head, .. } = submit(10).unwrap() else {
        panic!("expected canonical block");
    };
    let calls = rules.calls();
    let ProductionOutcome::SideBranch {
        head: retained,
        block,
    } = submit(11).unwrap()
    else {
        panic!("expected competing block");
    };
    assert_eq!(retained, head);
    assert_eq!(rules.calls(), (calls.0 + 1, calls.1 + 1, calls.2 + 1));
    assert_eq!(submit(11).unwrap(), ProductionOutcome::AlreadyKnown(block));
    assert!(submit(VALIDATION_TIME + 1).is_err());
    node.confirm_external(head.parent).unwrap();
    assert_eq!(
        submit(12).unwrap(),
        ProductionOutcome::Stale {
            expected: parent,
            current: head
        }
    );
}
