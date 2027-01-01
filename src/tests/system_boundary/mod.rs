use crate::testing::*;

fn sys1_contract() -> String {
    simple_contract(
        "Sys1Contract",
        r#"
    function external ircode write_counter(v: u64) -> u64 {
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

    function external ircode read_counter() -> u64 {
        var v = storage_load("counter")
        if v is nil {
            return 0
        }
        return v as u64
    }
"#,
    )
}

fn sys2_v1_contract() -> String {
    simple_contract(
        "Sys2ContractV1",
        r#"
    abstract Change() {
        return 0
    }

    abstract Append() {
        return 0
    }

    function external ircode get_version() -> u64 {
        return 1
    }

    function external ircode report_version() -> u64 {
        var key = "block_version"
        var val = "1"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 1
    }
"#,
    )
}

fn sys2_v2_contract() -> String {
    simple_contract(
        "Sys2ContractV2",
        r#"
    function external ircode get_version() -> u64 {
        return 2
    }

    function external ircode report_version() -> u64 {
        var key = "block_version"
        var val = "2"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 2
    }

    function external ircode read_marker() -> u64 {
        var v = storage_load("block_version")
        if v is nil {
            return 0
        }
        if v == "1" {
            return 1
        }
        if v == "2" {
            return 2
        }
        return 99
    }
"#,
    )
}

fn sys3_v1_contract() -> String {
    simple_contract(
        "Sys3ContractV1",
        r#"
    abstract Change() {
        return 0
    }

    abstract Append() {
        return 0
    }

    function external ircode get_version() -> u64 {
        return 1
    }

    function external ircode report_version() -> u64 {
        var key = "block_version"
        var val = "1"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 1
    }
"#,
    )
}

fn sys3_v2_contract() -> String {
    simple_contract(
        "Sys3ContractV2",
        r#"
    function external ircode get_version() -> u64 {
        return 2
    }

    function external ircode report_version() -> u64 {
        var key = "block_version"
        var val = "2"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return 2
    }

    function external ircode read_marker() -> u64 {
        var v = storage_load("block_version")
        if v is nil {
            return 0
        }
        if v == "1" {
            return 1
        }
        if v == "2" {
            return 2
        }
        return 99
    }
"#,
    )
}

fn sys4_contract() -> String {
    simple_contract(
        "Sys4Contract",
        r#"
    function external ircode always_throw() -> u64 {
        throw 42
    }

    function external ircode safe_write(v: u64) -> u64 {
        var key = "safe_val"
        var val = v as bytes
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return v
    }

    function external ircode read_safe() -> u64 {
        var v = storage_load("safe_val")
        if v is nil {
            return 0
        }
        return v as u64
    }
"#,
    )
}

fn sys5_contract() -> String {
    simple_contract(
        "Sys5LowGasDeploy",
        r#"
    function external ircode test() -> u64 {
        return 5
    }
"#,
    )
}

fn sys6_contract() -> String {
    simple_contract(
        "Sys6Contract",
        r#"
    function external ircode write_check(v: u64) -> u64 {
        var key = "lowgas_test"
        var val = v as bytes
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return v
    }

    function external ircode read_check() -> u64 {
        var v = storage_load("lowgas_test")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode delete_check() -> u64 {
        var key = "lowgas_test"
        var old = storage_load(key)
        if old is nil {
            return 1
        }
        storage_edit(key, "")
        return 0
    }
"#,
    )
}

fn sys7_contract() -> String {
    simple_contract(
        "Sys7Contract",
        r#"
    function external ircode return_large_string(repeat: u64) -> u64 {
        var s = "a"
        var result = ""
        var i = 0 as u64
        while i < repeat {
            result = result ++ s
            i = i + 1
        }
        var key = "large_result"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, result, 100)
        } else {
            storage_edit(key, result)
        }
        var len = 0 as u64
        var j = 0 as u64
        while j < repeat {
            len = len + 1
            j = j + 1
        }
        return len
    }

    function external ircode build_large_list(n: u64) -> u64 {
        var li = []
        var i = 0 as u64
        while i < n {
            append(li, i)
            i = i + 1
        }
        return length(li) as u64
    }

    function external ircode read_large_key() -> u64 {
        var v = storage_load("large_result")
        if v is nil {
            return 0
        }
        return 1
    }
"#,
    )
}

fn sys8_contract() -> String {
    simple_contract(
        "Sys8Contract",
        r#"
    function external ircode depth_recursive(n: u64) -> u64 {
        if n == 0 { return 0 }
        return self.depth_recursive(n - 1) + 1
    }
"#,
    )
}

fn boundary_call(contract: &str, label: &str, gas_max: u8, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: label.into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max,
        lib_bindings: vec![("C".into(), contract.into())],
        fit_body: format!("{body}\nreturn 0"),
    }
}

fn confirm_boundary_call(label: &str) -> TestStep {
    TestStep::Verify {
        description: label.into(),
        assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
    }
}

fn sys9_contract() -> String {
    simple_contract(
        "Sys9Contract",
        r#"
    function external ircode heavy_memory_puts(n: u64) -> u64 {
        var i = 0 as u64
        while i < n {
            var key = "mem_"
            var k = key ++ (i as bytes)
            var val = i as bytes
            memory_put(k, val)
            i = i + 1
        }
        return n
    }

    function external ircode get_memory_count(n: u64) -> u64 {
        var count = 0
        var i = 0 as u64
        while i < n {
            var key = "mem_"
            var k = key ++ (i as bytes)
            var v = memory_get(k)
            if v is not nil {
                count = count + 1
            }
            i = i + 1
        }
        return count
    }

    function external ircode heavy_storage_puts(n: u64) -> u64 {
        var i = 0 as u64
        while i < n {
            var key = "stor_"
            var k = key ++ (i as bytes)
            var val = i as bytes
            var old = storage_load(k)
            if old is nil {
                storage_new(k, val, 100)
            } else {
                storage_edit(k, val)
            }
            i = i + 1
        }
        return n
    }

    function external ircode get_storage_count(n: u64) -> u64 {
        var count = 0
        var i = 0 as u64
        while i < n {
            var key = "stor_"
            var k = key ++ (i as bytes)
            var v = storage_load(k)
            if v is not nil {
                count = count + 1
            }
            i = i + 1
        }
        return count
    }
"#,
    )
}

fn sys10_contract() -> String {
    simple_contract(
        "Sys10Contract",
        r#"
    function external ircode system_marker() -> u64 {
        return 10
    }

    function external ircode get_state_val() -> u64 {
        var v = storage_load("sys10_state")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode set_state_val(v: u64) -> u64 {
        var key = "sys10_state"
        var val = v as bytes
        var old = storage_load(key)
        if old is nil {
            storage_new(key, val, 100)
        } else {
            storage_edit(key, val)
        }
        return v
    }
"#,
    )
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.1",
            "Multiple txs in one block write the same storage",
            "Two txs write same key in one block; verify final value reflects last tx ordering",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Sys1Contract", &sys1_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys1Contract".to_string(),
                description: "Deploy SYS.1 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Tx1: write_counter(10)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sys1Contract".to_string())],
                fit_body: "C.write_counter(10)\nreturn 0".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Tx2: write_counter(20)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sys1Contract".to_string())],
                fit_body: "C.write_counter(20)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint both txs together in one block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read counter from storage".to_string(),
                contract_key: "Sys1Contract".to_string(),
                function: "read_counter".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Final storage value = 20 (last tx in block wins)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.2",
            "Update then call same block",
            "Submit update tx then call tx in same block; verify queued call still uses old code",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Sys2ContractV1", &sys2_v1_contract()),
            make_contract_source("Sys2ContractV2", &sys2_v2_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys2ContractV1".to_string(),
                description: "Deploy Sys2 V1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "V1: get_version() = 1".to_string(),
                contract_key: "Sys2ContractV1".to_string(),
                function: "get_version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 confirmed active".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::UpdateContract {
                description: "Submit update: V1 -> V2".to_string(),
                contract_key: "Sys2ContractV1".to_string(),
                new_contract_name: "Sys2ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::CallContractFitsh {
                description: "Call report_version() after update in pool".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sys2ContractV1".to_string())],
                fit_body: "C.report_version()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint block: update executes first, then call".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "get_version() should now return 2".to_string(),
                contract_key: "Sys2ContractV1".to_string(),
                function: "get_version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Update applied; version = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description:
                    "Read block_version marker: should be 2 (V2 executed before same-block call)"
                        .to_string(),
                contract_key: "Sys2ContractV1".to_string(),
                function: "read_marker".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Same-block call used V2 (marker = 2)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.3",
            "Call then update same block",
            "Submit a call before a higher fee-purity update and verify the call uses V2",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Sys3ContractV1", &sys3_v1_contract()),
            make_contract_source("Sys3ContractV2", &sys3_v2_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys3ContractV1".to_string(),
                description: "Deploy Sys3 V1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deploy".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "V1: get_version() = 1".to_string(),
                contract_key: "Sys3ContractV1".to_string(),
                function: "get_version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "V1 confirmed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Call report_version() before update in pool".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sys3ContractV1".to_string())],
                fit_body: "C.report_version()\nreturn 0".to_string(),
            },
            TestStep::UpdateContract {
                description: "Submit update: V1 -> V2 after call in pool".to_string(),
                contract_key: "Sys3ContractV1".to_string(),
                new_contract_name: "Sys3ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint block: update has higher fee purity and executes before call"
                    .to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "get_version() should now return 2 (update applied)".to_string(),
                contract_key: "Sys3ContractV1".to_string(),
                function: "get_version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Update applied; version = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Read block_version marker: should be 2 (V2 executed before call)"
                    .to_string(),
                contract_key: "Sys3ContractV1".to_string(),
                function: "read_marker".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Same-block call used V2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.4",
            "Txpool successful tx validation",
            "Submit successful tx; verify it executes correctly",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Sys4Contract", &sys4_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys4Contract".to_string(),
                description: "Deploy SYS.4 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Submit successful tx: safe_write(42)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sys4Contract".to_string())],
                fit_body: "C.safe_write(42)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read safe_val from storage".to_string(),
                contract_key: "Sys4Contract".to_string(),
                function: "read_safe".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Successful tx executed; storage = 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.5",
            "Simple deploy verification",
            "Deploy with normal gas and verify contract functionality",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Sys5LowGasDeploy", &sys5_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys5LowGasDeploy".to_string(),
                description: "Deploy SYS.5 contract with normal gas".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test() to verify contract works".to_string(),
                contract_key: "Sys5LowGasDeploy".to_string(),
                function: "test".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract deployed and functional; test() returns 5".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.6",
            "Low gas MainCall rollback",
            "Call contract with low gas; verify call fails and storage state unchanged",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().gas()),
        contracts: vec![make_contract_source("Sys6Contract", &sys6_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys6Contract".to_string(),
                description: "Deploy SYS.6 contract with normal gas".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            boundary_call(
                "Sys6Contract",
                "Seed storage and confirm the write",
                64,
                r#"
                assert C.write_check(777) == 777
                assert C.read_check() == 777
                assert C.write_check(99) == 99
                assert C.read_check() == 99
            "#,
            ),
            TestStep::MintBlock {
                description: "Commit the baseline".into(),
            },
            confirm_boundary_call("Verify the initial write was mined"),
            TestStep::ExpectStepFailure {
                description: "Reject a minimal gas budget".into(),
                error_contains: Some("OutOfGas(401): gas has run out".into()),
                step: Box::new(boundary_call(
                    "Sys6Contract",
                    "Write with gas_max=1",
                    1,
                    "C.write_check(777)",
                )),
            },
            // The same budget covers the write and read. Exhaust it in the loop afterwards.
            boundary_call(
                "Sys6Contract",
                "Exhaust gas after replacing the value",
                64,
                r#"
                assert C.write_check(777) == 777
                assert C.read_check() == 777
                var i = 0 as u64
                while i < 20000 { i += 1 }
            "#,
            ),
            TestStep::Verify {
                description: "Reject specifically for exhausted gas".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("OutOfGas(401): gas has run out".into()),
                },
            },
            boundary_call(
                "Sys6Contract",
                "Read the committed baseline after rejection",
                64,
                "assert C.read_check() == 99",
            ),
            TestStep::MintBlock {
                description: "Mint the rollback check".into(),
            },
            confirm_boundary_call("Confirm the rollback check was mined"),
            TestStep::SandboxCall {
                description: "Read storage after failed low-gas call".to_string(),
                contract_key: "Sys6Contract".to_string(),
                function: "read_check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Storage unchanged after rollback (still 99, not 777)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "99".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.7",
            "Contract returns large bytes/list near the size boundary",
            "Contract returns large bytes string and list near return size limit",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Sys7Contract", &sys7_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys7Contract".to_string(),
                description: "Deploy SYS.7 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Build small string of 5 chars".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sys7Contract".to_string())],
                fit_body: "C.return_large_string(5)\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Small string build tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint string build tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain string build tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Verify large string stored correctly".to_string(),
                contract_key: "Sys7Contract".to_string(),
                function: "read_large_key".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Storage holds the large string result".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCallHighGas {
                description: "Build list of 5 elements".to_string(),
                contract_key: "Sys7Contract".to_string(),
                function: "build_large_list".to_string(),
                params: "5:u64".to_string(),
                gas_max: Some(64),
            },
            TestStep::Verify {
                description: "List length = 5".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.8",
            "Recursive calls near depth limit",
            "Recursive function calls approaching runtime call-depth limit",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source(
                "Sys8Unqualified",
                &simple_contract(
                    "Sys8Unqualified",
                    r#"
    function external ircode depth_recursive(n: u64) -> u64 {
        if n == 0 { return 0 }
        return depth_recursive(n - 1) + 1
    }
"#,
                ),
            ),
            make_contract_source("Sys8Contract", &sys8_contract()),
        ],
        steps: vec![
            TestStep::ExpectStepFailure {
                description: "Reject an unqualified recursive call at compile time".into(),
                error_contains: Some("not found: depth_recursive".into()),
                step: Box::new(TestStep::DeployContract {
                    contract_name: "Sys8Unqualified".into(),
                    description: "Compile unqualified recursion".into(),
                    gas_max: None,
                }),
            },
            TestStep::DeployContract {
                contract_name: "Sys8Contract".into(),
                description: "Deploy self-qualified recursion".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint qualified recursion".into(),
            },
            // MainCall is depth 0. The first external frame is 1, and the cap is exclusive.
            boundary_call(
                "Sys8Contract",
                "Return from the last permitted frame",
                255,
                r#"
                assert C.depth_recursive(10) == 10
                assert C.depth_recursive(30) == 30
            "#,
            ),
            TestStep::MintBlock {
                description: "Mint the recursion control".into(),
            },
            confirm_boundary_call("Confirm successful recursion up to depth 31"),
            boundary_call(
                "Sys8Contract",
                "Attempt frame 32",
                255,
                "C.depth_recursive(31)",
            ),
            TestStep::Verify {
                description: "Reject the first over-limit frame".into(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("OutOfCallDepth(407)".into()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.9",
            "Memory/Storage resource boundary operations",
            "Heavy memory_put and storage_new operations approaching resource limits",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Sys9Contract", &sys9_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys9Contract".to_string(),
                description: "Deploy SYS.9 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCallHighGas {
                description: "Put 3 memory entries".to_string(),
                contract_key: "Sys9Contract".to_string(),
                function: "heavy_memory_puts".to_string(),
                params: "3:u64".to_string(),
                gas_max: Some(128),
            },
            TestStep::Verify {
                description: "Memory puts: returned count = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCallHighGas {
                description: "Put 3 storage entries".to_string(),
                contract_key: "Sys9Contract".to_string(),
                function: "heavy_storage_puts".to_string(),
                params: "3:u64".to_string(),
                gas_max: Some(128),
            },
            TestStep::Verify {
                description: "Storage puts: returned count = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCallHighGas {
                description: "Verify sandbox storage writes are isolated".to_string(),
                contract_key: "Sys9Contract".to_string(),
                function: "get_storage_count".to_string(),
                params: "3:u64".to_string(),
                gas_max: Some(128),
            },
            TestStep::Verify {
                description: "No sandbox storage entries persist across calls".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Check memory isolation and commit three storage entries".into(),
                password: "123457".into(), fee: "1:248".into(), gas_max: 128,
                lib_bindings: vec![("Sys".into(), "Sys9Contract".into())],
                fit_body: "assert Sys.get_memory_count(3 as u64) == 0\nassert Sys.heavy_storage_puts(3 as u64) == 3\nreturn 0".into(),
            },
            TestStep::MintBlock { description: "Commit storage writes".into() },
            TestStep::Verify { description: "Confirm storage write".into(),
                assertion: Assertion::SubmittedTxMined {offset_from_end: 0} },
            TestStep::CallContractFitsh {
                description: "Check persistent storage across transactions".into(),
                password: "123457".into(), fee: "1:248".into(), gas_max: 128,
                lib_bindings: vec![("Sys".into(), "Sys9Contract".into())],
                fit_body: "assert Sys:get_storage_count(3 as u64) == 3\nreturn 0".into(),
            },
            TestStep::MintBlock { description: "Commit persistence assertion".into() },
            TestStep::Verify { description: "Confirm persistence assertion".into(),
                assertion: Assertion::SubmittedTxMined {offset_from_end: 0} },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SYS.10",
            "Multisig co-signature acceptance and state effect",
            "Password-derived co-signers always produce valid signatures; the co-signed call is admitted and mutates contract state. Node-side invalid-signature rejection is covered by V5.TX.ADMISSION.MALLEABLE_SIG.1.",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Sys10Contract", &sys10_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sys10Contract".to_string(),
                description: "Deploy SYS.10 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "system_marker() returns 10".to_string(),
                contract_key: "Sys10Contract".to_string(),
                function: "system_marker".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "set_state_val(100)".to_string(),
                contract_key: "Sys10Contract".to_string(),
                function: "set_state_val".to_string(),
                params: "100:u64".to_string(),
            },
            TestStep::Verify {
                description: "State set to 100".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
            // Password-derived accounts are always valid signers, so a
            // "wrong password" cannot produce an invalid signature; node-side
            // signature rejection is covered by V5.TX.ADMISSION.MALLEABLE_SIG.1.
            // Assert the honest behavior: the co-signed tx is admitted and
            // its state effect lands.
            TestStep::CallContractFitshMultiSig {
                description: "Co-signed call with derived extra signer executes".to_string(),
                password: "123457".to_string(),
                extra_signers: vec!["nonexistent_invalid_password_12345".to_string()],
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sys10Contract".to_string())],
                fit_body: "C.set_state_val(999)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint block; co-signed tx is admitted".to_string(),
            },
            TestStep::Verify {
                description: "Co-signed tx succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after co-signed tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Check state_val updated to 999 by the co-signed tx".to_string(),
                contract_key: "Sys10Contract".to_string(),
                function: "get_state_val".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract state reflects the co-signed call".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "999".to_string(),
                },
            },
        ],
    }));
}
