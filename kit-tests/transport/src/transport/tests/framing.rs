use super::*;

#[test]
fn malformed_length_and_checksum_close_the_connection() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
    let config = TransportConfig {
        max_frame_bytes: 8,
        ..TransportConfig::default()
    };
    let (transport, mut inbound) = Transport::new(runtime.clone(), config).unwrap();
    let mut invalid_length = LEGACY_FRAME;
    invalid_length[3] = 9;
    let mut invalid_checksum = LEGACY_FRAME;
    invalid_checksum[5] ^= 1;
    for (packet, reason) in [
        (
            &invalid_length[..FRAME_HEADER_SIZE],
            CloseReason::InvalidFrameLength,
        ),
        (invalid_checksum.as_slice(), CloseReason::InvalidChecksum),
    ] {
        let (mut client, established) = tcp_pair(&runtime).await;
        let id = transport.register(established).unwrap().id();
        client.write_all(packet).await.unwrap();
        assert!(
            matches!(event(&runtime, &mut inbound).await, InboundEvent::Registered { id: opened } if opened == id)
        );
        assert!(
            matches!(event(&runtime, &mut inbound).await, InboundEvent::Closed { id: closed, reason: actual } if closed == id && actual == reason)
        );
    }
    transport.shutdown().await.unwrap();
    });
}

#[test]
fn write_deadline_releases_queued_credit_after_a_partial_write() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
        let mut writer = PartialWrite(false);
        let budget = Budget::new(2, 2 * LEGACY_FRAME.len());
        let (send, receive) = async_channel::unbounded();
        send.try_send(QueuedOutbound {
            kind: b'1',
            length: 8,
            body: Box::new(b"23456789".to_vec()),
            _mount_credit: budget.try_acquire(LEGACY_FRAME.len() as u32).unwrap(),
            _peer_credit: budget.try_acquire(LEGACY_FRAME.len() as u32).unwrap(),
        })
        .unwrap();
        assert_eq!(
            write_frames(&runtime, &mut writer, receive, Duration::from_millis(10)).await,
            CloseReason::WriteTimeout
        );
        assert!(budget.try_acquire(LEGACY_FRAME.len() as u32).is_some());
    });
}

#[test]
fn partial_body_expires_and_releases_the_last_ingress_credit() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
    let config = TransportConfig {
        max_frame_bytes: 8,
        inbound_frames: 1,
        inbound_bytes: LEGACY_FRAME.len(),
        read_timeout: Duration::from_millis(20),
        ..TransportConfig::default()
    };
    let (transport, mut inbound) = Transport::new(runtime.clone(), config).unwrap();
    let (mut first_remote, first_tcp) = tcp_pair(&runtime).await;
    let first = transport.register(first_tcp).unwrap();
    first_remote
        .write_all(&LEGACY_FRAME[..FRAME_HEADER_SIZE])
        .await
        .unwrap();
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Registered { id } if id == first.id())
    );
    assert_eq!(
        runtime.timeout(TEST_TIMEOUT, first.closed()).await.unwrap(),
        CloseReason::ReadTimeout,
    );
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Closed { id, reason: CloseReason::ReadTimeout } if id == first.id())
    );

    let (mut next_remote, next_tcp) = tcp_pair(&runtime).await;
    let next = transport.register(next_tcp).unwrap();
    next_remote.write_all(&LEGACY_FRAME).await.unwrap();
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Registered { id } if id == next.id())
    );
    assert!(
        matches!(event(&runtime, &mut inbound).await, InboundEvent::Message(frame) if frame.connection_id() == next.id())
    );
    transport.shutdown().await.unwrap();
    });
}

/// Model a stalled socket after the first byte without depending on OS buffer sizes.
struct PartialWrite(bool);

impl futures::io::AsyncWrite for PartialWrite {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        _: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        if self.0 {
            return std::task::Poll::Pending;
        }
        self.0 = true;
        std::task::Poll::Ready(Ok(1))
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_close(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}
