use super::*;
#[path = "../../support/network_contract.rs"]
mod contract;
use contract::Event;

struct Remote<'a>(&'a Net);
impl contract::Remote for Remote<'_> {
    async fn send(&mut self, event: Event) {
        let message = match event {
            Event::Status(status) => Message::notice(Notice::Status(status)),
            Event::Request(id, query) => Message::Request(Request {
                id: Tag::new(id).unwrap(),
                query,
            }),
            Event::Genesis(id, hash) => Message::Response(
                Tag::new(id).unwrap(),
                Arc::new(Answer::Hashes {
                    end: 0,
                    hashes: Arc::new([hash]),
                }),
            ),
            Event::Error(id, failure) => Message::Failed(Tag::new(id).unwrap(), failure),
            Event::Block(_) => unreachable!(),
        };
        self.0.peers[0].deliver(1, Arc::new(message));
    }
    async fn recv(&mut self) -> Event {
        let packet = self.0.packets.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((packet.from, packet.to), (0, 1));
        match packet.message.as_ref() {
            Message::Notice(n) => match n.as_ref() {
                Notice::Status(s) => Event::Status(*s),
                Notice::Block(b) => Event::Block(b.bind().block_hash),
                _ => panic!("unexpected notice"),
            },
            Message::Request(req) => Event::Request(req.id.get(), req.query),
            Message::Response(id, a) => match a.as_ref() {
                Answer::Hashes { end: 0, hashes } if hashes.len() == 1 => {
                    Event::Genesis(id.get(), hashes[0])
                }
                _ => panic!("expected genesis hash"),
            },
            Message::Failed(id, reason) => Event::Error(id.get(), *reason),
        }
    }
}

#[test]
fn network_contract() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
        let net = Net::new(1);
        let peer = &net.peers[0];
        let (chain_id, genesis) = peer.local.codec().identity();
        let status = Status {
            chain_id,
            genesis,
            head: peer.head(),
        };
        let block = peer
            .local
            .codec()
            .decode_block(leaf::genesis_ref().unwrap().bytes())
            .unwrap();
        peer.open(1, None, true, true);
        runtime
            .timeout(
                Duration::from_secs(5),
                contract::check(
                    peer.link.as_ref(),
                    SourceId(1),
                    &mut Remote(&net),
                    status,
                    block,
                    CALL_LIMIT,
                ),
            )
            .await
            .unwrap();
    });
}
