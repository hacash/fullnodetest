#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v3_round_trip_accepts_large_selector_sets_and_unknown_versions() {
        let features = Features::new(
            (0..100)
                .map(|code| Selector::new(32000, code))
                .chain(GAS.iter().copied()),
        );
        let events = vec![
            Event {
                path: ActionPath::from_slice(&[0]),
                kind: EventKind::new(32000, 41, 1),
                data: vec![1, 2],
            },
            Event {
                path: ActionPath::from_slice(&[0]),
                kind: EventKind::new(32000, 41, 99),
                data: vec![],
            },
            Event {
                path: ActionPath::from_slice(&[u32::MAX; 24]),
                kind: EventKind::new(32000, 99, 1),
                data: vec![0xff; 285],
            },
        ];
        let record = BlockReceipts {
            block_hash: Hash::default(),
            features,
            transactions: vec![TxReceipt {
                gas_used: 100,
                gas_charged: 80,
                events: events.into(),
            }],
            block_events: vec![Event {
                path: ActionPath::default(),
                kind: EventKind::new(32000, 4, 8),
                data: vec![7],
            }],
        };
        let mut bytes = record.encode();
        assert_eq!(bytes[0], 3);
        assert!(bytes.len() <= record.encoded_len_upper_bound());
        assert_eq!(BlockReceipts::decode(&bytes).unwrap(), record);
        for n in 0..bytes.len() {
            assert!(BlockReceipts::decode(&bytes[..n]).is_err());
        }
        bytes.push(0);
        assert!(BlockReceipts::decode(&bytes).is_err());
        bytes[0] = 4;
        assert!(BlockReceipts::decode(&bytes).is_err());
    }

    #[test]
    fn v3_rejects_duplicate_unordered_and_oversized_selector_lists() {
        for mut input in [
            &[2, 1, 1, 1, 1][..],
            &[2, 2, 1, 1, 1],
            &[1, 0x80, 0x80, 4, 1],
            &[0xff, 0xff, 0xff, 0xff, 15],
        ] {
            assert!(Features::decode(&mut input).is_err());
        }
    }
}

#[test]
fn collection_must_cover_transaction_and_settlement_even_for_unknown_versions() {
    let kind = EventKind::new(700, 51, 255);
    let event = Event {
        path: Default::default(),
        kind,
        data: vec![1],
    };
    for tx in [false, true] {
        let mut r = BlockReceipts {
            block_hash: Hash::default(),
            features: Features::default(),
            transactions: vec![TxReceipt {
                gas_used: 0,
                gas_charged: 0,
                events: if tx {
                    vec![event.clone()].into()
                } else {
                    Arc::default()
                },
            }],
            block_events: if tx { vec![] } else { vec![event.clone()] },
        };
        assert!(r.storage_bytes().is_err());
        assert!(BlockReceipts::decode(&r.encode()).is_err());
        r.features = Features::new([kind.selector()]);
        assert_eq!(
            BlockReceipts::decode(&r.storage_bytes().unwrap()).unwrap(),
            r
        );
    }
}
