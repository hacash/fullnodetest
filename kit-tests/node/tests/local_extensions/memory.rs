//! Multi-node tests. Only delivery is simulated. Every endpoint has its own
//! engine, chain, policy, pool, router and block application worker.
use crate::*;
use chain::ParentBind;
use node::network::{
    Answer, Failure, HistoryCapabilities, NetworkError, NetworkWorker, Pending, Query,
    RelayOutcome, ReplyOnce, RequestError, Response, Status,
};
use node::network::{DedupKey, Message as _};
use node::production::Announcement;
use node::transactions::SubmissionMode;
use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;
use std::time::Instant;

// Test transport only. Packet tags let tests reorder, duplicate and misroute
// responses without exposing the transport's matching table to the nodes.
type Tag = std::num::NonZeroU64;
#[derive(Clone, Copy)]
struct Request {
    id: Tag,
    query: Query,
}
enum Message {
    Notice(Arc<Notice<ExtendedChain>>),
    Request(Request),
    Response(Tag, Arc<Answer<ExtendedChain>>),
    Failed(Tag, Failure),
}
impl Message {
    fn notice(value: Notice<ExtendedChain>) -> Self {
        Self::Notice(Arc::new(value))
    }
}
type Key = (SourceId, Tag);
type ResultSender =
    futures::channel::oneshot::Sender<Result<Response<ExtendedChain>, RequestError>>;
type Routes = Arc<Mutex<BTreeMap<Key, ResultSender>>>;
struct Cancel(Routes, Key);
impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.lock().unwrap().remove(&self.1);
    }
}

#[derive(Clone)]
struct Packet {
    from: usize,
    to: usize,
    message: Arc<Message>,
}

const CALL_LIMIT: usize = 8;

struct Destination {
    handler: Arc<dyn NodeHandler<ExtendedChain>>,
    matched_status: bool,
    accepts_transactions: bool,
    known: HashSet<DedupKey>,
}

struct Link {
    id: usize,
    tx: mpsc::Sender<Packet>,
    peers: Mutex<BTreeMap<SourceId, Destination>>,
    next: std::sync::atomic::AtomicU64,
    routes: Routes,
}
impl Link {
    fn new(id: usize, tx: mpsc::Sender<Packet>) -> Self {
        Self {
            id,
            tx,
            peers: Default::default(),
            next: std::sync::atomic::AtomicU64::new(1),
            routes: Default::default(),
        }
    }
    fn emit(&self, target: SourceId, message: Arc<Message>) -> Result<(), SendError> {
        self.tx
            .send(Packet {
                from: self.id,
                to: target.0 as usize,
                message,
            })
            .map_err(|_| SendError::Disconnected)
    }
}
impl Network<ExtendedChain> for Link {
    fn send(&self, target: SourceId, notice: Arc<Notice<ExtendedChain>>) -> Result<(), SendError> {
        let peers = self.peers.lock().unwrap();
        if !peers.contains_key(&target) {
            return Err(SendError::Disconnected);
        }
        self.emit(target, Arc::new(Message::Notice(notice)))
    }
    fn request(&self, to: SourceId, query: Query) -> Result<Pending<ExtendedChain>, SendError> {
        let peers = self.peers.lock().unwrap();
        if !peers.contains_key(&to) {
            return Err(SendError::Disconnected);
        }
        let mut routes = self.routes.lock().unwrap();
        if routes.keys().filter(|(source, _)| *source == to).count() >= CALL_LIMIT {
            return Err(SendError::Full);
        }
        let id = Tag::new(self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).unwrap();
        let (tx, rx) = futures::channel::oneshot::channel();
        routes.insert((to, id), tx);
        drop(routes);
        let guard = Cancel(self.routes.clone(), (to, id));
        self.emit(to, Arc::new(Message::Request(Request { id, query })))?;
        Ok(Box::pin(async move {
            let _cancel = guard;
            rx.await
                .map_err(|_| RequestError::Transport(NetworkError::Disconnected))?
        }))
    }
    fn broadcast(&self, broadcast: Broadcast<ExtendedChain>) {
        let message: Arc<Notice<ExtendedChain>> = broadcast.into();
        let key = message.dedup_key().unwrap();
        for (&target, dest) in self.peers.lock().unwrap().iter_mut() {
            if !dest.matched_status
                || (matches!(key, DedupKey::Tx(_)) && !dest.accepts_transactions)
            {
                continue;
            }
            if !dest.known.contains(&key)
                && self
                    .emit(target, Arc::new(Message::Notice(message.clone())))
                    .is_ok()
            {
                dest.known.insert(key);
            }
        }
    }
    fn disconnect(&self, source: SourceId) {
        let dest = self.peers.lock().unwrap().remove(&source);
        if let Some(dest) = dest {
            dest.handler.on_disconnected(source);
            self.routes.lock().unwrap().retain(|(s, _), _| *s != source);
        }
    }
    fn ban(&self, source: SourceId, _: Duration) {
        self.disconnect(source);
    }
}

struct Peer {
    node: Arc<Node<Config>>,
    local: Arc<ExtendedChain>,
    txs: Arc<NodeTransactions<LeafChain, Counter>>,
    worker: NetworkWorker<ExtendedChain>,
    link: Arc<Link>,
}

impl Peer {
    fn new(id: usize, tx: mpsc::Sender<Packet>, options: NetworkOptions) -> Self {
        let link = Arc::new(Link::new(id, tx));
        let chain = Chain::open(
            Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
            TestRules::new(),
            TestHooks::new(),
            LongestHeightForkChoice,
        )
        .unwrap();
        let local = Arc::new(ExtendedChain::with_extensions(chain).unwrap());
        let pool = MemTxPool::new(vec![GroupConfig {
            id: GROUP,
            ordering: TxOrdering::Fee,
            max_transactions: 16,
            max_bytes: 4096,
        }])
        .unwrap();
        let (node, txs) = Node::open_with_pool(
            Config(local.codec().identity()),
            local.clone(),
            Arc::new(pool),
            Arc::new(Pool),
        )
        .unwrap();
        let node = Arc::new(node);
        let worker = node
            .attach_network_with_policy(link.clone(), options, txs.clone())
            .unwrap();
        Self {
            node,
            local,
            txs,
            worker,
            link,
        }
    }

    fn head(&self) -> ParentBind {
        self.local.head().unwrap()
    }

    fn reached(&self, tip: ParentBind) -> bool {
        match self.local.head() {
            Ok(head) => head == tip,
            Err(e) if e.is(chain::codes::READ_PUBLISHING) => false,
            Err(e) => panic!("head read failed: {e}"),
        }
    }

    fn append(&self, branch: u64, announce: bool) -> ParentBind {
        let prev = self.head();
        let height = prev.height + 1;
        let time = VALIDATION_TIME + height * 10 + branch;
        let raw = leaf::build_block(
            prev.block_hash,
            height,
            time,
            leaf::prelude(leaf::leaf_miner_address(), time),
            vec![],
        );
        let block = self.local.codec().decode_block(raw.bytes()).unwrap();
        let bind = block.bind();
        if announce {
            let (_, relay) = self
                .node
                .submit_and_announce(block, time, Some(&self.worker.block_announcements()))
                .unwrap();
            assert_eq!(relay, Announcement::Queued);
        } else {
            self.local.submit_network_block(&block, time).unwrap();
        }
        assert_eq!(self.head(), bind);
        bind
    }

    fn open(
        &self,
        id: usize,
        initial: Option<ParentBind>,
        accepts_transactions: bool,
        full_window: bool,
    ) {
        let source = SourceId(id as u64);
        let caps = PeerCapabilities {
            history: Some(HistoryCapabilities {
                min_reply_bytes: 1,
                max_reply_bytes: 1 << 20,
                max_blocks: 2,
                max_hashes: if full_window { 256 } else { 2 },
                max_inflight: 3,
            }),
            accepts_transactions,
            ..Default::default()
        };
        self.link.peers.lock().unwrap().insert(
            source,
            Destination {
                handler: Arc::new(self.worker.ingress()),
                matched_status: false,
                accepts_transactions,
                known: HashSet::new(),
            },
        );
        self.worker.ingress().on_connected(source, caps).unwrap();
        if let Some(head) = initial {
            let (chain_id, genesis) = self.local.codec().identity();
            self.deliver(
                id,
                Arc::new(Message::notice(Notice::Status(Status {
                    chain_id,
                    genesis,
                    head,
                }))),
            );
        }
    }

    fn deliver(&self, from: usize, message: Arc<Message>) {
        // Chain handles are instance-bound. Rebind the original sealed payload
        // in the destination chain without introducing a transport wire format.
        let codec = self.local.codec();
        let source = SourceId(from as u64);
        let ingress = self.worker.ingress();
        match &*message {
            Message::Notice(n) => {
                {
                    let mut peers = self.link.peers.lock().unwrap();
                    let Some(dest) = peers.get_mut(&source) else {
                        return;
                    };
                    if let Notice::Status(status) = n.as_ref() {
                        dest.matched_status = status.matches(codec.identity());
                    } else if !dest.matched_status {
                        return;
                    }
                    if let Some(key) = n.dedup_key() {
                        dest.known.insert(key);
                    }
                }
                let n = match n.as_ref() {
                    Notice::Tx(tx) => Arc::new(Notice::Tx(codec.decode_tx(tx.bytes()).unwrap())),
                    Notice::Block(block) => {
                        Arc::new(Notice::Block(codec.decode_block(block.bytes()).unwrap()))
                    }
                    _ => n.clone(),
                };
                ingress.on_notice(source, n, None).unwrap();
            }
            Message::Request(Request { id, query }) => {
                let link = self.link.clone();
                let id = *id;
                let reply = ReplyOnce::new(move |result| {
                    link.emit(
                        source,
                        Arc::new(match result {
                            Ok(answer) => Message::Response(id, answer),
                            Err(reason) => Message::Failed(id, reason),
                        }),
                    )
                });
                ingress.on_request(source, *query, reply, None).unwrap();
            }
            Message::Response(id, _) | Message::Failed(id, _) => {
                let Some(sender) = self.link.routes.lock().unwrap().remove(&(source, *id)) else {
                    return;
                };
                let result = match &*message {
                    Message::Failed(_, failure) => Err(RequestError::Remote(*failure)),
                    Message::Response(_, answer) => {
                        let bound = match answer.as_ref() {
                            Answer::Range {
                                start,
                                max_blocks,
                                max_bytes,
                                remote_tip,
                                blocks,
                            } => Arc::new(Answer::Range {
                                start: *start,
                                max_blocks: *max_blocks,
                                max_bytes: *max_bytes,
                                remote_tip: *remote_tip,
                                blocks: blocks
                                    .iter()
                                    .map(|b| codec.decode_block(b.bytes()).unwrap())
                                    .collect(),
                            }),
                            Answer::Hashes { .. } => answer.clone(),
                        };
                        Ok(Response::new(bound, None))
                    }
                    _ => unreachable!(),
                };
                let _ = sender.send(result);
            }
        }
    }
}

struct Net {
    peers: Vec<Peer>,
    packets: mpsc::Receiver<Packet>,
}

impl Net {
    fn new(n: usize) -> Self {
        let (tx, packets) = mpsc::channel();
        let peers = (0..n)
            .map(|i| Peer::new(i, tx.clone(), NetworkOptions::default()))
            .collect();
        Self { peers, packets }
    }

    fn connect(&self, a: usize, b: usize) {
        self.peers[a].open(b, None, true, true);
        self.peers[b].open(a, None, true, true);
    }

    fn deliver(&self, p: Packet) {
        self.peers[p.to].deliver(p.from, p.message);
    }

    // A deadline detects stalls. Ordering is controlled by queued objects and
    // explicit replies, never by sleeping to guess when a router is ready.
    fn run(&self, mut done: impl FnMut() -> bool, mut handle: impl FnMut(Packet)) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(
                Instant::now() < deadline,
                "network stalled at heights {:?}",
                self.peers
                    .iter()
                    .map(|p| p.head().height)
                    .collect::<Vec<_>>()
            );
            match self.packets.recv_timeout(Duration::from_millis(10)) {
                Ok(packet) => handle(packet),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(e) => panic!("{e}"),
            }
        }
    }

    fn barrier(&self, peer: usize, from: usize) {
        let id = Tag::MAX;
        self.peers[peer].deliver(
            from,
            Arc::new(Message::Request(Request {
                id,
                query: Query::Hashes { end: 1, limit: 1 },
            })),
        );
        let seen = std::cell::Cell::new(false);
        self.run(
            || seen.get(),
            |p| {
                if p.from == peer
                    && matches!(*p.message, Message::Response(key, _) | Message::Failed(key,_) if key == id)
                {
                    seen.set(true);
                } else {
                    assert!(
                        !matches!(&*p.message, Message::Notice(n) if matches!(**n, Notice::Tx(_))),
                        "unexpected transaction relay"
                    );
                    self.deliver(p);
                }
            },
        );
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        for peer in &mut self.peers {
            peer.worker.shutdown().unwrap();
        }
    }
}

mod adapter;
mod contracts;
mod gossip;
mod limits;
mod sync;
