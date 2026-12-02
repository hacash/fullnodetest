use crate::testing::*;

fn fresh_hacd_frac_probe_fit_body() -> String {
    r#"
assert HacdFrac.total() == (0 as u64)
assert HacdFrac.balance() == (0 as u64)
assert HacdFrac.has_balance() == (0 as u64)
assert balance_fungible({{HacdFrac}}, u64_to_fold64(3)) == (0 as u64)
return 0
"#
    .into()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "HACD.FRAC.1",
            "Deploy HacdFrac contract",
            "Deploy HacdFrac fractionalization protocol contract",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacdFrac", &hacd_frac_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacdFrac".to_string(),
                description: "Deploy HacdFrac".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call the deployed contract and read its empty state".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 255,
                lib_bindings: vec![("HacdFrac".into(), "HacdFrac".into())],
                fit_body: fresh_hacd_frac_probe_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint probe block".to_string(),
            },
            TestStep::Verify {
                description: "Verify deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
