#[cfg(test)]
mod tests {
    use super::*;
    use field::Address;

    fn addr(seed: u8) -> ContractAddress {
        let mut raw = [0u8; Address::SIZE];
        raw[0] = 1u8;
        raw[1] = seed;
        ContractAddress::from_addr(Address::from(raw), &crate::test_address_policy()).unwrap()
    }

    #[test]
    fn defer_auth_dedup_and_lifo_drain() {
        let a = addr(1);
        let b = addr(2);
        let mut reg = DeferredRegistry::new();
        let err = reg.register_current(&a, Some(Some(1))).unwrap_err();
        assert_eq!(err.0, ItrErrCode::DeferredError);
        assert!(err.1.contains("defer_auth mismatch"), "{}", err.1);

        let old = reg.replace_defer_auth(Some(a));
        assert_eq!(old, None);
        reg.register_current(&a, Some(Some(1))).unwrap();
        let dup = reg.register_current(&a, Some(Some(1))).unwrap_err();
        assert_eq!(dup.0, ItrErrCode::DeferredError);
        assert!(dup.1.contains("duplicate"), "{}", dup.1);
        // Same contract, distinct scope: distinct entry.
        reg.register_current(&a, Some(None)).unwrap();
        // Nested auth swap restores the outer authorization.
        assert_eq!(reg.replace_defer_auth(Some(b)), Some(a));
        reg.register_current(&b, None).unwrap();
        assert_eq!(reg.replace_defer_auth(Some(a)), Some(b));
        // Entry for b happened while auth was b; auth is now a again.
        reg.register_current(&a, Some(Some(2))).unwrap();

        let drained = reg.drain_lifo();
        assert_eq!(
            drained,
            vec![
                DeferredEntry {
                    addr: a,
                    intent_scope: Some(Some(2))
                },
                DeferredEntry {
                    addr: b,
                    intent_scope: None
                },
                DeferredEntry {
                    addr: a,
                    intent_scope: Some(None)
                },
                DeferredEntry {
                    addr: a,
                    intent_scope: Some(Some(1))
                },
            ]
        );
        assert!(reg.drain_lifo().is_empty(), "single drain");
    }
}
