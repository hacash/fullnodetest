#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_by_password_is_deterministic() {
        let a = Account::create_by("123456").unwrap();
        let b = Account::create_by("123456").unwrap();
        assert_eq!(a.address(), b.address());
        assert_eq!(a.readable(), b.readable());
        assert_eq!(a.address()[0], 0, "private-key version byte");
    }

    #[test]
    fn create_by_accepts_hex_secret_key() {
        let hex_key = "1122334455667788112233445566778811223344556677881122334455667788";
        let a = Account::create_by(hex_key).unwrap();
        let direct =
            Account::create_by_secret_key_value(hex::decode(hex_key).unwrap().try_into().unwrap())
                .unwrap();
        assert_eq!(a.address(), direct.address());
    }

    #[test]
    fn sign_and_verify_roundtrip() {
        let acc = Account::create_by("123456").unwrap();
        let msg = [7u8; 32];
        let sig = acc.do_sign(&msg);
        assert!(Account::verify_signature(
            &msg,
            &acc.public_key().serialize_compressed(),
            &sig
        ));
        let mut tampered = sig;
        tampered[0] ^= 1;
        assert!(!Account::verify_signature(
            &msg,
            &acc.public_key().serialize_compressed(),
            &tampered
        ));
    }

    #[test]
    fn address_matches_sha2_then_ripemd() {
        let acc = Account::create_by("123456").unwrap();
        let derived = Account::get_address_by_public_key(acc.public_key().serialize_compressed());
        assert_eq!(acc.address(), &derived);
        // readable form round-trips through the version-prefixed body
        let readable = Account::to_readable(&derived);
        assert_eq!(readable, acc.readable());
    }

    #[test]
    fn check_addr_error_carries_readable_forms() {
        let acc = Account::create_by("123456").unwrap();
        let other = Account::create_by("654321").unwrap();
        acc.check_addr(acc.address()).unwrap();
        let e = acc.check_addr(other.address()).unwrap_err();
        assert!(e.msg.contains(acc.readable()));
        assert!(e.msg.contains(other.readable()));
    }

    #[test]
    fn compressed_public_key_valid_rejects_garbage() {
        let acc = Account::create_by("123456").unwrap();
        let pk = acc.public_key().serialize_compressed();
        assert!(Account::compressed_public_key_valid(&pk));
        let mut bad = pk;
        bad[0] = 0x05;
        assert!(!Account::compressed_public_key_valid(&bad));
    }

    #[test]
    fn recover_public_key_roundtrips_a_low_s_signature() {
        let acc = Account::create_by("123456").unwrap();
        let msg = [9u8; 32];
        let sig = acc.do_sign(&msg);
        // RecoveryId 0/1 cover the two public-key x parities; one of them
        // reproduces the account's compressed public key.
        for rid in 0..4u8 {
            if let Some(pubkey) = Account::recover_public_key(&msg, &sig, rid) {
                if let Ok(parsed) = libsecp256k1::PublicKey::parse(&pubkey) {
                    assert_eq!(
                        parsed.serialize_compressed(),
                        acc.public_key().serialize_compressed()
                    );
                    return;
                }
            }
        }
        panic!("recovery never reproduced the account public key");
    }

    #[test]
    fn create_randomly_never_returns_an_invalid_key() {
        // deterministic filler: valid 32-byte values
        let fill = |buf: &mut [u8]| {
            for (i, b) in buf.iter_mut().enumerate() {
                *b = (i as u8) | 0x10;
            }
            Ok(())
        };
        let acc = Account::create_randomly(&fill).unwrap();
        assert_eq!(acc.address()[0], 0);
    }
}
