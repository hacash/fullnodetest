#[cfg(test)]
mod plan_tests {
    use super::*;

    #[test]
    fn fee_and_gas_defaults_parse() {
        assert!(Amount::from(DEFAULT_FEE_TEXT).is_ok());
        assert_eq!(DEFAULT_GAS_MAX, 17);
    }

    /// the update estimator mirrors the deploy one, with the
    /// billable size being `ContractEdit::size()` (the executor's
    /// `edit.size()` charge). A real edit yields a positive lawful deposit,
    /// and a bigger edit cannot be cheaper.
    #[test]
    fn update_cost_follows_the_edit_payload_size() {
        let fee = Amount::from(DEFAULT_FEE_TEXT).unwrap();
        let mut addr_bytes = [1u8; Address::SIZE];
        addr_bytes[0] = 0x01;
        let address = Address::from(addr_bytes);
        let empty = crate::vm::contract::ContractEdit::default();
        let empty_cost = estimate_update_cost(&empty, address, &fee, &crate::test_address_policy());
        let mut edit = crate::vm::contract::ContractEdit::default();
        edit.new_revision = field::Uint2::from(1u16);
        let mut one = [1u8; Address::SIZE];
        one[3] = 2;
        edit.library_add = field::ListW1::from(vec![
            crate::vm::ContractAddress::from_addr(
                Address::from(one),
                &crate::test_address_policy(),
            )
            .unwrap(),
        ])
        .unwrap();
        let small = estimate_update_cost(&edit, address, &fee, &crate::test_address_policy());
        assert!(small.is_positive());
        assert!(small >= empty_cost, "a larger payload cannot be cheaper");
        let mut two = [1u8; Address::SIZE];
        two[3] = 3;
        edit.library_add = field::ListW1::from(vec![
            crate::vm::ContractAddress::from_addr(
                Address::from(one),
                &crate::test_address_policy(),
            )
            .unwrap(),
            crate::vm::ContractAddress::from_addr(
                Address::from(two),
                &crate::test_address_policy(),
            )
            .unwrap(),
        ])
        .unwrap();
        let big = estimate_update_cost(&edit, address, &fee, &crate::test_address_policy());
        assert!(big >= small, "a larger payload cannot be cheaper");
    }
}
