#[cfg(test)]
mod tests {
    use super::*;
    use field::Decode;

    struct Multi;
    impl SignerPolicy for Multi {
        fn identity(&self) -> [u8; 32] {
            [29; 32]
        }
        fn is_signer(&self, a: &Address) -> bool {
            matches!(a.version(), 3 | 7 | 11) && a.as_array()[1] != 0
        }
        fn is_unknown(&self, _: &Address) -> bool {
            false
        }
        fn derive(&self, b: [u8; 20]) -> Address {
            let mut raw = [0; 21];
            raw[0] = if b[0] % 2 == 0 { 3 } else { 7 };
            raw[1..].copy_from_slice(&b);
            Address::from(raw)
        }
    }
    #[test]
    fn signer_only_chain_has_no_vm_or_one_version_requirement() {
        let admission = AddressPolicy::new(0x188).unwrap();
        let p = ChainPolicy::new(admission, Signer::Custom(Arc::new(Multi))).unwrap();
        assert!(ChainPolicy::new(admission, Signer::Version(1)).is_none());
        assert!(ChainPolicy::new(admission, Signer::Version(32)).is_none());
        for v in [3, 7, 8, 11] {
            let a = Address::from([v; 21]);
            assert_eq!(p.is_signer(&a), matches!(v, 3 | 7));
            assert_eq!(Address::decode(a.as_bytes(), p.context()).is_ok(), v != 11);
        }
        assert_eq!(p.derive_signer([2; 21]).unwrap().version(), 3);
        assert_eq!(p.derive_signer([1; 21]).unwrap().version(), 7);
        assert!(p.derive_signer([0; 21]).is_err());
        let narrow = ChainPolicy::from_bits(8, Signer::Custom(Arc::new(Multi))).unwrap();
        assert!(narrow.derive_signer([1; 21]).is_err());
    }

    #[test]
    fn reserved_range_requires_explicit_selection() {
        let plain = ChainPolicy::from_bits(8, Signer::Version(3)).unwrap();
        let reserved = ChainPolicy::from_bits(8, Signer::ReservedLow32(3)).unwrap();
        assert_ne!(plain, reserved);
        for tail in [0, 1, u32::MAX - 1, u32::MAX] {
            let mut raw = [0; 21];
            raw[0] = 3;
            raw[17..].copy_from_slice(&tail.to_be_bytes());
            assert_eq!(reserved.is_unknown(&Address::from(raw)), tail < u32::MAX);
            assert!(!plain.is_unknown(&Address::from(raw)));
            raw[16] = 1;
            assert!(!reserved.is_unknown(&Address::from(raw)));
        }
    }
}

/// ```compile_fail,E0308
/// fn borrowed(p: &dyn chain_policy::SignerPolicy) {
///     let _ = chain_policy::Signer::Custom(p);
/// }
/// ```
#[allow(dead_code)]
struct DocExample1;

/// ```compile_fail,E0061
/// chain_policy::ChainPolicy::new(field::AddressPolicy::new(1).unwrap());
/// ```
#[allow(dead_code)]
struct DocExample2;

/// ```compile_fail,E0599
/// chain_policy::ChainPolicy::default();
/// ```
#[allow(dead_code)]
struct DocExample3;

/// ```compile_fail,E0277
/// fn copy_only<T:Copy>() {}
/// copy_only::<chain_policy::ChainPolicy>();
/// ```
#[allow(dead_code)]
struct DocExample4;

/// ```compile_fail,E0515
/// fn dangling<'a>() -> chain_policy::DecodeContext<'a> {
///     let policy = chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap();
///     policy.context()
/// }
/// ```
#[allow(dead_code)]
struct DocExample5;
