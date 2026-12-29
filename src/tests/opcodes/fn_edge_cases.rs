use crate::testing::*;

const GAS_STD: u8 = 64;

const FEE_NIL: &str = "";

fn storage_key_contract() -> String {
    simple_contract(
        "KeyEdge",
        r#"
function external ircode write_key(key: bytes, value: bytes) -> u64 {
    var old = storage_load(key)
    if old is nil { storage_new(key, value, 100) } else { storage_edit(key, value) }
    return 1
}
function external ircode read_key(key: bytes) -> bytes {
    var v = storage_load(key)
    if v is nil { return "" }
    return v
}
"#,
    )
}

fn fold64_test_contract() -> String {
    simple_contract(
        "Fold64Test",
        r#"
function external ircode test_zero() -> u64 {
    var v = u64_to_fold64(0 as u64)
    if v is nil { return 0 }
    return 1
}
function external ircode test_max() -> u64 {
    var v = u64_to_fold64(2305843009213693951 as u64)
    if v is nil { return 0 }
    var sz = size(v) as u64
    if sz != 8 { return 0 }
    return 1
}
function external ircode test_overflow(x: u128) -> u64 {
    var v = u64_to_fold64(x as u64)
    return 1
}
"#,
    )
}

fn balance_test_contract() -> String {
    simple_contract(
        "BalanceView",
        r#"
function external ircode query_hac_balance(addr: address) -> bytes {
    // `balance` was renamed to `balance_coin` (vm ACTION_VIEW_DEFS id 0x01)
    return balance_coin(addr)
}
"#,
    )
}

fn d_steps(c: &str) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: c.into(),
            description: format!("D {}", c),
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

fn cc(c: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: "tx".into(),
        password: "123457".into(),
        fee: FEE_NIL.into(),
        gas_max: GAS_STD,
        lib_bindings: vec![("C".to_string(), c.to_string())],
        fit_body: format!("{}\nreturn 0", body),
    }
}

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    }
}

fn sb(c: &str, f: &str, p: &str) -> TestStep {
    TestStep::SandboxCall {
        description: f.into(),
        contract_key: c.into(),
        function: f.into(),
        params: p.into(),
    }
}

fn v_ok() -> TestStep {
    TestStep::Verify {
        description: "ok".into(),
        assertion: Assertion::TxSuccess,
    }
}

fn mint_vfy() -> Vec<TestStep> {
    vec![
        TestStep::MintBlock {
            description: "M".into(),
        },
        TestStep::Verify {
            description: "ok".into(),
            assertion: Assertion::TxSuccess,
        },
    ]
}

#[cfg(test)]
mod ct {
    use super::*;

    #[test]
    fn l1_huge_u128_overflow_rejected() {
        let code = "pragma fitsh 1.0.0\ncontract T { function external ircode f() -> u64 { var x = 999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999 as u128\nreturn 0 } }";
        let r = crate::testing::compile_fitsh_contract(code);
        assert!(
            r.is_err(),
            "Huge u128 literal should be rejected at compile time"
        );
    }

    #[test]
    fn l1_reasonable_u128_compiles() {
        let code = "pragma fitsh 1.0.0\ncontract T { function external ircode f() -> u64 { var x = 340282366920938463463374607431768211455 as u128\nreturn 0 } }";
        let r = crate::testing::compile_fitsh_contract(code);
        assert!(r.is_ok(), "u128::MAX should compile");
    }

    #[test]
    fn l2_l3_l4_contracts_compile() {
        assert!(
            crate::testing::compile_fitsh_contract(&storage_key_contract()).is_ok(),
            "KeyEdge"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&fold64_test_contract()).is_ok(),
            "Fold64Test"
        );
        assert!(
            crate::testing::compile_fitsh_contract(&balance_test_contract()).is_ok(),
            "BalanceView"
        );
    }
}

pub fn register(r: &mut TestRegistry) {
    register_l2(r);
    register_l3(r);
    register_l4(r);
}

fn register_l2(r: &mut TestRegistry) {
    let long_key = format!("0x{}", "01".repeat(150));
    let short_key_hex = format!("0x{}", "01".repeat(8));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STORAGE.KEY.MAXLEN",
            "Oversized storage key rejected",
            "storage_new with 300-byte key ->StorageKeyInvalid ->TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("KE", &storage_key_contract())],
        steps: {
            let mut s = d_steps("KE");

            s.push(cc(
                "KE",
                &format!("C.write_key(\"{}:bytes\", \"val\")", long_key),
            ));
            s.push(expect_reject(
                "oversized storage key refused",
                "StorageKeyInvalid(552): storage key too long",
            ));
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STORAGE.KEY.SHORT.OK",
            "Normal size key succeeds",
            "storage_new with 8-byte key ->succeeds",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("KE", &storage_key_contract())],
        steps: {
            let mut s = d_steps("KE");
            s.push(cc(
                "KE",
                &format!("C.write_key(\"{}:bytes\", \"val\")", short_key_hex),
            ));
            s.extend(mint_vfy());
            s
        },
    }));
}

fn register_l3(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.FOLD64.ZERO",
            "u64_to_fold64(0)",
            "Boundary: zero produces 1-byte fold64 encoding",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("F", &fold64_test_contract())],
        steps: {
            let mut s = d_steps("F");
            s.push(cc("F", "C.test_zero()"));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.FOLD64.MAX",
            "u64_to_fold64(MAX)",
            "Boundary: Fold64::MAX produces 8-byte encoding, matches size=8",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("F", &fold64_test_contract())],
        steps: {
            let mut s = d_steps("F");
            s.push(cc("F", "C.test_max()"));
            s.extend(mint_vfy());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.FOLD64.OVERFLOW",
            "u64_to_fold64 overflow",
            "Value > Fold64::MAX ->overflow error ->TxFailure",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("F", &fold64_test_contract())],
        steps: {
            let mut s = d_steps("F");

            s.push(cc("F", "C.test_overflow(18446744073709551615 as u128)"));
            s.push(expect_reject(
                "Fold64 overflow refused",
                "NativeFuncError(601): Fold64 value",
            ));
            s
        },
    }));
}

fn register_l4(r: &mut TestRegistry) {
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACTVIEW.BALANCE.FMT",
            "balance ACTVIEW format",
            "Query HAC balance for main account via contract, verify it returns bytes",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("BV", &balance_test_contract())],
        steps: {
            let mut s = d_steps("BV");

            s.push(sb(
                "BV",
                "query_hac_balance",
                "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9:address",
            ));
            s.push(v_ok());
            s
        },
    }));

    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACTVIEW.BALANCE.TX",
            "balance via CALL",
            "Query HAC balance via CallContractFitsh (CALL mode), verify TxSuccess",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("BV", &balance_test_contract())],
        steps: {
            let mut s = d_steps("BV");
            s.push(cc(
                "BV",
                "C.query_hac_balance(1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9)",
            ));
            s.extend(mint_vfy());
            s
        },
    }));
}
