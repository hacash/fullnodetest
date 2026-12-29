#[cfg(test)]
mod tests {
    use super::*;
    use field::Decode as _;
    use field::Fixed4;

    fn libs_of(addrs: &[Address]) -> ContractAddrListW1 {
        ContractAddrListW1::from(
            addrs
                .iter()
                .map(|a| {
                    super::super::value::ContractAddress::from_addr(
                        *a,
                        &crate::test_address_policy(),
                    )
                    .unwrap()
                })
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }

    fn caddr(n: u8) -> Address {
        let mut raw = [0u8; Address::SIZE];
        raw[0] = 1u8;
        for b in raw[1..].iter_mut() {
            *b = n;
        }
        Address::from(raw)
    }

    /// PosiHash is 33 raw bytes: u8 posi + 32-byte hash (the old pin).
    #[test]
    fn posi_hash_wire_is_33_bytes() {
        let step = PosiHash {
            posi: Uint1::from(1),
            hash: Hash::from([7u8; 32]),
        };
        let bytes = step.encode();
        assert_eq!(bytes.len(), 33);
        assert_eq!(bytes[0], 1);
        let (back, used) = PosiHash::decode(&bytes, ()).unwrap();
        assert_eq!(used, 33);
        assert_eq!(back, step);
    }

    /// The derivation is deterministic and the root ends in a SCRIPTMH
    /// address; a proof step flips with `posi` (both orders derive the same
    /// root when mirrored).
    #[test]
    fn scriptmh_derivation_shape() {
        let libs = libs_of(&[caddr(1), caddr(2)]);
        let codeconf = CodeConf::from_type(super::super::code::CodeType::Bytecode);
        let lockbox = [0xefu8; 4];
        let leaf = Hash::from(p2sh_sha3(
            [
                "p2sh_leaf_".as_bytes().to_vec(),
                libs.encode(),
                vec![codeconf.raw()],
                lockbox.to_vec(),
            ]
            .concat(),
        ));
        let sibling = Hash::from(p2sh_sha3(b"sibling"));
        let proof_right = MerkelStuffs::from(vec![PosiHash {
            posi: Uint1::from(1),
            hash: sibling,
        }])
        .unwrap();
        let a = calc_scriptmh_from_lockbox(
            &libs,
            codeconf,
            &lockbox,
            &proof_right,
            &crate::test_address_policy(),
        )
        .unwrap();
        assert!(crate::test_address_policy().is_scriptmh(&a.address));
        assert_eq!(a.sha3_path.len(), 2);
        assert_eq!(a.sha3_path[0], leaf);
        // posi == 0 mirrors the pair; the root changes.
        let proof_left = MerkelStuffs::from(vec![PosiHash {
            posi: Uint1::from(0),
            hash: sibling,
        }])
        .unwrap();
        let b = calc_scriptmh_from_lockbox(
            &libs,
            codeconf,
            &lockbox,
            &proof_left,
            &crate::test_address_policy(),
        )
        .unwrap();
        assert_ne!(a.address, b.address);
        // posi > 1 rejects; self pair rejects.
        let bad = MerkelStuffs::from(vec![PosiHash {
            posi: Uint1::from(2),
            hash: sibling,
        }])
        .unwrap();
        assert!(calc_scriptmh_from_lockbox(
            &libs,
            codeconf,
            &lockbox,
            &bad,
            &crate::test_address_policy()
        )
        .is_err());
        let self_pair = MerkelStuffs::from(vec![PosiHash {
            posi: Uint1::from(1),
            hash: leaf,
        }])
        .unwrap();
        assert!(calc_scriptmh_from_lockbox(
            &libs,
            codeconf,
            &lockbox,
            &self_pair,
            &crate::test_address_policy()
        )
        .is_err());
        // The zero-value Fixed4 etc. stay unused here; sanity on the helper.
        let _ = Fixed4::default();
    }

    /// The entry payload parse: scriptmh context + self-describing lib list
    /// + the rest as the lockbox.
    #[test]
    fn entry_payload_parse() {
        let libs = libs_of(&[caddr(3)]);
        let mut payload = create_scriptmh_addr([9u8; 20], &crate::test_address_policy())
            .unwrap()
            .encode();
        payload.extend(libs.encode());
        payload.extend_from_slice(&[0xef]);
        let (addr, libs_back, codes) =
            parse_p2sh_entry_payload(&payload, crate::test_address_policy().context()).unwrap();
        assert!(crate::test_address_policy().is_scriptmh(&addr));
        assert_eq!(libs_back.len(), 1);
        assert_eq!(codes, vec![0xef]);
        // A non-scriptmh context rejects.
        let mut bad = caddr(4).encode();
        bad.extend(libs.encode());
        assert!(parse_p2sh_entry_payload(&bad, crate::test_address_policy().context()).is_err());
    }
}
