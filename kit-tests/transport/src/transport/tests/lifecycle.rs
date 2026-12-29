use super::*;

#[test]
fn registration_outside_ambient_runtime_uses_the_injected_handle() {
    let runtime = runtime_async::runtime();
    let (mut client, established) = runtime.block_on(tcp_pair(&runtime));
    let (transport, mut inbound) =
        Transport::new(runtime.clone(), TransportConfig::default()).unwrap();
    let connection = transport.register(established).unwrap();
    let sender = transport.sender();
    let id = connection.id();
    sender
        .try_send(
            id,
            Frame {
                kind: b'1',
                body: b"23456789".to_vec(),
            },
        )
        .unwrap();

    runtime.block_on(async {
        assert!(matches!(event(&runtime, &mut inbound).await, InboundEvent::Registered { id: issued } if issued == id));
        let mut packet = [0; LEGACY_FRAME.len()];
        runtime.timeout(TEST_TIMEOUT, client.read_exact(&mut packet)).await.unwrap().unwrap();
        assert_eq!(packet, LEGACY_FRAME);

        client.write_all(&LEGACY_FRAME).await.unwrap();
        drop(client);
        let InboundEvent::Message(message) = event(&runtime, &mut inbound).await else {
            panic!("expected the complete frame before its disconnect");
        };
        assert_eq!(message.connection_id(), id);
        assert_eq!(message.into_frame(), Frame { kind: b'1', body: b"23456789".to_vec() });
        assert!(matches!(event(&runtime, &mut inbound).await, InboundEvent::Closed { id: closed, reason: CloseReason::RemoteEof } if closed == id));
        assert_eq!(connection.closed().await, CloseReason::RemoteEof);

        transport.shutdown().await.unwrap();
        assert!(runtime.timeout(TEST_TIMEOUT, inbound.recv()).await.unwrap().is_none());
        assert_eq!(sender.try_send_body(id, 1, vec![]), Err(SendError::Closed));
    });
}

#[test]
fn saturated_ingress_preserves_close_without_waiting_for_the_consumer() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
    let config = TransportConfig {
        max_connections: 1,
        max_frame_bytes: 8,
        inbound_frames: 1,
        inbound_bytes: LEGACY_FRAME.len(),
        ..TransportConfig::default()
    };
    let (transport, mut inbound) = Transport::new(runtime.clone(), config).unwrap();
    let (mut client, established) = tcp_pair(&runtime).await;
    let connection = transport.register(established).unwrap();
    let id = connection.id();
    client.write_all(&LEGACY_FRAME).await.unwrap();
    client.write_all(&LEGACY_FRAME).await.unwrap();
    runtime.timeout(TEST_TIMEOUT, async {
        while inbound.receiver.len() != 2 {
            runtime.yield_now().await;
        }
    })
    .await
    .unwrap();

    runtime.timeout(TEST_TIMEOUT, transport.shutdown())
        .await
        .unwrap()
        .unwrap();
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Registered { id: registered } if registered == id)
    );
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Message(frame) if frame.connection_id() == id)
    );
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Closed { id: closed, reason: CloseReason::Shutdown } if closed == id)
    );
    assert!(inbound.recv().await.is_none());
    });
}

#[test]
fn closed_event_reclaims_the_slot_and_new_mounts_use_fresh_ids() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
    let config = TransportConfig {
        max_connections: 1,
        ..TransportConfig::default()
    };
    let (transport, mut inbound) = Transport::new(runtime.clone(), config).unwrap();
    let (_client, established) = tcp_pair(&runtime).await;
    let first = transport.register(established).unwrap();
    let sender = transport.sender();
    assert!(sender.disconnect(first.id()));
    assert_eq!(
        runtime.timeout(TEST_TIMEOUT, first.closed()).await.unwrap(),
        CloseReason::Disconnected
    );
    let (_unused, established) = tcp_pair(&runtime).await;
    assert!(matches!(
        transport.register(established),
        Err(RegisterError::AtCapacity)
    ));
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Registered { id } if id == first.id())
    );
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Closed { id, .. } if id == first.id())
    );

    let (other, mut other_inbound) =
        Transport::new(runtime.clone(), TransportConfig::default()).unwrap();
    let (mut remote, established) = tcp_pair(&runtime).await;
    let second = other.register(established).unwrap();
    assert_ne!(first.id(), second.id());
    transport.shutdown().await.unwrap();
    assert_eq!(
        other
            .sender()
            .try_send_body(first.id(), b'1', b"23456789".to_vec()),
        Err(SendError::UnknownConnection)
    );
    other
        .sender()
        .try_send_body(second.id(), b'1', b"23456789".to_vec())
        .unwrap();
    let mut packet = [0; LEGACY_FRAME.len()];
    runtime.timeout(TEST_TIMEOUT, remote.read_exact(&mut packet))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(packet, LEGACY_FRAME);
    other.shutdown().await.unwrap();
    assert!(
        matches!(event(&runtime, &mut other_inbound).await, InboundEvent::Registered { id } if id == second.id())
    );
    });
}
