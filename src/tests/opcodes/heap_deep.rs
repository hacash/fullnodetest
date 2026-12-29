use crate::testing::*;

const CONTRACT: &str = "HeapDeepTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &heap_deep_contract())]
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
        "1.19.1",
        "HeapDeep: u8 typed read roundtrip",
        "Mark 5 = uty 0 (u8), seg 5 reads back the written byte",
        "heap_read_u8_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.19.2",
        "HeapDeep: u16 typed read roundtrip",
        "Mark 69 = uty 1 (u16), seg 5 reads two bytes at offset 10",
        "heap_read_u16_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.19.3",
        "HeapDeep: u32 typed read roundtrip",
        "Mark 133 = uty 2 (u32), seg 5 reads four bytes at offset 20",
        "heap_read_u32_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.19.4",
        "HeapDeep: u128 read via the long form",
        "heap_read_uint_long(128, 0) builds mark 0x8000: uty 4, seg 0",
        "heap_read_u128_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.19.5",
        "HeapDeep: last byte of a segment is readable",
        "A 1-byte read at offset 255 ends exactly at the boundary",
        "heap_read_last_byte_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.19.6",
        "HeapDeep: grow accumulates across calls",
        "16 + 8 segments = 6144 bytes and the top bytes round-trip (the full 64-segment heap needs ~15k resource gas, beyond the chain's 6100-unit execution budget, and is documented as unreachable)",
        "heap_multi_grow_ok",
        "",
        "1",
    );
    reverts_case(
        registry,
        "1.19.7",
        "HeapDeep: long read with invalid uint type",
        "Long marks with uty 5..7 pin the uint-type message",
        "heap_read_ulong_bad_uty",
        "",
        "uint type 5 not supported",
    );
    reverts_case(
        registry,
        "1.19.8",
        "HeapDeep: heap_read length must be uint",
        "The window length is extracted as u16; bytes operands fault",
        "heap_read_len_non_uint",
        "",
        r#"CastParamFail(502): cannot cast type "\"ab\"" to u16"#,
    );
    reverts_case(
        registry,
        "1.19.9",
        "HeapDeep: non-scalar heap write faults",
        "heap_write_x extracts bytes from scalars only",
        "heap_write_non_scalar",
        "",
        "HeapError",
    );
}
