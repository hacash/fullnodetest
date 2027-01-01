use crate::testing::*;

fn fn1_contract() -> String {
    simple_contract(
        "FN1Storage",
        r#"
    function external ircode write(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil { storage_new(key, value, 100) } else { storage_edit(key, value) }
        return 1
    }

    function external ircode write_period(key: bytes, value: bytes, period: u64) -> u64 {
        var old = storage_load(key)
        if old is nil { storage_new(key, value, period) } else { storage_edit(key, value) }
        return 1
    }

    function external ircode del(key: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil { return 0 }
        storage_del(key)
        return 1
    }

    function external ircode read(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    function external ircode read_flag(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil { return 0 }
        return 1
    }

    function external ircode rent_extend(key: bytes, period: u64) -> u64 {
        var old = storage_load(key)
        if old is nil { return 0 }
        storage_rent(key, period)
        return 1
    }

    function external ircode double_new(key: bytes, value: bytes) -> u64 {
        // Bypass the nil check to trigger StorageKeyExists
        storage_new(key, value, 100)
        storage_new(key, value, 100)
        return 1
    }

    function external ircode edit_absent(key: bytes, value: bytes) -> u64 {
        // SEDIT on a key never created -should fail
        storage_edit(key, value)
        return 1
    }

    function external ircode write_period_raw(key: bytes, value: bytes, period: u64) -> u64 {
        storage_new(key, value, period)
        return 1
    }

    function external ircode ping() -> u64 { return 1 }
"#,
    )
}

#[cfg(test)]
mod compile_tests {
    use super::*;
    #[test]
    fn fn1_contract_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&fn1_contract()).is_ok(),
            "FN1 contract compiles"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.1",
            "storage_new + immediate read",
            "Create key, read back, verify value matches",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "write key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write(\"k\", \"v1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint write".to_string(),
            },
            TestStep::Verify {
                description: "Write accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "read k".to_string(),
                contract_key: "FN1Storage".to_string(),
                function: "read".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "value = v1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "v1".to_string(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.2",
            "storage_edit updates existing key",
            "Write, then overwrite with new value, verify new value",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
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
                description: "write k=v1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write(\"k\", \"v1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint v1".to_string(),
            },
            TestStep::Verify {
                description: "V1 OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "edit k=v2".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write(\"k\", \"v2\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint v2".to_string(),
            },
            TestStep::Verify {
                description: "V2 OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "read k".to_string(),
                contract_key: "FN1Storage".to_string(),
                function: "read".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "value = v2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "v2".to_string(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.3",
            "storage_del makes key nil",
            "Create, delete, read returns nil",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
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
                description: "write k".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write(\"k\", \"x\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint write".to_string(),
            },
            TestStep::Verify {
                description: "Write OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "delete k".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.del(\"k\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint del".to_string(),
            },
            TestStep::Verify {
                description: "Del OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "read after del".to_string(),
                contract_key: "FN1Storage".to_string(),
                function: "read".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "".to_string(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.4",
            "delete then recreate",
            "Delete key, create same key with new value, verify new value",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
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
                description: "write k=old".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write(\"k\", \"old\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Write OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "del k".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.del(\"k\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint del".to_string(),
            },
            TestStep::Verify {
                description: "Del OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "write k=new".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write(\"k\", \"new\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Recreate OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "read k".to_string(),
                contract_key: "FN1Storage".to_string(),
                function: "read".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "= new".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "new".to_string(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.5",
            "storage_rent extends live period",
            "Create key with period=1, extend via rent, still alive after period",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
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
                description: "write k with p=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write_period(\"k\", \"data\", 1)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Write OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "rent extend k 100".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.rent_extend(\"k\", 100)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint rent".to_string(),
            },
            TestStep::Verify {
                description: "Rent OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "read k after rent".to_string(),
                contract_key: "FN1Storage".to_string(),
                function: "read".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "still alive".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "data".to_string(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.6",
            "SNEW on existing key fails",
            "Write key, then try to storage_new same key again -must fail",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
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
                description: "call double_new on k".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.double_new(\"k\", \"x\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "second SNEW must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("StorageKeyExists(560)".into()),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.7",
            "SEDIT on non-existent key fails",
            "Call storage_edit on a key that was never created -must fail",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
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
                description: "edit absent key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.edit_absent(\"nonexist\", \"val\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "SEDIT on missing key must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("StorageKeyNotFind(553)".into()),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.STOR.8",
            "period=0 creation fails",
            "storage_new with period=0 must be rejected",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN1Storage", &fn1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN1Storage".to_string(),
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
                description: "write with period=0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN1Storage".to_string())],
                fit_body: "S.write_period_raw(\"k\", \"v\", 0)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "period=0 must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("StoragePeriodErr(556): period min is 1".into()),
                },
            },
        ],
    }));
}
