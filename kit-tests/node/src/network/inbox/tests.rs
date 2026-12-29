use super::*;
use crate::network::{
    BlockObject, NoExtension, NodeHandler, Notice, Query, ReplyOnce, Status, TxObject,
};
use chain::ParentBind;

struct Item;
impl TxObject for Item {
    fn original_len(&self) -> usize {
        1
    }
    fn hash(&self) -> field::Hash {
        field::Hash::default()
    }
}
impl BlockObject for Item {
    fn original_len(&self) -> usize {
        1
    }
    fn bind(&self) -> ParentBind {
        unreachable!()
    }
    fn parent_hash(&self) -> field::Hash {
        unreachable!()
    }
}
struct TestChain;
impl MessageTypes for TestChain {
    type Tx = Item;
    type Block = Item;
    type Extension = NoExtension;
}

fn ingress() -> NetworkIngress<TestChain> {
    NetworkIngress::new(Arc::new(Inbox::new(NetworkOptions::default(), 1024)))
}

fn tx() -> Arc<Notice<TestChain>> {
    Arc::new(Notice::Tx(Item))
}

fn status() -> Arc<Notice<TestChain>> {
    let genesis = field::Hash::default();
    Arc::new(Notice::Status(Status {
        chain_id: 0,
        genesis,
        head: ParentBind {
            height: 0,
            block_hash: genesis,
        },
    }))
}

fn open(ingress: &NetworkIngress<TestChain>, source: SourceId) {
    let handler: &dyn NodeHandler<TestChain> = ingress;
    let caps = PeerCapabilities {
        accepts_transactions: true,
        ..Default::default()
    };
    handler.on_connected(source, caps.clone()).unwrap();
    handler.on_notice(source, status(), None).unwrap();
    let next = || ingress.inbox.next(Some(Duration::ZERO)).unwrap().work;
    assert!(matches!(next(), Some(Work::Open(id, actual, _)) if id == source && actual == caps));
    assert!(matches!(next(), Some(Work::Message(_, msg)) if msg._capacity.status));
}

#[test]
fn first_status_is_an_arrival_barrier_before_priority_scheduling() {
    let ingress = ingress();
    let source = SourceId(1);
    ingress.on_connected(source, Default::default()).unwrap();
    let early = tx();
    for message in [early.clone(), Arc::new(Notice::Block(Item))] {
        ingress.on_notice(source, message, None).unwrap();
    }
    ingress
        .on_request(
            source,
            Query::Hashes { end: 1, limit: 1 },
            ReplyOnce::new(|_| panic!("early request")),
            None,
        )
        .unwrap();
    assert_eq!(Arc::strong_count(&early), 1);
    assert_eq!(ingress.inbox.lock().usage.messages, 0);
    ingress.on_notice(source, status(), None).unwrap();
    ingress
        .on_notice(source, Arc::new(Notice::Block(Item)), None)
        .unwrap();
    let next = || ingress.inbox.next(Some(Duration::ZERO)).unwrap().work;
    assert!(matches!(next(), Some(Work::Open(..))));
    assert!(matches!(next(), Some(Work::Message(_, msg)) if msg._capacity.status));
    assert!(
        matches!(next(), Some(Work::Message(_, msg)) if matches!(&msg.message, Incoming::Notice(n) if matches!(**n, Notice::Block(_))))
    );
    assert!(next().is_none());
}

#[test]
fn late_status_cannot_reopen_an_expired_source() {
    let ingress = ingress();
    let source = SourceId(7);
    ingress.on_connected(source, Default::default()).unwrap();
    ingress
        .inbox
        .lock()
        .waiting
        .insert(source, Instant::now() - Duration::from_secs(11));
    ingress.on_notice(source, status(), None).unwrap();
    assert_eq!(
        ingress.inbox.next(Some(Duration::ZERO)).unwrap().expired,
        [source]
    );
    assert_eq!(ingress.inbox.lock().usage.status, 0);
}

#[test]
fn retire_keeps_other_work_in_order_and_releases_credits() {
    let ingress = ingress();
    let (a, b) = (SourceId(1), SourceId(2));
    let permit = Arc::new(());
    for source in [a, b] {
        open(&ingress, source);
    }
    let active = ingress.inbox.lock().sources[&a].active.clone();
    ingress.on_notice(a, tx(), None).unwrap();
    ingress.on_notice(b, tx(), None).unwrap();
    ingress.inbox.check_orphans();
    ingress
        .on_request(
            a,
            Query::Hashes { end: 1, limit: 1 },
            ReplyOnce::new(|_| panic!("disconnected")),
            Some(&IngressLease::new(permit.clone())),
        )
        .unwrap();
    ingress.on_notice(b, tx(), None).unwrap();
    ingress.on_disconnected(a);
    ingress.on_disconnected(a);

    assert!(!active.load(Ordering::Acquire));
    assert_eq!(Arc::strong_count(&permit), 1);
    let state = ingress.inbox.lock();
    assert_eq!(
        (state.usage.status, state.usage.messages, state.usage.bytes),
        (0, 2, 2)
    );
    assert!(state.retired && state.has_check_orphans);
    drop(state);
    let next = || ingress.inbox.next(Some(Duration::ZERO)).unwrap().work;
    assert!(matches!(next(), Some(Work::CheckOrphans)));
    for _ in 0..2 {
        assert!(matches!(next(), Some(Work::Message(SourceId(2), _))));
    }
    assert!(next().is_none());
}

#[test]
fn old_inflight_work_cannot_release_new_source_credits() {
    let ingress = ingress();
    let source = SourceId(1);
    let enqueue = || {
        open(&ingress, source);
        ingress.on_notice(source, tx(), None).unwrap();
    };
    enqueue();
    let next = || {
        ingress
            .inbox
            .next(Some(Duration::ZERO))
            .unwrap()
            .work
            .unwrap()
    };
    let old = next();
    ingress.on_disconnected(source);
    enqueue();
    assert_eq!(ingress.inbox.lock().usage.messages, 2);
    drop(old);
    let state = ingress.inbox.lock();
    assert_eq!(state.usage.messages, 1);
    assert_eq!(state.sources[&source].usage.messages, 1);
}

#[test]
fn low_priority_saturation_reserves_capacity_for_blocks_and_close() {
    let ingress = NetworkIngress::<TestChain>::new(Arc::new(Inbox::new(
        NetworkOptions {
            max_source_inbound_messages: 4,
            ..Default::default()
        },
        1024,
    )));
    let source = SourceId(1);
    open(&ingress, source);
    for _ in 0..3 {
        ingress.on_notice(source, tx(), None).unwrap();
    }
    let token = Arc::new(());
    let lease = IngressLease::new(token.clone());
    let message = tx();
    assert_eq!(
        ingress.on_notice(source, message.clone(), Some(&lease)),
        Err(IngressError::Full)
    );
    assert_eq!(Arc::strong_count(&token), 2);
    ingress
        .on_notice(source, Arc::new(Notice::Block(Item)), None)
        .unwrap();
    let next = || {
        ingress
            .inbox
            .next(Some(Duration::ZERO))
            .unwrap()
            .work
            .unwrap()
    };
    assert!(
        matches!(next(),Work::Message(_,inbound) if inbound.message.priority()==Priority::Critical)
    );
    ingress.on_disconnected(source);
    assert_eq!(
        ingress.on_notice(source, message, Some(&lease)),
        Err(IngressError::UnknownSource)
    );
    drop(lease);
    assert_eq!(Arc::strong_count(&token), 1);
    assert_eq!(ingress.inbox.lock().usage.messages, 0);
}

#[test]
fn request_backpressure_returns_the_same_reply_handle() {
    let ingress = NetworkIngress::<TestChain>::new(Arc::new(Inbox::new(
        NetworkOptions {
            max_source_inbound_messages: 1,
            ..Default::default()
        },
        1024,
    )));
    let source = SourceId(1);
    open(&ingress, source);
    let reservation = ingress.inbox.reserve_response(source, 32).unwrap();
    let query = Query::Hashes { end: 1, limit: 1 };
    let (tx, rx) = std::sync::mpsc::channel();
    let reply = ReplyOnce::new(move |result| {
        tx.send(result.err()).unwrap();
        Ok(())
    });
    let handler: &dyn NodeHandler<TestChain> = &ingress;
    let token = Arc::new(());
    let lease = IngressLease::new(token.clone());
    let (err, reply) = handler
        .on_request(source, query, reply, Some(&lease))
        .unwrap_err();
    assert_eq!(err, IngressError::Full);
    assert_eq!(ingress.inbox.lock().usage.messages, 1);
    drop(reservation);
    handler
        .on_request(source, query, reply, Some(&lease))
        .unwrap();
    drop(lease);
    assert_eq!(Arc::strong_count(&token), 2);
    let Some(Work::Message(_, inbound)) = ingress.inbox.next(Some(Duration::ZERO)).unwrap().work
    else {
        panic!()
    };
    let Incoming::Request(request, reply) = inbound.message else {
        panic!()
    };
    assert_eq!(request, query);
    drop(inbound._lease);
    assert_eq!(Arc::strong_count(&token), 1);
    reply.send(Err(crate::network::Failure::Busy)).unwrap();
    assert_eq!(rx.recv().unwrap(), Some(crate::network::Failure::Busy));
    assert!(rx.try_recv().is_err());
}
