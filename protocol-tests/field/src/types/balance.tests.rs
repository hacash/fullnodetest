#[cfg(test)]
mod json_tests {
    use super::*;
    use crate::{Fold64, Satoshi};
    use crate::{FromJSON, ToJSON};

    #[test]
    fn signed_amount_cannot_be_a_negative_balance() {
        let amount = Amount::from("-1:240").unwrap();
        assert_eq!(Amount::decode(&amount.encode(), ()).unwrap().0, amount);
        let mut balance = Balance::hac(amount);
        for sat in [0, 1] {
            balance.satoshi = SatoshiAuto::from_satoshi(&Satoshi::from(sat)).unwrap();
            assert!(balance.validate(()).is_err());
            assert!(balance.clone().checked().is_err());
            assert!(Balance::decode(&balance.encode(), ()).is_err());
            assert!(Balance::default()
                .from_json(&balance.to_json(), ())
                .is_err());
        }
    }

    #[test]
    fn balance_json_roundtrip_runs_check_assets() {
        let empty = Balance::default();
        let mut back = Balance::default();
        back.from_json(&empty.to_json(), ()).unwrap();
        assert_eq!(back, empty);

        let mut dup = Balance::default();
        dup.assets = AssetAmtW1::from(vec![
            AssetAmt {
                serial: Fold64::from(1).unwrap(),
                amount: Fold64::from(1).unwrap(),
            },
            AssetAmt {
                serial: Fold64::from(1).unwrap(),
                amount: Fold64::from(2).unwrap(),
            },
        ])
        .unwrap();
        let mut parsed = Balance::default();
        assert!(parsed.from_json(&dup.to_json(), ()).is_err());
    }
}
