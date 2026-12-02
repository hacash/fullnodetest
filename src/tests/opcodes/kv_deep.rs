use crate::testing::*;

const CONTRACT: &str = "KvDeepTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &kv_deep_contract())]
}

fn deploy_steps() -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: CONTRACT.to_string(),
            description: format!("Deploy {}", CONTRACT),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment transaction".to_string(),
        },
    ]
}

fn returns_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    params: &str,
    expected: &str,
) {
    let mut steps = deploy_steps();
    steps.push(TestStep::SandboxCall {
        description: format!("Call {}({})", function, params),
        contract_key: CONTRACT.to_string(),
        function: function.to_string(),
        params: params.to_string(),
    });
    steps.push(TestStep::Verify {
        description: format!("Verify {} returned {}", function, expected),
        assertion: Assertion::ReturnEquals {
            expected: expected.to_string(),
        },
    });
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: contract(),
        steps,
    }));
}

fn reverts_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    function: &str,
    params: &str,
    error_contains: &str,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        )
        .with_tags(TestTags::new().edge()),
        contracts: contract(),
        steps: vec![
            TestStep::DeployContract {
                contract_name: CONTRACT.to_string(),
                description: format!("Deploy {}", CONTRACT),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: format!("Call {}({})", function, params),
                contract_key: CONTRACT.to_string(),
                function: function.to_string(),
                params: params.to_string(),
            },
            TestStep::Verify {
                description: format!("Verify {} reverts with the pinned fault", function),
                assertion: Assertion::TxFailure {
                    error_contains: Some(error_contains.to_string()),
                },
            },
        ],
    }));
}

pub fn register(registry: &mut TestRegistry) {
    returns_case(
        registry,
        "1.17.1",
        "KvDeep: uint global keys collapse across widths",
        "U8(1) and U64(1) share one minimal-width big-endian slot",
        "gkey_width_collision",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.2",
        "KvDeep: uint key equals the bytes key with the same bytes",
        "U8(97) and \"a\" ([0x61]) land in the same slot",
        "gkey_bytes_uint_same_slot",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.3",
        "KvDeep: global nil put deletes",
        "GPUT of nil removes the key and the next read is nil",
        "gdel_nil",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.4",
        "KvDeep: global overwrite with 40 entries",
        "Overwriting a present key succeeds even with the map full",
        "gcap_overwrite_ok",
        "",
        "1",
    );

    returns_case(
        registry,
        "1.17.5",
        "KvDeep: memory_once puts if absent",
        "MONCE stores the value and a later MGET reads it",
        "monce_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.6",
        "KvDeep: memory_take returns and deletes",
        "MTAKE hands out the value and empties the slot",
        "mtake_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.7",
        "KvDeep: memory overwrite with 24 entries",
        "Overwriting a present key succeeds with the map full",
        "mcap_overwrite_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.8",
        "KvDeep: memory nil put deletes",
        "MPUT of nil removes the key",
        "mdel_nil",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.9",
        "KvDeep: memory_patch rewrites bytes",
        "The (offset, delete_len, insert) patch swaps the first byte",
        "mpatch_ok",
        "",
        "1",
    );

    returns_case(
        registry,
        "1.17.10",
        "KvDeep: status put/get roundtrip",
        "SPUT then SGET inside one call",
        "status_roundtrip",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.11",
        "KvDeep: status nil put deletes",
        "SPUT of nil removes the status key",
        "status_del_nil",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.12",
        "KvDeep: status payload exactly at the 128-byte cap",
        "Two 64-byte (key + value) entries sum to the whole budget",
        "status_payload_at_cap",
        "",
        "1",
    );

    returns_case(
        registry,
        "1.17.13",
        "KvDeep: storage_new then storage_load",
        "A rented key created and read inside one call",
        "snew_load_roundtrip",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.14",
        "KvDeep: storage_rent and storage_recv extend credits",
        "SRENT and SRECV succeed on a live key (the 30000-period max success needs more gas than the chain budget allows and is documented as unreachable)",
        "srent_recv_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.15",
        "KvDeep: storage_edit replaces the value",
        "SEDIT over an existing rented key",
        "sedit_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.16",
        "KvDeep: storage_stat on an absent key is nil",
        "SSTAT reports nil for unknown keys",
        "sstat_absent",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.17.17",
        "KvDeep: storage_patch rewrites bytes",
        "SPATCH applies the (offset, delete_len, insert) patch",
        "spatch_ok",
        "",
        "1",
    );

    reverts_case(
        registry,
        "1.17.18",
        "KvDeep: global Bool key faults",
        "GPUT rejects Bool keys",
        "gkey_bool",
        "",
        "GlobalError",
    );
    reverts_case(
        registry,
        "1.17.19",
        "KvDeep: global nil key faults",
        "GPUT rejects nil keys (nil is only a value: the delete sentinel)",
        "gkey_nil",
        "",
        "GlobalError",
    );
    reverts_case(
        registry,
        "1.17.20",
        "KvDeep: global empty bytes key faults",
        "GPUT rejects empty keys",
        "gkey_empty",
        "",
        "GlobalError",
    );
    reverts_case(
        registry,
        "1.17.21",
        "KvDeep: global 129-byte key faults",
        "Key cap is 128 bytes; pins the exact message",
        "gkey_too_long",
        "",
        "key too long, max 128 bytes but got 129",
    );
    reverts_case(
        registry,
        "1.17.22",
        "KvDeep: global container value faults",
        "GPUT values must be scalars",
        "gval_compo",
        "",
        "GlobalError",
    );
    reverts_case(
        registry,
        "1.17.23",
        "KvDeep: 41st global key exceeds the cap",
        "The volatile global map holds at most 40 entries",
        "gcap_over",
        "",
        "OutOfGlobal",
    );

    reverts_case(
        registry,
        "1.17.24",
        "KvDeep: memory_once twice faults",
        "MONCE pins the already-initialized message",
        "monce_twice",
        "",
        "memory_once key already initialized",
    );
    reverts_case(
        registry,
        "1.17.25",
        "KvDeep: memory_take on a missing key faults",
        "MTAKE faults where MGET returns nil",
        "mtake_missing",
        "",
        "memory take value not found",
    );
    reverts_case(
        registry,
        "1.17.26",
        "KvDeep: memory Bool key faults",
        "MPUT rejects Bool keys",
        "mkey_bool",
        "",
        "MemoryError",
    );
    reverts_case(
        registry,
        "1.17.27",
        "KvDeep: memory nil key faults",
        "MPUT rejects nil keys",
        "mkey_nil",
        "",
        "MemoryError",
    );
    reverts_case(
        registry,
        "1.17.28",
        "KvDeep: memory empty bytes key faults",
        "MPUT rejects empty keys",
        "mkey_empty",
        "",
        "MemoryError",
    );
    reverts_case(
        registry,
        "1.17.29",
        "KvDeep: memory 129-byte key faults",
        "Key cap is 128 bytes; pins the exact message",
        "mkey_too_long",
        "",
        "key too long, max 128 bytes but got 129",
    );
    reverts_case(
        registry,
        "1.17.30",
        "KvDeep: 25th memory key exceeds the cap",
        "The per-contract memory map holds at most 24 entries",
        "mcap_over",
        "",
        "OutOfMemory",
    );
    reverts_case(
        registry,
        "1.17.31",
        "KvDeep: memory_patch expected mismatch",
        "The stored bytes do not match the expected snapshot",
        "mpatch_mismatch",
        "",
        "memory patch expected mismatch",
    );
    reverts_case(
        registry,
        "1.17.32",
        "KvDeep: memory_patch on a missing key",
        "Patching an absent key faults",
        "mpatch_missing_key",
        "",
        "memory patch key not found",
    );
    reverts_case(
        registry,
        "1.17.33",
        "KvDeep: memory_patch non-bytes expected",
        "The expected snapshot must be bytes",
        "mpatch_expected_nonbytes",
        "",
        "memory patch expected must be bytes",
    );
    reverts_case(
        registry,
        "1.17.34",
        "KvDeep: memory_patch non-bytes stored value",
        "Only bytes values can be patched",
        "mpatch_value_nonbytes",
        "",
        "memory patch value must be bytes",
    );
    reverts_case(
        registry,
        "1.17.35",
        "KvDeep: patches list not a multiple of 3",
        "patches() requires (offset, delete_len, insert) triples",
        "patches_len_not_mult3",
        "",
        "not a multiple of 3",
    );
    reverts_case(
        registry,
        "1.17.36",
        "KvDeep: patches with overlapping offsets",
        "patches() requires strictly increasing, non-overlapping offsets",
        "patches_overlap",
        "",
        "strictly increasing and non-overlapping",
    );

    reverts_case(
        registry,
        "1.17.37",
        "KvDeep: status 129-byte key faults",
        "Status keys cap at 128 bytes with their own message",
        "status_key_too_long",
        "",
        "status key too long, max 128 bytes but got 129",
    );
    reverts_case(
        registry,
        "1.17.38",
        "KvDeep: status payload over the 128-byte cap",
        "The third 64-byte entry pushes the whole map past the budget",
        "status_payload_over",
        "",
        "status payload too large",
    );

    reverts_case(
        registry,
        "1.17.39",
        "KvDeep: storage_new period 0 faults",
        "Rent periods start at 1",
        "snew_period_zero",
        "",
        "period min is 1",
    );
    reverts_case(
        registry,
        "1.17.40",
        "KvDeep: storage_new period 30001 faults",
        "Rent periods cap at 30000; pins the exact message",
        "snew_period_over",
        "",
        "period value max is 30000 but got 30001",
    );
    reverts_case(
        registry,
        "1.17.41",
        "KvDeep: storage_new on an existing key faults",
        "SNEW cannot recreate a live key",
        "snew_key_exists",
        "",
        "StorageKeyExists",
    );
    reverts_case(
        registry,
        "1.17.42",
        "KvDeep: storage_new with nil value faults",
        "Rented storage cannot hold nil",
        "snew_nil_value",
        "",
        "StorageNilNotAllowed",
    );
    reverts_case(
        registry,
        "1.17.43",
        "KvDeep: storage 129-byte key faults",
        "Storage keys cap at 128 bytes with their own message",
        "storage_key_too_long",
        "",
        "storage key too long, max 128 bytes but got 129",
    );
    reverts_case(
        registry,
        "1.17.44",
        "KvDeep: storage_edit on a missing key faults",
        "SEDIT requires an existing rented key",
        "sedit_missing",
        "",
        "StorageKeyNotFind",
    );
    reverts_case(
        registry,
        "1.17.45",
        "KvDeep: storage_rent on a missing key faults",
        "SRENT requires an existing rented key",
        "srent_missing",
        "",
        "StorageKeyNotFind",
    );
    reverts_case(
        registry,
        "1.17.46",
        "KvDeep: storage_recv on a missing key faults",
        "SRECV requires an existing rented key",
        "srecv_missing",
        "",
        "StorageKeyNotFind",
    );
    reverts_case(
        registry,
        "1.17.47",
        "KvDeep: storage_patch expected mismatch",
        "SPATCH refuses to apply when the snapshot differs",
        "spatch_mismatch",
        "",
        "StoragePatchExpected",
    );
}
