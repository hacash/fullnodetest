#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_from_hex_checks_length() {
        assert_eq!(bytes_from_hex(b"0a1b", 2).unwrap(), vec![0x0a, 0x1b]);
        let e = bytes_from_hex(b"0a1", 2).unwrap_err();
        assert_eq!(e.msg, "hex size invalid: expected 4 chars but got 3");
        let e = bytes_from_hex(b"zzzz", 2).unwrap_err();
        assert!(e.is(codes::INVALID_FORMAT));
    }

    #[test]
    fn fixed_hex_matches_the_byte_decoder() {
        assert_eq!(fixed_from_hex::<0>(b"").unwrap(), []);
        assert_eq!(fixed_from_hex::<2>(b"aB0F").unwrap(), [0xab, 15]);
        for input in [
            b"".as_slice(),
            b"aBc",
            b"abcde",
            b"0x00",
            b" 0ff",
            b"af\xff0",
        ] {
            let old = bytes_from_hex(input, 2).unwrap_err();
            let fixed = fixed_from_hex::<2>(input).unwrap_err();
            assert!(fixed.is(codes::INVALID_FORMAT));
            assert_eq!(fixed.msg, old.msg);
        }
    }

    #[test]
    fn to_hex_matches_hex_crate() {
        assert_eq!([0u8, 255].to_hex(), "00ff");
        assert_eq!([0xABu8; 3].to_hex(), "ababab");
    }
}
