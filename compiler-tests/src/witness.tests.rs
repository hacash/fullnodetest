#[cfg(test)]
mod tests {
    use super::*;
    use field::Encode;

    #[test]
    fn bare_integer_uses_the_fitsh_natural_width() {
        assert_eq!(
            parse_witness_text("12", &crate::test_address_policy()).unwrap(),
            Value::U8(12).encode()
        );
        assert_eq!(
            parse_witness_text("1000", &crate::test_address_policy()).unwrap(),
            Value::U16(1000).encode()
        );
        assert_eq!(
            parse_witness_text("12u64", &crate::test_address_policy()).unwrap(),
            Value::U64(12).encode()
        );
    }

    #[test]
    fn bytes_bool_and_list_share_one_encoding() {
        let raw = parse_witness_text("0xabcd,true", &crate::test_address_policy()).unwrap();
        let mut expect = Value::Bytes(hex::decode("abcd").unwrap()).encode();
        expect.extend(Value::Bool(true).encode());
        assert_eq!(raw, expect);
        assert!(
            parse_witness_text("", &crate::test_address_policy())
                .unwrap()
                .is_empty()
        );
        assert!(parse_witness_text("300u8", &crate::test_address_policy()).is_err());
    }
}
