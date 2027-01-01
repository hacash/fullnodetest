use crate::testing::*;

fn abst_edge() -> String {
    simple_contract(
        "AbstEdge",
        r#"abstract PayableHAC(from_addr:address,amount:bytes){var k="cb";var v="f";var o=storage_load(k);if o is nil{storage_new(k,v,100)}else{storage_edit(k,v)};return 0}
abstract PayableSAT(from_addr:address,amount:u64){var k="satcb";var v="s";var o=storage_load(k);if o is nil{storage_new(k,v,100)}else{storage_edit(k,v)};return 0}
function external ircode check()->u64{var v=storage_load("cb");if v is nil{return 0};return 1}
function external ircode ping()->u64{return 21}"#,
    )
}

fn abst_throw() -> String {
    simple_contract(
        "AbstThrow",
        r#"abstract PayableHAC(from_addr:address,amount:bytes){storage_new("tr","y",100);throw 99}
function external ircode check()->u64{var v=storage_load("tr");if v is nil{return 0};return 1}
function external ircode ping()->u64{return 22}"#,
    )
}

fn abst_zero() -> String {
    simple_contract(
        "AbstZero",
        r#"abstract PayableHAC(from_addr:address,amount:bytes){storage_new("zf","y",100);return 0}
function external ircode check()->u64{var v=storage_load("zf");if v is nil{return 0};return 1}
function external ircode ping()->u64{return 23}"#,
    )
}

#[cfg(test)]
mod ct {
    use super::*;
    #[test]
    fn all_compile() {
        assert!(crate::testing::compile_fitsh_contract(&abst_edge()).is_ok());
        assert!(crate::testing::compile_fitsh_contract(&abst_throw()).is_ok());
        assert!(crate::testing::compile_fitsh_contract(&abst_zero()).is_ok());
    }
}

pub fn register(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.EDGE.4",
            "PayableHAC write+throw",
            "Callback writes then throws -rollback",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Thr", &abst_throw())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Thr".into(),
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
                description: "tr".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("A".into(), "Thr".into())],
                fit_body: "var a=address_ptr(1)\ntransfer_hac_to(a,zhu_to_hac(10))\nreturn 0"
                    .into(),
            },
            TestStep::MintBlock {
                description: "M".into(),
            },
            TestStep::Verify {
                description: "fail".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ActCallError(604): ThrowAbort(652): VM return failed: 99u8".into()),
                },
            },
        ],
    }));
    r.register(Box::new(SimpleTestCase{
        metadata:TestMetadata::new("ABST.EDGE.7","HAC+SAT same tx","Two callbacks fire",TestCategory::Permission,ExpectedOutcome::Success,TestPriority::P2).with_tags(TestTags::new().security()),
        contracts:vec![make_contract_source("Ed",&abst_edge())],
        steps:vec![
            TestStep::DeployContract{contract_name:"Ed".into(),description:"D".into(),gas_max:None},
            TestStep::MintBlock{description:"M".into()},TestStep::MintBlockDrain{description:"D".into()},
            TestStep::CallContractFitsh{description:"h+s".into(),password:"123457".into(),fee:"1:248".into(),gas_max:96,lib_bindings:vec![("A".into(),"Ed".into())],fit_body:"var a=address_ptr(1)\ntransfer_hac_to(a,zhu_to_hac(5))\ntransfer_sat_to(a,200 as u64)\nreturn 0".into()},
            TestStep::MintBlock{description:"M".into()},
            TestStep::Verify{description:"OK".into(),assertion:Assertion::TxSuccess},
        ],
    }));
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABST.EDGE.12",
            "PayableHAC zero amount",
            "Current fullnodedev rejects zero HAC transfer before callback",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source("Ze", &abst_zero())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Ze".into(),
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
                description: "0".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 64,
                lib_bindings: vec![("A".into(), "Ze".into())],
                fit_body: "var a=address_ptr(1)\ntransfer_hac_to(a,zhu_to_hac(0))\nreturn 0".into(),
            },
            TestStep::Verify {
                description: "Verify rejection: zero-amount HAC transfer refused".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("amount 0:0 value is not positive".into()),
                },
            },
        ],
    }));
    r.register(Box::new(SimpleTestCase{
        metadata:TestMetadata::new("ABST.EDGE.15","5 payables in order","5 transfers in one tx",TestCategory::Permission,ExpectedOutcome::Success,TestPriority::P2).with_tags(TestTags::new().edge()),
        contracts:vec![make_contract_source("Ed2",&abst_edge())],
        steps:vec![
            TestStep::DeployContract{contract_name:"Ed2".into(),description:"D".into(),gas_max:None},
            TestStep::MintBlock{description:"M".into()},TestStep::MintBlockDrain{description:"D".into()},
            TestStep::CallContractFitsh{description:"5x".into(),password:"123457".into(),fee:"1:248".into(),gas_max:128,lib_bindings:vec![("A".into(),"Ed2".into())],
                fit_body:"var a=address_ptr(1)\ntransfer_hac_to(a,zhu_to_hac(1))\ntransfer_hac_to(a,zhu_to_hac(1))\ntransfer_hac_to(a,zhu_to_hac(1))\ntransfer_hac_to(a,zhu_to_hac(1))\ntransfer_hac_to(a,zhu_to_hac(1))\nreturn 0".into()},
            TestStep::MintBlock{description:"M".into()},
            TestStep::Verify{description:"OK".into(),assertion:Assertion::TxSuccess},
        ],
    }));
}
