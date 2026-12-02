use crate::testing::*;

const CONTRACT: &str = "RawMiscTest";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &raw_misc_contract())]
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

pub fn register(registry: &mut TestRegistry) {
    returns_case(
        registry,
        "1.23.1",
        "RawMisc: PNIL pushes a nil value",
        "TNIL on the pushed nil selects the true branch",
        "op_pnil_isnil",
        "0:u64",
        "1",
    );
    returns_case(
        registry,
        "1.23.2",
        "RawMisc: PNBUF pushes an empty buffer",
        "SIZE of the pushed empty buffer is 0",
        "op_pnbuf_size",
        "0:u64",
        "0",
    );
    returns_case(
        registry,
        "1.23.3",
        "RawMisc: PTRUE pushes Bool true",
        "The pushed Bool selects the true branch",
        "op_ptrue",
        "0:u64",
        "1",
    );
    returns_case(
        registry,
        "1.23.4",
        "RawMisc: PFALSE pushes Bool false",
        "The pushed Bool selects the false branch",
        "op_pfalse",
        "0:u64",
        "0",
    );
    returns_case(
        registry,
        "1.23.5",
        "RawMisc: EQ on two Bools",
        "true == true holds for content equality on Bools",
        "op_bool_eq",
        "0:u64",
        "1",
    );
    returns_case(
        registry,
        "1.23.6",
        "RawMisc: NEQ on differing Bools",
        "true != false holds",
        "op_bool_neq",
        "0:u64",
        "1",
    );
    returns_case(
        registry,
        "1.23.7",
        "RawMisc: JOIN of three empty buffers",
        "JOIN 3 produces an empty buffer (size 0)",
        "op_join3_empty",
        "0:u64",
        "0",
    );
    returns_case(
        registry,
        "1.23.8",
        "RawMisc: REV 2 swaps the top two",
        "After the reversal the original second operand is on top",
        "op_rev2",
        "7:u64,9:u64",
        "7",
    );
    returns_case(
        registry,
        "1.23.9",
        "RawMisc: REV 4 reverses four operands",
        "The bottom of the reversed window lands on top",
        "op_rev4",
        "1:u64,2:u64,3:u64,4:u64",
        "1",
    );
    returns_case(
        registry,
        "1.23.10",
        "RawMisc: XLG not-equal on differing operands",
        "5 != 7 selects the true branch",
        "op_xlg_ne_true",
        "5:u64,7:u64",
        "1",
    );
    returns_case(
        registry,
        "1.23.11",
        "RawMisc: XLG not-equal on equal operands",
        "7 != 7 selects the false branch",
        "op_xlg_ne_false",
        "7:u64,7:u64",
        "0",
    );
    returns_case(
        registry,
        "1.23.12",
        "RawMisc: CHOOSE accepts a uint condition",
        "A non-zero uint condition is truthy and picks the yes branch",
        "op_choose_uint_cond",
        "7:u64,9:u64",
        "9",
    );
    returns_case(
        registry,
        "1.23.13",
        "RawMisc: NOT on a uint is truthiness negation",
        "NOT on a non-zero uint yields false",
        "op_not_uint",
        "7:u64",
        "0",
    );
    returns_case(
        registry,
        "1.23.14",
        "RawMisc: type_id numbering for the uint widths",
        "U8 2, U16 3, U32 4, U64 5, U128 6",
        "tid_uints",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.23.15",
        "RawMisc: type_id numbering for non-uint types",
        "Nil 0, Bool 1, Bytes 8, Address 9, Tuple 13, Compo 14 (list and map share it)",
        "tid_others",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.23.16",
        "RawMisc: choose truthiness and mixed-width branches",
        "choose(5,..) picks yes, choose(0,..) picks no, widths follow the picked branch",
        "choose_fitsh",
        "",
        "1",
    );
    returns_case(
        registry,
        "1.23.17",
        "RawMisc: logical not through fitsh",
        "!5 is false and !0 is true",
        "not_fitsh",
        "",
        "1",
    );
}
