#[cfg(test)]
mod tests {
    use super::*;

    fn sample(chain_id: u32) -> Status {
        Status {
            chain_id,
            genesis: Hash::from([0xaa; 32]),
            head: ParentBind {
                height: 0x0102030405,
                block_hash: Hash::from([0xbb; 32]),
            },
        }
    }

    #[test]
    fn negotiated_status_is_one_80_byte_packet_without_query() {
        for chain in [0, 1234] {
            let mut s = sample(chain);
            s.head.height = u64::MAX;
            let format = StatusFormat::negotiate(&[107, STATUS], chain);
            assert!(format.opening().is_none());
            let frame = format.packet(&s).unwrap();
            assert_eq!(frame.kind, STATUS);
            assert_eq!(frame.body.len(), 80);
            assert_eq!(format.size(&s).unwrap(), 80);
            format.check(frame.kind, &frame.body).unwrap();
            assert_eq!(format.decode(&frame.body).unwrap(), s);
            assert!(format.check(STATUS_REQUEST, &[]).is_err());
            assert!(format.check(STATUS_RESPONSE, &[0; 78]).is_err());
            for len in [78, 79, 81, 82] {
                assert!(format.check(STATUS, &vec![0; len]).is_err());
            }
        }
    }

    #[test]
    fn legacy_query_precedes_status_and_old_payloads_match_exactly() {
        for chain in [0, 0x01020304] {
            let format = StatusFormat::negotiate(&[107], chain);
            let first = format.opening().unwrap();
            assert_eq!(first.kind, 1);
            assert!(first.body.is_empty());
            format.check(first.kind, &first.body).unwrap();
            let mut s = sample(chain);
            let frame = format.packet(&s).unwrap();
            let mut bytes = vec![0xaa; 32];
            bytes.extend_from_slice(&[1, 2, 0, 12, 0, 1, 0, 0, 0, 1, 2, 3, 4, 5]);
            bytes.extend_from_slice(&[0xbb; 32]);
            if chain != 0 {
                bytes.extend_from_slice(&[1, 2, 3, 4]);
            }
            assert_eq!(frame.kind, 2);
            assert_eq!(frame.body.as_ref(), &bytes[..]);
            assert_eq!(format.size(&s).unwrap(), bytes.len());
            format.check(frame.kind, &frame.body).unwrap();
            assert_eq!(format.decode(&bytes).unwrap(), s);
            assert!(format.check(STATUS, &[0; 80]).is_err());
            assert!(format.check(STATUS_RESPONSE, &[0; 80]).is_err());
            assert!(format.check(STATUS_REQUEST, &[1]).is_err());
            assert!(format
                .check(STATUS_RESPONSE, &vec![0; if chain == 0 { 82 } else { 78 }])
                .is_err());
            s.head.height = 1u64 << 40;
            assert!(matches!(format.packet(&s), Err(CodecError::InvalidHeight)));
        }
    }
}
