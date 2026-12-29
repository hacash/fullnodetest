use crate::testing::*;

const TX_FEE: &str = "1:248";
const STABILIZER_TO: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const STABILIZE_BLOCKS: usize = 5;
const LOG_HEIGHT_DELTA: i64 = -5;

const T_LOG1_T0: &str = "4c4f47315f5430";
const D_LOG1: &str = "4c4f47315f44415441";
const T_LOG2_T0: &str = "4c4f47325f5430";
const T_LOG2_T1: &str = "4c4f47325f5431";
const D_LOG2: &str = "4c4f47325f44415441";
const T_LOG3_T0: &str = "4c4f47335f5430";
const T_LOG3_T1: &str = "4d495353";
const T_LOG4_T0: &str = "4c4f47345f5430";
const T_LOG4_T1: &str = "4c4f47345f5431";
const T_LOG4_T2: &str = "4c4f47345f5432";
const T_LOG4_T3: &str = "4c4f47345f5433";
const D_LOG4: &str = "4c4f47345f44415441";

fn act_hac_to(to: &str, zhu: u64) -> ActionData {
    ActionData::new(1, "HacToTrs", serde_json::json!({ "to": to, "zhu": zhu }))
}

fn emit_logs_fit_body() -> String {
    r#"
var r = LogCase.emit_all()
assert r == 0
return 0
"#
    .to_string()
}

fn append_stabilize_steps(steps: &mut Vec<TestStep>) {
    for round in 1..=STABILIZE_BLOCKS {
        steps.push(TestStep::SubmitTransaction {
            description: format!(
                "Submit stabilization tx {}/{} to advance finality window",
                round, STABILIZE_BLOCKS
            ),
            password: "123457".to_string(),
            fee: TX_FEE.to_string(),
            gas_max: 0,
            actions: vec![act_hac_to(STABILIZER_TO, round as u64)],
        });
        steps.push(TestStep::MintBlock {
            description: format!("Mint stabilization block {}/{}", round, STABILIZE_BLOCKS),
        });
    }
}

pub fn register(registry: &mut TestRegistry) {
    let mut steps = vec![
        TestStep::MintBlockDrain {
            description: "Pre-drain txpool before LOG API test".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "LogApiTest".to_string(),
            description: "Deploy LOG API test contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deploy tx".to_string(),
        },
        TestStep::CallContractFitsh {
            description: "Call emit_all() to write LOG1~LOG4 entries".to_string(),
            password: "123457".to_string(),
            fee: TX_FEE.to_string(),
            gas_max: 64,
            lib_bindings: vec![("LogCase".to_string(), "LogApiTest".to_string())],
            fit_body: emit_logs_fit_body(),
        },
        TestStep::MintBlock {
            description: "Mint emit_all() tx and persist logs".to_string(),
        },
    ];

    append_stabilize_steps(&mut steps);

    steps.extend(vec![
        TestStep::QueryContractLogs {
            description: "Read LOG1 entry with address filter".to_string(),
            height: None,
            height_delta: Some(LOG_HEIGHT_DELTA),
            index: 0,
            address: Some("{{LogApiTest}}".to_string()),
            topic0: None,
            topic1: None,
            topic2: None,
            topic3: None,
        },
        TestStep::Verify {
            description: "Verify LOG1 topic0".to_string(),
            assertion: Assertion::ReturnContains {
                substring: format!("\"topic0\":\"{}\"", T_LOG1_T0),
            },
        },
        TestStep::Verify {
            description: "Verify LOG1 data".to_string(),
            assertion: Assertion::ReturnContains {
                substring: format!("\"data\":\"{}\"", D_LOG1),
            },
        },
        TestStep::QueryContractLogs {
            description: "Read LOG2 entry filtered by one topic (topic0)".to_string(),
            height: None,
            height_delta: Some(LOG_HEIGHT_DELTA),
            index: 1,
            address: Some("{{LogApiTest}}".to_string()),
            topic0: Some(T_LOG2_T0.to_string()),
            topic1: None,
            topic2: None,
            topic3: None,
        },
        TestStep::Verify {
            description: "Verify LOG2 topic1".to_string(),
            assertion: Assertion::ReturnContains {
                substring: format!("\"topic1\":\"{}\"", T_LOG2_T1),
            },
        },
        TestStep::Verify {
            description: "Verify LOG2 data".to_string(),
            assertion: Assertion::ReturnContains {
                substring: format!("\"data\":\"{}\"", D_LOG2),
            },
        },
        TestStep::QueryContractLogs {
            description: "Read LOG4 entry filtered by multiple topics (topic0~topic3)".to_string(),
            height: None,
            height_delta: Some(LOG_HEIGHT_DELTA),
            index: 3,
            address: Some("{{LogApiTest}}".to_string()),
            topic0: Some(T_LOG4_T0.to_string()),
            topic1: Some(T_LOG4_T1.to_string()),
            topic2: Some(T_LOG4_T2.to_string()),
            topic3: Some(T_LOG4_T3.to_string()),
        },
        TestStep::Verify {
            description: "Verify LOG4 data".to_string(),
            assertion: Assertion::ReturnContains {
                substring: format!("\"data\":\"{}\"", D_LOG4),
            },
        },
        TestStep::QueryContractLogs {
            description: "Read LOG3 with mismatched topic filter should return ignore".to_string(),
            height: None,
            height_delta: Some(LOG_HEIGHT_DELTA),
            index: 2,
            address: Some("{{LogApiTest}}".to_string()),
            topic0: Some(T_LOG3_T0.to_string()),
            topic1: Some(T_LOG3_T1.to_string()),
            topic2: None,
            topic3: None,
        },
        TestStep::Verify {
            description: "Verify mismatched topic returns ignore".to_string(),
            assertion: Assertion::ReturnContains {
                substring: "\"ignore\":true".to_string(),
            },
        },
        TestStep::QueryContractLogs {
            description: "Read next index should reach end after LOG4".to_string(),
            height: None,
            height_delta: Some(LOG_HEIGHT_DELTA),
            index: 4,
            address: Some("{{LogApiTest}}".to_string()),
            topic0: None,
            topic1: None,
            topic2: None,
            topic3: None,
        },
        TestStep::Verify {
            description: "Verify only four logs were written".to_string(),
            assertion: Assertion::ReturnContains {
                substring: "\"end\":true".to_string(),
            },
        },
        TestStep::DeleteContractLogs {
            description: "Delete logs at emit block height".to_string(),
            height: None,
            height_delta: Some(LOG_HEIGHT_DELTA),
        },
        TestStep::Verify {
            description: "Verify delete API removed all four logs".to_string(),

            assertion: Assertion::ReturnContains {
                substring: "\"deleted\":4".to_string(),
            },
        },
        TestStep::QueryContractLogs {
            description: "Query deleted logs should return end".to_string(),
            height: None,
            height_delta: Some(LOG_HEIGHT_DELTA),
            index: 0,
            address: Some("{{LogApiTest}}".to_string()),
            topic0: None,
            topic1: None,
            topic2: None,
            topic3: None,
        },
        TestStep::Verify {
            description: "Verify deleted logs are no longer readable".to_string(),
            assertion: Assertion::ReturnContains {
                substring: "\"end\":true".to_string(),
            },
        },
    ]);

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.14",
            "LOG1~LOG4 and log API read/delete",
            "Emit LOG1~LOG4 in one tx, query logs with single/multi-topic filters, then delete and ensure logs are not readable",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security().edge()),
        contracts: vec![make_contract_source("LogApiTest", &log_api_contract())],
        steps,
    }));
}
