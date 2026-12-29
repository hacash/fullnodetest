//! Run the same observable behavior against each adapter. Only the simulated
//! remote endpoint sees correlation tags. The Node uses the public API.
use field::Hash;
use node::network::{
    Answer, Broadcast, Failure, MessageTypes, Network, NetworkError, Notice, Query, RequestError,
    SendError, SourceId, Status,
};
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Status(Status),
    Block(Hash),
    Request(u64, Query),
    Genesis(u64, Hash),
    Error(u64, Failure),
}

pub trait Remote {
    async fn send(&mut self, event: Event);
    async fn recv(&mut self) -> Event;

    async fn request_id(&mut self, expected: Query) -> u64 {
        let Event::Request(id, query) = self.recv().await else {
            panic!("expected a single request")
        };
        assert_eq!(query, expected);
        id
    }
}

pub async fn check<C: MessageTypes>(
    network: &dyn Network<C>,
    source: SourceId,
    remote: &mut impl Remote,
    status: Status,
    genesis: C::Block,
    capacity: usize,
) {
    let query = Query::Hashes { end: 0, limit: 1 };
    let block = Arc::new(Notice::Block(genesis));
    let broadcast = || network.broadcast(Broadcast::from_shared(block.clone()).unwrap());
    let request = || network.request(source, query);

    // An answered request is a barrier. No delay-based negative assertions.
    assert_eq!(remote.recv().await, Event::Status(status));
    broadcast();
    remote.send(Event::Request(400, query)).await;
    remote.send(Event::Status(status)).await;
    remote.send(Event::Request(401, query)).await;
    assert_eq!(remote.recv().await, Event::Genesis(401, status.genesis));

    broadcast();
    broadcast();
    assert_eq!(remote.recv().await, Event::Block(status.genesis));
    let cancelled = request().unwrap();
    let stale = remote.request_id(query).await;
    drop(cancelled);

    // Same query, different futures. Late and duplicate replies must not
    // complete a newer call. The successful reply arrives out of order.
    let first = request().unwrap();
    let a = remote.request_id(query).await;
    let second = request().unwrap();
    let b = remote.request_id(query).await;
    assert!(a != b && a != stale && b != stale);
    remote.send(Event::Error(stale, Failure::Pruned)).await;
    remote.send(Event::Genesis(b, status.genesis)).await;
    remote.send(Event::Error(b, Failure::NotFound)).await;
    remote.send(Event::Error(a, Failure::Busy)).await;
    assert!(matches!(
        first.await,
        Err(RequestError::Remote(Failure::Busy))
    ));
    assert!(
        matches!(&*second.await.unwrap().answer, Answer::Hashes { end: 0, hashes }
        if hashes.as_ref() == [status.genesis])
    );

    // Drain each outgoing frame so only live call slots can cause Full.
    let mut live = Vec::new();
    for _ in 0..capacity {
        live.push(request().unwrap());
        remote.request_id(query).await;
    }
    assert!(matches!(request(), Err(SendError::Full)));
    drop(live.pop().unwrap());
    live.push(request().unwrap());
    remote.request_id(query).await;

    network.disconnect(source);
    for pending in live {
        assert!(matches!(
            pending.await,
            Err(RequestError::Transport(NetworkError::Disconnected))
        ));
    }
    assert!(matches!(request(), Err(SendError::Disconnected)));
    assert_eq!(network.send(source, block), Err(SendError::Disconnected));
}
