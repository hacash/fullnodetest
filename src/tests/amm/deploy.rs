use crate::testing::*;

fn fresh_pool_probe_fit_body() -> String {
    r#"
var tot = HacSwap.total()
assert (tot[0] as u64) == (0 as u64)
assert (tot[1] as u64) == (0 as u64)
assert (tot[2] as u64) == (0 as u64)
var mine = HacSwap.shares(tx_main_addr()) as u64
assert mine == (0 as u64)
return 0
"#
    .into()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "AMM.1",
            "AMM contract deployment",
            "Deploy HAC/SAT AMM with PayableHAC/SAT, PermitHAC/SAT hooks, 0.3% fee LP",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("HacSatAMM", &amm_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HacSatAMM".to_string(),
                description: "Deploy HAC/SAT AMM contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call into the deployed pool and read its empty state".to_string(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 160,
                lib_bindings: vec![("HacSwap".into(), "HacSatAMM".into())],
                fit_body: fresh_pool_probe_fit_body(),
            },
            TestStep::MintBlock {
                description: "Mint probe block".to_string(),
            },
            TestStep::Verify {
                description: "Verify AMM deployment succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
