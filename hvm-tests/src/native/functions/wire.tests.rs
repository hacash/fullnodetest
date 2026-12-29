#[cfg(test)]
mod address_ptr_tests {
    use super::*;

    #[test]
    fn address_ptr_uses_the_protocol_addr_or_ptr_wire_marker() {
        for index in [0, 1, 17, field::AddrOrPtr::MAX_INDEX] {
            let marker = address_ptr_wire_byte(index).unwrap();
            let (decoded, used) =
                field::AddrOrPtr::decode(&[marker], crate::test_address_policy().context())
                    .unwrap();
            assert_eq!(decoded, field::AddrOrPtr::Ptr(index));
            assert_eq!(used, 1);
        }
        assert_eq!(address_ptr_wire_byte(field::AddrOrPtr::MAX_INDEX + 1), None);
        assert_eq!(address_ptr_wire_byte(1), Some(21));
    }
}
