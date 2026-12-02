use crate::testing::*;

fn iso_a_contract() -> String {
    simple_contract(
        "IsoA",
        r#"
function external ircode write_x(key: bytes, val: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, val, 100) } else { storage_edit(key, val) }
    return 1
}
function external ircode read_x(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn iso_b_contract() -> String {
    simple_contract(
        "IsoB",
        r#"
function external ircode read_x(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil { return "" }
    return v
}
function external ircode ping() -> u64 { return 1 }
"#,
    )
}

fn sandbox_write_contract() -> String {
    simple_contract(
        "SandboxWrite",
        r#"
function external ircode read_val(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil { return "" }
    return v
}
function external ircode write_and_read(key: bytes, val: bytes) -> bytes {
    var old = storage_load(key)
    if old is nil { storage_new(key, val, 100) } else { storage_edit(key, val) }
    return val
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
            crate::testing::compile_fitsh_contract(&iso_a_contract()).is_ok(),
            "IsoA"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&iso_b_contract()).is_ok(),
            "IsoB"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&sandbox_write_contract()).is_ok(),
            "SandboxWrite"
        );
    }
}

fn ds(cname: &str, _code: &str) -> Vec<TestStep> {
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

fn tx(cname: &str, func: &str, params: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: func.into(),
        password: "123457".into(),
        fee: "".into(),
        gas_max: 64,
        lib_bindings: vec![("C".to_string(), cname.to_string())],
        fit_body: format!("C.{}({})\nreturn 0", func, params),
    }
}

fn sb(cname: &str, func: &str, params: &str) -> TestStep {
    TestStep::SandboxCall {
        description: func.into(),
        contract_key: cname.into(),
        function: func.into(),
        params: params.into(),
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ISO.1",
            "Storage isolation A/B",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("IsoA", &iso_a_contract()),
            make_contract_source("IsoB", &iso_b_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract {
                    contract_name: "IsoA".into(),
                    description: "DA".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
                TestStep::DeployContract {
                    contract_name: "IsoB".into(),
                    description: "DB".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
            ];
            s.push(tx("IsoA", "write_x", "\"x\", \"from_A\""));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(TestStep::Verify {
                description: "write ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(TestStep::MintBlockDrain {
                description: "Dr".into(),
            });
            s.push(sb("IsoB", "read_x", "0x78:bytes"));
            s.push(TestStep::Verify {
                description: "isolated".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "".into(),
                },
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ISO.2",
            "Sandbox write ephemeral",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("SW", &sandbox_write_contract())],
        steps: {
            let mut s = ds("SW", &sandbox_write_contract());
            s.push(sb("SW", "write_and_read", "0x78:bytes,0x76616c:bytes"));
            s.push(TestStep::Verify {
                description: "sandbox write returns".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(TestStep::MintBlockDrain {
                description: "Dr".into(),
            });
            s.push(sb("SW", "read_val", "0x78:bytes"));
            s.push(TestStep::Verify {
                description: "not persisted".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "".into(),
                },
            });
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.ISO.3",
            "Cross-contract isolation",
            "",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("IsoA", &iso_a_contract()),
            make_contract_source("IsoB", &iso_b_contract()),
        ],
        steps: {
            let mut s = vec![
                TestStep::DeployContract {
                    contract_name: "IsoA".into(),
                    description: "DA".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
                TestStep::DeployContract {
                    contract_name: "IsoB".into(),
                    description: "DB".into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "M".into(),
                },
                TestStep::MintBlockDrain {
                    description: "Dr".into(),
                },
            ];
            s.push(tx("IsoA", "write_x", "\"a_key\", \"val_A\""));
            s.push(TestStep::MintBlock {
                description: "M".into(),
            });
            s.push(TestStep::Verify {
                description: "write ok".into(),
                assertion: Assertion::TxSuccess,
            });
            s.push(TestStep::MintBlockDrain {
                description: "Dr".into(),
            });

            s.push(sb("IsoB", "read_x", "0x615f6b6579:bytes"));
            s.push(TestStep::Verify {
                description: "b isolated".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "".into(),
                },
            });
            s
        },
    }));
}
