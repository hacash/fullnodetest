use super::*;

#[test]
fn history_serving_clamps_to_its_own_limits_but_echoes_original_request() {
    use node::network::Failure;
    let (tx, rx) = mpsc::channel();
    let mut peer = Peer::new(
        0,
        tx,
        NetworkOptions {
            serve_max_hashes: 81,
            serve_max_blocks: 1,
            serve_max_bytes: 65536 + 100,
            ..Default::default()
        },
    );
    let genesis = peer.head();
    peer.append(0, false);
    let tip = peer.append(0, false);
    peer.open(1, Some(genesis), true, true);
    assert!(matches!(
        *rx.recv_timeout(Duration::from_secs(3)).unwrap().message,
        Message::Notice(ref n) if matches!(**n, Notice::Status(_))
    ));
    let query = |n, query| {
        let id = Tag::new(n).unwrap();
        peer.deliver(1, Arc::new(Message::Request(Request { id, query })));
        let packet = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(packet.to, 1);
        assert!(
            matches!(*packet.message, Message::Response(key, _) | Message::Failed(key, _) if key == id)
        );
        packet.message
    };
    let page = query(1, Query::Hashes { end: 2, limit: 81 });
    assert!(
        matches!(&*page, Message::Response(_, a) if matches!(&**a, Answer::Hashes { end: 2, hashes }
            if hashes.len() == 3 && hashes[2] == genesis.block_hash && hashes[0] == tip.block_hash))
    );
    assert!(matches!(
        *query(2, Query::Hashes { end: 2, limit: 0 }),
        Message::Failed(_, Failure::InvalidRequest)
    ));
    let answer = query(
        3,
        Query::Range {
            start: 1,
            max_blocks: 20_000,
            max_bytes: 131072,
        },
    );
    assert!(
        matches!(&*answer,Message::Response(_,a) if matches!(&**a,Answer::Range{max_blocks:20_000,max_bytes:131072,blocks,..} if blocks.len()==1))
    );
    assert!(matches!(
        *query(
            4,
            Query::Range {
                start: 1,
                max_blocks: 2,
                max_bytes: 1
            }
        ),
        Message::Failed(_, Failure::BudgetTooSmall)
    ));
    peer.worker.shutdown().unwrap();
}

#[test]
fn each_direction_must_fit_one_maximum_block() {
    let net = Net::new(1);
    let node = &net.peers[0].node;
    let max = 64 * 1024 + 100;
    let prepare = |download_batch_bytes, serve_max_bytes| {
        node.prepare_network(NetworkOptions {
            download_batch_bytes,
            serve_max_bytes,
            download_batch_size: 20_000,
            serve_max_blocks: 30_000,
            ..Default::default()
        })
    };
    assert!(prepare(max - 1, max).is_err());
    assert!(prepare(max, max - 1).is_err());
    assert!(prepare(max, max).is_ok());
}

#[test]
fn local_relay_bounds_queued_count_and_bytes_before_worker_start() {
    let net = Net::new(1);
    let peer = &net.peers[0];
    let tx = transfer_tx(
        &leaf_account(1),
        &Address::from(*leaf_account(2).address()),
        10,
        10,
        VALIDATION_TIME,
    )
    .unwrap();
    let bytes = tx.bytes().len();
    for (max_relay_messages, max_relay_bytes) in [(1, bytes * 2), (2, bytes)] {
        let prepared = peer
            .node
            .prepare_network(NetworkOptions {
                max_relay_messages,
                max_relay_bytes,
                ..Default::default()
            })
            .unwrap();
        let relay = prepared.tx_relay();
        let send = || relay.enqueue(peer.local.codec().bind_tx(tx.clone()).unwrap());
        assert_eq!(send(), RelayOutcome::Queued);
        assert_eq!(send(), RelayOutcome::Full);
        drop(prepared);
        assert_eq!(send(), RelayOutcome::Stopped);
    }
}

#[test]
fn a_full_send_retries_the_same_sealed_reply_and_handle() {
    let net = Net::new(1);
    let peer = &net.peers[0];
    let genesis = peer.head();
    let tip = peer.append(0, false);
    peer.open(1, Some(genesis), true, true);
    let (tx, rx) = mpsc::channel();
    let mut first = true;
    let reply = ReplyOnce::new(move |result| {
        tx.send(result.unwrap()).unwrap();
        if std::mem::take(&mut first) {
            Err(SendError::Full)
        } else {
            Ok(())
        }
    });
    peer.worker
        .ingress()
        .on_request(
            SourceId(1),
            Query::Range {
                start: 1,
                max_blocks: 2,
                max_bytes: 4096,
            },
            reply,
            None,
        )
        .unwrap();
    let recv = || rx.recv_timeout(Duration::from_secs(3)).unwrap();
    let (first, retry) = (recv(), recv());
    assert!(Arc::ptr_eq(&first, &retry));
    assert!(
        matches!(&*retry, Answer::Range { blocks, .. } if blocks.len() == 1 && blocks[0].bind() == tip)
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn status_never_expires_or_refreshes_and_ready_fires_only_once() {
    struct Ready(mpsc::Sender<SourceId>);
    impl NetworkPolicy<ExtendedChain> for Ready {
        fn peer_ready(
            &self,
            source: SourceId,
            _: &PeerCapabilities,
        ) -> Ret<Option<NetworkTx<LeafChain>>> {
            self.0.send(source).unwrap();
            Ok(None)
        }
    }
    let mut net = Net::new(1);
    let peer = &mut net.peers[0];
    peer.worker.shutdown().unwrap();
    let (tx, rx) = mpsc::channel();
    let (ready, notified) = mpsc::channel();
    peer.link = Arc::new(Link::new(0, tx));
    peer.worker = peer
        .node
        .attach_network_with_policy(
            peer.link.clone(),
            NetworkOptions {
                status_timeout: Duration::from_millis(75),
                progress_timeout: Duration::from_millis(20),
                ..Default::default()
            },
            Arc::new(Ready(ready)),
        )
        .unwrap();
    let head = peer.head();
    let (chain_id, genesis) = peer.local.codec().identity();
    peer.open(1, Some(head), true, true);
    let timeout = Duration::from_secs(3);
    assert_eq!(notified.recv_timeout(timeout).unwrap(), SourceId(1));
    assert!(matches!(
        *rx.recv_timeout(timeout).unwrap().message,
        Message::Notice(ref n) if matches!(**n, Notice::Status(_))
    ));
    assert!(matches!(
        rx.recv_timeout(Duration::from_millis(130)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    assert_eq!(peer.node.status().unwrap().sync, node::SyncStatus::Synced);
    // A later request must be served with no new exchange.
    let query = |id| {
        peer.deliver(
            1,
            Arc::new(Message::Request(Request {
                id,
                query: Query::Hashes { end: 1, limit: 1 },
            })),
        );
        let p = rx.recv_timeout(timeout).unwrap();
        assert!(
            matches!(*p.message, Message::Failed(key, _) | Message::Response(key, _) if key == id)
        );
    };
    query(Tag::MIN);
    peer.deliver(
        1,
        Arc::new(Message::notice(Notice::Status(Status {
            chain_id,
            genesis,
            head,
        }))),
    );
    query(Tag::MAX);
    assert!(notified.try_recv().is_err());
}

#[test]
fn local_pressure_does_not_time_out_a_probe_or_first_range() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct Hold {
        blocked: AtomicBool,
        attempted: mpsc::Sender<Query>,
        link: Arc<Link>,
    }
    impl Network<ExtendedChain> for Hold {
        fn request(&self, to: SourceId, query: Query) -> Result<Pending<ExtendedChain>, SendError> {
            if self.blocked.load(Ordering::Acquire) {
                self.attempted.send(query).unwrap();
                return Err(SendError::Full);
            }
            self.link.request(to, query)
        }
        fn send(&self, to: SourceId, n: Arc<Notice<ExtendedChain>>) -> Result<(), SendError> {
            self.link.send(to, n)
        }
        fn broadcast(&self, n: Broadcast<ExtendedChain>) {
            self.link.broadcast(n)
        }
        fn disconnect(&self, id: SourceId) {
            self.link.disconnect(id)
        }
        fn ban(&self, id: SourceId, duration: Duration) {
            self.link.ban(id, duration)
        }
    }

    for probe in [false, true] {
        let mut net = Net::new(1);
        let peer = &mut net.peers[0];
        peer.worker.shutdown().unwrap();
        if probe {
            peer.append(0, false);
        }
        let (attempted, rx) = mpsc::channel();
        let hold = Arc::new(Hold {
            blocked: AtomicBool::new(true),
            attempted,
            link: peer.link.clone(),
        });
        let timeout = Duration::from_millis(60);
        peer.worker = peer
            .node
            .attach_network(
                hold.clone(),
                NetworkOptions {
                    progress_timeout: timeout,
                    ..Default::default()
                },
            )
            .unwrap();
        let head = peer.head();
        peer.open(
            1,
            Some(ParentBind {
                height: head.height + 1,
                ..head
            }),
            true,
            true,
        );
        let recv = || net.packets.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(&*recv().message, Message::Notice(n) if matches!(**n, Notice::Status(_))));
        let attempt = || rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let first = attempt();
        assert_eq!(matches!(first, Query::Hashes { .. }), probe);
        let start = Instant::now();
        while start.elapsed() < 2 * timeout {
            assert_eq!(attempt(), first);
        }
        hold.blocked.store(false, Ordering::Release);
        let admitted = recv();
        assert_eq!(admitted.to, 1);
        assert!(matches!(*admitted.message, Message::Request(req) if req.query == first));
        peer.worker.shutdown().unwrap();
    }
}
