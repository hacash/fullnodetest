use crate::testing::*;

fn expect_reject(what: &str, error_contains: &str) -> TestStep {
    TestStep::Verify {
        description: format!("Verify rejection: {what}"),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    }
}

fn native_deep_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract NativeDeepTest {
    // --- Hash extended: each returns size for verification ---
    function external ircode test_keccak256(data: bytes) -> u64 {
        var h = keccak256(data)
        return size(h) as u64
    }

    function external ircode test_blake2s256(data: bytes) -> u64 {
        var h = blake2s256(data)
        return size(h) as u64
    }

    function external ircode test_blake2b256(data: bytes) -> u64 {
        var h = blake2b256(data)
        return size(h) as u64
    }

    // --- Hash consistency: 0 = all ok ---
    function external ircode hash_consistency_checks() -> u64 {
        var input = "hello"
        var h1 = sha2(input)
        var h2 = sha3(input)
        var h3 = keccak256(input)
        var h4 = blake2s256(input)
        var h5 = blake2b256(input)
        var h6 = ripemd160(input)
        if size(h1) != 32 { return 1 }
        if size(h2) != 32 { return 2 }
        if size(h3) != 32 { return 3 }
        if size(h4) != 32 { return 4 }
        if size(h5) != 32 { return 5 }
        if size(h6) != 20 { return 6 }
        // Different hash algos on same input should differ
        if h1 == h2 { return 100 }
        if h2 == h3 { return 101 }
        if h3 == h4 { return 102 }
        if h4 == h5 { return 103 }
        return 0
    }

    // --- verify_signature ---
    function external ircode test_verify_signature(msg: bytes, addr: address, sig: bytes) -> u64 {
        if verify_signature(sha2(msg), addr, sig) {
            return 1
        }
        return 0
    }

    // --- ASCII functions: 1 = non-nil result ---
    // ascii_parse_flat_kv now takes explicit delimiter/class/flag args:
    // (open, kv_sep, pair_sep, close, key_class, value_class, flags, doc).
    // The legacy fixtures pack the four delimiters big-endian in one u64
    // (`{=,}` -> 0x7B3D2C7D), so unpack them here. Classes/flags mirror the
    // live simple_semi_json_parser.fitsh caller (1, 1, 7).
    function external ircode test_ascii_parse_flat_kv(data: bytes, seps: u64) -> u64 {
        var result = ascii_parse_flat_kv(
            ((seps >> 56) & 255) as u8,
            ((seps >> 48) & 255) as u8,
            ((seps >> 40) & 255) as u8,
            ((seps >> 32) & 255) as u8,
            1 as u8,
            1 as u8,
            7 as u8,
            data
        )
        if result is nil { return 0 }
        return 1
    }

    function external ircode test_ascii_parse_flat_kv_len(data: bytes, seps: u64) -> u64 {
        var result = ascii_parse_flat_kv(
            ((seps >> 56) & 255) as u8,
            ((seps >> 48) & 255) as u8,
            ((seps >> 40) & 255) as u8,
            ((seps >> 32) & 255) as u8,
            1 as u8,
            1 as u8,
            7 as u8,
            data
        )
        if result is nil { return 0 }
        return length(result) as u64
    }

    // ascii_validate_transform now takes (class_id, flags, data); class 2 /
    // flags 15 mirror the live hacd_protocol_parser_optimized.fitsh caller.
    function external ircode test_ascii_validate_transform(data: bytes) -> u64 {
        var result = ascii_validate_transform(2 as u8, 15 as u8, data)
        if result is nil { return 0 }
        return 1
    }

    // ascii_u128_dec_unit now takes (unit_mask, flags, data); 31/15 mirror the
    // live hacd_protocol_parser_optimized.fitsh caller (ASCII_UNIT_ALL).
    function external ircode test_ascii_u128_dec_unit(data: bytes) -> u64 {
        var result = ascii_u128_dec_unit(31 as u8, 15 as u8, data)
        if result is nil { return 0 }
        return 1
    }

    function external ircode test_ascii_hex_lower(data: bytes) -> u64 {
        var result = ascii_hex_lower(data)
        if result is nil { return 0 }
        return 1
    }

    function external ircode test_ascii_base58(data: bytes) -> u64 {
        var result = ascii_base58_validate_or_echo(data)
        if result is nil { return 0 }
        return 1
    }

    // --- pack_asset ---
    function external ircode test_pack_asset(serial: u64, amount: u64) -> u64 {
        var p = pack_asset(serial, amount)
        if p is nil { return 0 }
        return size(p) as u64
    }

    // --- address_ptr ---
    function external ircode test_address_ptr(idx: u8) -> u64 {
        return address_ptr(idx)
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.HASH.1",
            "keccak256 hash",
            "Test keccak256() returns 32-byte Keccak-256 hash",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "keccak256 size".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_keccak256".to_string(),
                params: "0x68656c6c6f:bytes".to_string(),
            },
            TestStep::Verify {
                description: "keccak256 returns 32 bytes".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "32".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.HASH.2",
            "blake2s256 hash",
            "Test blake2s256() returns 32-byte BLAKE2s hash",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "blake2s256 size".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_blake2s256".to_string(),
                params: "0x68656c6c6f:bytes".to_string(),
            },
            TestStep::Verify {
                description: "blake2s256 returns 32 bytes".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "32".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.HASH.3",
            "blake2b256 hash",
            "Test blake2b256() returns 32-byte BLAKE2b hash",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "blake2b256 size".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_blake2b256".to_string(),
                params: "0x68656c6c6f:bytes".to_string(),
            },
            TestStep::Verify {
                description: "blake2b256 returns 32 bytes".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "32".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.HASH.4",
            "Hash consistency",
            "All hash functions return correct sizes and different outputs",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "hash_consistency_checks()".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "hash_consistency_checks".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "All checks pass (0)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.ASCII.1",
            "ascii_parse_flat_kv",
            "Parse flat key=value ASCII pairs",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "ascii_parse_flat_kv".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_ascii_parse_flat_kv".to_string(),
                params: "0x7b613d627d:bytes,8880302955643863040:u64".to_string(),
            },
            TestStep::Verify {
                description: "Returns non-nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.ASCII.2",
            "ascii_validate_transform",
            "Validate ASCII bytes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "ascii_validate_transform".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_ascii_validate_transform".to_string(),
                params: "0x68656c6c6f:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Returns non-nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.ASCII.3",
            "ascii_u128_dec_unit",
            "Parse decimal u128 string",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "ascii_u128_dec_unit".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_ascii_u128_dec_unit".to_string(),
                params: "0x3132333435:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Returns non-nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.ASCII.4",
            "ascii_hex_lower",
            "Lowercase hex string",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "ascii_hex_lower('FF')".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_ascii_hex_lower".to_string(),
                params: "0x4646:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Returns non-nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.ASCII.5",
            "ascii_base58_validate",
            "Validate base58 address",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "ascii_base58 validate".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_ascii_base58".to_string(),
                params:
                    "0x3141317a5031655035514765666932444d505466544c35534c6d7637446976664e61:bytes"
                        .to_string(),
            },
            TestStep::Verify {
                description: "Returns non-nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.SIG.1",
            "verify_signature empty sig",
            "Current fullnodedev rejects invalid verify_signature argv length",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("NativeDeepTest", &native_deep_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "verify_signature(msg, '', addr)".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_verify_signature".to_string(),
                params: "0x6d7367:bytes,18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address,0x00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000:bytes".to_string(),
            },
            expect_reject(
                "empty signature argv refused",
                "NativeFuncError(601)",
            ),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.SIG.2",
            "verify_signature invalid",
            "Current fullnodedev rejects malformed verify_signature argv",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("NativeDeepTest", &native_deep_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "verify_signature bad".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_verify_signature".to_string(),
                params: "0x74657374:bytes,18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K:address,0x000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000:bytes".to_string(),
            },
            expect_reject(
                "malformed signature argv refused",
                "NativeFuncError(601)",
            ),
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.CONV.1",
            "pack_asset returns packed bytes",
            "Test pack_asset returns non-empty bytes",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "pack_asset(2001, 5)".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_pack_asset".to_string(),
                params: "2001:u64,5:u64".to_string(),
            },
            TestStep::Verify {
                description: "pack_asset returns expected size".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "NATIVE.CONV.2",
            "address_ptr returns pointer value",
            "Test address_ptr(1) returns encoded address pointer",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "NativeDeepTest",
            &native_deep_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "NativeDeepTest".to_string(),
                description: "Deploy native deep test".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::SandboxCall {
                description: "address_ptr(1)".to_string(),
                contract_key: "NativeDeepTest".to_string(),
                function: "test_address_ptr".to_string(),
                params: "1:u8".to_string(),
            },
            TestStep::Verify {
                description: "Returns encoded pointer".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "21".to_string(),
                },
            },
        ],
    }));
}
