#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn persist_map_matches_btreemap_and_shares_unmodified_nodes() {
        let mut oracle = BTreeMap::new();
        let mut map = PersistMap::new();
        for i in 0..64u32 {
            let k = i.to_be_bytes().to_vec();
            let v = vec![i as u8; 3];
            oracle.insert(k.clone(), v.clone());
            map = map.insert(k, v);
        }
        let before = map.clone();
        let root = before.root.as_ref().unwrap();
        let allocs_before = PERSIST_NODE_ALLOCS.load(Ordering::Relaxed);
        map = map.insert(7u32.to_be_bytes().to_vec(), b"xyz".to_vec());
        // The root was rebuilt, but its unchanged payload (and the
        // entire untouched branch) must still be shared.
        let updated = map.root.as_ref().unwrap();
        assert!(!Arc::ptr_eq(root, updated));
        assert!(Arc::ptr_eq(&root.row.bytes, &updated.row.bytes));
        assert!(Arc::ptr_eq(
            root.right.as_ref().unwrap(),
            updated.right.as_ref().unwrap()
        ));
        let allocs = PERSIST_NODE_ALLOCS.load(Ordering::Relaxed) - allocs_before;
        assert!(allocs < 32, "one update path-copied {allocs} nodes");
        oracle.insert(7u32.to_be_bytes().to_vec(), b"xyz".to_vec());
        map = map.remove(&3u32.to_be_bytes());
        oracle.remove(3u32.to_be_bytes().as_slice());

        let mut seen = BTreeMap::new();
        map.visit(&mut |k, v| {
            seen.insert(k.to_vec(), v.to_vec());
        });
        assert_eq!(seen, oracle);
        assert_eq!(
            before.get(&7u32.to_be_bytes()).as_deref(),
            Some(&[7u8, 7, 7][..])
        );
        assert_eq!(map.len(), oracle.len());
    }
}
