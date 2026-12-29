//! External host. Use two separate single-worker executors without Tokio.
use explorer::{EmbeddedExplorer, ExplorerConfig};
use futures_channel::oneshot;
use hascan::{Store, server};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::Duration,
};

fn get(addr: SocketAddr, path: &str) -> serde_json::Value {
    let deadline = Duration::from_secs(10);
    let mut stream = TcpStream::connect_timeout(&addr, deadline).unwrap();
    stream.set_read_timeout(Some(deadline)).unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap()
}

#[test]
fn embedded_explorer_queries_a_separate_index_and_releases_both_listeners() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("index.sqlite");
    let _store = Store::open(&path).unwrap();
    let index = runtime_async::runtime();
    let web = runtime_async::runtime();
    let socket = index
        .block_on(index.bind("127.0.0.1:0".parse().unwrap()))
        .unwrap();
    let addr = socket.local_addr().unwrap();
    let router = server::router(&path, 2, index.clone()).unwrap();
    let (stop, wait) = oneshot::channel();
    let worker = index.spawn(server::serve_loopback(socket, router, async move {
        let _ = wait.await;
    }));
    let mut cfg = ExplorerConfig::desktop();
    cfg.upstream.fullnode_url = format!("http://{addr}");
    cfg.upstream.hascan_url = format!("http://{addr}");
    let explorer = web
        .block_on(EmbeddedExplorer::start_with(
            cfg,
            explorer_http::host(web.clone()),
        ))
        .unwrap();
    let endpoint = explorer.address();
    let status = get(endpoint, "/api/index/status");
    assert_eq!(status["version"], 1, "{status}");
    web.block_on(web.timeout(Duration::from_secs(6), explorer.shutdown()))
        .unwrap()
        .unwrap();
    assert!(TcpStream::connect(endpoint).is_err());
    let _ = get(addr, "/v1/status");
    stop.send(()).unwrap();
    index
        .block_on(index.timeout(Duration::from_secs(6), worker))
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(TcpStream::connect(addr).is_err());
}
