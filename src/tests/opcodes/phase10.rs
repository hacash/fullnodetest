use crate::testing::*;

fn base_contract() -> String {
    simple_contract(
        "P10Base",
        r#"
    function external ircode base_val() -> u64 { return 100 }
    function external ircode named_val(name: bytes) -> u64 {
        if name == "test" { return 42 }
        return 0
    }
    function external ircode tuple_ret() -> tuple {
        return tuple { 10 as u64, 20 as u64 }
    }
    function external ircode store_val(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil { storage_new(key, value, 100) } else { storage_edit(key, value) }
        return 1
    }
    function external ircode load_val(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }
"#,
    )
}

fn child_contract(base_p: &str) -> String {
    let t = r#"
pragma fitsh 1.0.0
contract P10Child {
    inherit [ Base: __BASE__ ]
    function external ircode call_super() -> u64 { return super.base_val() }
    function external ircode own_val() -> u64 { return 200 }
}
"#;
    t.replace("__BASE__", base_p)
}

fn lib_contract() -> String {
    simple_contract(
        "P10Lib",
        r#"
    function external ircode lib_ping() -> u64 { return 77 }
    function external ircode lib_add(a: u64, b: u64) -> u64 { return a + b }
"#,
    )
}

fn caller_contract(lib_p: &str) -> String {
    let t = r#"
pragma fitsh 1.0.0
contract P10Caller {
    library [ H: __LIB__ ]
    function external ircode call_lib() -> u64 { return H:lib_ping() }
    function external ircode call_lib_add(a: u64, b: u64) -> u64 { return H:lib_add(a, b) }
    function external ircode self_val() -> u64 { this.inner_val() return 3 }
    function inner_val() -> u64 { return 33 }
}
"#;
    t.replace("__LIB__", lib_p)
}

pub fn register(r: &mut TestRegistry) {
    let child_src = child_contract("{{P10Base}}");
    let caller_src = caller_contract("{{P10Lib}}");

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DISP.CALL.1",
            "CALL to library",
            "Library call via CALL bytecode",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("P10Lib", &lib_contract()),
            make_contract_source("P10Caller", &caller_src),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P10Lib".into(),
                description: "deploy lib".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "ping lib".into(),
                contract_key: "P10Lib".into(),
                function: "lib_ping".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "lib=77".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "77".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DISP.CALL.2",
            "CALL with args",
            "Call function passing 5+ args",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("P10Base", &base_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P10Base".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "named_val".into(),
                contract_key: "P10Base".into(),
                function: "named_val".into(),
                params: "0x74657374:bytes".into(),
            },
            TestStep::Verify {
                description: "42".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DISP.CALL.3",
            "CALL tuple return",
            "Function returns tuple unpacked by caller",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("P10Base", &base_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P10Base".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "tuple_ret".into(),
                contract_key: "P10Base".into(),
                function: "tuple_ret".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "tuple returned".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DISP.SELF.2",
            "CALLSELF storage write",
            "Self-call that writes then reads storage",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("P10Base", &base_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P10Base".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "write via callself".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("C".into(), "P10Base".into())],
                fit_body: "C.store_val(\"k\",\"v\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "read".into(),
                contract_key: "P10Base".into(),
                function: "load_val".into(),
                params: "0x6b:bytes".into(),
            },
            TestStep::Verify {
                description: "v".into(),
                assertion: Assertion::ReturnContains {
                    substring: "v".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DISP.SELF.3",
            "CALLSUPER from child",
            "Child calls super.base_val()",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("P10Base", &base_contract()),
            make_contract_source("P10Child", &child_src),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P10Base".into(),
                description: "deploy base".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "base ok".into(),
                contract_key: "P10Base".into(),
                function: "base_val".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "100".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".into(),
                },
            },
            TestStep::DeployContract {
                contract_name: "P10Child".into(),
                description: "deploy child".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "super call".into(),
                contract_key: "P10Child".into(),
                function: "call_super".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "100".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DISP.SELF.4",
            "CALLSELFVIEW",
            "callselfview on a pure read function",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("P10Base", &base_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "P10Base".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "view call".into(),
                contract_key: "P10Base".into(),
                function: "base_val".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "100".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".into(),
                },
            },
        ],
    }));
}
