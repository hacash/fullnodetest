//! A reader needs neither chain execution nor a producer-specific decoder.
use engine::receipts::{ActionPath, BlockReceipts, Event, EventKind, Features, TxReceipt, GAS};
use field::Hash;

#[test]
fn block_format_has_one_version_and_events_have_their_own_versions() {
    // Empty block with no selectors, transactions or block events. All fields
    // after the version are valid independently of the version discriminator.
    let mut empty = [0u8; 36];
    for version in 0..=u8::MAX {
        empty[0] = version;
        assert_eq!(
            BlockReceipts::decode(&empty).is_ok(),
            version == 3,
            "{version}"
        );
    }

    let kind = EventKind::new(95, 5, 255);
    let block = BlockReceipts {
        block_hash: Hash::from([9; 32]),
        features: Features::new([kind.selector(), GAS[0]]),
        transactions: vec![
            TxReceipt {
                gas_used: 250,
                gas_charged: 221,
                events: vec![Event {
                    path: ActionPath::from_slice(&[0]),
                    kind,
                    data: vec![0xab, 0xcd],
                }]
                .into(),
            },
            TxReceipt {
                gas_used: 2,
                gas_charged: 2,
                events: [].into(),
            },
        ],
        block_events: vec![Event {
            path: ActionPath::default(),
            kind: EventKind::new(95, 5, 1),
            data: vec![],
        }],
    };
    let mut bytes = vec![3];
    bytes.extend_from_slice(&[9; 32]);
    bytes.extend_from_slice(&[
        2, 0, 0, 95, 5, // ordered selectors, including gas
        2, 1, 250, 1, 221, 1, // two transactions, first with a refund
        1, 8, 95, 5, 255, 2, 0xab, 0xcd, // path [0], opaque bytes
        5, 0, // full charge, no events
        1, 0, 95, 5, 1, 0, // block event with an empty path and empty payload
    ]);
    assert_eq!(block.encode(), bytes);
    assert_eq!(BlockReceipts::decode(&bytes).unwrap(), block);
    for end in 0..bytes.len() {
        assert!(BlockReceipts::decode(&bytes[..end]).is_err());
    }
    bytes.push(0);
    assert!(BlockReceipts::decode(&bytes).is_err());
}
