use super::*;

#[test]
fn sync_buffers_reordered_ranges_and_refills_a_short_prefix() {
    let (tx, packets) = mpsc::channel();
    let net = Net {
        peers: vec![
            Peer::new(
                0,
                tx.clone(),
                NetworkOptions {
                    serve_max_blocks: 1,
                    ..Default::default()
                },
            ),
            Peer::new(1, tx, NetworkOptions::default()),
        ],
        packets,
    };
    let [a, b] = net.peers.as_slice() else {
        unreachable!()
    };
    for _ in 0..11 {
        a.append(0, false);
    }
    let tip = a.head();
    net.connect(0, 1);
    let mut first = None;
    let mut requests = Vec::new();
    let mut reordered = false;
    net.run(
        || b.reached(tip),
        |p| {
            match &*p.message {
                Message::Request(Request {
                    query: Query::Range {start,max_blocks,..}, ..
                }) => {
                    assert!(*max_blocks <= 2);
                    requests.push((*start,*max_blocks));
                }
                Message::Response(_, answer)
                    if matches!(&**answer, Answer::Range { start: 1, max_blocks:2, blocks,.. } if blocks.len()==1) =>
                {
                    first = Some(p);
                    return;
                }
                Message::Response(_, answer)
                    if matches!(**answer, Answer::Range { start: 3, .. }) =>
                {
                    net.deliver(p.clone());
                    net.deliver(p); // late duplicate cannot consume another call
                    net.deliver(first.take().unwrap());
                    reordered = true;
                    return;
                }
                _ => {}
            }
            net.deliver(p);
        },
    );
    assert!(reordered);
    assert!(requests.contains(&(2, 1)));
    assert_eq!(
        b.local.block_hashes(11, 11).unwrap(),
        a.local.block_hashes(11, 11).unwrap()
    );
}

#[test]
fn fork_checks_inclusive_suffix_then_switches_heads() {
    let net = Net::new(2);
    let [a, b] = net.peers.as_slice() else {
        unreachable!()
    };
    for _ in 0..2 {
        assert_eq!(a.append(0, false), b.append(0, false));
    }
    for _ in 0..2 {
        b.append(1, false);
    }
    for _ in 0..4 {
        a.append(2, false);
    }
    assert_ne!(
        a.local.block_hashes(4, 1).unwrap(),
        b.local.block_hashes(4, 1).unwrap()
    );
    net.connect(0, 1);
    let mut probes = Vec::new();
    let mut starts = Vec::new();
    net.run(
        || b.reached(a.head()),
        |p| {
            match &*p.message {
                Message::Request(Request {
                    query: Query::Hashes { end, limit },
                    ..
                }) => probes.push((*end, *limit)),
                Message::Request(Request {
                    query: Query::Range { start, .. },
                    ..
                }) => starts.push(*start),
                _ => {}
            }
            net.deliver(p);
        },
    );
    assert_eq!(probes, [(4, 5)]);
    assert_eq!(starts[0], 3);
    assert_eq!(
        b.local.block_hashes(6, 6).unwrap(),
        a.local.block_hashes(6, 6).unwrap()
    );
}

#[test]
fn short_hash_windows_stop_at_the_verified_genesis() {
    let net = Net::new(2);
    let [a, b] = net.peers.as_slice() else {
        unreachable!()
    };
    for _ in 0..4 {
        a.append(1, false);
        b.append(2, false);
    }
    let tip = a.append(1, false);
    a.open(1, None, true, true);
    b.open(0, None, true, false);
    let mut probes = Vec::new();
    let mut starts = Vec::new();
    net.run(
        || b.reached(tip),
        |p| {
            if let Message::Request(req) = &*p.message {
                match req.query {
                    Query::Hashes { end, limit } => probes.push((end, limit)),
                    Query::Range { start, .. } => starts.push(start),
                }
            }
            net.deliver(p);
        },
    );
    assert_eq!(probes, [(4, 2), (2, 2)]);
    assert_eq!(starts.first(), Some(&1));
}

#[test]
fn remote_error_cancels_all_ranges_and_waits_for_an_independent_event() {
    use node::network::Failure;
    let net = Net::new(3);
    let p = &net.peers;
    let client = &p[2];
    for _ in 0..6 {
        assert_eq!(p[0].append(0, false), p[1].append(0, false));
    }
    let tip = p[0].head();
    // Give only the client an initial status. No late status from the
    // simulated wire may act as a second trigger while checking cancellation.
    client.open(0, Some(tip), true, true);
    client.open(1, Some(client.head()), true, true);
    let mut ids = vec![];
    let mut statuses = 0;
    while ids.len() < 3 || statuses < 2 {
        let packet = net.packets.recv_timeout(Duration::from_secs(3)).unwrap();
        if matches!(*packet.message, Message::Notice(ref n) if matches!(**n, Notice::Status(_))) {
            statuses += 1;
            continue;
        }
        assert_eq!((packet.from, packet.to), (2, 0));
        let Message::Request(Request {
            id,
            query: Query::Range { .. },
        }) = *packet.message
        else {
            panic!("expected a range request")
        };
        ids.push(id);
    }
    let failed = Arc::new(Message::Failed(ids[0], Failure::Busy));
    client.deliver(1, failed.clone());
    net.barrier(2, 1);
    assert_eq!(client.head().height, 0);

    client.deliver(0, failed.clone());
    client.deliver(0, failed);
    let deadline = Instant::now() + Duration::from_secs(3);
    while !client.link.routes.lock().unwrap().is_empty() {
        assert!(
            Instant::now() < deadline,
            "other requests were not cancelled"
        );
        std::thread::yield_now();
    }
    net.barrier(2, 1);
    assert!(client.link.routes.lock().unwrap().is_empty());
    assert!(net
        .packets
        .recv_timeout(Duration::from_millis(150))
        .is_err());
    assert!(client.link.peers.lock().unwrap().contains_key(&SourceId(0)));
    // A fresh status supplies a new target. Timer ticks alone cannot restart.
    let tip = p[1].append(0, false);
    p[1].open(2, Some(client.head()), true, true);
    let mut fallback = Vec::new();
    net.run(
        || client.reached(tip),
        |packet| {
            if let Message::Request(Request {
                id,
                query: Query::Range { start, .. },
            }) = *packet.message
            {
                assert_eq!(packet.to, 1);
                assert!(!ids.contains(&id));
                fallback.push(start);
            }
            net.deliver(packet);
        },
    );
    assert_eq!(fallback, [1, 3, 5, 7]);
    assert_eq!(client.head(), tip);
}

#[test]
fn live_block_arriving_before_the_final_range_is_replayed_after_sync() {
    let net = Net::new(2);
    let [a, b] = net.peers.as_slice() else {
        unreachable!()
    };
    a.append(0, false);
    net.connect(0, 1);
    let mut latest = None;
    let mut held = None;
    let delivered = std::cell::Cell::new(false);
    net.run(
        || delivered.get(),
        |p| {
            match &*p.message {
                Message::Response(_, answer)
                    if matches!(&**answer, Answer::Range { start: 1, blocks,.. } if blocks.len()==1) =>
                {
                    held = Some(p);
                    latest = Some(a.append(0, true));
                }
                Message::Notice(ref n) if matches!(**n, Notice::Block(_)) => {
                    net.deliver(p);
                    // Make the pending announcement observable before resuming the range.
                    net.barrier(1, 0);
                    net.deliver(held.take().unwrap());
                    delivered.set(true);
                }
                _ => net.deliver(p),
            }
        },
    );
    net.run(
        || b.reached(latest.unwrap()),
        |p| {
            if let Message::Request(r) = &*p.message {
                assert!(matches!(r.query, Query::Range { start: 2, .. }));
            }
            net.deliver(p);
        },
    );
}

#[test]
fn download_timeout_cancels_the_window_and_ignores_late_packets() {
    let (tx, rx) = mpsc::channel();
    let mut client = Peer::new(
        0,
        tx,
        NetworkOptions {
            progress_timeout: Duration::from_millis(100),
            ..NetworkOptions::default()
        },
    );
    let genesis = client.head();
    client.open(
        1,
        Some(ParentBind {
            height: 6,
            block_hash: Hash::from([7; 32]),
        }),
        true,
        true,
    );
    let timeout = Duration::from_secs(3);
    let mut requests = vec![];
    while requests.len() < 3 {
        let packet = rx.recv_timeout(timeout).unwrap();
        if let Message::Request(request) = *packet.message {
            requests.push(request);
        }
    }
    let deadline = Instant::now() + timeout;
    while !client.link.peers.lock().unwrap().is_empty() {
        assert!(
            Instant::now() < deadline,
            "download timeout did not retire the source"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(client.link.routes.lock().unwrap().is_empty());
    for request in requests {
        client.deliver(1, Arc::new(Message::Failed(request.id, Failure::Busy)));
    }
    client.worker.shutdown().unwrap();
    assert_eq!(client.head(), genesis);
}

#[test]
fn matching_tip_also_requests_the_inclusive_suffix() {
    let net = Net::new(2);
    let [a, b] = net.peers.as_slice() else {
        unreachable!()
    };
    for _ in 0..4 {
        assert_eq!(a.append(0, false), b.append(0, false));
    }
    let tip = a.append(0, false);
    net.connect(0, 1);
    let mut probes = Vec::new();
    net.run(
        || b.reached(tip),
        |packet| {
            if let Message::Request(Request {
                query: Query::Hashes { end, limit },
                ..
            }) = *packet.message
            {
                probes.push((end, limit));
            }
            net.deliver(packet);
        },
    );
    assert_eq!(probes, [(4, 5)]);
    assert!(b.link.routes.lock().unwrap().is_empty());
}

#[test]
fn later_tip_extends_an_active_window_without_a_second_status() {
    let net = Net::new(2);
    let (a, b) = (&net.peers[0], &net.peers[1]);
    for _ in 0..7 {
        a.append(0, false);
    }
    let tip = a.head();
    net.connect(0, 1);
    let mut starts = vec![];
    net.run(
        || b.reached(tip),
        |p| {
            match &*p.message {
                Message::Notice(n) if p.from == 0 => {
                    let Notice::Status(mut status) = **n else {
                        panic!()
                    };
                    status.head.height = 1;
                    b.deliver(0, Arc::new(Message::notice(Notice::Status(status))));
                    return;
                }
                Message::Request(Request {
                    query: Query::Range { start, .. },
                    ..
                }) => starts.push(*start),
                _ => {}
            }
            net.deliver(p);
        },
    );
    assert_eq!(starts, [1, 2, 4, 6]);
}

#[test]
fn reorg_between_batches_restarts_at_the_committed_head_without_disconnect() {
    let net = Net::new(3);
    let (a, b, other) = (&net.peers[0], &net.peers[1], &net.peers[2]);
    for _ in 0..5 {
        a.append(0, false);
        other.append(1, false);
    }
    let mut replaced = false;
    let mut probes = Vec::new();
    net.connect(0, 1);
    net.run(
        || b.reached(a.head()),
        |p| {
            match &*p.message {
                Message::Request(Request {
                    query: Query::Hashes { end, limit },
                    ..
                }) => probes.push((*end, *limit)),
                Message::Response(id, answer) if !replaced => {
                    if let Answer::Range {
                        start: 3,
                        max_blocks,
                        max_bytes,
                        remote_tip,
                        ..
                    } = answer.as_ref()
                    {
                        let (_, blocks) = other
                            .local
                            .network_blocks(3, *max_blocks as usize, *max_bytes as usize)
                            .unwrap();
                        b.deliver(
                            0,
                            Arc::new(Message::Response(
                                *id,
                                Arc::new(Answer::Range {
                                    start: 3,
                                    max_blocks: *max_blocks,
                                    max_bytes: *max_bytes,
                                    remote_tip: *remote_tip,
                                    blocks: blocks.into(),
                                }),
                            )),
                        );
                        replaced = true;
                        return;
                    }
                }
                _ => {}
            }
            net.deliver(p);
        },
    );
    assert!(replaced);
    assert_eq!(probes, [(2, 3)]);
    assert!(b.link.peers.lock().unwrap().contains_key(&SourceId(0)));
}

#[test]
fn inconsistent_blocks_in_one_batch_retire_the_source() {
    let net = Net::new(3);
    let (a, b, other) = (&net.peers[0], &net.peers[1], &net.peers[2]);
    for _ in 0..2 {
        a.append(0, false);
        other.append(1, false);
    }
    net.connect(0, 1);
    net.run(
        || !b.link.peers.lock().unwrap().contains_key(&SourceId(0)),
        |p| {
            if let Message::Response(id, answer) = &*p.message {
                let Answer::Range {
                    start,
                    max_blocks,
                    max_bytes,
                    remote_tip,
                    ..
                } = answer.as_ref()
                else {
                    panic!()
                };
                let mut blocks = a.local.network_blocks(1, 1, 4096).unwrap().1;
                blocks.extend(other.local.network_blocks(2, 1, 4096).unwrap().1);
                b.deliver(
                    0,
                    Arc::new(Message::Response(
                        *id,
                        Arc::new(Answer::Range {
                            start: *start,
                            max_blocks: *max_blocks,
                            max_bytes: *max_bytes,
                            remote_tip: *remote_tip,
                            blocks: blocks.into(),
                        }),
                    )),
                );
                return;
            }
            net.deliver(p);
        },
    );
    assert_eq!(b.head().height, 0);
}

#[test]
fn transport_failure_replans_from_an_already_known_peer() {
    let net = Net::new(3);
    let client = &net.peers[2];
    let recv = || net.packets.recv_timeout(Duration::from_secs(2)).unwrap();
    let peer_tip = |height| ParentBind {
        height,
        ..client.head()
    };
    client.open(0, Some(peer_tip(4)), true, true);
    assert!(matches!(*recv().message, Message::Notice(_)));
    let first = recv();
    let Message::Request(request) = *first.message else {
        panic!()
    };
    assert_eq!(first.to, 0);
    assert!(matches!(*recv().message, Message::Request(_)));
    client.open(1, Some(peer_tip(2)), true, true);
    assert!(matches!(*recv().message, Message::Notice(_)));
    net.barrier(2, 1);

    // No new Status, disconnection or block event will wake the planner.
    let sender = client
        .link
        .routes
        .lock()
        .unwrap()
        .remove(&(SourceId(0), request.id))
        .unwrap();
    assert!(sender
        .send(Err(RequestError::Transport(NetworkError::Undeliverable)))
        .is_ok());
    let next = recv();
    assert_eq!(next.to, 1);
    assert!(matches!(
        *next.message,
        Message::Request(Request {
            query: Query::Range {
                start: 1,
                max_blocks: 2,
                ..
            },
            ..
        })
    ));
    assert!(client
        .link
        .routes
        .lock()
        .unwrap()
        .keys()
        .all(|(id, _)| *id == SourceId(1)));
}
