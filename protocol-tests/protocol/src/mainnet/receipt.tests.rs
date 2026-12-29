#[test]
fn decoding_requires_full_mainnet_identity() {
    let policy = chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap();
    let record = MainnetEvent::AssetCreated.into_event();
    let decode = |kind| MainnetEvent::decode_event(kind, &record.data, policy.context()).unwrap();
    assert_eq!(decode(record.kind), Some(MainnetEvent::AssetCreated));
    assert!(decode(EventKind {
        namespace: 5,
        ..record.kind
    })
    .is_none());
    assert!(decode(EventKind {
        version: 2,
        ..record.kind
    })
    .is_none());
    assert!(MainnetEvent::decode_event(record.kind, &[0], policy.context()).is_err());
}
