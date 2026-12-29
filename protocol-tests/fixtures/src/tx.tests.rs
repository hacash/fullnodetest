#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_decode;

    #[test]
    fn vectors_have_expected_byte_lengths() {
        for vector in STD_TX_VECTORS {
            assert_eq!(
                hex_decode(vector.unsigned_hex).len(),
                UNSIGNED_LEN,
                "{} unsigned length",
                vector.name
            );
            assert_eq!(
                hex_decode(vector.signed_hex).len(),
                SIGNED_LEN,
                "{} signed length",
                vector.name
            );
            assert_eq!(hex_decode(vector.id_hex).len(), 32);
            assert_eq!(hex_decode(vector.hash_hex).len(), 32);
            assert_eq!(hex_decode(vector.main_sign_digest_hex).len(), 32);
            assert_eq!(hex_decode(vector.action_payload_hex).len(), 26);
        }
    }

    #[test]
    fn component_consts_are_consistent() {
        assert_eq!(hex_decode(STD_TX_MAIN_ADDRESS_HEX).len(), 21);
        assert_eq!(hex_decode(STD_TX_PUBLIC_KEY_HEX).len(), 33);
        assert_eq!(hex_decode(STD_TX_TIMESTAMP_HEX).len(), 5);
        assert_eq!(hex_decode(STD_TX_FEE_HEX).len(), 3);
        assert_eq!(hex_decode(STD_TX_ACTION_PAYLOAD_HEX).len(), 26);
        assert_eq!(hex_decode(STD_TX_ACTION_LIST_HEX).len(), 28);
        let list = hex_decode(STD_TX_ACTION_LIST_HEX);
        let payload = hex_decode(STD_TX_ACTION_PAYLOAD_HEX);
        assert_eq!(&list[..2], &[0x00, 0x01]);
        assert_eq!(&list[2..], &payload[..]);
    }

    #[test]
    fn unsigned_vectors_decode_into_documented_fields() {
        for vector in STD_TX_VECTORS {
            let bytes = hex_decode(vector.unsigned_hex);
            assert_eq!(bytes[0], vector.tx_type, "{} ty", vector.name);
            assert_eq!(&bytes[1..6], &hex_decode(STD_TX_TIMESTAMP_HEX));
            assert_eq!(&bytes[6..27], &hex_decode(STD_TX_MAIN_ADDRESS_HEX));
            assert_eq!(&bytes[27..30], &hex_decode(STD_TX_FEE_HEX));
            assert_eq!(
                &bytes[30..32],
                &[0x00, 0x01],
                "{} action count",
                vector.name
            );
            assert_eq!(&bytes[32..58], &hex_decode(STD_TX_ACTION_PAYLOAD_HEX));
            assert_eq!(&bytes[58..60], &[0x00, 0x00], "{} empty signs", vector.name);
            let want_gas = if vector.tx_type == 3 {
                STD_TX_TYPE3_GAS_MAX
            } else {
                0
            };
            assert_eq!(bytes[60], want_gas, "{} gas_max", vector.name);
            assert_eq!(bytes[61], 0x00, "{} ano_mark", vector.name);
        }
    }

    #[test]
    fn signed_vectors_are_unsigned_plus_one_sign_item() {
        for vector in STD_TX_VECTORS {
            let unsigned = hex_decode(vector.unsigned_hex);
            let signed = hex_decode(vector.signed_hex);
            // Identical body before the signs section.
            assert_eq!(
                &signed[..UNSIGNED_SIGNS_OFFSET],
                &unsigned[..UNSIGNED_SIGNS_OFFSET]
            );
            // Sign section: Uint2 count 1 + one 97-byte item
            // (33-byte compressed public key + 64-byte signature).
            assert_eq!(&signed[58..60], &[0x00, 0x01]);
            assert_eq!(signed[60..60 + SIGN_ITEM_LEN].len(), SIGN_ITEM_LEN);
            assert_eq!(&signed[60..93], &hex_decode(STD_TX_PUBLIC_KEY_HEX));
            assert_eq!(signed[93..157].len(), 64);
            // Same gas_max/ano_mark tail as the unsigned form.
            assert_eq!(signed[157], unsigned[60]);
            assert_eq!(signed[158], unsigned[61]);
        }
    }

    #[test]
    fn sign_digest_follows_the_canonical_rule() {
        for vector in STD_TX_VECTORS {
            let expected = if vector.tx_type == 1 {
                vector.id_hex
            } else {
                vector.hash_hex
            };
            assert_eq!(vector.main_sign_digest_hex, expected, "{}", vector.name);
        }
    }

    #[test]
    fn types_share_body_and_differ_only_where_documented() {
        let (t1, t2, t3) = (&STD_TX_VECTORS[0], &STD_TX_VECTORS[1], &STD_TX_VECTORS[2]);
        let u1 = hex_decode(t1.unsigned_hex);
        let u2 = hex_decode(t2.unsigned_hex);
        let u3 = hex_decode(t3.unsigned_hex);
        // Types 1/2 differ only in the leading ty byte.
        assert_eq!(&u1[1..], &u2[1..]);
        // Type 3 differs in ty and in gas_max only.
        assert_eq!(&u3[1..60], &u1[1..60]);
        assert_eq!(u3[60], STD_TX_TYPE3_GAS_MAX);
        assert_eq!(u3[61], u1[61]);
        // All three lock different hashes and different signatures.
        assert_ne!(t1.id_hex, t2.id_hex);
        assert_ne!(t1.id_hex, t3.id_hex);
        assert_ne!(
            hex_decode(t1.signed_hex)[93..157],
            hex_decode(t2.signed_hex)[93..157]
        );
    }
}
