use super::*;

#[test]
fn outbound_broadcast_shares_payload_and_charges_each_recipient() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
        let config = TransportConfig {
            max_frame_bytes: 8,
            outbound_frames: 8,
            peer_outbound_frames: 1,
            outbound_bytes: 2 * LEGACY_FRAME.len(),
            ..TransportConfig::default()
        };
        let (transport, _inbound) = Transport::new(runtime.clone(), config).unwrap();
        let (mut first_remote, first_tcp) = tcp_pair(&runtime).await;
        let (mut second_remote, second_tcp) = tcp_pair(&runtime).await;
        let first = transport.register(first_tcp).unwrap();
        let second = transport.register(second_tcp).unwrap();
        // Enqueue and inspect both credits in one poll on the single worker,
        // before either session can write and release its share.
        let sender = transport.sender();
        let shared = runtime
            .spawn(async move {
                let shared: Arc<[u8]> = Arc::from(b"23456789".as_slice());
                sender
                    .try_send_body(first.id(), b'1', shared.clone())
                    .unwrap();
                assert_eq!(
                    sender.try_send_body(first.id(), b'1', shared.clone()),
                    Err(SendError::Full)
                );
                sender
                    .try_send_body(second.id(), b'1', shared.clone())
                    .unwrap();
                assert_eq!(Arc::strong_count(&shared), 3);
                let budget = sender.state.outbound.try_acquire(FRAME_HEADER_SIZE as u32);
                assert!(
                    budget.is_none(),
                    "the global byte budget includes both recipients"
                );

                shared
            })
            .await
            .unwrap();
        for remote in [&mut first_remote, &mut second_remote] {
            let mut packet = [0; LEGACY_FRAME.len()];
            runtime
                .timeout(TEST_TIMEOUT, remote.read_exact(&mut packet))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(packet, LEGACY_FRAME);
        }
        transport.shutdown().await.unwrap();
        assert_eq!(Arc::strong_count(&shared), 1);
    });
}

#[test]
fn selected_control_frames_keep_their_credit_when_ordinary_credit_is_held() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
    let config = TransportConfig {
        inbound_frames: 1,
        peer_inbound_frames: 1,
        ..TransportConfig::default()
    };
    let (transport, mut inbound) =
        Transport::with_control_frames(runtime.clone(), config, &[19], 0).unwrap();
    let (mut client, established) = tcp_pair(&runtime).await;
    let mut bound = None;
    let connection = transport
        .register_with(established, |id| bound = Some(id))
        .unwrap();
    assert_eq!(bound, Some(connection.id()));
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Registered { id } if id == bound.unwrap())
    );
    client.write_all(&LEGACY_FRAME).await.unwrap();
    let InboundEvent::Message(ordinary) = event(&runtime, &mut inbound).await else {
        panic!("expected an ordinary transport frame");
    };
    let (frame, ordinary_credit) = ordinary.into_parts();
    assert_eq!(frame.body, b"23456789");

    crate::write_frame(&mut client, 19, &[]).await.unwrap();
    let InboundEvent::Message(control) = event(&runtime, &mut inbound).await else {
        panic!("expected a control frame while ordinary credit is held");
    };
    assert_eq!(control.frame().kind, 19);
    assert!(control.frame().body.is_empty());
    transport.shutdown().await.unwrap();
    assert!(matches!(
        event(&runtime, &mut inbound).await,
        InboundEvent::Closed { .. }
    ));
    drop(ordinary_credit);
    });
}
