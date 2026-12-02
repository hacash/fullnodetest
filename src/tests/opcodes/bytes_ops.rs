use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.9",
            "CAT byte concatenation",
            "Test byte concatenation a ++ b",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BytesTest", &bytes_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesTest".to_string(),
                description: "Deploy byte test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_concat() which concatenates the literals hello ++ world"
                    .to_string(),
                contract_key: "BytesTest".to_string(),
                function: "test_concat".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify the sandbox call succeeded".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify concatenation keeps both operands in order: hello ++ world"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "helloworld".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.15",
            "SIZE get byte size",
            "Test size(bytes) gets length",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BytesTest", &bytes_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesTest".to_string(),
                description: "Deploy byte test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_size_fixed() returns size(hello)=5".to_string(),
                contract_key: "BytesTest".to_string(),
                function: "test_size_fixed".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify size(hello) = 5".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.13",
            "LEFT left slice",
            "Test buf_left(n, data) slices left n bytes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BytesTest", &bytes_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesTest".to_string(),
                description: "Deploy byte test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_left() = buf_left(3, hello)".to_string(),
                contract_key: "BytesTest".to_string(),
                function: "test_left".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify buf_left(3, hello) = hel".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify the left slice keeps the first 3 bytes: hel".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "hel".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.14",
            "RIGHT right slice",
            "Test buf_right(n, data) slices right n bytes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("BytesTest", &bytes_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesTest".to_string(),
                description: "Deploy byte test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_right() = buf_right(2, hello)".to_string(),
                contract_key: "BytesTest".to_string(),
                function: "test_right".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify buf_right(2, hello) = lo".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify the right slice keeps the last 2 bytes: lo".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "lo".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.16",
            "buf_cut slice",
            "Test buf_cut(buf, start, len) slices",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "BytesExtendedTest",
            &bytes_extended_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesExtendedTest".to_string(),
                description: "Deploy bytes extended contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_buf_cut() = buf_cut(hello, 1, 3)".to_string(),
                contract_key: "BytesExtendedTest".to_string(),
                function: "test_buf_cut".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify buf_cut compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify buf_cut(hello, 1, 3) = ell".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "ell".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.17",
            "buf_left_drop",
            "Test buf_left_drop(n, buf) drops left n bytes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "BytesExtendedTest",
            &bytes_extended_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesExtendedTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_buf_left_drop() = buf_left_drop(2, hello)".to_string(),
                contract_key: "BytesExtendedTest".to_string(),
                function: "test_buf_left_drop".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify buf_left_drop compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify dropping 2 bytes from the left leaves llo".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "llo".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.18",
            "buf_right_drop",
            "Test buf_right_drop(n, buf) drops right n bytes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "BytesExtendedTest",
            &bytes_extended_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesExtendedTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_buf_right_drop() = buf_right_drop(2, hello)".to_string(),
                contract_key: "BytesExtendedTest".to_string(),
                function: "test_buf_right_drop".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify buf_right_drop compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify dropping 2 bytes from the right leaves hel".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "hel".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.5.19",
            "byte at index",
            "Test byte(buf, index) returns byte at index",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "BytesExtendedTest",
            &bytes_extended_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "BytesExtendedTest".to_string(),
                description: "Deploy contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_byte() = byte(ABC, 1)".to_string(),
                contract_key: "BytesExtendedTest".to_string(),
                function: "test_byte".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify byte() compiles and deploys".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify index 1 of ABC is byte 66 (B)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "66".to_string(),
                },
            },
        ],
    }));
}
