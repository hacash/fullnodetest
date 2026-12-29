#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_updates_reuse_the_unshared_map_and_isolate_pinned_forks() {
        let mut head = Memory::new(
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        );
        let rows = Arc::as_ptr(&head.rows);
        for n in 0..128u8 {
            let mut draft = head.fork();
            draft.set(b"credit", vec![n]);
            let changes = head.publish(draft).unwrap();
            assert_eq!(changes[0].before, n.checked_sub(1).map(|v| vec![v]));
            assert_eq!(changes[0].value, Some(vec![n]));
            assert_eq!(Arc::as_ptr(&head.rows), rows);
            assert_eq!(Arc::strong_count(&head.rows), 1);
        }

        let pinned = head.clone();
        let stale = head.fork();
        let mut draft = head.fork();
        draft.set(b"debit", vec![7]);
        draft.del(b"credit");
        let changes = head.publish(draft).unwrap();
        assert!(!Arc::ptr_eq(&head.rows, &pinned.rows));
        assert_eq!(changes[0].key, b"credit");
        assert_eq!(changes[0].before, Some(vec![127]));
        assert_eq!(changes[0].value, None);
        assert_eq!(changes[1].key, b"debit");
        assert_eq!(pinned.get(b"credit").unwrap(), Some(vec![127]));
        assert!(pinned.get(b"debit").unwrap().is_none());
        assert!(head.publish(stale).is_err());
        assert!(head.get(b"credit").unwrap().is_none());
        assert_eq!(head.get(b"debit").unwrap(), Some(vec![7]));
    }

    #[test]
    fn an_open_scope_cannot_publish_any_part_of_the_draft() {
        let mut head = Memory::new(
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        );
        let mut draft = head.fork();
        let id = head.id;
        draft.set(b"first", vec![1]);
        draft.checkpoint();
        draft.set(b"child", vec![2]);
        assert!(head.publish(draft).is_err());
        assert_eq!(head.id, id);
        assert_eq!(head.entries().count(), 0);
    }
}
