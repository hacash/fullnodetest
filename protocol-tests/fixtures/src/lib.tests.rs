#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_helpers_round_trip() {
        let bytes = hex_decode("00f80101FF");
        assert_eq!(bytes, vec![0x00, 0xf8, 0x01, 0x01, 0xff]);
        assert_eq!(hex_encode(&bytes), "00f80101ff");
    }

    #[test]
    #[should_panic(expected = "odd length")]
    fn hex_decode_rejects_odd_length() {
        hex_decode("abc");
    }

    #[test]
    #[should_panic(expected = "invalid hex digit")]
    fn hex_decode_rejects_bad_digit() {
        hex_decode("zz");
    }
}
