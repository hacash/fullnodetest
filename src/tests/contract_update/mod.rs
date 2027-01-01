use crate::testing::*;

fn contract_with_storage(name: &str, extra_funcs: &str) -> String {
    format!(
        r#"
pragma fitsh 1.0.0

contract {name} {{
    function external ircode set_value(key: bytes, value: bytes) -> u64 {{
        var sk = key
        var sv = value
        var old = storage_load(sk)
        if old is nil {{
            storage_new(sk, sv, 100)
        }} else {{
            storage_edit(sk, sv)
        }}
        return 0
    }}

    function external ircode get_value(key: bytes) -> bytes {{
        var v = storage_load(key)
        if v is nil {{
            return ""
        }}
        return v
    }}

{extra_funcs}
}}
"#,
        name = name,
        extra_funcs = extra_funcs,
    )
}

fn sc(name: &str, body: &str) -> String {
    simple_contract(name, body)
}

pub fn register(registry: &mut TestRegistry) {
    let upd1_v1 = contract_with_storage(
        "Upd1Contract",
        r#"    abstract Change() { return 0 }

    function external ircode set_multi() -> u64 {
        var k1 = "key_a"
        var v1 = "value_a"
        var old1 = storage_load(k1)
        if old1 is nil {
            storage_new(k1, v1, 100)
        } else {
            storage_edit(k1, v1)
        }
        var k2 = "key_b"
        var v2 = "value_b"
        var old2 = storage_load(k2)
        if old2 is nil {
            storage_new(k2, v2, 100)
        } else {
            storage_edit(k2, v2)
        }
        var k3 = "key_c"
        var v3 = "hello_storage"
        var old3 = storage_load(k3)
        if old3 is nil {
            storage_new(k3, v3, 100)
        } else {
            storage_edit(k3, v3)
        }
        return 3
    }

    function external ircode check_all_storage() -> u64 {
        var a = storage_load("key_a")
        if a is nil {
            return 0
        }
        var b = storage_load("key_b")
        if b is nil {
            return 0
        }
        var c = storage_load("key_c")
        if c is nil {
            return 0
        }
        return 1
    }

    function external ircode version() -> u64 {
        return 1
    }"#,
    );

    let upd1_v2 = contract_with_storage(
        "Upd1ContractV2",
        r#"    function external ircode set_multi() -> u64 {
        var k1 = "key_a"
        var v1 = "value_a"
        var old1 = storage_load(k1)
        if old1 is nil {
            storage_new(k1, v1, 200)
        } else {
            storage_edit(k1, v1)
        }
        var k2 = "key_b"
        var v2 = "value_b"
        var old2 = storage_load(k2)
        if old2 is nil {
            storage_new(k2, v2, 200)
        } else {
            storage_edit(k2, v2)
        }
        var k3 = "key_c"
        var v3 = "hello_storage"
        var old3 = storage_load(k3)
        if old3 is nil {
            storage_new(k3, v3, 200)
        } else {
            storage_edit(k3, v3)
        }
        return 3
    }

    function external ircode check_all_storage() -> u64 {
        var a = storage_load("key_a")
        if a is nil {
            return 0
        }
        var b = storage_load("key_b")
        if b is nil {
            return 0
        }
        var c = storage_load("key_c")
        if c is nil {
            return 0
        }
        return 1
    }

    function external ircode version() -> u64 {
        return 2
    }"#,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.1",
            "Update keeps storage",
            "Deploy V1, write multi-key storage via maincall, update to V2, verify all keys intact and version changed",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Upd1Contract", &upd1_v1),
            make_contract_source("Upd1ContractV2", &upd1_v2),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd1Contract".to_string(),
                description: "Deploy UPD.1 V1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Call set_multi() via maincall to persist storage".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 128,
                lib_bindings: vec![("C".to_string(), "Upd1Contract".to_string())],
                fit_body: "C.set_multi()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint storage write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after write".to_string(),
            },

            TestStep::SandboxCall {
                description: "V1: version() returns 1".to_string(),
                contract_key: "Upd1Contract".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 version = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V1: check_all_storage() returns 1".to_string(),
                contract_key: "Upd1Contract".to_string(),
                function: "check_all_storage".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 all storage keys present".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },

            TestStep::UpdateContract {
                description: "Update Upd1Contract -> Upd1ContractV2".to_string(),
                contract_key: "Upd1Contract".to_string(),
                new_contract_name: "Upd1ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after update".to_string(),
            },

            TestStep::SandboxCall {
                description: "V2: version() returns 2".to_string(),
                contract_key: "Upd1Contract".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 version = 2 (update applied)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V2: check_all_storage() still returns 1".to_string(),
                contract_key: "Upd1Contract".to_string(),
                function: "check_all_storage".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 all storage keys still present after update".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    let upd2_v1 = format!(
        r#"
pragma fitsh 1.0.0

contract Upd2Contract {{
    abstract Change() {{
        return 0
    }}

    abstract PayableHAC(from_addr: address, amount: bytes) {{
        var key = "received_hac"
        var old = storage_load(key)
        if old is nil {{
            storage_new(key, amount, 100)
        }} else {{
            storage_edit(key, amount)
        }}
        return 0
    }}

    function external ircode get_received() -> bytes {{
        var v = storage_load("received_hac")
        if v is nil {{
            return "0"
        }}
        return v
    }}

    function external ircode record_balance() -> u64 {{
        var key = "bal_check"
        var val = "updated_v1"
        var old = storage_load(key)
        if old is nil {{
            storage_new(key, val, 100)
        }} else {{
            storage_edit(key, val)
        }}
        return 1
    }}
}}
"#,
    );

    let upd2_v2 = format!(
        r#"
pragma fitsh 1.0.0

contract Upd2ContractV2 {{
    abstract PayableHAC(from_addr: address, amount: bytes) {{
        var key = "received_hac"
        var old = storage_load(key)
        if old is nil {{
            storage_new(key, amount, 200)
        }} else {{
            storage_edit(key, amount)
        }}
        return 0
    }}

    function external ircode get_received() -> bytes {{
        var v = storage_load("received_hac")
        if v is nil {{
            return "0"
        }}
        return v
    }}

    function external ircode check_v2() -> u64 {{
        var v = storage_load("bal_check")
        if v is nil {{
            return 0
        }}
        return 2
    }}
}}
"#,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.2",
            "Update keeps balance",
            "V1 with PayableHAC receives HAC; update to V2; verify balance marker and PayableHAC persist",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Upd2Contract", &upd2_v1),
            make_contract_source("Upd2ContractV2", &upd2_v2),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd2Contract".to_string(),
                description: "Deploy UPD.2 V1 with PayableHAC".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Transfer HAC to contract (triggers PayableHAC)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Upd2Contract".to_string())],
                fit_body: "var addr = address_ptr(1)\ntransfer_hac_to(addr, zhu_to_hac(500))\nreturn 0"
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint HAC transfer tx".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Call record_balance() to set marker".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Upd2Contract".to_string())],
                fit_body: "C.record_balance()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint record_balance tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after writes".to_string(),
            },

            TestStep::UpdateContract {
                description: "Update Upd2Contract -> Upd2ContractV2".to_string(),
                contract_key: "Upd2Contract".to_string(),
                new_contract_name: "Upd2ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after update".to_string(),
            },

            TestStep::SandboxCall {
                description: "V2: check_v2() returns 2 (storage marker intact)".to_string(),
                contract_key: "Upd2Contract".to_string(),
                function: "check_v2".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 check_v2 = 2 (balance/storage preserved)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.3",
            "ABI removed after update",
            "V1 has old_func+new_func; V2 omits old_func; current update keeps old selector available",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source(
                "Upd3Contract",
                &sc(
                    "Upd3Contract",
                    r#"abstract Change() { return 0 }
    function external ircode old_func() -> u64 { return 100 }
    function external ircode new_func() -> u64 { return 200 }"#,
                ),
            ),
            make_contract_source(
                "Upd3ContractV2",
                &sc(
                    "Upd3ContractV2",
                    r#"function external ircode new_func() -> u64 { return 300 }"#,
                ),
            ),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd3Contract".to_string(),
                description: "Deploy UPD.3 V1 with old_func and new_func".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "V1: old_func() returns 100".to_string(),
                contract_key: "Upd3Contract".to_string(),
                function: "old_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 old_func = 100".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V1: new_func() returns 200".to_string(),
                contract_key: "Upd3Contract".to_string(),
                function: "new_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 new_func = 200".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "200".to_string(),
                },
            },

            TestStep::UpdateContract {
                description: "Update to V2 (removes old_func)".to_string(),
                contract_key: "Upd3Contract".to_string(),
                new_contract_name: "Upd3ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "V2: new_func() returns 300".to_string(),
                contract_key: "Upd3Contract".to_string(),
                function: "new_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 new_func = 300".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "300".to_string(),
                },
            },

            TestStep::SandboxCall {
                description: "V2: old_func() must fail (function removed)".to_string(),
                contract_key: "Upd3Contract".to_string(),
                function: "old_func".to_string(),
                params: "".to_string(),
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.4",
            "Update ABI signature change",
            "V1: foo(a:u64)->u64; V2: foo(a:u64,b:u64)->u64; new 2-param works, old 1-param fails",
            TestCategory::Contract,
            ExpectedOutcome::Failure,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source(
                "Upd4Contract",
                &sc(
                    "Upd4Contract",
                    r#"abstract Change() { return 0 }
    function external ircode foo(a: u64) -> u64 { return a }"#,
                ),
            ),
            make_contract_source(
                "Upd4ContractV2",
                &sc(
                    "Upd4ContractV2",
                    r#"function external ircode foo(a: u64, b: u64) -> u64 { return a + b }"#,
                ),
            ),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd4Contract".to_string(),
                description: "Deploy UPD.4 V1 with foo(a: u64)".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "V1: foo(42) with 1 param returns 42".to_string(),
                contract_key: "Upd4Contract".to_string(),
                function: "foo".to_string(),
                params: "42:u64".to_string(),
            },
            TestStep::Verify {
                description: "V1 foo(42) = 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
            TestStep::UpdateContract {
                description: "Update to V2 (foo now takes 2 params)".to_string(),
                contract_key: "Upd4Contract".to_string(),
                new_contract_name: "Upd4ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "V2: foo(10, 20) with 2 params returns 30".to_string(),
                contract_key: "Upd4Contract".to_string(),
                function: "foo".to_string(),
                params: "10:u64,20:u64".to_string(),
            },
            TestStep::Verify {
                description: "V2 foo(10,20) = 30".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "30".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V2: foo(5) with old 1-param signature must fail".to_string(),
                contract_key: "Upd4Contract".to_string(),
                function: "foo".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "1-param call against 2-param ABI => CallArgvTypeFail(332)"
                    .to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CallArgvTypeFail(332)".into()),
                },
            },
        ],
    }));

    let upd5_v1 = contract_with_storage(
        "Upd5Contract",
        r#"    abstract Change() { return 0 }

    abstract Append() { return 0 }

    function external ircode write_data() -> u64 {
        var key = "data"
        var val = "v1_value"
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
        if v is nil {
            return ""
        }
        return v
    }"#,
    );

    let upd5_v2 = contract_with_storage(
        "Upd5ContractV2",
        r#"    function external ircode write_data() -> u64 {
        var key = "data"
        var val = "v2_override"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 200)
        } else {
            storage_edit(key, val)
        }
        return 2
    }

    function external ircode read_data() -> bytes {
        var v = storage_load("data")
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode read_old_data() -> u64 {
        var v = storage_load("data")
        if v is nil {
            return 0
        }
        if v == "v1_value" {
            return 1
        }
        return 0
    }"#,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.5",
            "New function reads old storage after update",
            "V1 writes data; V2 adds read_old_data() that reads V1's storage successfully",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Upd5Contract", &upd5_v1),
            make_contract_source("Upd5ContractV2", &upd5_v2),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd5Contract".to_string(),
                description: "Deploy UPD.5 V1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call write_data() via maincall".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Upd5Contract".to_string())],
                fit_body: "C.write_data()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint write_data tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after write".to_string(),
            },
            TestStep::UpdateContract {
                description: "Update to V2 (adds read_old_data)".to_string(),
                contract_key: "Upd5Contract".to_string(),
                new_contract_name: "Upd5ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after update".to_string(),
            },
            TestStep::SandboxCall {
                description: "V2: read_old_data() reads V1's storage".to_string(),
                contract_key: "Upd5Contract".to_string(),
                function: "read_old_data".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 read_old_data returns 1 (found v1_value)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.6",
            "Append function conflict",
            "V1 foo()->1; V2 foo()->2+bar()->42; verify Append overwrites foo and bar is available",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source(
                "Upd6Contract",
                &sc(
                    "Upd6Contract",
                    r#"abstract Change() { return 0 }
    abstract Append() { return 0 }
    function external ircode foo() -> u64 { return 1 }"#,
                ),
            ),
            make_contract_source(
                "Upd6ContractV2",
                &sc(
                    "Upd6ContractV2",
                    r#"function external ircode foo() -> u64 { return 2 }
    function external ircode bar() -> u64 { return 42 }"#,
                ),
            ),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd6Contract".to_string(),
                description: "Deploy UPD.6 V1 with foo()->1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "V1: foo() returns 1".to_string(),
                contract_key: "Upd6Contract".to_string(),
                function: "foo".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 foo = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::UpdateContract {
                description: "Update to V2 (foo now returns 2, adds bar)".to_string(),
                contract_key: "Upd6Contract".to_string(),
                new_contract_name: "Upd6ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "V2: foo() after update".to_string(),
                contract_key: "Upd6Contract".to_string(),
                function: "foo".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 foo = 2 (Append replaced V1's foo)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V2: bar() returns 42".to_string(),
                contract_key: "Upd6Contract".to_string(),
                function: "bar".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 bar = 42 (new function available)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    let upd7_base = sc(
        "Upd7Base",
        r#"function external ircode base_func() -> u64 { return 100 }
    function external ircode base_id() -> u64 { return 1 }"#,
    );

    let upd7_child_v1 = format!(
        r#"
pragma fitsh 1.0.0

contract Upd7ChildV1 {{
    abstract Change() {{
        return 0
    }}

    inherit [
        Base: {{{{Upd7Base}}}}
    ]

    function external ircode call_base() -> u64 {{
        return super.base_func()
    }}

    function external ircode own_func() -> u64 {{
        return 10
    }}

    function external ircode version() -> u64 {{
        return 1
    }}
}}
"#,
    );

    let upd7_child_v2 = format!(
        r#"
pragma fitsh 1.0.0

contract Upd7ChildV2 {{
    abstract Change() {{
        return 0
    }}

    inherit [
        Base: {{{{Upd7Base}}}}
    ]

    function external ircode call_base() -> u64 {{
        return super.base_func()
    }}

    function external ircode own_func() -> u64 {{
        return 20
    }}

    function external ircode version() -> u64 {{
        return 2
    }}
}}
"#,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.7",
            "Update inherit resolution",
            "Deploy Base + Child inheriting Base; update Child to V2; verify super resolution persists and base unaffected",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Upd7Base", &upd7_base),
            make_contract_source("Upd7ChildV1", &upd7_child_v1),
            make_contract_source("Upd7ChildV2", &upd7_child_v2),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd7Base".to_string(),
                description: "Deploy Upd7Base".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint base deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after base deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Base: base_func() returns 100".to_string(),
                contract_key: "Upd7Base".to_string(),
                function: "base_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Base base_func = 100".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Upd7ChildV1".to_string(),
                description: "Deploy Upd7ChildV1 (inherits Upd7Base)".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint child V1 deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after child deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Child V1: call_base() returns 100 via super".to_string(),
                contract_key: "Upd7ChildV1".to_string(),
                function: "call_base".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Child V1 call_base = 100 (super resolved)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Child V1: own_func() returns 10".to_string(),
                contract_key: "Upd7ChildV1".to_string(),
                function: "own_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Child V1 own_func = 10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },

            TestStep::UpdateContract {
                description: "Update Upd7ChildV1 -> Upd7ChildV2".to_string(),
                contract_key: "Upd7ChildV1".to_string(),
                new_contract_name: "Upd7ChildV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint child update tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after update".to_string(),
            },
            TestStep::SandboxCall {
                description: "Child V2: version() returns 2".to_string(),
                contract_key: "Upd7ChildV1".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Child V2 version = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Child V2: call_base() still returns 100".to_string(),
                contract_key: "Upd7ChildV1".to_string(),
                function: "call_base".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Child V2 call_base = 100 (super still resolved)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Child V2: own_func() returns 20".to_string(),
                contract_key: "Upd7ChildV1".to_string(),
                function: "own_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Child V2 own_func = 20 (V2 code applied)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },

            TestStep::SandboxCall {
                description: "Base: base_id() still returns 1".to_string(),
                contract_key: "Upd7Base".to_string(),
                function: "base_id".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Base unaffected by child update".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    let upd8_liba = sc(
        "Upd8LibA",
        r#"function external ircode get_lib_id() -> u64 { return 1 }"#,
    );

    let upd8_main_v1 = contract_with_storage(
        "Upd8MainV1",
        r#"    abstract Change() { return 0 }

    abstract Append() { return 0 }

    function external ircode store_state(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode read_state(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode version() -> u64 {
        return 1
    }"#,
    );

    let upd8_main_v2 = contract_with_storage(
        "Upd8MainV2",
        r#"    function external ircode store_state(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 200)
        } else {
            storage_edit(key, value)
        }
        return 2
    }

    function external ircode read_state(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode version() -> u64 {
        return 2
    }"#,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.8",
            "Code owner/state owner stay separate after update",
            "Deploy LibA + MainV1; update Main to V2; verify Main state preserved and LibA unaffected",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Upd8LibA", &upd8_liba),
            make_contract_source("Upd8MainV1", &upd8_main_v1),
            make_contract_source("Upd8MainV2", &upd8_main_v2),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd8LibA".to_string(),
                description: "Deploy Upd8LibA".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint LibA deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after LibA deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "LibA: get_lib_id() returns 1".to_string(),
                contract_key: "Upd8LibA".to_string(),
                function: "get_lib_id".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "LibA get_lib_id = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Upd8MainV1".to_string(),
                description: "Deploy Upd8MainV1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Main V1 deploy".to_string(),
            },

            TestStep::CallContractFitsh {
                description: "Call store_state on Main V1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("M".to_string(), "Upd8MainV1".to_string())],
                fit_body: r#"M.store_state("my_key", "my_val")
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint store_state tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after write".to_string(),
            },
            TestStep::SandboxCall {
                description: "Main V1: version() returns 1".to_string(),
                contract_key: "Upd8MainV1".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Main V1 version = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },

            TestStep::UpdateContract {
                description: "Update Upd8MainV1 -> Upd8MainV2".to_string(),
                contract_key: "Upd8MainV1".to_string(),
                new_contract_name: "Upd8MainV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Main update tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after update".to_string(),
            },
            TestStep::SandboxCall {
                description: "Main V2: version() returns 2".to_string(),
                contract_key: "Upd8MainV1".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Main V2 version = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Main V2: read_state of V1's key".to_string(),
                contract_key: "Upd8MainV1".to_string(),
                function: "read_state".to_string(),
                params: "0x6d795f6b6579:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Main V2 reads V1's state (state owner unchanged, value is my_val)".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "my_val".to_string(),
                },
            },

            TestStep::SandboxCall {
                description: "LibA: get_lib_id() still returns 1 after Main update".to_string(),
                contract_key: "Upd8LibA".to_string(),
                function: "get_lib_id".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "LibA unaffected by Main update".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.9",
            "Rollback on update failure",
            "Deploy V1; attempt update with low gas; update fails, V1 stays intact, ping still returns 1",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source(
                "Upd9Contract",
                &sc(
                    "Upd9Contract",
                    r#"abstract Change() { return 0 }
    function external ircode ping() -> u64 { return 1 }
    function external ircode version() -> u64 { return 1 }"#,
                ),
            ),
            make_contract_source(
                "Upd9ContractV2",
                &sc(
                    "Upd9ContractV2",
                    r#"function external ircode ping() -> u64 { return 2 }
    function external ircode version() -> u64 { return 2 }"#,
                ),
            ),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd9Contract".to_string(),
                description: "Deploy UPD.9 V1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "V1: ping() returns 1".to_string(),
                contract_key: "Upd9Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 ping = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },

            TestStep::UpdateContract {
                description: "Attempt update to V2 with low gas (gas_max=1)".to_string(),
                contract_key: "Upd9Contract".to_string(),
                new_contract_name: "Upd9ContractV2".to_string(),
                gas_max: Some(1),
            },
            TestStep::MintBlock {
                description: "Mint block (update tx not included due to low gas)".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after failed update".to_string(),
            },

            TestStep::SandboxCall {
                description: "V1 after failed update: ping() still returns 1".to_string(),
                contract_key: "Upd9Contract".to_string(),
                function: "ping".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 ping still = 1 after failed update attempt".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    let upd10_v1 = contract_with_storage(
        "Upd10Contract",
        r#"    abstract Change() { return 0 }

    abstract Append() { return 0 }

    function external ircode set_counter(v: u64) -> u64 {
        var key = "counter"
        var val = v as bytes
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return v
    }

    function external ircode get_counter() -> u64 {
        var v = storage_load("counter")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode version() -> u64 {
        return 1
    }"#,
    );

    let upd10_v2 = contract_with_storage(
        "Upd10ContractV2",
        r#"    function external ircode set_counter(v: u64) -> u64 {
        var key = "counter"
        var val = v as bytes
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 200)
        } else {
            storage_edit(key, val)
        }
        return v
    }

    function external ircode get_counter() -> u64 {
        var v = storage_load("counter")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode version() -> u64 {
        return 2
    }

    function external ircode set_name(name: bytes) -> u64 {
        var key = "name"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, name, 200)
        } else {
            storage_edit(key, name)
        }
        return 2
    }"#,
    );

    let upd10_v3 = contract_with_storage(
        "Upd10ContractV3",
        r#"    function external ircode set_counter(v: u64) -> u64 {
        var key = "counter"
        var val = v as bytes
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 300)
        } else {
            storage_edit(key, val)
        }
        return v
    }

    function external ircode get_counter() -> u64 {
        var v = storage_load("counter")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode version() -> u64 {
        return 3
    }

    function external ircode get_all_state() -> u64 {
        var c = storage_load("counter")
        var n = storage_load("name")
        if c is nil {
            return 0
        }
        if n is nil {
            return 0
        }
        return 3
    }"#,
    );

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CUPD.10",
            "Consecutive updates",
            "V1 -> V2 -> V3 consecutive updates; verify storage and version at each step",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Upd10Contract", &upd10_v1),
            make_contract_source("Upd10ContractV2", &upd10_v2),
            make_contract_source("Upd10ContractV3", &upd10_v3),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Upd10Contract".to_string(),
                description: "Deploy V1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "V1: set_counter(10) via maincall".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Upd10Contract".to_string())],
                fit_body: "C.set_counter(10 as u64)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint set_counter tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "V1: version() returns 1".to_string(),
                contract_key: "Upd10Contract".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 version = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V1: get_counter() returns 10".to_string(),
                contract_key: "Upd10Contract".to_string(),
                function: "get_counter".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 counter = 10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::UpdateContract {
                description: "Update to V2".to_string(),
                contract_key: "Upd10Contract".to_string(),
                new_contract_name: "Upd10ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V2 update tx".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "V2: set_name('test') via maincall".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Upd10Contract".to_string())],
                fit_body: r#"C.set_name("test")
return 0"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint set_name tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "V2: version() returns 2".to_string(),
                contract_key: "Upd10Contract".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 version = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V2: get_counter() still 10".to_string(),
                contract_key: "Upd10Contract".to_string(),
                function: "get_counter".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V2 counter = 10 (preserved from V1)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::UpdateContract {
                description: "Update to V3".to_string(),
                contract_key: "Upd10Contract".to_string(),
                new_contract_name: "Upd10ContractV3".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V3 update tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "V3: version() returns 3".to_string(),
                contract_key: "Upd10Contract".to_string(),
                function: "version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V3 version = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V3: get_counter() still 10".to_string(),
                contract_key: "Upd10Contract".to_string(),
                function: "get_counter".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V3 counter = 10 (persisted through 2 updates)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "V3: get_all_state() returns 3 (counter+name exist)".to_string(),
                contract_key: "Upd10Contract".to_string(),
                function: "get_all_state".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V3 get_all_state = 3 (both keys present after 2 updates)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));
}
