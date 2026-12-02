use crate::testing::*;

const GGET_PROBE: &str = r#"
    function external ircode gget_probe() -> bytes {
        global_put("gget_key", "gget_value")
        global_put("gget_other", "other_value")
        return global_get("gget_key")
    }
"#;

const GPUT_PROBE: &str = r#"
    function external ircode gput_probe() -> bytes {
        global_put("gput_key", "first_value")
        global_put("gput_key", "second_value")
        global_put("gput_other", "other_value")
        return global_get("gput_key")
    }
"#;

const MGET_PROBE: &str = r#"
    function external ircode mget_probe() -> bytes {
        memory_put("mget_key", "memory_value")
        memory_put("mget_other", "other_value")
        return memory_get("mget_key")
    }
"#;

const LOG_PROBE: &str = r#"
    function external ircode log_probe() -> u64 {
        log("SLOG5_T0", "SLOG5_DATA")
        return 1
    }
"#;

const LOG_TOPIC0: &str = "SLOG5_T0";
const LOG_DATA: &str = "SLOG5_DATA";
const LOG_STABILIZER_TO: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

const LOG_STABILIZE_BLOCKS: usize = 5;
const LOG_HEIGHT_DELTA: i64 = -5;

fn bytes_arg(text: &str) -> String {
    format!("0x{}:bytes", hex::encode(text))
}

fn mint(description: &str) -> TestStep {
    TestStep::MintBlock {
        description: description.to_string(),
    }
}

fn storage_write_step(description: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.to_string(),
        password: "123457".to_string(),
        fee: "1:248".to_string(),
        gas_max: 0,
        lib_bindings: vec![("StorageTest".to_string(), "StorageTest".to_string())],
        fit_body: format!("{}\nreturn 0\n", body),
    }
}

fn set_value_step(key: &str, value: &str) -> TestStep {
    storage_write_step(
        &format!(
            "Call set_value(\"{}\", \"{}\") in a real transaction",
            key, value
        ),
        &format!(
            "var r = StorageTest.set_value(\"{}\", \"{}\")\nassert r == 0",
            key, value
        ),
    )
}

fn del_value_step(key: &str) -> TestStep {
    storage_write_step(
        &format!("Call del_value(\"{}\") in a real transaction", key),
        &format!("var r = StorageTest.del_value(\"{}\")\nassert r == 0", key),
    )
}

fn read_back(key: &str, expected: &str, description: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: format!("Call get_value(\"{}\")", key),
            contract_key: "StorageTest".to_string(),
            function: "get_value".to_string(),
            params: bytes_arg(key),
        },
        TestStep::Verify {
            description: description.to_string(),
            assertion: Assertion::ReturnEquals {
                expected: expected.to_string(),
            },
        },
    ]
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: "StorageTest".to_string(),
            description: "Deploy storage test contract".to_string(),
            gas_max: None,
        },
        mint("Mint deployment transaction"),
    ]
}

fn append_log_stabilize_steps(steps: &mut Vec<TestStep>) {
    for round in 1..=LOG_STABILIZE_BLOCKS {
        steps.push(TestStep::SubmitTransaction {
            description: format!("Submit stabilization tx {}/{}", round, LOG_STABILIZE_BLOCKS),
            password: "123457".to_string(),
            fee: "1:248".to_string(),
            gas_max: 0,
            actions: vec![ActionData::new(
                1,
                "HacToTrs",
                serde_json::json!({ "to": LOG_STABILIZER_TO, "zhu": round as u64 }),
            )],
        });
        steps.push(mint(&format!(
            "Mint stabilization block {}/{}",
            round, LOG_STABILIZE_BLOCKS
        )));
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.10",
            "SLOAD load storage value",
            "Test storage_load returns the value an earlier transaction committed under an existing key",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify load storage value".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(set_value_step("sload_key", "sload_value"));
            steps.push(mint("Mint the set_value tx so the key is committed"));
            steps.extend(read_back(
                "sload_key",
                "sload_value",
                "Verify SLOAD returns the committed value",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.11",
            "SLOAD load non-existent key returns nil",
            "Test storage_load returns nil for non-existent key",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StorageTest".to_string(),
                description: "Deploy storage test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call get_value_missing() returns empty for nonexistent key"
                    .to_string(),
                contract_key: "StorageTest".to_string(),
                function: "get_value_missing".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify non-existent key returns empty".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.12",
            "SSAVE save storage value",
            "Test storage_save writes a new key and overwrites it on the second save",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().gas()),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify storage save succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });

            steps.push(set_value_step("ssave_key", "first_value"));
            steps.push(mint("Mint the storage_new tx"));
            steps.extend(read_back(
                "ssave_key",
                "first_value",
                "Verify SSAVE stored the first value",
            ));
            steps.push(set_value_step("ssave_key", "second_value"));
            steps.push(mint("Mint the storage_edit tx"));
            steps.extend(read_back(
                "ssave_key",
                "second_value",
                "Verify SSAVE overwrote the stored value",
            ));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.13",
            "SDEL delete storage key",
            "Test storage_del removes a key that a previous transaction saved",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", ""),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify delete storage key succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(set_value_step("sdel_key", "sdel_value"));
            steps.push(mint("Mint the set_value tx"));

            steps.extend(read_back(
                "sdel_key",
                "sdel_value",
                "Verify the key exists before the delete",
            ));
            steps.push(del_value_step("sdel_key"));
            steps.push(mint("Mint the del_value tx"));
            steps.extend(read_back("sdel_key", "", "Verify SDEL removed the key"));
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.1",
            "GGET read global variable",
            "Test global_get returns the value global_put wrote under that key",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", GGET_PROBE),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify read global variable".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(TestStep::SandboxCall {
                description: "Call gget_probe(): put two globals, read one back".to_string(),
                contract_key: "StorageTest".to_string(),
                function: "gget_probe".to_string(),
                params: "".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify GGET returned the value stored under its own key".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "gget_value".to_string(),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.2",
            "GPUT store global variable",
            "Test global_put stores a global, overwrites it, and keeps distinct keys apart",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", GPUT_PROBE),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify store global variable".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(TestStep::SandboxCall {
                description: "Call gput_probe(): write one key twice and another key once"
                    .to_string(),
                contract_key: "StorageTest".to_string(),
                function: "gput_probe".to_string(),
                params: "".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify GPUT left the second value and did not leak the other key"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "second_value".to_string(),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.3",
            "MGET read memory variable",
            "Test memory_get returns the value memory_put wrote under that key",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", MGET_PROBE),
        )],
        steps: {
            let mut steps = deploy_steps();
            steps.push(TestStep::Verify {
                description: "Verify read memory variable".to_string(),
                assertion: Assertion::TxSuccess,
            });
            steps.push(TestStep::SandboxCall {
                description: "Call mget_probe(): put two memory slots, read one back".to_string(),
                contract_key: "StorageTest".to_string(),
                function: "mget_probe".to_string(),
                params: "".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify MGET returned the value stored under its own key".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "memory_value".to_string(),
                },
            });
            steps
        },
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.8.5",
            "LOG logging",
            "Test a logged entry is persisted with its topic and data payload and read back by the log API",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "StorageTest",
            &storage_contract("", LOG_PROBE),
        )],
        steps: {
            let mut steps = vec![
                TestStep::MintBlockDrain {
                    description: "Drain txpool so the LOG entry is the only one in its block"
                        .to_string(),
                },
                TestStep::DeployContract {
                    contract_name: "StorageTest".to_string(),
                    description: "Deploy storage test contract".to_string(),
                    gas_max: None,
                },
                mint("Mint deployment transaction"),
                TestStep::Verify {
                    description: "Verify logging".to_string(),
                    assertion: Assertion::TxSuccess,
                },
                TestStep::CallContractFitsh {
                    description: "Call log_probe() to emit the LOG entry".to_string(),
                    password: "123457".to_string(),
                    fee: "1:248".to_string(),
                    gas_max: 0,
                    lib_bindings: vec![("StorageTest".to_string(), "StorageTest".to_string())],
                    fit_body: "var r = StorageTest.log_probe()\nassert r == 1\nreturn 0\n"
                        .to_string(),
                },
                mint("Mint the log_probe() tx and persist its LOG entry"),
            ];
            append_log_stabilize_steps(&mut steps);
            steps.push(TestStep::QueryContractLogs {
                description: "Read the LOG entry emitted by log_probe()".to_string(),
                height: None,
                height_delta: Some(LOG_HEIGHT_DELTA),
                index: 0,
                address: Some("{{StorageTest}}".to_string()),
                topic0: Some(hex::encode(LOG_TOPIC0)),
                topic1: None,
                topic2: None,
                topic3: None,
            });
            steps.push(TestStep::Verify {
                description: "Verify the logged topic0".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: format!("\"topic0\":\"{}\"", hex::encode(LOG_TOPIC0)),
                },
            });
            steps.push(TestStep::Verify {
                description: "Verify the logged data payload".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: format!("\"data\":\"{}\"", hex::encode(LOG_DATA)),
                },
            });
            steps
        },
    }));
}
