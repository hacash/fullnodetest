#[cfg(test)]
mod tests {
    use super::*;

    fn owner() -> Arc<(u32, Hash)> {
        Arc::new((1u32, Hash::from([9u8; 32])))
    }

    #[test]
    fn linear_coverage_membership() {
        let src = TrustedLinearSource::covering(
            1,
            Hash::from([9u8; 32]),
            10,
            vec![Hash::from([1u8; 32]), Hash::from([2u8; 32])].into(),
        )
        .unwrap();
        assert!(src.covers(10, &Hash::from([1u8; 32])));
        assert!(src.covers(11, &Hash::from([2u8; 32])));
        assert!(!src.covers(12, &Hash::from([2u8; 32])));
        assert!(!src.covers(10, &Hash::from([3u8; 32])));
    }

    #[test]
    fn replay_coverage_membership_and_empty_reject() {
        assert!(HostReplayCredential::from_pairs(1, Hash::from([9u8; 32]), Vec::new()).is_err());
        let cred = HostReplayCredential::from_pairs(
            1,
            Hash::from([9u8; 32]),
            vec![(5u64, Hash::from([5u8; 32]))],
        )
        .unwrap();
        assert!(cred.covers(5, &Hash::from([5u8; 32])));
        assert!(!cred.covers(5, &Hash::from([6u8; 32])));
        assert!(!cred.covers(6, &Hash::from([5u8; 32])));
        let _ = owner();
    }
}
