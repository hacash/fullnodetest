#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_requires_exact_length_and_matching_genesis() {
        let genesis = field::Hash::from([1u8; 32]);
        let raw = identity_bytes(7, &genesis);
        assert_eq!(parse_identity(&raw).unwrap(), (7, genesis));
        for len in [35, 37, 68] {
            let mut invalid = raw.clone();
            invalid.resize(len, 0);
            assert!(parse_identity(&invalid)
                .unwrap_err()
                .is(codes::STATE_CORRUPT));
        }
        let err = verify_identity(
            |key| {
                assert_eq!(key, META_ENGINE_IDENTITY);
                Ok(Some(raw.clone()))
            },
            7,
            field::Hash::from([2u8; 32]),
        )
        .unwrap_err();
        assert!(err.is(codes::IDENTITY_MISMATCH));
    }
}
