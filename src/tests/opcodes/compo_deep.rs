use crate::testing::*;

const CONTRACT: &str = "CompoDeepTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &compo_deep_contract())]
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
        "1.16.1",
        "CompoDeep: INSERT at idx == len appends",
        "INSERT onto an empty tail slot is the append-at-end boundary",
        "insert_at_end_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.16.2",
        "CompoDeep: list HASKEY out of range is false",
        "HASKEY never faults on out-of-range list indexes",
        "haskey_list_oor",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.16.3",
        "CompoDeep: map overwrite at the 128 cap",
        "Overwriting a present key succeeds even with 128 entries",
        "map_cap_overwrite_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.16.4",
        "CompoDeep: CLEAR empties in place",
        "CLEAR mutates the container and length drops to 0",
        "clear_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.16.5",
        "CompoDeep: CLONE breaks aliasing",
        "A clone mutates independently from its source list",
        "clone_alias_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.16.6",
        "CompoDeep: container content equality",
        "== on lists and maps is deep content equality, != sees differences",
        "eq_content_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.16.7",
        "CompoDeep: tuple with container item",
        "Tuples accept Compo items where lists reject them",
        "tuple_container_item_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.16.8",
        "CompoDeep: TLIST true on a list",
        "The raw TLIST probe flags a fresh list",
        "op_tlist_true",
        "0:u64",
        "1",
    );
    returns_case(
        registry,
        "1.16.9",
        "CompoDeep: TLIST false on a uint",
        "The raw TLIST probe rejects a u64 value",
        "op_tlist_false",
        "7:u64",
        "0",
    );
    returns_case(
        registry,
        "1.16.10",
        "CompoDeep: TMAP true on a map",
        "The raw TMAP probe flags a fresh map",
        "op_tmap_true",
        "0:u64",
        "1",
    );
    returns_case(
        registry,
        "1.16.11",
        "CompoDeep: TMAP false on a uint",
        "The raw TMAP probe rejects a u64 value",
        "op_tmap_false",
        "7:u64",
        "0",
    );
    returns_case(
        registry,
        "1.16.12",
        "CompoDeep: TLIST false on a tuple",
        "Tuples are neither list nor map for the type probes",
        "op_tlist_on_tuple",
        "1:u64",
        "0",
    );
    returns_case(
        registry,
        "1.16.13",
        "CompoDeep: TMAP false on a tuple",
        "Tuples are neither list nor map for the type probes",
        "op_tmap_on_tuple",
        "1:u64",
        "0",
    );

    reverts_case(
        registry,
        "1.16.14",
        "CompoDeep: INSERT past the end faults",
        "INSERT at idx == len + 1 overflows (idx == len succeeds)",
        "insert_past_end",
        "",
        "CompoOpOverflow",
    );
    reverts_case(
        registry,
        "1.16.15",
        "CompoDeep: REMOVE at idx == len faults",
        "REMOVE is off-by-one against INSERT: idx == len finds nothing",
        "remove_at_len",
        "",
        "CompoNoFindItem",
    );
    reverts_case(
        registry,
        "1.16.16",
        "CompoDeep: list ITEMGET at idx == len faults",
        "Reading one past the last element faults",
        "itemget_at_len",
        "",
        "CompoNoFindItem",
    );
    reverts_case(
        registry,
        "1.16.17",
        "CompoDeep: map ITEMGET missing key faults",
        "Missing map keys fault on read (HASKEY returns false instead)",
        "itemget_map_missing",
        "",
        "CompoNoFindItem",
    );
    reverts_case(
        registry,
        "1.16.18",
        "CompoDeep: KEYS on a list faults",
        "KEYS requires a map",
        "keys_on_list",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.19",
        "CompoDeep: VALUES on a list faults",
        "VALUES requires a map",
        "values_on_list",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.20",
        "CompoDeep: KEYS on a tuple faults",
        "KEYS requires a map (tuples included in the rejection)",
        "keys_on_tuple",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.21",
        "CompoDeep: MERGE with itself faults",
        "Self-merge through the same Rc is rejected before content math",
        "merge_self_alias",
        "",
        "CompoOpInvalid",
    );
    reverts_case(
        registry,
        "1.16.22",
        "CompoDeep: MERGE list from map faults",
        "Merging across container kinds is a type mismatch",
        "merge_list_from_map",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.23",
        "CompoDeep: MERGE duplicate map key faults",
        "merge pins the duplicate-key message",
        "merge_map_dup_key",
        "",
        "duplicate key in merge",
    );
    reverts_case(
        registry,
        "1.16.24",
        "CompoDeep: MERGE past the 128-item list cap",
        "Merge doubling reaches exactly 128; the next append faults",
        "merge_list_cap",
        "",
        "OutOfCompoLen",
    );
    reverts_case(
        registry,
        "1.16.25",
        "CompoDeep: map insert past the 128 cap",
        "A new key on a full 128-key map faults (overwrite succeeds)",
        "map_cap_insert",
        "",
        "OutOfCompoLen",
    );
    reverts_case(
        registry,
        "1.16.26",
        "CompoDeep: CLEAR on a scalar faults",
        "CLEAR requires a container",
        "clear_scalar",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.27",
        "CompoDeep: CLONE on a scalar faults",
        "CLONE requires a container",
        "clone_scalar",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.28",
        "CompoDeep: CLONE on a tuple faults",
        "CLONE requires a Compo (tuples are immutable)",
        "clone_tuple",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.29",
        "CompoDeep: TAKEFIRST on a map faults",
        "take_first/take_last are list-only",
        "take_first_map",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.30",
        "CompoDeep: LENGTH on a scalar faults",
        "LENGTH requires a container",
        "length_scalar",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.31",
        "CompoDeep: UNPACK of a map faults",
        "UNPACK passes the length check then fails on list access",
        "unpack_map",
        "",
        "CompoOpNotMatch",
    );
    reverts_case(
        registry,
        "1.16.32",
        "CompoDeep: UNPACK past the locals count",
        "UNPACK needs start + items local slots to exist",
        "unpack_locals_overflow",
        "9:u64",
        "OutOfStack",
    );
    reverts_case(
        registry,
        "1.16.33",
        "CompoDeep: 33-item tuple exceeds the cap",
        "Tuples cap at 32 items",
        "tuple_over_cap",
        "",
        "OutOfCompoLen",
    );
    reverts_case(
        registry,
        "1.16.34",
        "CompoDeep: empty bytes map key faults",
        "Map keys cannot be empty bytes",
        "map_key_empty",
        "",
        "CastBeKeyFail",
    );
    reverts_case(
        registry,
        "1.16.35",
        "CompoDeep: Bool map key faults",
        "Map keys cannot be Bool (raw INSERT with an EQ-produced Bool)",
        "op_map_key_bool",
        "0:u64",
        "CastBeKeyFail",
    );

    reverts_case(
        registry,
        "1.16.36",
        "CompoDeep: PACKLIST with count 0 faults",
        "Empty packs are rejected at runtime (constant zero counts are rejected at deploy)",
        "op_packlist_zero",
        "0:u64",
        "CompoPackError",
    );
    reverts_case(
        registry,
        "1.16.37",
        "CompoDeep: PACKMAP with an odd item count",
        "Three stack items cannot form whole key/value pairs",
        "op_packmap_odd",
        "0:u64",
        "CompoPackError",
    );
    reverts_case(
        registry,
        "1.16.38",
        "CompoDeep: PACKMAP duplicate key faults",
        "pack_map pins the duplicate-key message",
        "op_packmap_dup_key",
        "1:u64,2:u64,3:u64,4:u64",
        "duplicate key in pack_map",
    );
    reverts_case(
        registry,
        "1.16.39",
        "CompoDeep: PACKTUPLE with count 0 faults",
        "Empty packs are rejected at runtime",
        "op_packtuple_zero",
        "0:u64",
        "CompoPackError",
    );
    reverts_case(
        registry,
        "1.16.40",
        "CompoDeep: SIZE on a container faults",
        "SIZE only measures scalars (ItemNoSize)",
        "op_size_on_list",
        "0:u64",
        "ItemNoSize",
    );
}
