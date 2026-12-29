#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_matches_the_legacy_wire_image() {
        // CRC32C("123456789") is 0xe3069283.
        let expected = [0, 0, 0, 8, b'1', 0xe3, 0x06, 0x92, 0x83];
        let crc = runtime_async::runtime().block_on(checksum(b'1', b"23456789"));
        assert_eq!(Header::encode(b'1', 8, crc), expected);
    }
}
