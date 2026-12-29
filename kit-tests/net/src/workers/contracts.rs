//! Drive the actual socket, codec workers and Node with a scripted peer.
//! The connection starts immediately after VERSION negotiation.
#[path = "../../../node/tests/support/network_contract.rs"]
mod contract;

use super::*;
use crate::message_codec::{self, BLOCK, STATUS, SYNC_SERVICE};
use base::consensus::LongestHeightForkChoice;
use chain::Chain;
use contract::Event;
use engine::{memstore::MemStorage, Engine};
use field::{Encode, Hash};
use leaf::{LeafChain, LeafEngineConfig, TestHooks, TestRules};
use node::network::{payload::ErrorResponse, NetworkChain, NoExtension, Query, Status};
use node::{Node, NodeConfig};
use runtime::TcpStream;
use std::time::Duration;

struct Config((u32, Hash));
impl NodeConfig for Config {
    type Chain = LocalChain<LeafChain>;
    fn identity(&self) -> (u32, Hash) {
        self.0
    }
    fn max_tx_bytes(&self) -> usize {
        4096
    }
}

struct Remote {
    stream: TcpStream,
    local: Arc<LocalChain<LeafChain>>,
}

// Check wire discriminators, correlation, lengths and field order independently
// of the session used by the system under test.
const GET_HASHES: u8 = 27;
const HASHES: u8 = 28;
const ERROR: u8 = 31;
impl contract::Remote for Remote {
    async fn send(&mut self, event: Event) {
        let mut body = Vec::new();
        let kind = match event {
            Event::Status(status) => {
                body = status.encode();
                STATUS
            }
            Event::Request(id, Query::Hashes { end, limit }) => {
                body.extend(id.to_be_bytes());
                body.extend(end.to_be_bytes());
                body.extend(limit.to_be_bytes());
                GET_HASHES
            }
            Event::Genesis(id, hash) => {
                body.extend(id.to_be_bytes());
                body.extend(0u64.to_be_bytes());
                body.extend(1u16.to_be_bytes());
                body.extend_from_slice(hash.as_ref());
                HASHES
            }
            Event::Error(id, reason) => {
                body.extend(id.to_be_bytes());
                ErrorResponse::from_failure(reason).encode_to(&mut body);
                ERROR
            }
            _ => unreachable!(),
        };
        transport::write_frame(&mut self.stream, kind, &body)
            .await
            .unwrap();
    }

    async fn recv(&mut self) -> Event {
        let frame = transport::read_frame(&mut self.stream, transport::MAX_FRAME_BYTES)
            .await
            .unwrap();
        let body = frame.body.as_slice();
        let number = |start| u64::from_be_bytes(body[start..start + 8].try_into().unwrap());
        match frame.kind {
            STATUS => Event::Status(Status::decode_exact(body).unwrap()),
            BLOCK => {
                let block = self
                    .local
                    .codec()
                    .decode_block(sys::Bytes::from_vec(frame.body))
                    .unwrap();
                Event::Block(block.bind().block_hash)
            }
            GET_HASHES => Event::Request(
                number(0),
                Query::Hashes {
                    end: number(8),
                    limit: u16::from_be_bytes(body[16..].try_into().unwrap()),
                },
            ),
            HASHES => {
                assert_eq!(number(8), 0);
                assert_eq!(&body[16..18], &1u16.to_be_bytes());
                Event::Genesis(
                    number(0),
                    Hash::from(<[u8; 32]>::try_from(&body[18..]).unwrap()),
                )
            }
            kind => panic!("unexpected frame {kind}"),
        }
    }
}

#[test]
fn network_contract() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
        runtime
            .timeout(Duration::from_secs(10), run(runtime.clone()))
            .await
            .unwrap();
    });
}

async fn run(runtime: runtime::Runtime) {
    let chain = Chain::open(
        Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap(),
        TestRules::new(),
        TestHooks::new(),
        LongestHeightForkChoice,
    )
    .unwrap();
    let local = Arc::new(LocalChain::<LeafChain>::new(chain).unwrap());
    let (chain_id, genesis) = local.codec().identity();
    let block = local
        .codec()
        .decode_block(leaf::genesis_ref().unwrap().bytes())
        .unwrap();
    let status = Status {
        chain_id,
        genesis,
        head: local.head().unwrap(),
    };
    let node = Arc::new(Node::open(Config((chain_id, genesis)), local.clone()).unwrap());
    let protocol = WireProtocol::for_node(node.as_ref()).unwrap();
    let config = TransportConfig::default();
    let (transport, input) = transport::Transport::with_control_frames(
        runtime.clone(),
        config.clone(),
        message_codec::CONTROL_KINDS,
        message_codec::MAX_STATUS_LEN,
    )
    .unwrap();
    let book = Arc::new(PeerBook::new(
        [1; 16],
        &crate::Config::default(),
        None,
        Default::default(),
    ));
    let shared = Arc::new(Shared::<LeafChain, NoExtension>::new(
        config,
        transport.sender(),
        protocol,
        book,
    ));
    let mut worker = node
        .attach_network(shared.clone(), Default::default())
        .unwrap();
    let handler = Arc::new(worker.ingress());
    let (queue, codecs) = start(shared.clone(), handler.clone())
        .map_err(|(err, _)| err)
        .unwrap();
    let delivery = runtime.spawn(deliver(input, handler, shared.clone(), queue));
    let listener = runtime.bind("127.0.0.1:0".parse().unwrap()).await.unwrap();
    let stream = runtime
        .connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let (socket, _) = listener.accept().await.unwrap();
    let version = PeerVersion {
        name: [0; 16],
        key: [2; 16],
        listen_port: 0,
        services: 1 | SYNC_SERVICE,
        relay: true,
        kinds: vec![STATUS],
    };
    let conn = transport
        .register_with(socket, |id| {
            shared.bind(id, Binding::new(&shared, &version))
        })
        .unwrap();
    let mut peer = Remote { stream, local };
    contract::check(
        shared.as_ref(),
        SourceId(conn.id().get()),
        &mut peer,
        status,
        block,
        64,
    )
    .await;
    transport.shutdown().await.unwrap();
    delivery.await.unwrap();
    codecs.join(&runtime).await.unwrap();
    worker.shutdown().unwrap();
}
