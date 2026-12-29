use super::session::write_frames;
use super::*;
use crate::{Frame, FRAME_HEADER_SIZE};
use futures::io::{AsyncReadExt, AsyncWriteExt};
use runtime::TcpStream;
use std::time::Duration;

const TEST_TIMEOUT: Duration = Duration::from_secs(3);
const LEGACY_FRAME: [u8; 17] = [
    0, 0, 0, 8, b'1', 0xe3, 0x06, 0x92, 0x83, b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9',
];

async fn tcp_pair(runtime: &Runtime) -> (TcpStream, TcpStream) {
    let listener = runtime.bind("127.0.0.1:0".parse().unwrap()).await.unwrap();
    let address = listener.local_addr().unwrap();
    let (client, server) = futures::join!(runtime.connect(address), listener.accept());
    (client.unwrap(), server.unwrap().0)
}

async fn event(runtime: &Runtime, inbound: &mut Inbound) -> InboundEvent {
    runtime
        .timeout(TEST_TIMEOUT, inbound.recv())
        .await
        .unwrap()
        .unwrap()
}

mod flow_control;
mod framing;
mod lifecycle;
