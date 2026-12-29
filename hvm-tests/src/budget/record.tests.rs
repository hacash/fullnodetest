#[cfg(test)]
mod tests {
    use base::params::ParamTable;

    use super::*;

    #[test]
    fn storage_fee_section_preserves_missing_and_invalid_profiles() {
        let mut params = ParamTable::new();
        assert_eq!(storage_fee_config(&params).unwrap(), None);
        let disabled = ContractStorageFeeConfig::disabled();
        params.put(disabled.clone()).unwrap();
        assert_eq!(storage_fee_config(&params).unwrap(), Some(disabled));

        params.put_replace(ContractStorageFeeConfig {
            rule_version: 2,
            supplement_schedule: vec![(1000, 5)],
            ..ContractStorageFeeConfig::disabled()
        });
        assert_eq!(
            storage_fee_config(&params).unwrap_err().msg,
            "unsupported contract storage rule version 2"
        );
    }

    #[test]
    fn storage_fee_schedule_must_preserve_capacity() {
        let mut params = ParamTable::new();
        let mut config = ContractStorageFeeConfig {
            target_capacity_blocks: 1000,
            curve_steps: 1000,
            period_floor: 10,
            max_block_discount_bytes: 16384,
            ..ContractStorageFeeConfig::disabled()
        };
        for schedule in [
            vec![(0, 10), (2, 5)],
            vec![(0, 10), (0, 20)],
            vec![(2, 10), (1, 20)],
            vec![(0, 0)],
        ] {
            config.supplement_schedule = schedule;
            params.put_replace(config.clone());
            assert!(storage_fee_config(&params).is_err());
        }
        config.supplement_schedule = vec![(0, 10), (2, 20), (3, 20)];
        params.put_replace(config.clone());
        assert_eq!(storage_fee_config(&params).unwrap(), Some(config.clone()));
        assert_eq!(config.capacity_at(1).unwrap(), 10_000);
        assert_eq!(config.capacity_at(2).unwrap(), 20_000);
        config.target_capacity_blocks = 0;
        assert!(config.validate().is_err());

        config.target_capacity_blocks = u64::MAX;
        config.supplement_schedule = vec![(0, 1), (2, u64::MAX)];
        assert!(config
            .validate()
            .unwrap_err()
            .msg
            .contains("overflows Uint12"));

        let mut fixed = ContractStorageFeeConfig::disabled();
        assert_eq!(fixed.store_perm_periods_max, 10_000);
        assert!(fixed.validate().is_ok());
        fixed.store_perm_periods_max = 0;
        assert!(fixed.validate().is_err());
    }

    #[test]
    fn storage_fee_quote_keeps_unclassified_curve_faults() {
        let cfg = ContractStorageFeeConfig {
            curve_steps: 1000,
            period_floor: 10,
            ..ContractStorageFeeConfig::disabled()
        };
        let error = cfg.discount_periods(0, u128::MAX, 10_000).unwrap_err();
        assert!(error.is_fault());
        assert_eq!(error.class(), None);
        assert!(error.msg.contains("price curve overflow"));
    }

    #[test]
    fn budget_fault_keeps_both_classes() {
        let error = budget_fatal("broken");
        assert!(error.is(codes::STATE_DECODE_FAILED));
        assert!(error.is(crate::budget::BUDGET_INVARIANT));
        assert!(error.is_fatal());
        assert!(error.value.is_none());
    }
}
