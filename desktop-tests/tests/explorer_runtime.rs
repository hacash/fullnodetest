//! Exercise Desktop's real backend selection without starting a WebView.
#[path = "../../../desktop/app/src/explorer/backend.rs"]
mod backend;

use backend::ExplorerRuntime;
use explorer::EmbeddedExplorer;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

fn check_help(address: SocketAddr) {
    assert!(address.ip().is_loopback());
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(2)).unwrap();
    socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(
        socket,
        "GET /help HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut reply = String::new();
    socket.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 200 "), "{address}: {reply}");
}

#[test]
fn both_desktop_backends_serve_and_stop_independently() {
    let desktop = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let tokio: ExplorerRuntime = serde_json::from_str(r#""tokio""#).unwrap();
    let independent: ExplorerRuntime = serde_json::from_str(r#""async""#).unwrap();
    let tokio_host = tokio.host(|| desktop.handle().clone()).unwrap();
    let async_host = independent
        .host(|| panic!("independent runtime borrowed the desktop executor"))
        .unwrap();
    let (first, second) = desktop.block_on(async {
        tokio::join!(
            EmbeddedExplorer::start(tokio_host),
            EmbeddedExplorer::start(async_host)
        )
    });
    let first = first.unwrap();
    let second = second.unwrap();
    let first_address = first.address();
    let second_address = second.address();
    assert_ne!(first_address, second_address);
    check_help(first_address);
    check_help(second_address);

    desktop.block_on(first.shutdown()).unwrap();
    assert!(TcpStream::connect_timeout(&first_address, Duration::from_secs(1)).is_err());
    check_help(second_address);
    desktop.block_on(second.shutdown()).unwrap();
    assert!(TcpStream::connect_timeout(&second_address, Duration::from_secs(1)).is_err());
}
