#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_prefixes_round_trip_without_consuming_the_next_field() {
        fn check<T: Encode + Decode<()> + AsRef<[u8]>>(value: T, prefix: &[u8]) {
            let mut wire = value.encode();
            assert_eq!(wire.len(), value.size());
            assert_eq!(&wire[..prefix.len()], prefix);
            assert!(T::decode(&wire[..wire.len() - 1], ()).is_err());
            wire.push(0xff);
            let (decoded, used) = T::decode(&wire, ()).unwrap();
            assert_eq!(used, value.size());
            assert_eq!(decoded.as_ref(), value.as_ref());
        }
        check(BytesW1::from(vec![42; 255]).unwrap(), &[255]);
        check(BytesW2::from(vec![42; 256]).unwrap(), &[1, 0]);
        check(BytesW4::from(vec![42; 65536]).unwrap(), &[0, 1, 0, 0]);
        assert!(BytesW1::from(vec![0; 256]).is_err());
        assert!(BytesW2::from(vec![0; 65536]).is_err());
    }
}
