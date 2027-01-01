use crate::testing::*;

const CONTRACT: &str = "StateMapsTest";

// The contract source lives with the shared suite fixtures in
// `src/testing/contracts/state_maps.fitsh`; its Rust wrapper module is not part
// of `testing::contracts`' mod tree, so include the source here directly.
fn state_maps_contract() -> String {
    include_str!("../../testing/contracts/state_maps.fitsh").to_string()
}

fn deploy_and_drain() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: CONTRACT.to_string(),
            description: "Deploy state maps test contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment transaction".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain txpool before sandbox calls".to_string(),
        },
    ]
}

fn sandbox_expect(description: &str, function: &str, expected: &str) -> Vec<TestStep> {
    vec![
        TestStep::SandboxCall {
            description: description.to_string(),
            contract_key: CONTRACT.to_string(),
            function: function.to_string(),
            params: "".to_string(),
        },
        TestStep::Verify {
            description: format!("Verify {function} returns {expected}"),
            assertion: Assertion::ReturnEquals {
                expected: expected.to_string(),
            },
        },
    ]
}

fn register_success_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    call_description: &str,
    expected: &str,
) {
    let mut steps = deploy_and_drain();
    steps.extend(sandbox_expect(call_description, function, expected));
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge()),
        contracts: vec![make_contract_source(CONTRACT, &state_maps_contract())],
        steps,
    }));
}

fn register_failure_sandbox(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    call_description: &str,
    expected: &str,
) {
    let mut steps = deploy_and_drain();
    steps.push(TestStep::SandboxCall {
        description: call_description.to_string(),
        contract_key: CONTRACT.to_string(),
        function: function.to_string(),
        params: "".to_string(),
    });
    // The sandbox call is the expected failure target; verify it so the
    // Failure-expecting outcome machinery marks the test verified.
    steps.push(TestStep::Verify {
        description: format!("{} must fail", call_description),
        assertion: Assertion::TxFailure {
            error_contains: Some(expected.into()),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        )
        .with_tags(TestTags::new().edge().security()),
        contracts: vec![make_contract_source(CONTRACT, &state_maps_contract())],
        steps,
    }));
}

#[cfg(test)]
mod compile_tests {
    use crate::testing::vm_exec::execute_lang_with_params;

    fn run_body(body: &str) -> Result<String, String> {
        execute_lang_with_params(body, "0:u64")
            .map(|v| format!("{:?}", v))
            .map_err(|e| format!("{e:?}"))
    }

    #[test]
    fn uint49_and_ascii_one_share_map_slot() {
        let out = run_body(r#"memory_put(49 as u64, "from_uint"); return memory_get("1")"#)
            .expect("uint49 put/get");
        assert!(
            out.contains("102") && out.contains("117"),
            "expected collision at normalized key 0x31, got {out}"
        );
    }

    #[test]
    fn uint1_and_ascii_one_are_distinct_keys() {
        let out = run_body(r#"memory_put(1 as u64, "u"); return memory_get("1")"#)
            .expect("uint1 vs str1");
        assert!(
            out.contains("Nil") || out == "\"\"",
            "expected nil/empty for distinct keys, got {out}"
        );
    }
}

pub fn register(registry: &mut TestRegistry) {
    register_success_case(
        registry,
        "OP.MAPS.4",
        "MPUT memory put/get roundtrip",
        "memory_put then memory_get returns the stored bytes value",
        "mem_put_get_roundtrip",
        "memory_put/get roundtrip",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.7",
        "MTAKE clears memory slot",
        "memory_take returns value and leaves memory_get nil",
        "mem_take_clears",
        "memory_take clears key",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.8",
        "GPUT/GGET u64 roundtrip",
        "global_put stores u64 and global_get reads it back",
        "global_put_get_u64",
        "global u64 roundtrip",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.9",
        "SPUT/SGET status roundtrip",
        "status_put stores u64 and status_get reads it back",
        "status_put_get_roundtrip",
        "status roundtrip",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.19",
        "MPUT overwrite",
        "Second memory_put on same key replaces the value",
        "mem_overwrite",
        "memory overwrite",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.20",
        "Memory key uint49 collides with bytes \"1\"",
        "uint key 49 normalizes to 0x31, same slot as ASCII \"1\"",
        "key_collision_u49_str1",
        "uint49 vs string 1 collision",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.21",
        "Memory key uint1 distinct from bytes \"1\"",
        "uint key 1 (0x01) must not alias ASCII \"1\" (0x31)",
        "key_no_collision_u1_str1",
        "uint1 vs string 1 isolation",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.22",
        "Memory key uint1 collides with byte 0x01",
        "uint key 1 and bytes key 0x01 normalize to the same slot",
        "key_collision_u1_byte01",
        "uint1 vs byte 0x01 collision",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.23",
        "Global key uint49 collides with bytes \"1\"",
        "global_put with uint key 49 shares slot with global_get(\"1\")",
        "global_key_collision_u49_str1",
        "global uint49 vs string 1 collision",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.24",
        "Memory/global/status/storage namespace isolation",
        "Same string key in four namespaces keeps independent values",
        "namespace_isolation",
        "cross-namespace isolation",
        "5",
    );

    register_success_case(
        registry,
        "OP.MAPS.25",
        "Missing memory key returns nil",
        "memory_get on absent key returns nil",
        "mem_missing_key",
        "missing memory key",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.26",
        "Missing global key returns nil",
        "global_get on absent key returns nil",
        "global_missing_key",
        "missing global key",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.27",
        "Missing status key returns nil",
        "status_get on absent key returns nil",
        "status_missing_key",
        "missing status key",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.28",
        "Storage bytes key 0x01 vs string \"1\"",
        "storage_load uses raw bytes keys without uint/string aliasing",
        "storage_key_byte01_vs_str1",
        "storage key byte01 vs str1",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.29",
        "Missing storage key returns nil",
        "storage_load on absent key returns nil",
        "storage_missing_key",
        "missing storage key",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.30",
        "Storage new/edit roundtrip",
        "storage_new then storage_load returns persisted bytes",
        "storage_roundtrip",
        "storage roundtrip",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.31",
        "GPUT/GGET bytes scalar roundtrip",
        "global_put accepts bytes scalar values",
        "global_put_get_bytes",
        "global bytes roundtrip",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.32",
        "GPUT overwrite",
        "Second global_put replaces prior u64 value",
        "global_overwrite",
        "global overwrite",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.33",
        "SPUT overwrite",
        "Second status_put replaces prior u64 value",
        "status_overwrite",
        "status overwrite",
        "1",
    );

    register_success_case(
        registry,
        "OP.MAPS.34",
        "SDEL missing key is tolerated",
        "storage_del on absent key does not abort",
        "storage_del_missing",
        "storage_del missing key",
        "1",
    );

    register_failure_sandbox(
        registry,
        "OP.MAPS.35",
        "MPUT rejects empty key",
        "memory_put with empty bytes key must fail",
        "err_empty_key_memory",
        "memory_put empty key",
        "MemoryError(425)",
    );

    register_failure_sandbox(
        registry,
        "OP.MAPS.36",
        "GPUT rejects empty key",
        "global_put with empty bytes key must fail",
        "err_empty_key_global",
        "global_put empty key",
        "GlobalError(426)",
    );

    register_failure_sandbox(
        registry,
        "OP.MAPS.37",
        "SPUT rejects empty key",
        "status_put with empty bytes key must fail",
        "err_empty_key_status",
        "status_put empty key",
        "StorageKeyInvalid(552)",
    );

    register_failure_sandbox(
        registry,
        "OP.MAPS.38",
        "MPUT rejects list value",
        "memory_put with composite list value must fail at runtime",
        "err_list_value_memory",
        "memory_put list value",
        "MemoryError(425)",
    );
}
