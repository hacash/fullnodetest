//! Public consumer with no dependency on the mainnet host or its executor.
use runtime::JoinError;
use std::time::Duration;
use transport::{InboundEvent, Transport, TransportConfig};

#[test]
fn independent_workers_exchange_frames_and_shutdown_separately() {
    let left = runtime_async::runtime();
    let right = runtime_async::runtime();
    let listen = left
        .block_on(left.bind("127.0.0.1:0".parse().unwrap()))
        .unwrap();
    let socket = right
        .block_on(right.connect(listen.local_addr().unwrap()))
        .unwrap();
    let (peer, _) = left.block_on(listen.accept()).unwrap();
    let (a, mut received) = Transport::new(left.clone(), TransportConfig::default()).unwrap();
    let (b, mut sent) = Transport::new(right.clone(), TransportConfig::default()).unwrap();
    let local = a.register(peer).unwrap();
    let remote = b.register(socket).unwrap();
    assert_ne!(local.id(), remote.id());
    let wait = Duration::from_secs(5);
    assert!(
        matches!(left.block_on(left.timeout(wait, received.recv())).unwrap(),
        Some(InboundEvent::Registered { id }) if id == local.id())
    );
    assert!(
        matches!(right.block_on(right.timeout(wait, sent.recv())).unwrap(),
        Some(InboundEvent::Registered { id }) if id == remote.id())
    );
    b.sender()
        .try_send_body(remote.id(), 17, b"isolated")
        .unwrap();
    let Some(InboundEvent::Message(frame)) =
        left.block_on(left.timeout(wait, received.recv())).unwrap()
    else {
        panic!("expected first payload")
    };
    assert_eq!(frame.connection_id(), local.id());
    assert_eq!(frame.frame().kind, 17);
    assert_eq!(frame.frame().body, b"isolated");
    drop(frame);
    left.block_on(left.timeout(wait, a.shutdown()))
        .unwrap()
        .unwrap();
    drop((listen, left));
    assert!(
        matches!(right.block_on(right.timeout(wait, sent.recv())).unwrap(),
        Some(InboundEvent::Closed { id, .. }) if id == remote.id())
    );
    let job = right.spawn(async { 123 });
    assert_eq!(right.block_on(right.timeout(wait, job)).unwrap(), Ok(123));
    right
        .block_on(right.timeout(wait, b.shutdown()))
        .unwrap()
        .unwrap();
}

#[test]
fn cancellation_is_local_and_timers_progress_while_a_worker_blocks() {
    let rt = runtime_async::runtime();
    let limit = Duration::from_secs(5);
    let (release, gate) = std::sync::mpsc::channel();
    let blocking = rt.spawn_blocking(move || gate.recv_timeout(limit));
    let abandoned = rt.spawn(std::future::pending::<()>());
    abandoned.abort();
    assert_eq!(
        rt.block_on(rt.timeout(limit, abandoned)).unwrap(),
        Err(JoinError::Cancelled)
    );
    let timer = rt.sleep(Duration::from_millis(5));
    rt.block_on(rt.timeout(limit, rt.spawn(timer)))
        .unwrap()
        .unwrap();
    release.send(42).unwrap();
    assert_eq!(
        rt.block_on(rt.timeout(limit, blocking)).unwrap().unwrap(),
        Ok(42)
    );
}
