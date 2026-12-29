use crate::message_codec::{decode_extension, encode_extension, estimate_decode};
use node::network::{ExtensionId, ExtensionObject};
use sys::Bytes;

use crate::WireExtension;
use field::Hash;

const VOTE: ExtensionId = ExtensionId("vote");

struct Vote(u8);
impl ExtensionObject for Vote {
    fn id(&self) -> ExtensionId {
        VOTE
    }
    fn retained_size(&self) -> usize {
        1
    }
}
impl WireExtension for Vote {
    const TYPES: &'static [(u8, ExtensionId)] = &[(107, VOTE)];
    fn encoded_len(&self) -> usize {
        1
    }
    fn encode(&self) -> Bytes {
        Bytes::from_vec(vec![self.0])
    }
    fn decode(_: u8, body: Bytes) -> sys::Ret<Self> {
        if body.len() != 1 {
            return Err(sys::errf!("bad vote length"));
        }
        Ok(Self(body[0]))
    }
}

#[test]
fn two_peers_exchange_versions_and_a_negotiated_extension_frame() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
        use crate::handshake::{exchange, LocalVersion};
        use crate::peers::PeerBook;
        let a = LocalVersion {
            key: [1; 16],
            name: String::new(),
            user_agent: "test",
            listen_port: 0,
            services: 0,
            genesis: Hash::from([1; 32]),
            chain_id: 81,
            kinds: crate::extension_kinds::<Vote>().unwrap(),
            height: 0,
        };
        let b = LocalVersion {
            key: [2; 16],
            kinds: vec![105, 107],
            ..a.clone()
        };
        let book = |key| PeerBook::new(key, &crate::Config::default(), None, Default::default());
        let (peers_a, peers_b) = (book(a.key), book(b.key));
        let (mut dial, mut accept) = {
            let listener = runtime.bind("127.0.0.1:0".parse().unwrap()).await.unwrap();
            let stream = runtime
                .connect(listener.local_addr().unwrap())
                .await
                .unwrap();
            (stream, listener.accept().await.unwrap().0)
        };
        let (remote_b, remote_a) = futures::join!(
            exchange(&runtime, &mut dial, true, &a, &peers_a, false),
            exchange(&runtime, &mut accept, false, &b, &peers_b, true),
        );
        for remote in [remote_a, remote_b] {
            assert_eq!(remote.unwrap().unwrap().kinds, [107]);
        }
        let msg = encode_extension(&Vote(42), 1).unwrap();
        transport::write_frame(&mut dial, msg.kind, &msg.body)
            .await
            .unwrap();
        let frame = transport::read_frame(&mut accept, 1).await.unwrap();
        let value = decode_extension::<Vote>(frame.kind, Bytes::from_vec(frame.body)).unwrap();
        assert_eq!(value.0, 42);
    });
}

#[test]
fn extension_round_trip_checks_kind_and_payload() {
    assert_eq!(
        crate::extension_kinds::<Vote>().unwrap(),
        [107, crate::message_codec::STATUS]
    );
    let vote = Vote(42);
    let frame = encode_extension(&vote, vote.encoded_len()).unwrap();
    assert_eq!(frame.kind, 107);
    assert_eq!(
        estimate_decode(frame.kind, &frame.body)
            .unwrap()
            .sealed_bytes,
        1
    );
    assert!(decode_extension::<Vote>(108, frame.body.clone()).is_err());
    assert_eq!(
        decode_extension::<Vote>(frame.kind, frame.body).unwrap().0,
        42
    );
    assert!(decode_extension::<Vote>(107, Bytes::from_vec(vec![1, 2])).is_err());
    assert!(encode_extension(&vote, 2).is_err());
}
