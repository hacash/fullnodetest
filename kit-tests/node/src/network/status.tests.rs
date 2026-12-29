#[test]
fn status_wire_is_exact_big_endian_and_clears_reserved_bytes() {
    let status = Status {
        chain_id: 0x01020304,
        genesis: Hash::from([0x11; 32]),
        head: ParentBind {
            height: 0x0102030405060708,
            block_hash: Hash::from([0x22; 32]),
        },
    };
    let mut bytes = status.encode();
    assert_eq!(bytes.len(), Status::WIRE_SIZE);
    assert_eq!(&bytes[..4], &[1, 2, 3, 4]);
    assert_eq!(&bytes[4..36], &[0x11; 32]);
    assert_eq!(&bytes[36..44], &[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(&bytes[44..76], &[0x22; 32]);
    assert_eq!(&bytes[76..], &[0; 4]);
    bytes[76..].fill(0xff);
    let decoded = Status::decode_exact(&bytes).unwrap();
    assert_eq!(decoded, status);
    assert_eq!(&decoded.encode()[76..], &[0; 4]);
    for n in 0..80 {
        assert!(Status::decode_exact(&bytes[..n]).is_err());
    }
    for _ in 0..2 {
        bytes.push(0);
        assert!(Status::decode_exact(&bytes).is_err());
    }
}
