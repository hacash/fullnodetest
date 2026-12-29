#[cfg(test)]
mod tests {
    use super::*;

    /// Patch wire layout and round-trip.
    #[test]
    fn patch_set_wire() {
        let set = encode_patch_set(&[(0, 1, b"H")]).unwrap();
        assert_eq!(set, vec![1, 0, 0, 0, 1, 0, 1, b'H']);
        let patches = decode_patch_set(&set).unwrap();
        assert_eq!(patches, vec![(0u16, 1u16, b"H".to_vec())]);

        let set = encode_patch_set(&[(0, 1, b"H"), (2, 1, b"LL"), (4, 0, b"!")]).unwrap();
        let patches = decode_patch_set(&set).unwrap();
        assert_eq!(patches.len(), 3);
    }

    /// Apply semantics: splice inserts, keep the tail, cap the result.
    #[test]
    fn apply_semantics() {
        let cap = SpaceCap::new(0);
        let patch = encode_patch_set(&[(0, 1, b"H")]).unwrap();
        let out = decode_and_apply(b"hello", &patch, &cap).unwrap();
        assert_eq!(out, b"Hello");

        let patch = encode_patch_set(&[(5, 0, b" world")]).unwrap();
        let out = decode_and_apply(b"hello", &patch, &cap).unwrap();
        assert_eq!(out, b"hello world");

        // Out-of-bounds delete rejects.
        let patch = encode_patch_set(&[(4, 2, b"")]).unwrap();
        assert!(decode_and_apply(b"hello", &patch, &cap).is_err());
    }

    /// Compare-current gate and the sha2 digest.
    #[test]
    fn expected_gate_and_digest() {
        let cap = SpaceCap::new(0);
        let gst = GasExtra::default();
        let patch = Value::Bytes(encode_patch_set(&[(0, 1, b"H")]).unwrap());
        let e = apply_patch_checked(
            b"hello",
            &Value::Bytes(b"HELLO".to_vec()),
            &patch,
            &cap,
            &gst,
        )
        .unwrap_err();
        assert_eq!(e.0, ItrErrCode::StoragePatchExpected);
        let (final_bytes, digest) = apply_patch_checked(
            b"hello",
            &Value::Bytes(b"hello".to_vec()),
            &patch,
            &cap,
            &gst,
        )
        .unwrap();
        assert_eq!(final_bytes, b"Hello");
        assert_eq!(digest, sys::sha2_256(b"Hello").to_vec());
        // Non-bytes patch_set is invalid.
        let e = apply_patch_checked(
            b"hello",
            &Value::Bytes(b"hello".to_vec()),
            &Value::U64(1),
            &cap,
            &gst,
        )
        .unwrap_err();
        assert_eq!(e.0, ItrErrCode::StoragePatchInvalid);
    }
}
