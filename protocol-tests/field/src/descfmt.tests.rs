#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hac_decimals_are_exact_and_trim_trailing_zeros() {
        assert_eq!(Amount::from("0:0").unwrap().to_hac_string(), "0");
        assert_eq!(Amount::from("1:248").unwrap().to_hac_string(), "1");
        assert_eq!(
            Amount::from("37947332:240").unwrap().to_hac_string(),
            "0.37947332"
        );
        // sub-unit value keeps leading zeros, trailing zeros are stripped
        assert_eq!(Amount::from("1:244").unwrap().to_hac_string(), "0.0001");
        assert_eq!(Amount::from("120:244").unwrap().to_hac_string(), "0.012");
        assert_eq!(
            Amount::from("123:236").unwrap().to_hac_string(),
            "0.000000000123"
        );
        assert_eq!(Amount::from("-1:244").unwrap().to_hac_string(), "-0.0001");
    }

    #[test]
    fn addr_refs_stay_distinguishable_from_addresses() {
        let addr = crate::Address::from([0u8; 21]);
        assert_eq!(addr_or_ptr_text(&AddrOrPtr::Addr(addr)), addr.to_readable());
        assert_eq!(addr_or_ptr_text(&AddrOrPtr::Ptr(3)), "<address pointer 3>");
    }

    #[test]
    fn user_text_quotes_ascii_and_escapes_only_quote_and_backslash() {
        assert_eq!(user_text(b"hello"), "\"hello\"");
        assert_eq!(user_text(b"say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(user_text(b"a\\b"), "\"a\\\\b\"");
        // non-ASCII / control content falls back to full hex
        assert_eq!(user_text(&[0x68, 0xc3, 0xa9]), "0x68c3a9");
        assert_eq!(user_text(&[b'a', 0x00, b'b']), "0x610062");
    }

    #[test]
    fn hex_preview_marks_truncation_only_when_truncated() {
        assert_eq!(hex_preview(&[0x01, 0xab], 128), "0x01ab");
        assert_eq!(
            hex_preview(&[0x5a; 128], 128),
            format!("0x{}", "5a".repeat(128))
        );
        assert_eq!(
            hex_preview(&[0x5a; 129], 128),
            format!("0x{}...", "5a".repeat(128))
        );
    }
}
