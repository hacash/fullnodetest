#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_string_helpers() {
        assert!(check_readable_string(b"hello"));
        assert!(!check_readable_string(&[0x7f]));
        assert_eq!(bytes_to_readable_string(b"hi\x00"), "hi");
        assert_eq!(
            bytes_from_readable_string(b"hi\x00", 3).unwrap(),
            b"hi ".to_vec()
        );
        assert!(bytes_from_readable_string(b"hi", 3).is_err());
        assert_eq!(bytes_to_readable_string_or_hex(&[0x00]), "00");
        assert_eq!(bytes_to_readable_string_or_hex(b"ok"), "ok");
        assert_eq!(left_readable_string(b"abc\x00def"), "abc");
        assert!(start_with_char("hello", 'h'));
        assert!(!start_with_char("", 'h'));
    }
}
