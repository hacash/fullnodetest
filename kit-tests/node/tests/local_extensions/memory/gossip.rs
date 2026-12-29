use super::*;

#[test]
fn higher_orphan_recovers_by_normal_sync() {
    let net = Net::new(2);
    let [a, b] = net.peers.as_slice() else {
        unreachable!()
    };
    assert_eq!(a.append(0, false), b.append(0, false));
    a.open(1, Some(b.head()), true, true);
    b.open(0, Some(a.head()), true, true);
    net.barrier(0, 1);
    net.barrier(1, 0);
    a.append(0, false);
    let tip = a.append(0, true);
    let mut queries = vec![];
    net.run(
        || b.reached(tip),
        |p| {
            if let Message::Request(r) = &*p.message {
                queries.push(r.query);
            }
            net.deliver(p);
        },
    );
    assert!(matches!(
        queries.as_slice(),
        [
            Query::Hashes { end: 1, limit: 2 },
            Query::Range { start: 2, .. }
        ]
    ));
}

#[test]
fn admitted_transaction_crosses_two_hops_once_and_respects_opt_out() {
    let net = Net::new(4);
    let p = &net.peers;
    for other in [0, 2, 3] {
        p[1].open(other, Some(p[other].head()), other != 3, true);
        p[other].open(1, Some(p[1].head()), true, true);
        net.barrier(other, 1);
    }
    net.barrier(1, 0);
    let tx = transfer_tx(
        &leaf_account(1),
        &Address::from(*leaf_account(2).address()),
        10,
        10,
        VALIDATION_TIME,
    )
    .unwrap();
    assert!(
        p[0].txs
            .submit_transaction(&tx, SubmissionMode::Relay, VALIDATION_TIME)
            .unwrap()
            .relay
    );
    assert_eq!(
        p[0].worker
            .tx_relay()
            .enqueue(p[0].local.codec().bind_tx(tx.clone()).unwrap()),
        RelayOutcome::Queued
    );
    let mut hops = Vec::new();
    net.run(
        || p[2].txs.pool().get(&tx.id()).unwrap().is_some(),
        |packet| {
            if matches!(*packet.message, Message::Notice(ref n) if matches!(**n, Notice::Tx(_))) {
                hops.push((packet.from, packet.to));
                if packet.from == 0 {
                    net.deliver(packet.clone());
                }
            }
            net.deliver(packet);
        },
    );
    net.barrier(1, 0);
    net.barrier(2, 1);
    assert_eq!(hops, [(0, 1), (1, 2)]);
    for peer in &p[..3] {
        assert_eq!(
            peer.txs.pool().get(&tx.id()).unwrap().unwrap().hash(),
            tx.hash()
        );
    }
    assert!(p[3].txs.pool().get(&tx.id()).unwrap().is_none());

    // A fee bump replaces the same pool entry but has a new relay key.
    let bumped = transfer_tx(
        &leaf_account(1),
        &Address::from(*leaf_account(2).address()),
        10,
        20,
        VALIDATION_TIME,
    )
    .unwrap();
    assert_eq!(tx.id(), bumped.id());
    assert_ne!(tx.hash(), bumped.hash());
    assert!(
        p[0].txs
            .submit_transaction(&bumped, SubmissionMode::Relay, VALIDATION_TIME)
            .unwrap()
            .relay
    );
    assert_eq!(
        p[0].worker
            .tx_relay()
            .enqueue(p[0].local.codec().bind_tx(bumped.clone()).unwrap()),
        RelayOutcome::Queued
    );
    let mut hops = vec![];
    net.run(
        || {
            p[2].txs
                .pool()
                .get(&tx.id())
                .unwrap()
                .is_some_and(|seen| seen.hash() == bumped.hash())
        },
        |packet| {
            if let Message::Notice(n) = &*packet.message {
                if let Notice::Tx(_) = **n {
                    assert_eq!(n.dedup_key(), Some(DedupKey::Tx(bumped.hash())));
                    hops.push((packet.from, packet.to));
                }
            }
            net.deliver(packet);
        },
    );
    assert_eq!(hops, [(0, 1), (1, 2)]);
    assert!(p[3].txs.pool().get(&tx.id()).unwrap().is_none());
}

#[test]
fn same_height_orphan_waits_for_its_announced_parent() {
    let net = Net::new(2);
    let producer = &net.peers[0];
    let receiver = &net.peers[1];
    let genesis = producer.head();
    producer.open(1, Some(genesis), true, true);
    receiver.open(0, Some(genesis), true, true);
    net.barrier(0, 1);
    net.barrier(1, 0);
    let canonical = producer.append(0, false);
    let tip = producer.append(0, false);
    let side = |prev: ParentBind| {
        let time = VALIDATION_TIME + prev.height * 10 + 11;
        let raw = leaf::build_block(
            prev.block_hash,
            prev.height + 1,
            time,
            leaf::prelude(leaf::leaf_miner_address(), time),
            vec![],
        );
        producer.local.codec().decode_block(raw.bytes()).unwrap()
    };
    let parent = side(genesis);
    let child = side(parent.bind());
    producer
        .local
        .submit_network_block(&parent, VALIDATION_TIME + 100)
        .unwrap();
    assert_ne!(parent.bind(), canonical);
    assert_eq!(producer.head(), tip);
    receiver.append(0, false);
    receiver.append(0, false);
    let expected = child.bind();
    receiver.deliver(0, Arc::new(Message::notice(Notice::Block(child))));
    net.barrier(1, 0);
    assert!(!receiver.local.known_network_block(expected).unwrap());
    receiver.deliver(0, Arc::new(Message::notice(Notice::Block(parent))));
    net.run(
        || {
            receiver
                .local
                .known_network_block(expected)
                .unwrap_or(false)
        },
        |packet| {
            assert!(!matches!(*packet.message, Message::Request(_)));
            net.deliver(packet);
        },
    );
    assert_eq!(receiver.head(), tip);
}
