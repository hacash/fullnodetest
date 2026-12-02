use crate::testing::diamonds;
use crate::testing::*;

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    }
}

fn hacd_view_contract() -> String {
    simple_contract(
        "HacdView",
        r#"
function external ircode list_names(addr: address) -> bytes {
    return hacd_name_list(addr, 0 as u64, 100 as u64)
}
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&hacd_view_contract()).is_ok(),
            "HacdView"
        );
    }
}

fn deploy_mint_drain(cname: &str, _code: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: cname.into(),
            description: "D".into(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::MintBlockDrain {
            description: "Dr".into(),
        },
    ]
}

pub fn register(r: &mut TestRegistry) {
    let single_diamond = diamonds::next();
    let batch_diamonds = diamonds::take(2).join(",");

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.HACD.1",
            "HACD view contract deploy",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("H", &hacd_view_contract())],
        steps: deploy_mint_drain("H", &hacd_view_contract()),
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FN.HACD.2","Diamond single transfer","",TestCategory::Transfer,ExpectedOutcome::Success,TestPriority::P2),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "DiaSingleTrs".into(), password: "123457".into(), fee: "1:248".into(), gas_max: 64,
                actions: vec![ActionData::new(5, "DiaSingleTrs", serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","diamond":single_diamond}))],
            },
            TestStep::MintBlock { description: "M".into() },
            TestStep::Verify { description: "ok".into(), assertion: Assertion::TxSuccess },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FN.HACD.3","Diamond batch transfer","",TestCategory::Transfer,ExpectedOutcome::Success,TestPriority::P2),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "DiaToTrs".into(), password: "123457".into(), fee: "1:248".into(), gas_max: 64,
                actions: vec![ActionData::new(7, "DiaToTrs", serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","diamonds":batch_diamonds}))],
            },
            TestStep::MintBlock { description: "M".into() },
            TestStep::Verify { description: "ok".into(), assertion: Assertion::TxSuccess },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.HACD.4",
            "Invalid diamond transfer",
            "",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "DiaToTrs invalid".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    7,
                    "DiaToTrs",
                    serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","diamonds":"AAAAAA"}),
                )],
            },
            expect_reject("unknown diamond status", "diamond status AAAAAA not found"),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ASSET.1",
            "Asset helper contract",
            "",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("H", &hacd_view_contract())],
        steps: deploy_mint_drain("H", &hacd_view_contract()),
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new("FN.ASSET.2","Asset serial 0 fail","",TestCategory::Transfer,ExpectedOutcome::Failure,TestPriority::P2),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Asset serial 0".into(), password: "123457".into(), fee: "1:248".into(), gas_max: 64,
                actions: vec![ActionData::new(17, "AssetToTrs", serde_json::json!({"to":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9","serial":0u64,"amount":1u64}))],
            },
            expect_reject("zero asset serial", "AssetAmt.serial cannot be zero"),
        ],
    }));
}
