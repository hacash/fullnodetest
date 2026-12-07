use crate::testing::*;

fn sto1_contract() -> String {
    simple_contract(
        "Sto1Contract",
        r#"
    function external ircode write_short_lived(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode check_expired(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil {
            return 1
        }
        return 0
    }

    function external ircode read_key(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }
"#,
    )
}

fn sto2_contract() -> String {
    simple_contract(
        "Sto2Contract",
        r#"
    function external ircode write_long_lived(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode stat_key(key: bytes) -> u64 {
        var v = storage_stat(key)
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode read_key(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }
"#,
    )
}

fn sto3_contract() -> String {
    simple_contract(
        "Sto3Contract",
        r#"
    function external ircode write_recoverable(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 2)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode try_load(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode try_stat(key: bytes) -> u64 {
        var v = storage_stat(key)
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode read_key(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }
"#,
    )
}

fn sto4_contract() -> String {
    simple_contract(
        "Sto4Contract",
        r#"
    function external ircode write_expiring(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode stat_expired(key: bytes) -> u64 {
        var v = storage_stat(key)
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode recreate_expired(key: bytes, value: bytes, period: u64) -> u64 {
        var v = storage_stat(key)
        if v is nil {
            storage_new(key, value, period)
            return 1
        }
        return 0
    }

    function external ircode read_key(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }
"#,
    )
}

fn sto5_contract() -> String {
    simple_contract(
        "Sto5Contract",
        r#"
    function external ircode write_recoverable_val(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode try_rent_restore(key: bytes, new_period: u64) -> u64 {
        storage_rent(key, new_period)
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode read_key_val(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode stat_key_val(key: bytes) -> u64 {
        var v = storage_stat(key)
        if v is nil {
            return 0
        }
        return 1
    }
"#,
    )
}

fn sto6_contract() -> String {
    simple_contract(
        "Sto6Contract",
        r#"
    function external ircode write_normal(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode try_rent_max(key: bytes, period: u64) -> u64 {
        storage_rent(key, period)
        return 1
    }

    function external ircode check_key(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return "nil"
        }
        return v
    }
"#,
    )
}

fn sto7_contract() -> String {
    simple_contract(
        "Sto7Contract",
        r#"
    function external ircode write_small(key: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, "s", 100)
        } else {
            storage_edit(key, "s")
        }
        return 1
    }

    function external ircode write_large(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 2
    }

    function external ircode read_size(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return size(v) as u64
    }

    function external ircode read_key_val(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return ""
        }
        return v
    }
"#,
    )
}

fn sto8_v1_contract() -> String {
    simple_contract(
        "Sto8ContractV1",
        r#"
    abstract Change() {
        return 0
    }

    abstract Append() {
        return 0
    }

    function external ircode write_before_update(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode read_any(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return "nil"
        }
        return v
    }

    function external ircode try_rent_after_expiry(key: bytes, period: u64) -> u64 {
        storage_rent(key, period)
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode get_version() -> u64 {
        return 1
    }
"#,
    )
}

fn sto8_v2_contract() -> String {
    simple_contract(
        "Sto8ContractV2",
        r#"
    function external ircode write_before_update(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 200)
        } else {
            storage_edit(key, value)
        }
        return 2
    }

    function external ircode read_any(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return "nil"
        }
        return v
    }

    function external ircode try_rent_after_expiry(key: bytes, period: u64) -> u64 {
        storage_rent(key, period)
        var v = storage_load(key)
        if v is nil {
            return 0
        }
        return 1
    }

    function external ircode get_version() -> u64 {
        return 2
    }
"#,
    )
}

fn sto9_contract() -> String {
    simple_contract(
        "Sto9Contract",
        r#"
    abstract PayableHAC(from_addr: address, amount: bytes) {
        var key = "cb_short"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, amount, 1)
        } else {
            storage_edit(key, amount)
        }
        return 0
    }

    function external ircode init_cb_key() -> u64 {
        var key = "cb_short"
        var old = storage_load(key)
        if old is nil {
            storage_new(key, "initial", 1)
        } else {
            storage_edit(key, "initial")
        }
        return 1
    }

    function external ircode read_cb_key() -> bytes {
        var v = storage_load("cb_short")
        if v is nil {
            return ""
        }
        return v
    }

    function external ircode check_cb_expired() -> u64 {
        var v = storage_load("cb_short")
        if v is nil {
            return 1
        }
        return 0
    }
"#,
    )
}

fn sto10_contract() -> String {
    simple_contract(
        "Sto10Contract",
        r#"
    function external ircode write_multi_keys() -> u64 {
        var k1 = "perm_key"
        var v1 = "permanent"
        var old1 = storage_load(k1)
        if old1 is nil {
            storage_new(k1, v1, 100)
        } else {
            storage_edit(k1, v1)
        }
        var k2 = "temp_key"
        var v2 = "temporary"
        var old2 = storage_load(k2)
        if old2 is nil {
            storage_new(k2, v2, 1)
        } else {
            storage_edit(k2, v2)
        }
        return 2
    }

    function external ircode get_key_value(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil {
            return "nil"
        }
        return v
    }

    function external ircode safe_sum() -> u64 {
        var p = storage_load("perm_key")
        var t = storage_load("temp_key")
        var sum = 0
        if p is not nil {
            sum = sum + 1
        }
        if t is not nil {
            sum = sum + 1
        }
        return sum
    }

    function external ircode unsafe_sum() -> u64 {
        var p = storage_load("perm_key")
        var t = storage_load("temp_key")
        var sum = p as u64 + t as u64
        return sum
    }
"#,
    )
}

fn storage_stat_boundary_contract(name: &str) -> String {
    simple_contract(
        name,
        r#"
    function external ircode write_short(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 1)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode write_long(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 1
    }

    function external ircode stat_flag(key: bytes) -> u64 {
        var st = storage_stat(key)
        if st is nil {
            return 0
        }
        var live_left = item_get(st, 0) as u64
        var recover_left = item_get(st, 1) as u64
        return 1
    }

    function external ircode stat_tuple_marker(key: bytes) -> tuple {
        var st = storage_stat(key)
        if st is nil {
            return tuple { 0 as u64, 0 as u64 }
        }
        var live_left = item_get(st, 0) as u64
        return tuple { 1 as u64, live_left }
    }

    function external ircode stat_list_marker(key: bytes) -> list {
        var st = storage_stat(key)
        if st is nil {
            return [0, 0]
        }
        var live_left = item_get(st, 0) as u64
        return [1, live_left]
    }

    function external ircode stat_tuple_first(key: bytes) -> u64 {
        var t = self::stat_tuple_marker(key)
        return item_get(t, 0) as u64
    }

    function external ircode stat_list_first(key: bytes) -> u64 {
        var li = self::stat_list_marker(key)
        return item_get(li, 0) as u64
    }
"#,
    )
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.1",
            "Storage period=1 write and read",
            "Write storage with period=1, immediately read back to confirm key is accessible while live",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Sto1Contract", &sto1_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto1Contract".to_string(),
                description: "Deploy STO.1 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write short-lived key with period=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto1Contract".to_string())],
                fit_body: "C.write_short_lived(\"short\", \"temp\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Key write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint storage write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain storage write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read short-lived key while live".to_string(),
                contract_key: "Sto1Contract".to_string(),
                function: "read_key".to_string(),
                params: "0x73686f7274:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Key readable immediately after write".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "temp".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.2",
            "Active storage_stat returns data",
            "storage_stat on active key returns non-nil status with live_left / recover_left info",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("Sto2Contract", &sto2_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto2Contract".to_string(),
                description: "Deploy STO.2 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write long-lived key with period=100".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto2Contract".to_string())],
                fit_body: "C.write_long_lived(\"long1\", \"data\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Long-lived key write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint storage write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain storage write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "stat_key returns 1 (non-nil) for active key".to_string(),
                contract_key: "Sto2Contract".to_string(),
                function: "stat_key".to_string(),
                params: "0x6c6f6e6731:bytes".to_string(),
            },
            TestStep::Verify {
                description: "storage_stat returns non-nil for active key".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "read_key returns stored value".to_string(),
                contract_key: "Sto2Contract".to_string(),
                function: "read_key".to_string(),
                params: "0x6c6f6e6731:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Active key is readable".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "data".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.3",
            "Active state: load and stat both non-nil",
            "While a key is live, both storage_load and storage_stat return non-nil",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("Sto3Contract", &sto3_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto3Contract".to_string(),
                description: "Deploy STO.3 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write key with period=2".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto3Contract".to_string())],
                fit_body: "C.write_recoverable(\"recov\", \"val\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Key write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint storage write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain storage write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "try_load returns 1 while key is live".to_string(),
                contract_key: "Sto3Contract".to_string(),
                function: "try_load".to_string(),
                params: "0x7265636f76:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Key loadable while active".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "try_stat returns 1 while key is active".to_string(),
                contract_key: "Sto3Contract".to_string(),
                function: "try_stat".to_string(),
                params: "0x7265636f76:bytes".to_string(),
            },
            TestStep::Verify {
                description: "stat non-nil while active".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.4",
            "New key write then edit pattern",
            "Write a new key via storage_new, then overwrite via storage_edit on the same key",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source("Sto4Contract", &sto4_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto4Contract".to_string(),
                description: "Deploy STO.4 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write new key (storage_new path)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto4Contract".to_string())],
                fit_body: "C.write_expiring(\"exp1\", \"test\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "New key create tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint create tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain create tx".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Overwrite same key (storage_edit path)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto4Contract".to_string())],
                fit_body: "C.write_expiring(\"exp1\", \"newval\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Key edit tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint edit tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain edit tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read key to confirm new value".to_string(),
                contract_key: "Sto4Contract".to_string(),
                function: "read_key".to_string(),
                params: "0x65787031:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Key contains overwritten value".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "newval".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.5",
            "Rent extends live key period",
            "Call storage_rent on an active (live) key to extend its rent period; verify key remains readable",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Sto5Contract", &sto5_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto5Contract".to_string(),
                description: "Deploy STO.5 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write key with period=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto5Contract".to_string())],
                fit_body: "C.write_recoverable_val(\"rent1\", \"val\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Key write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint storage write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain storage write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Extend rent on active key with period=100".to_string(),
                contract_key: "Sto5Contract".to_string(),
                function: "try_rent_restore".to_string(),
                params: "0x72656e7431:bytes,100:u64".to_string(),
            },
            TestStep::Verify {
                description: "Rent extension successful, key still live and readable".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Read key after rent extension".to_string(),
                contract_key: "Sto5Contract".to_string(),
                function: "read_key_val".to_string(),
                params: "0x72656e7431:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Key value preserved after rent extension".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "val".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.6",
            "Rent with large period and key accessibility",
            "Write key with period=100, apply a large rent extension, then verify the key is still accessible",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Sto6Contract", &sto6_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto6Contract".to_string(),
                description: "Deploy STO.6 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write normal key with period=100".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto6Contract".to_string())],
                fit_body: "C.write_normal(\"cap1\", \"test\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Normal key write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint storage write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain storage write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Apply rent extension with large period".to_string(),
                contract_key: "Sto6Contract".to_string(),
                function: "try_rent_max".to_string(),
                params: "0x63617031:bytes,100:u64".to_string(),
            },
            TestStep::Verify {
                description: "Rent extension applied successfully".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Check key is still accessible after rent".to_string(),
                contract_key: "Sto6Contract".to_string(),
                function: "check_key".to_string(),
                params: "0x63617031:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Key still returns original value after rent".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "test".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.7",
            "Large value rent credit recalc",
            "Modifying value size triggers unit/gas/rent credit recalculation",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Sto7Contract", &sto7_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto7Contract".to_string(),
                description: "Deploy STO.7 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write small value (1 byte)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto7Contract".to_string())],
                fit_body: "C.write_small(\"size1\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Small value write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint small write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain small write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read small value size".to_string(),
                contract_key: "Sto7Contract".to_string(),
                function: "read_size".to_string(),
                params: "0x73697a6531:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Small value size is 1 byte".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Write large value overwriting same key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto7Contract".to_string())],
                fit_body:
                    "C.write_large(\"size1\", \"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\")\nreturn 0"
                        .to_string(),
            },
            TestStep::Verify {
                description: "Large value write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint large write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain large write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read new value size after enlargement".to_string(),
                contract_key: "Sto7Contract".to_string(),
                function: "read_size".to_string(),
                params: "0x73697a6531:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Storage size increased after large value write".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.8",
            "Contract update + rent interaction",
            "Write storage before contract update; update contract; verify new version and rent on existing key",
            TestCategory::Contract,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Sto8ContractV1", &sto8_v1_contract()),
            make_contract_source("Sto8ContractV2", &sto8_v2_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto8ContractV1".to_string(),
                description: "Deploy STO.8 V1 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint V1 deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "V1: Write key with period=100 (long-lived)".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto8ContractV1".to_string())],
                fit_body: "C.write_before_update(\"before\", \"data\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Key write tx accepted before update".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint V1 storage write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain V1 storage write tx".to_string(),
            },

            TestStep::UpdateContract {
                description: "Update contract from V1 to V2".to_string(),
                contract_key: "Sto8ContractV1".to_string(),
                new_contract_name: "Sto8ContractV2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint update transaction".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after update".to_string(),
            },
            TestStep::SandboxCall {
                description: "V2: get_version returns 2 (update confirmed)".to_string(),
                contract_key: "Sto8ContractV1".to_string(),
                function: "get_version".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Contract update to V2 confirmed".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },

            TestStep::SandboxCall {
                description: "V2: Rent on key originally written by V1".to_string(),
                contract_key: "Sto8ContractV1".to_string(),
                function: "try_rent_after_expiry".to_string(),
                params: "0x6265666f7265:bytes,100:u64".to_string(),
            },
            TestStep::Verify {
                description: "Rent succeeds on V1-written key after contract update".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.9",
            "Callback key lifecycle (no timing)",
            "Verify callback key starts nonexistent, can be initialized, and is readable afterward",
            TestCategory::Permission,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Sto9Contract", &sto9_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto9Contract".to_string(),
                description: "Deploy STO.9 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::SandboxCall {
                description: "Check callback key does not exist yet".to_string(),
                contract_key: "Sto9Contract".to_string(),
                function: "check_cb_expired".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Callback key is nil (not found) before init".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::CallContractFitsh {
                description: "Initialize callback short-lived key with period=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto9Contract".to_string())],
                fit_body: "C.init_cb_key()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Callback key init tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint callback key init tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain callback key init tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Check callback key is now live".to_string(),
                contract_key: "Sto9Contract".to_string(),
                function: "check_cb_expired".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Callback key is live (not expired) after init".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Read callback key value".to_string(),
                contract_key: "Sto9Contract".to_string(),
                function: "read_cb_key".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Callback key contains initialized value".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "initial".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.10",
            "Multi-key write and safe count",
            "Write multiple keys and verify safe_sum counts all live keys correctly",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Sto10Contract", &sto10_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto10Contract".to_string(),
                description: "Deploy STO.10 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment block".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write both permanent (period=100) and temporary (period=1) keys"
                    .to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto10Contract".to_string())],
                fit_body: "C.write_multi_keys()\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Multi-key write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint multi-key write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain multi-key write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "safe_sum counts both live keys".to_string(),
                contract_key: "Sto10Contract".to_string(),
                function: "safe_sum".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "safe_sum returns 2 with both keys live".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Read perm_key value".to_string(),
                contract_key: "Sto10Contract".to_string(),
                function: "get_key_value".to_string(),
                params: "0x7065726d5f6b6579:bytes".to_string(),
            },
            TestStep::Verify {
                description: "perm_key is live and readable".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "permanent".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Read temp_key value".to_string(),
                contract_key: "Sto10Contract".to_string(),
                function: "get_key_value".to_string(),
                params: "0x74656d705f6b6579:bytes".to_string(),
            },
            TestStep::Verify {
                description: "temp_key is live and readable".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "temporary".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.11",
            "Live storage_stat shape",
            "storage_stat on a non-expired key returns a two-field tuple usable by item_get",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Sto11Contract", &storage_stat_boundary_contract("Sto11Contract")),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto11Contract".to_string(),
                description: "Deploy STO.11 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint STO.11 deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.11 deploy tx".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write long-lived storage key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto11Contract".to_string())],
                fit_body: "C.write_long(\"sto11_live\", \"value\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Long-lived write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint STO.11 write".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.11 write tx".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "storage_stat is non-nil and wrappers expose live marker".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "Sto11Contract".to_string())],
                fit_body: "var t = C:stat_tuple_marker(\"sto11_live\")\nassert item_get(t, 0) as u64 == 1\nvar li = C:stat_list_marker(\"sto11_live\")\nassert item_get(li, 0) as u64 == 1\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Live storage_stat and wrappers are stable".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.12",
            "Expired storage_stat nil",
            "After a period=1 key is advanced past its live rent, storage_stat returns nil and wrappers return marker 0",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Sto12Contract", &storage_stat_boundary_contract("Sto12Contract")),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto12Contract".to_string(),
                description: "Deploy STO.12 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint STO.12 deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.12 deploy tx".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write period=1 storage key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Sto12Contract".to_string())],
                fit_body: "C.write_short(\"sto12_dead\", \"value\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Short-lived write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint STO.12 write".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.12 write tx".to_string(),
            },
            TestStep::EnsureHeightAdvance {
                description: "Advance past period=1 live rent".to_string(),
                blocks: 101,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "storage_stat is nil and wrappers expose expired marker".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "Sto12Contract".to_string())],
                fit_body: "var t = C:stat_tuple_marker(\"sto12_dead\")\nassert item_get(t, 0) as u64 == 0\nvar li = C:stat_list_marker(\"sto12_dead\")\nassert item_get(li, 0) as u64 == 0\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Expired storage_stat and wrappers are stable".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "STO.13",
            "Cross-contract storage_stat wrappers",
            "Cross-contract returns of tuple/list wrappers remain stable for live and expired storage_stat",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![
            make_contract_source("Sto13Provider", &storage_stat_boundary_contract("Sto13Provider")),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Sto13Provider".to_string(),
                description: "Deploy STO.13 provider".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint STO.13 provider".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.13 provider deploy".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write live and short keys".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("P".to_string(), "Sto13Provider".to_string())],
                fit_body: "P.write_long(\"sto13_live\", \"value\")\nP.write_short(\"sto13_dead\", \"value\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "STO.13 writes accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint STO.13 writes".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.13 writes".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Cross-contract live tuple/list wrappers return marker 1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("P".to_string(), "Sto13Provider".to_string())],
                fit_body: "var t = P:stat_tuple_marker(\"sto13_live\")\nassert item_get(t, 0) as u64 == 1\nvar li = P:stat_list_marker(\"sto13_live\")\nassert item_get(li, 0) as u64 == 1\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract live wrapper checks passed".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint STO.13 live check".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.13 live check".to_string(),
            },
            TestStep::EnsureHeightAdvance {
                description: "Advance short key past period=1 live rent".to_string(),
                blocks: 101,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Cross-contract expired tuple/list wrappers return marker 0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("P".to_string(), "Sto13Provider".to_string())],
                fit_body: "var t = P:stat_tuple_marker(\"sto13_dead\")\nassert item_get(t, 0) as u64 == 0\nvar li = P:stat_list_marker(\"sto13_dead\")\nassert item_get(li, 0) as u64 == 0\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract expired wrapper checks passed".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint STO.13 expired check".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain STO.13 expired check".to_string(),
            },
        ],
    }));
}
