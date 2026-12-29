use super::*;
use node::network::Priority;

fn status(peer: &Peer) -> Status {
    let (chain_id, genesis) = peer.local.codec().identity();
    Status {
        chain_id,
        genesis,
        head: peer.head(),
    }
}

#[test]
fn both_sides_push_status_once_and_do_not_echo_it() {
    let net = Net::new(2);
    net.connect(0, 1);
    let mut senders = HashSet::new();
    for _ in 0..2 {
        let packet = net.packets.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(senders.insert(packet.from));
        assert_eq!(packet.to, 1 - packet.from);
        let Message::Notice(notice) = &*packet.message else {
            panic!()
        };
        assert!(
            matches!(**notice, Notice::Status(value) if value == status(&net.peers[packet.from]))
        );
        assert_eq!(notice.dedup_key(), None);
        assert!(Broadcast::from_shared(notice.clone()).is_none());
        net.deliver(packet);
    }
    // A normal-priority query runs after the status callback. Any status
    // echoed from the callback would therefore arrive before this answer.
    for (to, from) in [(0, 1), (1, 0)] {
        let req = Arc::new(Message::Request(Request {
            id: Tag::MIN,
            query: Query::Hashes { end: 1, limit: 1 },
        }));
        net.peers[to].deliver(from, req);
        let answer = net.packets.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((answer.from, answer.to), (to, from));
        assert!(matches!(
            *answer.message,
            Message::Response(Tag::MIN, _) | Message::Failed(Tag::MIN, _)
        ));
    }
    assert!(net.packets.try_recv().is_err());
}

#[test]
fn silent_peer_expires_without_an_application_status_request() {
    assert_eq!(
        NetworkOptions::default().status_timeout,
        Duration::from_secs(10)
    );
    let (tx, rx) = mpsc::channel();
    let mut peer = Peer::new(
        0,
        tx,
        NetworkOptions {
            status_timeout: Duration::from_millis(40),
            ..Default::default()
        },
    );
    peer.open(1, None, true, true);
    let deadline = Instant::now() + Duration::from_secs(3);
    while !peer.link.peers.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline);
        if let Ok(p) = rx.recv_timeout(Duration::from_millis(10)) {
            assert!(
                matches!(*p.message, Message::Notice(ref n) if matches!(**n, Notice::Status(_)))
            );
        }
    }
    peer.worker.shutdown().unwrap();
}

#[test]
fn broadcast_preserves_the_shared_block_and_its_identity() {
    let net = Net::new(1);
    let a = &net.peers[0];
    let tip = a.append(0, false);
    let block = a.local.network_blocks(1, 1, 4096).unwrap().1.pop().unwrap();
    let announce = Arc::new(Notice::Block(block));
    assert_eq!(announce.dedup_key(), Some(DedupKey::Block(tip.block_hash)));
    assert_eq!(announce.priority(), Priority::Critical);
    let rebroadcast: Arc<Notice<ExtendedChain>> =
        Broadcast::from_shared(announce.clone()).unwrap().into();
    assert!(Arc::ptr_eq(&announce, &rebroadcast));
}

#[test]
fn mismatched_status_disconnects_and_retires_the_source() {
    let net = Net::new(1);
    let peer = &net.peers[0];
    let mut wrong = status(peer);
    wrong.chain_id ^= 1;
    peer.open(1, None, true, true);
    let source = SourceId(1);
    let notice = Arc::new(Notice::Status(wrong));
    peer.worker
        .ingress()
        .on_notice(source, notice.clone(), None)
        .unwrap();
    net.run(
        || !peer.link.peers.lock().unwrap().contains_key(&source),
        |p| {
            assert!(
                matches!(*p.message, Message::Notice(ref n) if matches!(**n, Notice::Status(_)))
            );
        },
    );
    assert_eq!(
        peer.worker.ingress().on_notice(source, notice, None),
        Err(node::network::IngressError::UnknownSource)
    );
}

#[test]
fn status_retries_after_temporary_backpressure() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct Retry(AtomicBool, mpsc::Sender<Status>);
    impl Network<ExtendedChain> for Retry {
        fn request(&self, _: SourceId, _: Query) -> Result<Pending<ExtendedChain>, SendError> {
            panic!()
        }
        fn disconnect(&self, _: SourceId) {}
        fn ban(&self, _: SourceId, _: Duration) {}
        fn broadcast(&self, _: Broadcast<ExtendedChain>) {
            panic!()
        }
        fn send(&self, _: SourceId, message: Arc<Notice<ExtendedChain>>) -> Result<(), SendError> {
            let Notice::Status(value) = *message else {
                panic!()
            };
            if self.0.swap(false, Ordering::Relaxed) {
                return Err(SendError::Full);
            }
            self.1.send(value).unwrap();
            Ok(())
        }
    }
    let mut net = Net::new(1);
    let peer = &mut net.peers[0];
    peer.worker.shutdown().unwrap();
    let (tx, rx) = mpsc::channel();
    peer.worker = peer
        .node
        .attach_network(
            Arc::new(Retry(AtomicBool::new(true), tx)),
            NetworkOptions::default(),
        )
        .unwrap();
    peer.open(1, None, true, true);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        status(peer)
    );
}

#[test]
fn behind_equal_and_same_height_fork_do_not_trigger_download_or_echo() {
    let net = Net::new(1);
    let a = &net.peers[0];
    let genesis = a.head();
    let tip = a.append(0, false);
    let fork = ParentBind {
        height: tip.height,
        block_hash: Hash::from([0x21; 32]),
    };
    assert_ne!(fork, tip);
    let recv = || net.packets.recv_timeout(Duration::from_secs(2)).unwrap();
    for (from, remote) in [(1, genesis), (2, tip), (3, fork)] {
        a.open(from, None, true, true);
        let initial = recv();
        assert!(
            matches!(*initial.message,Message::Notice(ref n) if matches!(**n, Notice::Status(value) if value.head==tip))
        );
        let request = |id| {
            Arc::new(Message::Request(Request {
                id,
                query: Query::Hashes { end: 1, limit: 1 },
            }))
        };
        // The first query must not be replayed after verification.
        a.deliver(from, request(Tag::MIN));
        a.deliver(
            from,
            Arc::new(Message::notice(Notice::Status(Status {
                head: remote,
                ..status(a)
            }))),
        );
        a.deliver(from, request(Tag::MAX));
        let p = recv();
        assert_eq!(p.to, from);
        assert!(matches!(
            *p.message,
            Message::Response(Tag::MAX, ref a) if matches!(**a, Answer::Hashes { .. })
        ));
        assert_eq!(a.head(), tip);
    }
    let next = a.append(0, true);
    for _ in 0..3 {
        assert!(
            matches!(&*recv().message,Message::Notice(n) if matches!(&**n, Notice::Block(block) if block.bind()==next))
        );
    }
    assert!(net.packets.try_recv().is_err());
}

#[test]
fn completed_download_does_not_send_another_status() {
    let net = Net::new(2);
    let a = &net.peers[0];
    let b = &net.peers[1];
    let tip = a.append(0, false);
    net.connect(0, 1);
    let mut announced = HashSet::new();
    net.run(
        || b.reached(tip),
        |p| {
            if matches!(*p.message, Message::Notice(ref n) if matches!(**n, Notice::Status(_))) {
                assert!(announced.insert(p.from));
            }
            net.deliver(p);
        },
    );
    assert_eq!(announced.len(), 2);
    // The handler can only serve this read after the apply worker has finished.
    b.deliver(
        0,
        Arc::new(Message::Request(Request {
            id: Tag::MAX,
            query: Query::Hashes { end: 1, limit: 1 },
        })),
    );
    let p = net.packets.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(matches!(
        *p.message,
        Message::Response(Tag::MAX, ref a) if matches!(**a, Answer::Hashes { .. })
    ));
    assert!(net.packets.try_recv().is_err());
}

#[test]
fn lower_reply_never_shrinks_the_target_and_errors_pause_sync() {
    let net = Net::new(2);
    let a = &net.peers[0];
    let b = &net.peers[1];
    let tip = a.append(0, false);
    net.connect(0, 1);
    let mut starts = Vec::new();
    let mut failed = None;
    let seen = std::cell::Cell::new(false);
    net.run(
        || seen.get() && b.reached(tip),
        |p| {
            match &*p.message {
                Message::Notice(n) if p.from == 0 => {
                    let Notice::Status(mut value) = **n else {
                        panic!()
                    };
                    value.head.height = 2;
                    b.deliver(0, Arc::new(Message::notice(Notice::Status(value))));
                    return;
                }
                Message::Request(Request {
                    query: Query::Range { start, .. },
                    ..
                }) => starts.push(*start),
                Message::Failed(_, Failure::NotFound) => {
                    seen.set(true);
                    failed = Some(p);
                    return;
                }
                _ => {}
            }
            net.deliver(p);
        },
    );
    assert_eq!(starts, [1, 2]);
    net.deliver(failed.unwrap());
    for _ in 0..2 {
        b.deliver(
            0,
            Arc::new(Message::Request(Request {
                id: Tag::MAX,
                query: Query::Hashes { end: 1, limit: 1 },
            })),
        );
        let p = net.packets.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(
            *p.message,
            Message::Response(Tag::MAX, ref a) if matches!(**a, Answer::Hashes { .. })
        ));
    }
}
