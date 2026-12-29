#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slice_and_into_vec() {
        let b = Bytes::from_vec(vec![1, 2, 3, 4, 5]);
        assert_eq!(b.len(), 5);
        let s = b.slice(1, 3);
        assert_eq!(s.as_ref(), &[2, 3, 4]);
        assert_eq!(s.into_vec(), vec![2, 3, 4]);
        // full-range into_vec consumes the Arc without copying
        let whole = Bytes::from_vec(vec![9, 8]).into_vec();
        assert_eq!(whole, vec![9, 8]);
    }

    #[test]
    fn content_equality_regardless_of_range() {
        let a = Bytes::from_vec(vec![1, 2, 3]);
        let b = Bytes::from_vec(vec![0, 1, 2, 3]).slice(1, 3);
        assert_eq!(a, b);
        assert_ne!(a, Bytes::from_vec(vec![1, 2, 4]));
    }

    #[test]
    fn compact_keeps_whole_buffers_and_detaches_subranges() {
        let whole = Bytes::from_vec(vec![1, 2, 3, 4, 5]);
        let retained = whole.clone().into_compact();
        assert!(Arc::ptr_eq(&whole.data, &retained.data));

        let subrange = whole.slice(1, 3);
        let compact = subrange.clone().into_compact();
        assert_eq!(compact, subrange);
        assert!(!Arc::ptr_eq(&whole.data, &compact.data));
        assert_eq!((compact.start, compact.end, compact.data.len()), (0, 3, 3));

        let empty = whole.slice(2, 0).into_compact();
        assert!(empty.is_empty());
        assert!(!Arc::ptr_eq(&whole.data, &empty.data));
        assert!(empty.data.is_empty());
    }

    #[test]
    fn parse_u64_be_reads_big_endian() {
        assert_eq!(parse_u64_be(&[0, 0, 0, 0, 0, 0, 1, 0]), 256);
    }
}
