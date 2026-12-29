#[cfg(test)]
mod retention_tests {
    use super::*;

    #[test]
    fn publishing_drops_the_previous_generation_even_with_a_live_reader() {
        let store = MemStorage::default();
        let genesis = store
            .initialize(
                vec![(b"key".to_vec(), b"value".to_vec())],
                CommitMeta {
                    height: 0,
                    hash: Hash::default(),
                    marker: Vec::new(),
                },
                vec![],
            )
            .unwrap();
        let previous = Arc::downgrade(&store.current_gen().unwrap());
        let rows = Arc::downgrade(&store.current_gen().unwrap().state);
        store
            .commit_batch(
                genesis.as_ref(),
                StorageBatch {
                    steps: vec![],
                    bodies: vec![],
                    meta_dels: vec![],
                    state_marker: None,
                    meta_puts: vec![(b"idx".to_vec(), vec![1])],
                },
            )
            .unwrap();
        assert!(previous.upgrade().is_none());
        let mut keys = Vec::new();
        store
            .scan_state(genesis.as_ref(), &mut |k, _| keys.push(k.to_vec()))
            .unwrap();
        assert_eq!(keys, [b"key".to_vec()]);
        assert!(rows.upgrade().is_some());
        drop(genesis);
        assert!(rows.upgrade().is_none());
    }

    #[test]
    fn height_metadata_preserves_raw_overwrites_and_deletions() {
        let mut meta = Metadata::default();
        let key = crate::stable_index::height_key(u64::MAX);
        let mut similar = key.clone();
        similar.push(1);
        meta.put(similar.clone(), vec![1; 32]);
        meta.put(key.clone(), vec![2; 32]);
        assert_eq!(meta.heights.len(), 1);
        assert_eq!(meta.other.len(), 1);
        assert_eq!(meta.get(&key), Some(vec![2; 32]));
        meta.put(key.clone(), vec![3; 31]);
        assert!(meta.heights.is_empty());
        assert_eq!(meta.get(&key), Some(vec![3; 31]));
        meta.put(key.clone(), vec![4; 32]);
        assert_eq!(meta.get(&key), Some(vec![4; 32]));
        meta.remove(&key);
        assert_eq!(meta.get(&key), None);
        assert_eq!(meta.get(&similar), Some(vec![1; 32]));
    }

    #[test]
    fn opaque_receipts_do_not_require_an_address_policy() {
        use crate::receipts::{Event, EventKind, Features};
        let kind = EventKind::new(515, 1, 2);
        let record = Arc::new(BlockReceipts {
            block_hash: Hash::default(),
            features: Features::new([kind.selector()]),
            transactions: vec![],
            block_events: vec![Event {
                path: Default::default(),
                kind,
                data: vec![3; 21],
            }],
        });
        let stored = StoredReceipt::new(&record).unwrap();
        assert_eq!(stored.load(&record.block_hash).unwrap(), record);
    }

    #[test]
    fn compact_receipts_reject_gas_excluded_by_the_selection() {
        use crate::receipts::{TxReceipt, GAS};
        let hash = Hash::default();
        for features in [GAS, &[]] {
            let original = Arc::new(BlockReceipts {
                block_hash: hash,
                features: crate::receipts::Features::from_groups([features]),
                transactions: vec![TxReceipt {
                    gas_used: 10,
                    gas_charged: 8,
                    events: Arc::default(),
                }],
                block_events: vec![],
            });
            let stored = StoredReceipt::new(&original);
            if features.is_empty() {
                assert!(stored.is_err());
                continue;
            }
            let stored = stored.unwrap();
            assert_eq!(stored.load(&hash).unwrap(), original);
            assert!(stored.load(&Hash::from([1; 32])).is_err());
        }
    }
}
