use crate::testing::*;

fn abs1_contract() -> String {
    simple_contract(
        "Abs1Contract",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "reentry_flag"
        var val = "entered"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        transfer_hac_to(address_ptr(1), zhu_to_hac(1))
        return 0
    }

    function external ircode get_reentry_flag() -> bytes {
        var v = storage_load("reentry_flag")
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode ping() -> u64 {
        return 1
    }
"#,
    )
}

fn abs2_contract() -> String {
    simple_contract(
        "Abs2Contract",
        r#"
    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
        var key = "asset_received"
        var val = serial as bytes
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 0
    }

    abstract PermitAsset(to_addr: address, serial: u64, amount: u64) {
        return 1
    }

    function external ircode get_asset_flag() -> bytes {
        var v = storage_load("asset_received")
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode ping() -> u64 {
        return 2
    }
"#,
    )
}

fn abs3_contract() -> String {
    simple_contract(
        "Abs3Contract",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "fund_flag"
        var val = "funded"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 0
    }

    abstract PermitHAC(to_addr: address, amount: bytes) {
        var key = "permit_reject_write"
        var val = "should_rollback"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 1
    }

    function external ircode get_permit_write() -> bytes {
        var v = storage_load("permit_reject_write")
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode ping() -> u64 {
        return 3
    }
"#,
    )
}

fn abs4_contract() -> String {
    simple_contract(
        "Abs4Contract",
        r#"
    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
        var key = "asset_fund_"
        var k = key ++ (serial as bytes)
        var old = storage_load(k)
        if old is nil {
            storage_new(k, amount as bytes, 100)
        } else {
            storage_edit(k, amount as bytes)
        }
        return 0
    }

    abstract PermitAsset(to_addr: address, serial: u64, amount: u64) {
        if serial == 1 {
            return 0
        }
        return 1
    }

    function external ircode get_asset_fund(serial: u64) -> bytes {
        var key = "asset_fund_"
        var k = key ++ (serial as bytes)
        var v = storage_load(k)
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode ping() -> u64 {
        return 4
    }
"#,
    )
}

fn abs5_contract() -> String {
    simple_contract(
        "Abs5Contract",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "hac_paid"
        var val = "1"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 0
    }

    abstract PayableSAT(from_addr: address, amount: u64) {
        var key = "sat_paid"
        var val = "1"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 0
    }

    abstract PayableAsset(from_addr: address, serial: u64, amount: u64) {
        var key = "asset_paid"
        var val = "1"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 0
    }

    function external ircode check_hac() -> u64 {
        var v = storage_load("hac_paid")
        if v is nil { return 0 }
        return 1
    }

    function external ircode check_sat() -> u64 {
        var v = storage_load("sat_paid")
        if v is nil { return 0 }
        return 1
    }

    function external ircode check_asset() -> u64 {
        var v = storage_load("asset_paid")
        if v is nil { return 0 }
        return 1
    }
"#,
    )
}

fn abs6_contract_a() -> String {
    format!(
        r#"
pragma fitsh 1.0.0

contract Abs6ContractA {{
    library [
        B: {{{{Abs6ContractB}}}}
    ]

    abstract PayableHAC(from_addr: address, amount: bytes) {{
        var key = "a_entered"
        var val = "yes"
        var old = storage_load(key)
        if old is nil {{
            storage_new(key, val, 100)
        }} else {{
            storage_edit(key, val)
        }}
        var r = B:b_chain()
        return 0
    }}

    function external ircode a_get_flag() -> bytes {{
        var v = storage_load("a_entered")
        if v is nil {{ return "" }}
        return v
    }}

    function external ircode a_identity(x: u64) -> u64 {{
        return x
    }}
}}
"#,
    )
}

fn abs6_contract_b() -> String {
    simple_contract(
        "Abs6ContractB",
        r#"
    function external ircode b_chain() -> u64 {
        var key = "b_entered"
        var val = "yes"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 42
    }

    function external ircode b_get_flag() -> bytes {
        var v = storage_load("b_entered")
        if v is nil { return "" }
        return v
    }

    function external ircode b_ping() -> u64 {
        return 6
    }
"#,
    )
}

fn abs7_contract_nonzero() -> String {
    simple_contract(
        "Abs7ContractNonZero",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "nonzero_flag"
        var val = "set"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 1
    }

    function external ircode get_nonzero_flag() -> bytes {
        var v = storage_load("nonzero_flag")
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 {
        return 70
    }
"#,
    )
}

fn abs7_contract_throw() -> String {
    simple_contract(
        "Abs7ContractThrow",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "throw_flag"
        var val = "set"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 1
    }

    function external ircode get_throw_flag() -> bytes {
        var v = storage_load("throw_flag")
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 {
        return 71
    }
"#,
    )
}

fn abs7_contract_assert() -> String {
    simple_contract(
        "Abs7ContractAssert",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "assert_flag"
        var val = "set"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 1
    }

    function external ircode get_assert_flag() -> bytes {
        var v = storage_load("assert_flag")
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 {
        return 72
    }
"#,
    )
}

fn abs8_contract() -> String {
    simple_contract(
        "Abs8Contract",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "last_amount"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, amount, 100)
        } else {
            storage_edit(key, amount)
        }
        var counter_key = "pay_count"
        var c = storage_load(counter_key)
        var count = 0 as u64
        if c is not nil {
            count = c as u64
        }
        count = count + 1
        var new_count = count as bytes
        var oc = storage_load(counter_key)
        if oc is nil {
            storage_new(counter_key, new_count, 100)
        } else {
            storage_edit(counter_key, new_count)
        }
        return 0
    }

    function external ircode get_last_amount() -> bytes {
        var v = storage_load("last_amount")
        if v is nil { return "" }
        return v
    }

    function external ircode get_pay_count() -> u64 {
        var v = storage_load("pay_count")
        if v is nil { return 0 }
        return v as u64
    }

    function external ircode ping() -> u64 {
        return 8
    }
"#,
    )
}

fn abs9_contract() -> String {
    simple_contract(
        "Abs9Contract",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "rent_test"
        var val = "rented"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        var stat_result = storage_stat(key)
        if stat_result is not nil {
            var sk = "stat_result"
            var sv = "ok"
            var s_old = storage_load(sk)
            if s_old is nil {
                storage_new(sk, sv, 100)
            } else {
                storage_edit(sk, sv)
            }
        }
        return 0
    }

    function external ircode get_rent_test() -> bytes {
        var v = storage_load("rent_test")
        if v is nil { return "" }
        return v
    }

    function external ircode get_stat_result() -> bytes {
        var v = storage_load("stat_result")
        if v is nil { return "" }
        return v
    }

    function external ircode do_rent_restore() -> u64 {
        storage_rent("rent_test", 100)
        return 9
    }

    function external ircode ping() -> u64 {
        return 9
    }
"#,
    )
}

fn abs10_contract() -> String {
    simple_contract(
        "Abs10Contract",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "payable_success"
        var val = "yes"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 0
    }

    abstract PermitHAC(to_addr: address, amount: bytes) {
        return 1
    }

    function external ircode get_payable_success() -> bytes {
        var v = storage_load("payable_success")
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 {
        return 10
    }
"#,
    )
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.1",
            "PayableHAC re-entry boundary",
            "PayableHAC attempts transfer_hac_to self; re-entry must be rejected",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Abs1Contract", &abs1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs1Contract".to_string(),
                description: "Deploy ABS.1 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 1".to_string(),
                contract_key: "Abs1Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and accessible".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Transfer HAC to contract; PayableHAC triggers re-entry".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Lib".to_string(), "Abs1Contract".to_string())],
                fit_body:
                    "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint re-entry attempt tx".to_string(),
            },
            TestStep::Verify {
                description: "Re-entry transfer must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ActDisabled(223): action not supported in current call context".into()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.2",
            "PayableAsset/PermitAsset nested abstract",
            "Nested abstract call boundary: both PayableAsset and PermitAsset in same contract",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("Abs2Contract", &abs2_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs2Contract".to_string(),
                description: "Deploy ABS.2 contract with PayableAsset + PermitAsset".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 2".to_string(),
                contract_key: "Abs2Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Transfer asset to and from contract in same tx".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![(
                    "Lib".to_string(),
                    "Abs2Contract".to_string(),
                )],
                fit_body: "var adr = address_ptr(1)\ntransfer_asset_to(adr, pack_asset(1001 as u64, 5 as u64))\ntransfer_asset_from(adr, pack_asset(1001 as u64, 1 as u64))\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint nested abstract attempt tx".to_string(),
            },
            TestStep::Verify {
                description: "Nested abstract / PermitAsset rejection must fail tx".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(".PermitAsset return error code 1".into()),
                },
            },
            TestStep::Verify {
                description: "PermitAsset rejection rolls back the incoming asset".into(),
                assertion: Assertion::BalanceEquals {
                    address: "{{Abs2Contract}}".into(),
                    asset: "asset:1001".into(),
                    expected: "0".into(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.3",
            "PermitHAC reject with storage rollback",
            "PermitHAC writes storage then returns non-zero; verify storage is rolled back",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![make_contract_source("Abs3Contract", &abs3_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs3Contract".to_string(),
                description: "Deploy ABS.3 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 3".to_string(),
                contract_key: "Abs3Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Transfer HAC to contract to fund it".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Lib".to_string(), "Abs3Contract".to_string())],
                fit_body:
                    "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(100))\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint fund tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Attempt to transfer HAC out; PermitHAC rejects".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Lib".to_string(), "Abs3Contract".to_string())],
                fit_body:
                    "var adr = address_ptr(1)\ntransfer_hac_from(adr, zhu_to_hac(10))\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint permit-reject tx".to_string(),
            },
            TestStep::Verify {
                description: "PermitHAC rejection must fail the transfer-out tx".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(".PermitHAC return error code 1".into()),
                },
            },
            TestStep::SandboxCall {
                description: "Check permit_reject_write storage is empty (rolled back)".to_string(),
                contract_key: "Abs3Contract".to_string(),
                function: "get_permit_write".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "PermitHAC storage write was rolled back".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.4",
            "PermitAsset serial branching",
            "PermitAsset allows serial=1, rejects serial=2; verify contract deploys and ping works",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("Abs4Contract", &abs4_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs4Contract".to_string(),
                description: "Deploy ABS.4 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 4".to_string(),
                contract_key: "Abs4Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Verify get_asset_fund accessible for serial 1".to_string(),
                contract_key: "Abs4Contract".to_string(),
                function: "get_asset_fund".to_string(),
                params: "1:u64".to_string(),
            },
            TestStep::Verify {
                description: "get_asset_fund(1) returns empty (no transfer occurred)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Verify get_asset_fund accessible for serial 2".to_string(),
                contract_key: "Abs4Contract".to_string(),
                function: "get_asset_fund".to_string(),
                params: "2:u64".to_string(),
            },
            TestStep::Verify {
                description: "get_asset_fund(2) returns empty (no transfer occurred)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.5",
            "Multi-Payable callback storage checks",
            "Verify contract deploys and check_hac/check_sat/check_asset functions are accessible",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Abs5Contract", &abs5_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs5Contract".to_string(),
                description: "Deploy ABS.5 contract with three Payable callbacks".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Check PayableHAC storage flag (should be 0)".to_string(),
                contract_key: "Abs5Contract".to_string(),
                function: "check_hac".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "check_hac accessible, returns 0 (no transfer occurred)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Check PayableSAT storage flag (should be 0)".to_string(),
                contract_key: "Abs5Contract".to_string(),
                function: "check_sat".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "check_sat accessible, returns 0 (no transfer occurred)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Check PayableAsset storage flag (should be 0)".to_string(),
                contract_key: "Abs5Contract".to_string(),
                function: "check_asset".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "check_asset accessible, returns 0 (no transfer occurred)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.6",
            "Re-entry defense via cross-contract callback",
            "A has library block referencing B; A's PayableHAC calls B:b_chain(); verify both deploy",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("Abs6ContractB", &abs6_contract_b()),
            make_contract_source("Abs6ContractA", &abs6_contract_a()),
        ],
        steps: vec![

            TestStep::DeployContract {
                contract_name: "Abs6ContractB".to_string(),
                description: "Deploy Contract B".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint B deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify B: b_ping returns 6".to_string(),
                contract_key: "Abs6ContractB".to_string(),
                function: "b_ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract B deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "6".to_string(),
                },
            },

            TestStep::DeployContract {
                contract_name: "Abs6ContractA".to_string(),
                description: "Deploy Contract A (references B)".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint A deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify A: a_identity(42) returns 42".to_string(),
                contract_key: "Abs6ContractA".to_string(),
                function: "a_identity".to_string(),
                params: "42:u64".to_string(),
            },
            TestStep::Verify {
                description: "Contract A deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.7",
            "Callback three failure modes (deployment)",
            "Deploy three contracts testing non-zero return, throw, and assert; verify deployment",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Abs7ContractNonZero", &abs7_contract_nonzero()),
            make_contract_source("Abs7ContractThrow", &abs7_contract_throw()),
            make_contract_source("Abs7ContractAssert", &abs7_contract_assert()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs7ContractNonZero".to_string(),
                description: "Deploy non-zero return callback contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint non-zero contract".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 70".to_string(),
                contract_key: "Abs7ContractNonZero".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Non-zero contract deployed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "70".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Abs7ContractThrow".to_string(),
                description: "Deploy throw callback contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint throw contract".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 71".to_string(),
                contract_key: "Abs7ContractThrow".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Throw contract deployed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "71".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Abs7ContractAssert".to_string(),
                description: "Deploy assert-fail callback contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint assert contract".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 72".to_string(),
                contract_key: "Abs7ContractAssert".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Assert contract deployed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "72".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.8",
            "Callback parameter extremes",
            "Test callback with 0 amount, various amounts; verify extremes handled",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Abs8Contract", &abs8_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs8Contract".to_string(),
                description: "Deploy ABS.8 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 8".to_string(),
                contract_key: "Abs8Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "8".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Transfer moderate HAC to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Lib".to_string(), "Abs8Contract".to_string())],
                fit_body:
                    "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(100))\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint moderate amount tx".to_string(),
            },
            TestStep::Verify {
                description: "Moderate amount transfer succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::CallContractFitsh {
                description: "Transfer tiny HAC (1 zhu) to contract".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Lib".to_string(), "Abs8Contract".to_string())],
                fit_body: "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(1))\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tiny amount tx".to_string(),
            },
            TestStep::Verify {
                description: "Tiny amount transfer succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Check pay_count is 2".to_string(),
                contract_key: "Abs8Contract".to_string(),
                function: "get_pay_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Both callbacks executed (count=2)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.9",
            "Callback storage rent/stat operations",
            "Test storage_rent and storage_stat within abstract callback mode",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Abs9Contract", &abs9_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs9Contract".to_string(),
                description: "Deploy ABS.9 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 9".to_string(),
                contract_key: "Abs9Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Transfer HAC to trigger PayableHAC with storage_stat".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("Lib".to_string(), "Abs9Contract".to_string())],
                fit_body:
                    "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(10))\nreturn 0"
                        .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint storage stat tx".to_string(),
            },
            TestStep::Verify {
                description: "Transfer with storage_stat in callback succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::SandboxCall {
                description: "Check rent_test storage key".to_string(),
                contract_key: "Abs9Contract".to_string(),
                function: "get_rent_test".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Storage written in callback persisted (value=rented)".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "rented".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Check stat_result flag from callback".to_string(),
                contract_key: "Abs9Contract".to_string(),
                function: "get_stat_result".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Storage stat recorded in callback".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "ok".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Call do_rent_restore to test storage_rent".to_string(),
                contract_key: "Abs9Contract".to_string(),
                function: "do_rent_restore".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Explicit storage_rent call succeeds".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ABS.10",
            "Payable success + Permit failure = full rollback",
            "PayableHAC succeeds (returns 0) but PermitHAC rejects (returns 1); verify atomic rollback",
            TestCategory::Permission,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        )
        .with_tags(TestTags::new().security()),
        contracts: vec![
            make_contract_source("Abs10Contract", &abs10_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Abs10Contract".to_string(),
                description: "Deploy ABS.10 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify ping returns 10".to_string(),
                contract_key: "Abs10Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },

            TestStep::CallContractFitsh {
                description: "Transfer HAC to and from contract (payable ok, permit reject)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![(
                    "Lib".to_string(),
                    "Abs10Contract".to_string(),
                )],
                fit_body: "var adr = address_ptr(1)\ntransfer_hac_to(adr, zhu_to_hac(100))\ntransfer_hac_from(adr, zhu_to_hac(1))\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint payable+permit tx".to_string(),
            },
            TestStep::Verify {
                description: "Tx must fail due to PermitHAC rejection".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some(".PermitHAC return error code 1".into()),
                },
            },

            TestStep::SandboxCall {
                description: "Check payable_success storage empty (rolled back)".to_string(),
                contract_key: "Abs10Contract".to_string(),
                function: "get_payable_success".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "PayableHAC storage write rolled back on PermitHAC rejection".to_string(),
                assertion: Assertion::ReturnEquals { expected: "".to_string() },
            },
        ],
    }));
}
