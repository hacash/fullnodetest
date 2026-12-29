#[cfg(test)]
mod json_tests {
    use super::*;
    use crate::Fold64;
    use crate::{FromJSON, ToJSON};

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
