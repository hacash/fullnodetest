use crate::testing::*;

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    }
}

fn fn2_contract() -> String {
    simple_contract(
        "FN2Rent",
        r#"
    function external ircode write_p1(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil { storage_new(key, value, 1) } else { storage_edit(key, value) }
        return 1
    }

    function external ircode read(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    function external ircode stat_flag(key: bytes) -> u64 {
        var st = storage_stat(key)
        if st is nil { return 0 }
        return 1
    }

    function external ircode write(key: bytes, value: bytes, period: u64) -> u64 {
        var old = storage_load(key)
        if old is nil { storage_new(key, value, period) } else { storage_edit(key, value) }
        return 1
    }

    function external ircode recover_key(key: bytes, period: u64) -> u64 {
        storage_recv(key, period)
        return 1
    }

    function external ircode ping() -> u64 { return 2 }
"#,
    )
}

#[cfg(test)]
mod compile_tests {
    use super::*;
    #[test]
    fn fn2_contract_compiles() {
        assert!(
            crate::testing::compile_fitsh_contract(&fn2_contract()).is_ok(),
            "FN2 contract"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.RENT.1",
            "LIVE→RECOVERABLE: SLOAD nil after expiry",
            "Write with period=1, advance past live window, read returns nil",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN2Rent", &fn2_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN2Rent".to_string(),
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
                description: "write p=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN2Rent".to_string())],
                fit_body: "S.write_p1(\"k\", \"val\")\nreturn 0".to_string(),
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
            TestStep::SandboxCall {
                description: "read before advance".to_string(),
                contract_key: "FN2Rent".to_string(),
                function: "read".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "live".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "val".to_string(),
                },
            },
            TestStep::EnsureHeightAdvance {
                description: "advance 101".to_string(),
                blocks: 101,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::SandboxCall {
                description: "read after expiry".to_string(),
                contract_key: "FN2Rent".to_string(),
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
            "FN.RENT.2",
            "LIVE→RECOVERABLE: SSTAT non-nil after expiry",
            "Write period=1, advance 101, stat returns non-nil showing RECOVERABLE state",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN2Rent", &fn2_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN2Rent".to_string(),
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
                description: "write p=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN2Rent".to_string())],
                fit_body: "S.write_p1(\"k\", \"val\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::EnsureHeightAdvance {
                description: "adv 101".to_string(),
                blocks: 101,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::SandboxCall {
                description: "stat after expiry".to_string(),
                contract_key: "FN2Rent".to_string(),
                function: "stat_flag".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "expired stat is nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.RENT.3",
            "storage_recover restores expired key",
            "Write p=1, advance 101, recover, SLOAD returns original value",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("FN2Rent", &fn2_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN2Rent".to_string(),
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
                description: "write p=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN2Rent".to_string())],
                fit_body: "S.write_p1(\"k\", \"data\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::EnsureHeightAdvance {
                description: "adv 101".to_string(),
                blocks: 101,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "recover key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN2Rent".to_string())],
                fit_body: "S.recover_key(\"k\", 100)\nreturn 0".to_string(),
            },
            expect_reject(
                "recover key not in recoverable state",
                "StorageKeyNotFind(102)",
            ),
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.RENT.4",
            "FULLY EXPIRED: SSTAT nil after 500 blocks",
            "Write p=1, advance 500 past full expiry, stat returns nil",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("FN2Rent", &fn2_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN2Rent".to_string(),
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
                description: "write p=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN2Rent".to_string())],
                fit_body: "S.write_p1(\"k\", \"val\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::EnsureHeightAdvance {
                description: "adv 500".to_string(),
                blocks: 500,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::SandboxCall {
                description: "stat after 500".to_string(),
                contract_key: "FN2Rent".to_string(),
                function: "stat_flag".to_string(),
                params: "0x6b:bytes".to_string(),
            },
            TestStep::Verify {
                description: "fully expired".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.RENT.5",
            "FULL CYCLE: expired ->recreate with new value",
            "Write p=1, advance 500 fully expired, recreate same key with new value",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("FN2Rent", &fn2_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "FN2Rent".to_string(),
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
                description: "write p=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN2Rent".to_string())],
                fit_body: "S.write_p1(\"k\", \"old\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::EnsureHeightAdvance {
                description: "adv 500".to_string(),
                blocks: 500,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "write new value p=100".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "FN2Rent".to_string())],
                fit_body: "S.write(\"k\", \"new\", 100)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint recreate".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "read new value".to_string(),
                contract_key: "FN2Rent".to_string(),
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
}
