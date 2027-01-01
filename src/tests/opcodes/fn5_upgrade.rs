use crate::testing::*;

fn upd1_v1() -> String {
    simple_contract(
        "Upd1V1",
        r#"
abstract Change() { return 0 }
function external ircode version() -> u64 { return 1 }
function external ircode ping() -> u64 { return 42 }
"#,
    )
}

fn upd1_v2() -> String {
    simple_contract(
        "Upd1V2",
        r#"
function external ircode version() -> u64 { return 2 }
function external ircode ping() -> u64 { return 42 }
"#,
    )
}

fn upd2_v1() -> String {
    simple_contract(
        "Upd2V1",
        r#"
abstract Change() { return 0 }
function external ircode funcA() -> u64 { return 10 }
"#,
    )
}

fn upd2_v2() -> String {
    simple_contract(
        "Upd2V2",
        r#"
function external ircode funcA() -> u64 { return 10 }
function external ircode funcB() -> u64 { return 20 }
"#,
    )
}

fn upd3_v1() -> String {
    simple_contract(
        "Upd3V1",
        r#"
abstract Change() { return 0 }
function external ircode funcA() -> u64 { return 1 }
"#,
    )
}

fn upd3_v2() -> String {
    simple_contract(
        "Upd3V2",
        r#"
function external ircode funcA() -> u64 { return 2 }
"#,
    )
}

fn upd4_v1() -> String {
    simple_contract(
        "Upd4V1",
        r#"
abstract Change() { return 0 }
function external ircode write_data() -> u64 {
    var key = "data"
    var val = "persistent_value"
    var old = storage_load(key)
    if old is nil {
        storage_new(key, val, 100)
    } else {
        storage_edit(key, val)
    }
    return 1
}
function external ircode read_data() -> bytes {
    var v = storage_load("data")
    if v is nil { return "" }
    return v
}
function external ircode version() -> u64 { return 1 }
"#,
    )
}

fn upd4_v2() -> String {
    simple_contract(
        "Upd4V2",
        r#"
function external ircode read_data() -> bytes {
    var v = storage_load("data")
    if v is nil { return "" }
    return v
}
function external ircode check_data_persists() -> u64 {
    var v = storage_load("data")
    if v is nil { return 0 }
    if v == "persistent_value" { return 1 }
    return 0
}
function external ircode version() -> u64 { return 2 }
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    fn assert_compiles(src: &str, label: &str) {
        assert!(
            crate::testing::compile_fitsh_contract(src).is_ok(),
            "{}",
            label
        );
    }
    #[test]
    fn all_compile() {
        assert_compiles(&upd1_v1(), "Upd1V1");
        assert_compiles(&upd1_v2(), "Upd1V2");
        assert_compiles(&upd2_v1(), "Upd2V1");
        assert_compiles(&upd2_v2(), "Upd2V2");
        assert_compiles(&upd3_v1(), "Upd3V1");
        assert_compiles(&upd3_v2(), "Upd3V2");
        assert_compiles(&upd4_v1(), "Upd4V1");
        assert_compiles(&upd4_v2(), "Upd4V2");
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.1",
            "Basic upgrade version change",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Upd1V1", &upd1_v1()),
            make_contract_source("Upd1V2", &upd1_v2()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd1V1".into(),
                description: "Deploy V1".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V1 version".into(),
                contract_key: "Upd1V1".into(),
                function: "version".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V1 version=1".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".into(),
                },
            },
            TestStep::SandboxCall {
                description: "V1 ping".into(),
                contract_key: "Upd1V1".into(),
                function: "ping".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V1 ping=42".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".into(),
                },
            },
            TestStep::UpdateContract {
                description: "Upd1V1 -> Upd1V2".into(),
                contract_key: "Upd1V1".into(),
                new_contract_name: "Upd1V2".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V2 version".into(),
                contract_key: "Upd1V1".into(),
                function: "version".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 version=2".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".into(),
                },
            },
            TestStep::SandboxCall {
                description: "V2 ping".into(),
                contract_key: "Upd1V1".into(),
                function: "ping".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 ping=42".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.2",
            "New functions after upgrade",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Upd2V1", &upd2_v1()),
            make_contract_source("Upd2V2", &upd2_v2()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd2V1".into(),
                description: "Deploy V1".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V1 funcA".into(),
                contract_key: "Upd2V1".into(),
                function: "funcA".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V1 funcA=10".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".into(),
                },
            },
            TestStep::UpdateContract {
                description: "Upd2V1 -> Upd2V2".into(),
                contract_key: "Upd2V1".into(),
                new_contract_name: "Upd2V2".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V2 funcB (new)".into(),
                contract_key: "Upd2V1".into(),
                function: "funcB".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 funcB=20".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".into(),
                },
            },
            TestStep::SandboxCall {
                description: "V2 funcA still works".into(),
                contract_key: "Upd2V1".into(),
                function: "funcA".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 funcA=10".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.3",
            "Function behaviour change after upgrade",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Upd3V1", &upd3_v1()),
            make_contract_source("Upd3V2", &upd3_v2()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd3V1".into(),
                description: "Deploy V1".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V1 funcA".into(),
                contract_key: "Upd3V1".into(),
                function: "funcA".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V1 funcA=1".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".into(),
                },
            },
            TestStep::UpdateContract {
                description: "Upd3V1 -> Upd3V2".into(),
                contract_key: "Upd3V1".into(),
                new_contract_name: "Upd3V2".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V2 funcA changed".into(),
                contract_key: "Upd3V1".into(),
                function: "funcA".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 funcA=2".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.4",
            "Storage persists after upgrade",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Upd4V1", &upd4_v1()),
            make_contract_source("Upd4V2", &upd4_v2()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd4V1".into(),
                description: "Deploy V1".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V1 version".into(),
                contract_key: "Upd4V1".into(),
                function: "version".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V1 version=1".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".into(),
                },
            },
            TestStep::CallContractFitsh {
                description: "V1 write_data tx".into(),
                password: "123457".into(),
                fee: "".into(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Upd4V1".to_string())],
                fit_body: "C.write_data()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint write".into(),
            },
            TestStep::Verify {
                description: "Write accepted".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V1 read_data".into(),
                contract_key: "Upd4V1".into(),
                function: "read_data".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V1 data=persistent_value".into(),
                assertion: Assertion::ReturnContains {
                    substring: "persistent_value".into(),
                },
            },
            TestStep::UpdateContract {
                description: "Upd4V1 -> Upd4V2".into(),
                contract_key: "Upd4V1".into(),
                new_contract_name: "Upd4V2".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::SandboxCall {
                description: "V2 version".into(),
                contract_key: "Upd4V1".into(),
                function: "version".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 version=2".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".into(),
                },
            },
            TestStep::SandboxCall {
                description: "V2 read_data".into(),
                contract_key: "Upd4V1".into(),
                function: "read_data".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 data persists".into(),
                assertion: Assertion::ReturnContains {
                    substring: "persistent_value".into(),
                },
            },
            TestStep::SandboxCall {
                description: "V2 check_data_persists".into(),
                contract_key: "Upd4V1".into(),
                function: "check_data_persists".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "V2 check=1".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.UPD.5",
            "Updating an undeployed contract fails",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Upd5V1", &upd3_v1()),
            make_contract_source("Undeployed", &upd3_v1()),
            make_contract_source("Upd5V2", &upd3_v2()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd5V1".into(),
                description: "Deploy V1".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::UpdateContract {
                description: "Submit a valid update to an undeployed address".into(),
                contract_key: "Undeployed".into(),
                new_contract_name: "Upd5V2".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update attempt".into(),
            },
            TestStep::Verify {
                description: "Update must fail".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("does not exist".into()),
                },
            },
        ],
    }));
}
