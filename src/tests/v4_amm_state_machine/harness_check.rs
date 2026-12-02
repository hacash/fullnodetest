#[test]
fn registers_target_v4_amm_flow_ids() {
    let mut registry = crate::testing::TestRegistry::new();
    super::register(&mut registry);

    let ids = [
        "V4.FLOW.AMM.LP.MULTIUSER",
        "V4.FLOW.AMM.ROUTE.HAC_SAT_ASSET",
        "V4.FLOW.AMM.ROUTE.FAIL_MIDWAY",
        "V4.FLOW.AMM.SANDWICH.SLIPPAGE",
    ];

    assert_eq!(registry.count(), ids.len());
    for id in ids {
        assert!(registry.get(id).is_some(), "missing test id {id}");
    }
}

#[test]
fn each_registered_case_has_state_balance_and_failure_checks() {
    let mut registry = crate::testing::TestRegistry::new();
    super::register(&mut registry);

    for test in registry.all_tests() {
        let steps = test.steps();
        let has_state_check = steps.iter().any(|step| match step {
            crate::testing::TestStep::SandboxCall { .. } => true,
            crate::testing::TestStep::CallContractFitsh {
                description,
                fit_body,
                ..
            } => {
                description.to_ascii_lowercase().contains("state")
                    || fit_body.contains(".total()")
                    || fit_body.contains(".pair_status()")
                    || fit_body.contains(".shares(")
                    || fit_body.contains(".lp_of(")
            }
            crate::testing::TestStep::SimulateContractFitsh {
                description,
                fit_body,
                ..
            } => {
                description.to_ascii_lowercase().contains("state")
                    || fit_body.contains(".total()")
                    || fit_body.contains(".pair_status()")
                    || fit_body.contains(".shares(")
                    || fit_body.contains(".lp_of(")
            }
            _ => false,
        });
        let has_balance_check = steps.iter().any(|step| {
            matches!(
                step,
                crate::testing::TestStep::Verify {
                    assertion: crate::testing::Assertion::BalanceEquals { .. },
                    ..
                }
            )
        });
        let has_failure_check = steps.iter().any(|step| {
            matches!(
                step,
                crate::testing::TestStep::Verify {
                    assertion: crate::testing::Assertion::TxFailure { .. },
                    ..
                }
            )
        });

        let id = test.metadata().id;
        assert!(has_state_check, "{id} lacks state assertion step");
        assert!(has_balance_check, "{id} lacks balance assertion step");
        assert!(
            has_failure_check,
            "{id} lacks failure/rollback assertion step"
        );
    }
}
