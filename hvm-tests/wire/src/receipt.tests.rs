#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_scalars_are_exact_and_bounded_without_runtime_caps() {
        let policy = crate::test_address_policy();
        let value = Value::U32(0);
        let mut data = encode_return(&value).unwrap();
        assert_eq!(decode_return(&data, policy.context()).unwrap(), value);
        data.push(0);
        assert!(decode_return(&data, policy.context()).is_err());
        let long = Value::Bytes(vec![0; usize::from(u16::MAX)]);
        assert!(encode_return(&long).is_err());
        assert!(VmLog::new(Address::from([0; 21]), vec![Value::Nil, long]).is_err());
    }
}
