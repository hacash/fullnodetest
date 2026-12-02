use crate::testing::*;

fn cc() -> String {
    simple_contract(
        "ConcTest",
        r#"function external ircode w(k:bytes,v:bytes)->u64{var o=storage_load(k);if o is nil{storage_new(k,v,1000)}else{storage_edit(k,v)};return 1}function external ircode r(k:bytes)->bytes{var v=storage_load(k);if v is nil{return ""};return v}function external ircode t()->u64{throw 99}function external ircode p()->u64{return 26}"#,
    )
}
fn v1() -> String {
    simple_contract(
        "ConcV1",
        r#"function external ircode v()->u64{return 1}function external ircode p()->u64{return 100}"#,
    )
}
fn v2() -> String {
    simple_contract(
        "ConcV2",
        r#"function external ircode v()->u64{return 2}function external ircode p()->u64{return 200}"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_c() {
        assert!(crate::testing::compile_fitsh_contract(&cc()).is_ok());
        assert!(crate::testing::compile_fitsh_contract(&v1()).is_ok());
        assert!(crate::testing::compile_fitsh_contract(&v2()).is_ok());
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CONC.3",
            "Fail then succeed",
            "Current fullnodedev rejects failing tx at admission",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("CT", &cc())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CT".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::CallContractFitsh {
                description: "thr".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("C".into(), "CT".into())],
                fit_body: "C.t()\nreturn 0".into(),
            },
            TestStep::Verify {
                description: "Verify rejection: failing tx refused at admission".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(151): VM return failed: 99u8".into()),
                },
            },
        ],
    }));
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CONC.1",
            "Two writes same key",
            "Tx1=A=10, Tx2=A=20, final=20",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("CT2", &cc())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CT2".into(),
                description: "D".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::CallContractFitsh {
                description: "w10".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 128,
                lib_bindings: vec![("C".into(), "CT2".into())],
                fit_body: "C.w(\"a\",\"10\")\nreturn 0".into(),
            },
            TestStep::CallContractFitsh {
                description: "w20".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 128,
                lib_bindings: vec![("C".into(), "CT2".into())],
                fit_body: "C.w(\"a\",\"20\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "ok".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::SandboxCall {
                description: "r".into(),
                contract_key: "CT2".into(),
                function: "r".into(),
                params: "0x61:bytes".into(),
            },
            TestStep::Verify {
                description: "20".into(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".into(),
                },
            },
        ],
    }));
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CONC.6",
            "3 contracts same block",
            "Deploy 3, mint once, all work",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("CA", &cc()),
            make_contract_source("CB", &v1()),
            make_contract_source("CC", &v2()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CA".into(),
                description: "DA".into(),
                gas_max: None,
            },
            TestStep::DeployContract {
                contract_name: "CB".into(),
                description: "DB".into(),
                gas_max: None,
            },
            TestStep::DeployContract {
                contract_name: "CC".into(),
                description: "DC".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "all deploy".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "D".into(),
            },
            TestStep::SandboxCall {
                description: "A=26".into(),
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
                description: "B=100".into(),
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
                description: "C=200".into(),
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
