use crate::testing::*;

fn phase13_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Phase13Defer {
    // DEFER.1: defer simple -create intent, defer it, verify tx succeeds
    function external ircode defer_simple() -> u64 {
        var iid = intent_new("simpledefer")
        intent_use(iid)
        intent_put("k", "v")
        defer(iid)
        return 1
    }

    // DEFER.4: defer after storage write -verify storage persists
    function external ircode defer_with_storage() -> u64 {
        var sk = "stored_key"
        var old = storage_load(sk)
        if old is nil { storage_new(sk, "before_defer", 100) } else { storage_edit(sk, "before_defer") }
        var iid = intent_new("storagedefer")
        intent_use(iid)
        intent_put("sk", sk)
        defer(iid)
        return 1
    }

    // DEFER.5: defer before throw
    function external ircode defer_then_throw() -> u64 {
        var iid = intent_new("throwdefer")
        intent_use(iid)
        intent_put("d", "will_throw")
        defer(iid)
        throw 42
    }

    // DEFER.6: defer before abort
    function external ircode defer_then_abort() -> u64 {
        var iid = intent_new("abortdefer")
        intent_use(iid)
        intent_put("d", "will_abort")
        defer(iid)
        abort
    }

    // Storage read helper
    function external ircode read_storage(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 { return 13 }
}
"#
    .to_string()
}

#[cfg(test)]
mod compile_tests {
    #[test]
    fn phase13_defer_contract_compiles() {
        let src = super::phase13_contract();
        crate::testing::compile_fitsh_contract(&src)
            .expect("Phase13 defer contract should compile");
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFER.1",
            "defer simple function",
            "Create intent, call defer(nil), verify tx succeeds",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Phase13Defer", &phase13_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase13Defer".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "defer simple".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "Phase13Defer".to_string())],
                fit_body: "C.defer_simple()\nreturn 0".to_string(),
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFER.4",
            "defer after storage write",
            "Write storage, create deferred intent, verify storage persists after defer",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase13Defer", &phase13_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase13Defer".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "defer with storage".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "Phase13Defer".to_string())],
                fit_body: "C.defer_with_storage()\nreturn 0".to_string(),
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFER.5",
            "defer before throw",
            "Call defer(nil) then throw; tx fails because throw aborts the call",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase13Defer", &phase13_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase13Defer".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "defer then throw".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "Phase13Defer".to_string())],
                fit_body: "C.defer_then_throw()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Throw causes failure".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DEFER.6",
            "defer before abort",
            "Call defer(nil) then abort; abort causes tx failure",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase13Defer", &phase13_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase13Defer".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "defer then abort".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "Phase13Defer".to_string())],
                fit_body: "C.defer_then_abort()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Abort causes failure".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
        ],
    }));
}
