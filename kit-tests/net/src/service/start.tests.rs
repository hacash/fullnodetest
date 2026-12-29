#[cfg(test)]
#[test]
fn disabled_inbound_does_not_bind_even_a_configured_port() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
        let busy = runtime.bind("127.0.0.1:0".parse().unwrap()).await.unwrap();
        let addr = busy.local_addr().unwrap();
        let mut config = crate::Config {
            accept_nodes: false,
            listen_ip: addr.ip(),
            listen_port: addr.port(),
            ..Default::default()
        };
        assert!(bind_listener(&runtime, &config).await.unwrap().is_none());
        config.accept_nodes = true;
        assert!(bind_listener(&runtime, &config).await.is_err());
        config.listen_port = 0;
        assert!(bind_listener(&runtime, &config).await.unwrap().is_none());
    });
}
