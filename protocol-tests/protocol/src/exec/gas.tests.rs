#[cfg(test)]
mod tests {
    use super::*;
    /// GasPrice pricing rules (old exec/gas.rs tests): floor dominance and
    /// the fee-mantissa preservation.
    #[test]
    fn gas_price_floor_rules() {
        let price = GasPrice::from_parts(70_000, 3, 50_000_000_000).unwrap();
        assert_eq!(price.purity_fee, 150_000_000_000);
        assert_eq!(price.purity_size, 3);
        let price = GasPrice::from_parts(10 * 150_000_000_000, 3, 50_000_000_000).unwrap();
        assert_eq!(price.purity_fee, 1_500_000_000_000);
        assert!(GasPrice::from_parts(0, 3, 0).is_err());

        // sub-u238 fee ceils to exactly 1 u238 at settle.
        let fee = Amount::from("7:236").unwrap();
        let raw = fee.to_unit_u128(FEE_PRICING_UNIT).unwrap();
        assert_eq!(raw, 70_000);
        let out = burn_of(1, &GasPrice::from_parts(raw, 3, 0).unwrap()).unwrap();
        assert_eq!(out.to_unit_u128(field::UNIT_238).unwrap(), 1);
    }
}
