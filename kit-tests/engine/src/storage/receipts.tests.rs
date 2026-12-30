#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipts::{CoreEvent, EventKind, Features, TxReceipt, GAS, LOG_KIND};
    use base::tx_view::LogEntry;

    #[test]
    fn fragmented_coverage_keeps_inclusive_edges_and_gaps() {
        let mut ranges = Coverage::default();
        assert!(!ranges.contains(0));
        for start in (1..400).step_by(4) {
            ranges.append(start);
            ranges.append(start + 1);
        }
        ranges.append(u64::MAX);
        let decoded = Coverage::decode(Some(ranges.encode())).unwrap();
        for h in 0..=405 {
            assert_eq!(decoded.contains(h), h < 400 && matches!(h % 4, 1 | 2));
        }
        assert!(!decoded.contains(u64::MAX - 1));
        assert!(decoded.contains(u64::MAX));
        let mut overlapping = ranges.encode();
        overlapping.extend_from_slice(&u64::MAX.to_be_bytes().repeat(2));
        assert!(Coverage::decode(Some(overlapping)).is_err());
    }

    #[test]
    fn deletion_removes_one_family_across_versions_without_touching_other_producers() {
        let target = Selector::new(1000, 5);
        let other = Selector::new(1001, 5);
        let returned = Selector::new(1000, 6);
        let event = |s: Selector, version: u8| Event {
            path: Default::default(),
            kind: EventKind::new(s.namespace, s.code, version),
            data: vec![9],
        };
        let note = Event::new(
            Default::default(),
            CoreEvent::Log(LogEntry {
                topic: "other".into(),
                data: vec![3],
            }),
        );
        let old = Arc::new(BlockReceipts {
            block_hash: Hash::default(),
            features: Features::new([target, other, returned, LOG_KIND.selector(), GAS[0]]),
            transactions: vec![TxReceipt {
                gas_used: 100,
                gas_charged: 97,
                events: vec![
                    event(target, 1),
                    note.clone(),
                    event(returned, 1),
                    event(other, 2),
                ]
                .into(),
            }],
            block_events: vec![event(target, 3), event(other, 3)],
        });
        let (new, count) = strip_events(old.clone(), target).unwrap();
        assert_eq!(count, 2);
        assert!(!new.features.contains(target));
        assert_eq!(new.features, old.features.without(target));
        assert_eq!(new.transactions[0].gas_charged, 97);
        assert_eq!(
            new.transactions[0].events.as_ref(),
            [note, event(returned, 1), event(other, 2)]
        );
        assert_eq!(new.block_events, [event(other, 3)]);
        assert_eq!(old.transactions[0].events.len(), 4);
        assert!(strip_events(new, target).is_none());
    }
}
