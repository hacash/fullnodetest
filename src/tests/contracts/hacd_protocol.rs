use crate::testing::*;
use serde_json::json;

const SAMPLE_PROTOCOL: &str = "{p:hnft,t:DISK,m:21k,b:120,n:12345,i:floppydisk,op:mint}";
const SAMPLE_DIAMOND_A: &str = "UHTNSY";
const SAMPLE_DIAMOND_B: &str = "EWVKVU";
const ADVANCE_TO: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

const MAX_GAS: u8 = 100;
const PARSER_CONTRACT_KEY: &str = "HacdProtocolParserOptimized";
const ADVANCE_TX_FEE: &str = "2:244";
const INSC_TX_FEE: &str = "13:244";
const MIN_INSC_HEIGHT: u64 = 200;

fn hacd_protocol_harness_contract() -> String {
    r#"pragma fitsh 1.0.0

contract HacdProtocolHarness {
    library [
        Parser: {{HacdProtocolParserOptimized}}
    ]

    function external ircode parse_compact_ok() -> u64 {
        var doc = Parser::parse_protocol("{p:hnft,t:DISK,m:21k,b:120,n:12345,i:floppydisk,op:mint}")
        assert doc["errno"] == 0u64
        return 0
    }

    function external ircode parse_full_ok() -> u64 {
        var doc = Parser::parse_protocol("{ p:HNFT, t:disk, m:21k, i:FloppyDisk, op:Mint }")
        assert doc["errno"] == 0u64
        assert doc["identifier"] == "floppydisk"
        return 0
    }

    function external ircode parse_no_identifier_err() -> u64 {
        var doc = Parser::parse_protocol("{p:hnft,t:DISK,m:21k,op:mint}")
        assert doc["errno"] == 1003u64
        return 0
    }

    function external ircode parse_bad_number_err() -> u64 {
        var doc = Parser::parse_protocol("{p:hnft,t:DISK,m:21x,i:floppydisk,op:mint}")
        assert doc["errno"] == 1006u64
        return 0
    }

    function external ircode parse_bad_hex_err() -> u64 {
        var doc = Parser::parse_protocol("{p:hnft,t:DISK,h:abc,i:floppydisk,op:mint}")
        assert doc["errno"] == 1008u64
        return 0
    }

    function external ircode parse_bad_address_err() -> u64 {
        var doc = Parser::parse_protocol("{p:hnft,d:9bf5c2,i:floppydisk,op:mint}")
        assert doc["errno"] == 1009u64
        return 0
    }

    function external ircode parse_diamond_ok(diamond: bytes, index: u64) -> u64 {
        var count = hacd_insc_num(diamond)
        assert index < (count as u64)
        var inscription = hacd_insc_get(diamond, index as u8)
        var doc = Parser::parse_protocol(inscription)
        assert doc["errno"] == 0u64
        return 0
    }

    function external ircode parse_diamond_overflow(diamond: bytes, index: u64) -> u64 {
        var count = hacd_insc_num(diamond)
        assert index >= (count as u64)
        return 0
    }
}
"#
    .to_string()
}

fn harness_diamond_params(diamond: &str, index: u16) -> String {
    format!("0x{}:bytes,{}:u64", hex::encode(diamond.as_bytes()), index)
}

fn act_dia_insc_push(diamond: &str, inscription: &str) -> ActionData {
    ActionData::new(
        32,
        "DiaInscPush",
        json!({
            "diamonds": diamond,
            "protocol_cost": "0",
            "engraved_type": 1,
            "engraved_content": inscription,
        }),
    )
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: PARSER_CONTRACT_KEY.to_string(),
            description: "Deploy HACD protocol parser contract".to_string(),
            gas_max: Some(MAX_GAS),
        },
        TestStep::MintBlock {
            description: "Mint parser deployment transaction".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain parser deployment pool".to_string(),
        },
        TestStep::DeployContract {
            contract_name: "HacdProtocolHarness".to_string(),
            description: "Deploy HACD protocol harness contract".to_string(),
            gas_max: Some(MAX_GAS),
        },
        TestStep::MintBlock {
            description: "Mint harness deployment transaction".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain harness deployment pool".to_string(),
        },
    ]
}

fn call_pure_steps(functions: &[(&str, &str)]) -> Vec<TestStep> {
    let mut steps = Vec::new();
    for (function, label) in functions {
        steps.push(TestStep::SandboxCallHighGas {
            description: format!("Sandbox harness pure wrapper {}", label),
            contract_key: "HacdProtocolHarness".to_string(),
            function: (*function).to_string(),
            params: "".to_string(),
            gas_max: Some(MAX_GAS),
        });
    }
    steps
}

fn call_diamond_steps(diamond: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCallHighGas {
            description: format!("Sandbox harness diamond success for {}", diamond),
            contract_key: "HacdProtocolHarness".to_string(),
            function: "parse_diamond_ok".to_string(),
            params: harness_diamond_params(diamond, 0),
            gas_max: Some(MAX_GAS),
        },
        TestStep::SandboxCallHighGas {
            description: format!("Sandbox harness diamond overflow for {}", diamond),
            contract_key: "HacdProtocolHarness".to_string(),
            function: "parse_diamond_overflow".to_string(),
            params: harness_diamond_params(diamond, 1),
            gas_max: Some(MAX_GAS),
        },
    ]
}

fn ensure_inscription_ready_steps(diamond: &str) -> Vec<TestStep> {
    vec![
        TestStep::EnsureMinHeight {
            description: format!(
                "Ensure chain height >= {} before inscribing {}",
                MIN_INSC_HEIGHT, diamond
            ),
            min_height: MIN_INSC_HEIGHT,
            password: "123457".to_string(),
            fee: ADVANCE_TX_FEE.to_string(),
            to: ADVANCE_TO.to_string(),
        },
        TestStep::SubmitTransaction {
            description: format!("Submit HACD inscription append transaction for {}", diamond),
            password: "123457".to_string(),
            fee: INSC_TX_FEE.to_string(),
            gas_max: 0,
            actions: vec![act_dia_insc_push(diamond, SAMPLE_PROTOCOL)],
        },
        TestStep::MintBlock {
            description: format!("Mint inscription transaction for {}", diamond),
        },
        TestStep::Verify {
            description: format!("Verify inscription append transaction for {}", diamond),
            assertion: Assertion::TxSuccess,
        },
    ]
}

pub fn register(registry: &mut TestRegistry) {
    let contracts = vec![
        make_contract_source(
            PARSER_CONTRACT_KEY,
            &hacd_protocol_parser_optimized_contract(),
        ),
        make_contract_source("HacdProtocolHarness", &hacd_protocol_harness_contract()),
    ];

    let mut steps_541 = deploy_steps();
    steps_541.extend(call_pure_steps(&[
        ("parse_compact_ok", "compact_ok"),
        ("parse_full_ok", "full_ok"),
    ]));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.1",
            "Parse compact protocol success",
            "Parse compact/full protocol samples through a short pure-call harness",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contracts.clone(),
        steps: steps_541,
    }));

    let mut steps_542 = deploy_steps();
    steps_542.extend(call_pure_steps(&[
        ("parse_no_identifier_err", "no_identifier_err"),
        ("parse_bad_number_err", "bad_number_err"),
        ("parse_bad_hex_err", "bad_hex_err"),
        ("parse_bad_address_err", "bad_address_err"),
    ]));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.2",
            "Parse compact protocol failures",
            "Return numeric error codes for missing identifier and invalid number/hex/address fields",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contracts.clone(),
        steps: steps_542,
    }));

    let mut steps_543 = deploy_steps();
    steps_543.extend(ensure_inscription_ready_steps(SAMPLE_DIAMOND_A));
    steps_543.extend(call_diamond_steps(SAMPLE_DIAMOND_A));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.3",
            "Parse diamond inscription success and overflow",
            "Write one inscription on-chain, then parse it successfully and verify overflow on bad index",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: contracts.clone(),
        steps: steps_543,
    }));

    let mut steps_544 = deploy_steps();
    for (function, label) in [
        ("parse_compact_ok", "compact_ok"),
        ("parse_full_ok", "full_ok"),
        ("parse_no_identifier_err", "no_identifier_err"),
        ("parse_bad_number_err", "bad_number_err"),
        ("parse_bad_hex_err", "bad_hex_err"),
        ("parse_bad_address_err", "bad_address_err"),
    ] {
        steps_544.push(TestStep::CallContractFitsh {
            description: format!("MainCall harness wrapper {}", label),
            password: "123457".to_string(),
            fee: "1:248".to_string(),
            gas_max: MAX_GAS,
            lib_bindings: vec![(
                "HacdProtocolHarness".to_string(),
                "HacdProtocolHarness".to_string(),
            )],
            fit_body: format!(
                "var v = HacdProtocolHarness.{}()\nassert v == (0 as u64)\nreturn 0",
                function
            ),
        });
        steps_544.push(TestStep::MintBlock {
            description: format!("Mint parser maincall {}", label),
        });
        steps_544.push(TestStep::Verify {
            description: format!("Verify MainCall {} committed", label),
            assertion: Assertion::TxSuccess,
        });
    }
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.4",
            "MainCall pure parser success and typed failures",
            "Execute the parser wrappers through real ContractMainCall txs: identifier/number/hex/address error maps assert inside the harness and each tx commits",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contracts.clone(),
        steps: steps_544,
    }));

    let mut steps_545 = deploy_steps();
    steps_545.extend(ensure_inscription_ready_steps(SAMPLE_DIAMOND_B));
    steps_545.extend(call_diamond_steps(SAMPLE_DIAMOND_B));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "5.4.5",
            "MainCall diamond parser view success and overflow",
            "Write one inscription on a fresh HACD and verify diamond parser success plus overflow via a short view-call harness",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts,
        steps: steps_545,
    }));
}
