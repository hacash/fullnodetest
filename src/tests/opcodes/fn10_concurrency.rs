use crate::testing::*;

fn conc_contract() -> String {
    simple_contract(
        "ConcTest",
        r#"
function external ircode w(k: bytes, v: bytes) -> u64 {
    var old = storage_load(k)
    if old is nil { storage_new(k, v, 100) } else { storage_edit(k, v) }
    return 1
}
function external ircode r(k: bytes) -> bytes {
    var v = storage_load(k)
    if v is nil { return "" }
    return v
}
function external ircode t() -> u64 { throw 99 }
function external ircode p() -> u64 { return 26 }
"#,
    )
}

fn v1() -> String {
    simple_contract(
        "ConcV1",
        r#"
function external ircode v() -> u64 { return 1 }
function external ircode p() -> u64 { return 100 }
"#,
    )
}

fn v2() -> String {
    simple_contract(
        "ConcV2",
        r#"
function external ircode v() -> u64 { return 2 }
function external ircode p() -> u64 { return 200 }
"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&conc_contract()).is_ok(),
            "ConcTest"
        );
        assert!(crate::testing::compile_fitsh_contract(&v1()).is_ok(), "V1");
        assert!(crate::testing::compile_fitsh_contract(&v2()).is_ok(), "V2");
    }
}

fn call_fitsh(bind: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 64,
        lib_bindings: vec![("C".to_string(), bind.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn deploy_step(cname: &str, desc: &str) -> TestStep {
    TestStep::DeployContract {
        contract_name: cname.into(),
        description: desc.into(),
        gas_max: None,
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CONC.1",
            "Two writes same key",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("CT", &conc_contract())],
        steps: vec![
            deploy_step("CT", "D"),
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            call_fitsh("CT", "C.w(\"a\",\"10\")"),
            call_fitsh("CT", "C.w(\"a\",\"20\")"),
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "both tx accepted".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "read a".into(),
                contract_key: "CT".into(),
                function: "r".into(),
                params: "0x61:bytes".into(),
            },
            TestStep::Verify {
                description: "a=20".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CONC.2",
            "Two writes same block",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("CT2", &conc_contract())],
        steps: vec![
            deploy_step("CT2", "D"),
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::CallContractFitsh {
                description: "write pv".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "CT2".to_string())],
                fit_body: "C.w(\"k\",\"pv\")\nreturn 0".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "write ov".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "CT2".to_string())],
                fit_body: "C.w(\"x\",\"ov\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "both txs ok".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "read k".into(),
                contract_key: "CT2".into(),
                function: "r".into(),
                params: "0x6b:bytes".into(),
            },
            TestStep::Verify {
                description: "k=pv".into(),
                assertion: Assertion::ReturnContains {
                    substring: "pv".into(),
                },
            },
            TestStep::SandboxCall {
                description: "read x".into(),
                contract_key: "CT2".into(),
                function: "r".into(),
                params: "0x78:bytes".into(),
            },
            TestStep::Verify {
                description: "x=ov".into(),
                assertion: Assertion::ReturnContains {
                    substring: "ov".into(),
                },
            },
        ],
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "FN.CONC.3",
            "3 contracts same block",
            "",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("CA", &conc_contract()),
            make_contract_source("CB", &v1()),
            make_contract_source("CC", &v2()),
        ],
        steps: vec![
            deploy_step("CA", "DA"),
            deploy_step("CB", "DB"),
            deploy_step("CC", "DC"),
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "all deploy".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Dr".into(),
            },
            TestStep::SandboxCall {
                description: "A.p=26".into(),
                contract_key: "CA".into(),
                function: "p".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "26".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "26".into(),
                },
            },
            TestStep::SandboxCall {
                description: "B.p=100".into(),
                contract_key: "CB".into(),
                function: "p".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "100".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".into(),
                },
            },
            TestStep::SandboxCall {
                description: "C.p=200".into(),
                contract_key: "CC".into(),
                function: "p".into(),
                params: "".into(),
            },
            TestStep::Verify {
                description: "200".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "200".into(),
                },
            },
        ],
    }));
}
