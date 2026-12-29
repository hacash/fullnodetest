#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_only_expose_keys_stored_in_plaintext() {
        let addr = [1u8; field::Address::SIZE];
        let key = [7u8; sys::HASH_SIZE - field::Address::SIZE];
        let slot = encode_ctrt_kv_slot(&addr, &key);
        assert_eq!(
            split_ctrt_kv_slot(&slot),
            Some((field::Address::from(addr), key.as_slice()))
        );
        let hashed = encode_ctrt_kv_slot(&addr, &[2; sys::HASH_SIZE]);
        assert!(split_ctrt_kv_slot(&hashed).is_none());
        assert!(split_ctrt_kv_slot(&slot[..3]).is_none());
    }
}
