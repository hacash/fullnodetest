#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_standard_alphabet() {
        assert_eq!(b"hello".to_base64(), "aGVsbG8=");
        assert_eq!([0u8; 3].to_base64(), "AAAA");
        assert_eq!(to_readable_or_base64(b"ok"), "ok");
        assert_eq!(to_readable_or_base64(&[0xff, 0x00]), "/wA=");
    }
}
