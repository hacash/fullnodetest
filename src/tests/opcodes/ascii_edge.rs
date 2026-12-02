use crate::testing::*;

const CONTRACT: &str = "AsciiEdgeTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &ascii_edge_contract())]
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
        "1.22.1",
        "Ascii: validate accepts a decimal body",
        "errno 0 with the payload echoed",
        "validate_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.2",
        "Ascii: validate rejects an off-class char",
        "A letter inside a decimal body answers errno 2 with an empty payload",
        "validate_invalid_char",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.3",
        "Ascii: validate transforms to upper",
        "Class lower + flag 16 passes abc and echoes ABC",
        "validate_to_upper",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.4",
        "Ascii: validate trims outer whitespace",
        "Flag 1 trims ' 42 ' down to 42 before the class pass",
        "validate_trim",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.5",
        "Ascii: validate allows empty with flag 2",
        "An empty body answers errno 0 when allowed",
        "validate_empty_allow",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.6",
        "Ascii: validate rejects empty without flag 2",
        "An empty body answers errno 3 by default",
        "validate_empty_reject",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.7",
        "Ascii: dash as empty with flag 4",
        "A lone dash answers errno 0 when dash-as-empty is enabled",
        "validate_dash_allow",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.8",
        "Ascii: dash is off-class without flag 4",
        "A lone dash answers errno 2 by default",
        "validate_dash_reject",
        "",
        "1",
    );

    returns_case(
        registry,
        "1.22.9",
        "Ascii: dec unit plain digits",
        "No mask: 12345 parses to 12345",
        "dec_unit_plain",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.10",
        "Ascii: k suffix multiplies by 1e3",
        "Mask 2: 5k parses to 5000",
        "dec_unit_k",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.11",
        "Ascii: k suffix upper-case with case folding",
        "Flag 8: 5K parses to 5000",
        "dec_unit_k_upper",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.12",
        "Ascii: h suffix multiplies by 100",
        "Mask 1: 3h parses to 300",
        "dec_unit_h",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.13",
        "Ascii: dec unit trims whitespace",
        "Flag 1: ' 99 ' parses to 99",
        "dec_unit_trim",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.14",
        "Ascii: dec unit trailing junk is a format error",
        "12x answers errno 1 with value 0",
        "dec_unit_format_err",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.15",
        "Ascii: dec unit rejects empty without flag 2",
        "An empty body answers errno 3",
        "dec_unit_empty_reject",
        "",
        "1",
    );

    returns_case(
        registry,
        "1.22.16",
        "Ascii: hex lower echoes lowercase hex",
        "ABC123 lowers to abc123 with errno 0",
        "hex_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.17",
        "Ascii: hex odd length answers errno 6",
        "A 3-byte hex body is rejected as odd",
        "hex_odd_len",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.18",
        "Ascii: hex non-hex char answers errno 2",
        "G is not a hex digit",
        "hex_invalid_char",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.19",
        "Ascii: base58 valid body echoes itself",
        "rStUVw contains only base58 characters",
        "base58_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.20",
        "Ascii: base58 rejects the excluded zero digit",
        "0 is not in the base58 alphabet: errno 2",
        "base58_invalid_char",
        "",
        "1",
    );

    returns_case(
        registry,
        "1.22.21",
        "Ascii: flat kv parses two pairs",
        "[a=1&b=2] yields the map a=1, b=2",
        "kv_ok",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.22",
        "Ascii: flat kv lower-cases keys with flag 16",
        "[A=1] stores the key as a",
        "kv_lower_keys",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.23",
        "Ascii: flat kv missing close is a format error",
        "[a=1 without the close byte answers errno 1",
        "kv_format_err",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.24",
        "Ascii: flat kv duplicate key answers errno 4",
        "[a=1&a=2] rejects the repeated key",
        "kv_dup_key",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.25",
        "Ascii: flat kv empty doc rejected by default",
        "[] answers errno 3 without flag 4",
        "kv_empty_doc_reject",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.22.26",
        "Ascii: flat kv empty doc allowed with flag 4",
        "[] answers errno 0 with an empty map",
        "kv_empty_doc_allow",
        "",
        "1",
    );

    reverts_case(
        registry,
        "1.22.27",
        "Ascii: dec unit mask with unknown bits faults",
        "Bit 5 is not a valid unit mask",
        "dec_unit_unknown_mask",
        "",
        "unknown bits",
    );
    reverts_case(
        registry,
        "1.22.28",
        "Ascii: flat kv zero delimiter faults",
        "Delimiters must be non-zero bytes",
        "kv_zero_delim",
        "",
        "delimiters must be non-zero bytes",
    );
    reverts_case(
        registry,
        "1.22.29",
        "Ascii: flat kv duplicate delimiters fault",
        "open == close is rejected",
        "kv_same_delim",
        "",
        "must be distinct",
    );
    reverts_case(
        registry,
        "1.22.30",
        "Ascii: flat kv delimiter matching a class faults",
        "Open delimiter '1' collides with the decimal key class",
        "kv_delim_in_class",
        "",
        "must not match key or value class",
    );
}
