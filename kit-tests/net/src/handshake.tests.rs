#[cfg(test)]
mod tests {
    use super::*;

    fn local_version() -> LocalVersion {
        LocalVersion {
            key: [1; 16],
            name: String::new(),
            user_agent: "test",
            listen_port: 0,
            services: 0,
            genesis: Hash::from([0; 32]),
            chain_id: 0,
            kinds: vec![],
            height: 0,
        }
    }

    #[test]
    fn disabled_inbound_sends_no_magic_or_probe_response() {
        let runtime = runtime_async::runtime();
        runtime.block_on(async {
            let local = local_version();
            let peers = PeerBook::new(
                local.key,
                &crate::Config::default(),
                None,
                Default::default(),
            );
            for kind in [GETADDR, CHECK_PUBLIC, VERSION] {
                let (mut client, mut server) = {
                    let listener = runtime.bind("127.0.0.1:0".parse().unwrap()).await.unwrap();
                    let stream = runtime
                        .connect(listener.local_addr().unwrap())
                        .await
                        .unwrap();
                    (stream, listener.accept().await.unwrap().0)
                };
                client.write_all(&MAGIC).await.unwrap();
                transport::write_frame(&mut client, kind, &[])
                    .await
                    .unwrap();
                assert!(
                    exchange(&runtime, &mut server, false, &local, &peers, false)
                        .await
                        .is_err()
                );
                drop(server);
                let mut response = Vec::new();
                use futures::io::AsyncReadExt;
                // Closing a TCP stream with unread input can produce a reset.
                if let Err(error) = client.read_to_end(&mut response).await {
                    assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
                }
                assert!(response.is_empty());
            }
        });
    }

    #[test]
    fn version_isolates_ecosystem_chains_and_negotiates_common_kinds() {
        let mut local = local_version();
        let mut remote = local.clone();
        remote.key = [2; 16];
        let legacy = remote.encode();
        assert_eq!(legacy.len(), 87 + remote.user_agent.len());
        assert_eq!(&legacy[..2], &[0, 2]);
        assert_eq!(legacy.last(), Some(&0));
        local.chain_id = 81;
        local.kinds = vec![101, 107];
        assert!(parse_version(&legacy, &local).is_err());
        remote.chain_id = 82;
        assert!(parse_version(&remote.encode(), &local).is_err());
        remote.chain_id = 81;
        assert!(parse_version(&remote.encode(), &local)
            .unwrap()
            .kinds
            .is_empty());
        remote.kinds = vec![106, 107];
        let version = remote.encode();
        assert_eq!(parse_version(&version, &local).unwrap().kinds, [107]);
        assert!(parse_version(&version, &local_version()).is_err());
    }

    #[test]
    fn version_requires_strictly_increasing_custom_types() {
        let local = local_version();
        let mut remote = local.clone();
        remote.key = [2; 16];
        let mut body = remote.encode();
        body.pop();
        for (tail, valid) in [
            (&[0][..], true),
            (&[1, 101], true),
            (&[2, 101, 255], true),
            (&[1, 100], false),
            (&[2, 101, 101], false),
            (&[2, 102, 101], false),
            (&[2, 101], false),
            (&[0, 101], false),
            (&[], false),
        ] {
            let version = [body.as_slice(), tail].concat();
            assert_eq!(parse_version(&version, &local).is_ok(), valid, "{tail:?}");
        }
    }
}

#[cfg(test)]
mod status_negotiation {
    use super::*;
    use crate::message_codec::STATUS;
    use node::network::NoExtension;

    #[test]
    fn both_versions_must_advertise_status_on_mainnet_and_sidechains() {
        for chain_id in [0, 81] {
            let local = LocalVersion {
                key: [1; 16],
                name: String::new(),
                user_agent: "test",
                listen_port: 0,
                services: 5,
                genesis: Hash::default(),
                chain_id,
                kinds: crate::extension_kinds::<NoExtension>().unwrap(),
                height: 0,
            };
            let mut remote = LocalVersion {
                key: [2; 16],
                ..local.clone()
            };
            assert_eq!(
                parse_version(&remote.encode(), &local).unwrap().kinds,
                [STATUS]
            );
            remote.kinds.clear();
            assert!(parse_version(&remote.encode(), &local)
                .unwrap()
                .kinds
                .is_empty());
            assert!(parse_version(&local.encode(), &remote)
                .unwrap()
                .kinds
                .is_empty());
        }
    }
}
