#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog rows are CONSENSUS WIRE (the admission tables and the
    /// interpreter gas read them): the idx / gas / arity / pack faces are
    /// pinned to the old `native_catalog.rs` rows.
    #[test]
    fn catalog_rows_match_the_old_tables() {
        // env: only context_address = 1.
        assert!(NativeEnv::has_idx(1));
        assert!(!NativeEnv::has_idx(0) && !NativeEnv::has_idx(2));
        assert_eq!(NativeEnv::context_address.gas_of(), 6);
        assert_eq!(NativeEnv::context_address.rty_of(), ValueTy::Address);
        // func: the exact membership bands.
        for idx in [1u8, 2, 3, 4, 5, 6, 32, 33, 34, 40, 41, 42, 43, 44] {
            assert!(NativeFunc::has_idx(idx), "func idx {idx}");
        }
        for idx in 51u8..=64 {
            assert!(NativeFunc::has_idx(idx), "func idx {idx}");
        }
        for idx in 71u8..=80 {
            assert!(NativeFunc::has_idx(idx), "func idx {idx}");
        }
        for idx in 91u8..=96 {
            assert!(NativeFunc::has_idx(idx), "func idx {idx}");
        }
        for idx in 101u8..=105 {
            assert!(NativeFunc::has_idx(idx), "func idx {idx}");
        }
        for idx in [111u8, 112, 121, 122, 123, 124, 125] {
            assert!(NativeFunc::has_idx(idx), "func idx {idx}");
        }
        for idx in [
            0u8, 7, 31, 35, 45, 50, 65, 70, 81, 90, 97, 100, 106, 110, 113, 120, 126,
        ] {
            assert!(
                !NativeFunc::has_idx(idx),
                "func idx {idx} must stay undefined"
            );
        }
        // Gas pins (old rows).
        assert_eq!(NativeFunc::sha2.gas_of(), 25);
        assert_eq!(NativeFunc::sha3.gas_of(), 32);
        assert_eq!(NativeFunc::ripemd160.gas_of(), 20);
        assert_eq!(NativeFunc::verify_signature.gas_of(), 40);
        assert_eq!(NativeFunc::merkle_root.gas_of(), 16);
        assert_eq!(NativeFunc::hac_to_mei.gas_of(), 6);
        assert_eq!(NativeFunc::bitmap_find.gas_of(), 4);
        // Pack pins.
        assert_eq!(NativeFunc::argv_pack(1).unwrap(), NativeArgvPack::Concat);
        assert_eq!(NativeFunc::argv_pack(40).unwrap(), NativeArgvPack::Packed);
        assert_eq!(NativeFunc::argv_pack(124).unwrap(), NativeArgvPack::Concat);
        // ctl: defer 1,2 + intent 21..=68 + memory_init 81.
        for idx in [1u8, 2] {
            assert!(NativeCtl::has_idx(idx), "ctl idx {idx}");
        }
        for idx in 21u8..=68 {
            assert!(NativeCtl::has_idx(idx), "ctl idx {idx}");
        }
        assert!(NativeCtl::has_idx(81));
        for idx in [0u8, 3, 20, 69, 70, 80, 82] {
            assert!(
                !NativeCtl::has_idx(idx),
                "ctl idx {idx} must stay undefined"
            );
        }
        assert_eq!(NativeCtl::memory_init.gas_of(), 8);
        assert_eq!(NativeCtl::intent_new.gas_of(), 24);
        // name roundtrips.
        assert_eq!(NativeFunc::from_name("sha2"), Some((1, NativeFunc::sha2)));
        assert_eq!(NativeFunc::sha2.name(), "sha2");
    }
}
