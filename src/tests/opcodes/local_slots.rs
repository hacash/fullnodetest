use crate::testing::*;

const CONTRACT: &str = "LocalRawTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &local_raw_contract())]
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
        "1.18.1",
        "Local: ALLOC to exactly the 256-slot limit",
        "1 param + ALLOC 255 fills the frame exactly and the value survives",
        "op_alloc_255_ok",
        "7:u64",
        "9",
    );
    returns_case(
        registry,
        "1.18.2",
        "Local: PUTX then GET roundtrip",
        "PUTX pops value then idx (idx sits below the value on the stack)",
        "op_putx_roundtrip",
        "7:u64",
        "7",
    );
    returns_case(
        registry,
        "1.18.3",
        "Local: GETX replaces the top idx with the slot value",
        "GETX peeks the idx and swaps in locals[idx]",
        "op_getx",
        "7:u64",
        "7",
    );
    returns_case(
        registry,
        "1.18.4",
        "Local: XOP add in place",
        "XOP mark 0: local[0] += rhs",
        "op_xop_add",
        "3:u64,5:u64",
        "8",
    );
    returns_case(
        registry,
        "1.18.5",
        "Local: XOP sub in place",
        "XOP mark 64: local[0] -= rhs",
        "op_xop_sub",
        "10:u64,5:u64",
        "5",
    );
    returns_case(
        registry,
        "1.18.6",
        "Local: XOP mul in place",
        "XOP mark 128: local[0] *= rhs",
        "op_xop_mul",
        "6:u64,5:u64",
        "30",
    );
    returns_case(
        registry,
        "1.18.7",
        "Local: XOP div in place",
        "XOP mark 192: local[0] /= rhs",
        "op_xop_div",
        "20:u64,5:u64",
        "4",
    );
    returns_case(
        registry,
        "1.18.8",
        "Local: XLG and is logical truthiness",
        "XLG mark 0: local[0] AND rhs yields a Bool; a truthy uint selects 1",
        "op_xlg_and_true",
        "12:u64",
        "1",
    );
    returns_case(
        registry,
        "1.18.9",
        "Local: XLG or is logical truthiness",
        "XLG mark 32: local[0] OR rhs yields a Bool; a truthy uint selects 1",
        "op_xlg_or_true",
        "12:u64",
        "1",
    );
    returns_case(
        registry,
        "1.18.10",
        "Local: XLG eq flag",
        "XLG mark 64: a == a selects the true branch",
        "op_xlg_eq_flag",
        "7:u64",
        "1",
    );
    returns_case(
        registry,
        "1.18.11",
        "Local: XLG ge flag",
        "XLG mark 160: a >= a selects the true branch",
        "op_xlg_ge_flag",
        "7:u64",
        "1",
    );
    returns_case(
        registry,
        "1.18.12",
        "Local: XLG lt flag",
        "XLG mark 192: a < a selects the false branch",
        "op_xlg_lt_flag",
        "7:u64",
        "0",
    );
    returns_case(
        registry,
        "1.18.13",
        "Local: XLG le flag",
        "XLG mark 224: a <= a selects the true branch",
        "op_xlg_le_flag",
        "7:u64",
        "1",
    );
    returns_case(
        registry,
        "1.18.14",
        "Local: fixed GET0..GET3 opcodes",
        "The fixed-slot loads sum three params",
        "op_get_fixed3",
        "1:u64,2:u64,3:u64",
        "6",
    );

    reverts_case(
        registry,
        "1.18.15",
        "Local: GET past the allocation faults",
        "Slots are never auto-grown (1 param = 1 slot, GET 1 faults)",
        "op_get_beyond",
        "7:u64",
        "OutOfStack",
    );
    reverts_case(
        registry,
        "1.18.16",
        "Local: uninitialized slot read fails the declared output cast",
        "An allocated-but-unwritten slot is nil and nil cannot cast to u64",
        "op_get_uninit_rettype",
        "7:u64",
        "check output failed",
    );
    reverts_case(
        registry,
        "1.18.17",
        "Local: ALLOC past the 256-slot limit faults",
        "The second ALLOC pushes the frame over the cap",
        "op_alloc_overflow",
        "7:u64",
        "OutOfStack",
    );
    reverts_case(
        registry,
        "1.18.18",
        "Local: GETX on an unallocated slot faults",
        "GETX enforces the same allocation bounds as GET",
        "op_getx_unallocated",
        "7:u64",
        "OutOfStack",
    );
    reverts_case(
        registry,
        "1.18.19",
        "Local: PUTX to an unallocated slot faults",
        "PUTX never auto-grows the locals frame",
        "op_putx_unallocated",
        "7:u64",
        "OutOfStack",
    );
    reverts_case(
        registry,
        "1.18.20",
        "Local: XOP sub underflow faults",
        "2 - 5 fails the checked in-place subtraction",
        "op_xop_sub_underflow",
        "2:u64,5:u64",
        "arithmetic sub check failed",
    );
    reverts_case(
        registry,
        "1.18.21",
        "Local: XOP div by zero faults",
        "In-place division by zero pins the arithmetic message",
        "op_xop_div_zero",
        "5:u64,0:u64",
        "arithmetic div check failed",
    );
    reverts_case(
        registry,
        "1.18.22",
        "Local: XOP keeps the u8 slot width",
        "250 + 10 overflows the u8 slot's own width in place",
        "op_xop_u8_overflow",
        "250:u8,10:u8",
        "arithmetic add check failed",
    );
    reverts_case(
        registry,
        "1.18.23",
        "Local: XLG ordered compare on bytes faults",
        "Gt/Ge/Lt/Le only support uint operands",
        "op_xlg_ordered_bytes",
        "0x6162:bytes",
        "ordered compare only supports uint operands",
    );
    returns_case(
        registry,
        "1.18.24",
        "Local: XLG and on zero is false",
        "A zero slot AND zero rhs selects the false branch",
        "op_xlg_and_false",
        "0:u64",
        "0",
    );
    returns_case(
        registry,
        "1.18.25",
        "Local: XLG or on zero is false",
        "A zero slot OR zero rhs selects the false branch",
        "op_xlg_or_false",
        "0:u64",
        "0",
    );
}
