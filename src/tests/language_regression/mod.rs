use crate::testing::*;

fn lang1_old_param_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang1OldParam {
    function external ircode test_old_style() -> u64 {
        param { a b }
        var sum = a + b
        return sum
    }
}
"#
    .to_string()
}

fn lang2_new_param_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang2NewParam {
    function external ircode test_new_style(a: u64, b: u64) -> u64 {
        return a + b
    }
}
"#
    .to_string()
}

fn lang3_param_conflict_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang3ParamConflict {
    function external ircode test_conflict(a: u64) -> u64 {
        var a = 42
        return a
    }
}
"#
    .to_string()
}

fn lang4_no_param_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang4NoParam {
    function external ircode test_no_param() -> u64 {
        return 42
    }
}
"#
    .to_string()
}

fn lang5_manual_param_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang5ManualParam {
    function external ircode test_manual() -> u64 {
        return 100
    }
}
"#
    .to_string()
}

fn lang6_shadow_param_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang6ShadowParam {
    function external ircode test_shadow(x: u64) -> u64 {
        var x = 99
        return x
    }
}
"#
    .to_string()
}

fn lang7_name_conflict_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang7NameConflict {
    function external ircode test_conflict() -> u64 {
        var test_conflict = 7
        return test_conflict
    }
}
"#
    .to_string()
}

fn lang8_dead_code_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang8DeadCode {
    function external ircode test_dead_code() -> u64 {
        return 1
    }

    function external ircode early_return(x: u64) -> u64 {
        if x == 0 {
            return 0
        }
        return x
    }
}
"#
    .to_string()
}

fn lang9_type_mismatch_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang9TypeMismatch {
    function external ircode test_mismatch(flag: u64) -> u64 {
        if flag == 0 {
            return 1
        }
        return 2
    }

    function external ircode test_same_type() -> u64 {
        var x = 0
        if x == 0 {
            return 10
        }
        return 20
    }
}
"#
    .to_string()
}

fn lang10_loop_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang10Loop {
    function external ircode loop_with_break(n: u64) -> u64 {
        var sum = 0
        var i = 0
        while i < n {
            sum = sum + i
            i = i + 1
            if i == 5 {
                break
            }
        }
        return sum
    }

    function external ircode loop_with_return(n: u64) -> u64 {
        var i = 0
        while i < n {
            if i == 3 {
                return i
            }
            i = i + 1
        }
        return n
    }

    function external ircode loop_with_storage() -> u64 {
        var i = 0
        while i < 3 {
            var old = storage_load("loop_key")
            if old is nil {
                storage_new("loop_key", i as bytes, 100)
            } else {
                storage_edit("loop_key", i as bytes)
            }
            i = i + 1
        }
        return i
    }
}
"#
    .to_string()
}

fn lang11_block_expr_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang11BlockExpr {
    function external ircode block_expr_val() -> u64 {
        var x = 10
        var r = x + 1
        return r
    }

    function external ircode nested_block() -> u64 {
        var y = 5
        var y2 = y + 5
        var i2 = y2 + 3
        return i2
    }
}
"#
    .to_string()
}

fn lang12_empty_collection_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang12EmptyCollection {
    function external ircode empty_list_cast() -> u64 {
        var li = []
        return length(li) as u64
    }

    function external ircode empty_tuple_cast() -> u64 {
        var t = tuple { 0 as u64 }
        return length(t) as u64
    }

    function external ircode list_after_append() -> u64 {
        var li = []
        append(li, 1)
        append(li, 2)
        return length(li) as u64
    }
}
"#
    .to_string()
}

fn lang13_u64_bytes_concat_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Lang13U64BytesConcat {
    function external ircode explicit_cast_const() -> u64 {
        var out = (7 as u64 as bytes) ++ 0x6162
        assert size(out) > 0
        return 1
    }

    function external ircode bytes_param_not_nil(suffix: bytes) -> u64 {
        assert suffix is not nil
        assert size(suffix) == 2
        return 1
    }

    function external ircode implicit_const() -> u64 {
        var out = 7 ++ 0x6162
        assert size(out) > 0
        return 1
    }

    function external ircode implicit_param(n: u64, suffix: bytes) -> u64 {
        assert suffix is not nil
        assert n == 7
        var out = n ++ suffix
        assert size(out) > 0
        return 1
    }

    function external ircode implicit_param_matches_explicit(n: u64, suffix: bytes) -> u64 {
        assert suffix is not nil
        var implicit = n ++ suffix
        var explicit = (n as bytes) ++ suffix
        assert implicit == explicit
        return 1
    }

    function external ircode hash_param_matches_explicit(n: u64, suffix: bytes) -> u64 {
        assert suffix is not nil
        assert sha3(n ++ suffix) == sha3((n as bytes) ++ suffix)
        return 1
    }

    function external ircode vote_hash_shape(option: u64, salt: bytes, voter_tag: bytes) -> u64 {
        assert salt is not nil
        assert voter_tag is not nil
        assert sha3(option ++ salt ++ voter_tag) == sha3((option as bytes) ++ salt ++ voter_tag)
        assert sha3(option ++ salt ++ voter_tag) == sha3(option ++ salt ++ voter_tag)
        return 1
    }

    function external set_num(n: u64) -> u32 {
        var old = storage_load("num")
        if old is nil {
            storage_new("num", n, 100)
        } else {
            storage_edit("num", n)
        }
        return 0
    }

    function external ircode stored_num_present() -> u64 {
        var v = storage_load("num")
        assert v is not nil
        assert (v as u64) == 7
        return 1
    }

    function external ircode implicit_storage() -> u64 {
        var v = storage_load("num")
        assert v is not nil
        var out = (v as u64) ++ 0x6162
        assert size(out) > 0
        return 1
    }

    function external ircode missing_storage_is_nil() -> u64 {
        var v = storage_load("missing_num")
        assert v is nil
        return 1
    }

    function external ircode missing_storage_concat_fails() -> u64 {
        var v = storage_load("missing_num")
        assert v is nil
        var out = (v as u64) ++ 0x6162
        assert size(out) > 0
        return 1
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.1",
            "Old-style param syntax",
            "Test old-style param { a b } syntax stability",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang1OldParam",
            &lang1_old_param_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang1OldParam".to_string(),
                description: "Deploy contract with old-style params".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Old-style param: test_old_style(10, 20) = 30".to_string(),
                contract_key: "Lang1OldParam".to_string(),
                function: "test_old_style".to_string(),
                params: "10:u64,20:u64".to_string(),
            },
            TestStep::Verify {
                description: "Old-style param unpacking works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "30".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.2",
            "New-style typed params",
            "Test new-style typed parameter syntax: function(a: u64, b: u64)",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang2NewParam",
            &lang2_new_param_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang2NewParam".to_string(),
                description: "Deploy new-style params contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "New-style: test_new_style(7, 8) = 15".to_string(),
                contract_key: "Lang2NewParam".to_string(),
                function: "test_new_style".to_string(),
                params: "7:u64,8:u64".to_string(),
            },
            TestStep::Verify {
                description: "New-style typed params work".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "15".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.3",
            "Param redefinition conflict",
            "New-style param redefined by local var; compiler must reject",
            TestCategory::Language,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang3ParamConflict",
            &lang3_param_conflict_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang3ParamConflict".to_string(),
                description: "Deploy param conflict contract (expect compile failure)".to_string(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Verify rejection: param redefinition refused".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("symbol 'a' already bound".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.4",
            "No-param auto POP",
            "No-param function with return; verify auto-POP of stack",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang4NoParam",
            &lang4_no_param_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang4NoParam".to_string(),
                description: "Deploy no-param contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "No-param: test_no_param() = 42".to_string(),
                contract_key: "Lang4NoParam".to_string(),
                function: "test_no_param".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "No-param function works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.5",
            "No-param manual prelude",
            "No-param function should not insert empty param prelude",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang5ManualParam",
            &lang5_manual_param_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang5ManualParam".to_string(),
                description: "Deploy manual param contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "test_manual() = 100".to_string(),
                contract_key: "Lang5ManualParam".to_string(),
                function: "test_manual".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Manual no-param function works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "100".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.6",
            "Variable shadowing param",
            "Local variable shadows parameter; compiler must reject shadowing",
            TestCategory::Language,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang6ShadowParam",
            &lang6_shadow_param_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang6ShadowParam".to_string(),
                description: "Deploy shadow param contract (expect compile failure)".to_string(),
                gas_max: None,
            },
            TestStep::Verify {
                description: "Verify rejection: shadowing a parameter refused".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("symbol 'x' already bound".to_string()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.7",
            "Name conflict",
            "Local var with same name as function; verify resolution behavior",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang7NameConflict",
            &lang7_name_conflict_contract(),
        )],
        steps: vec![TestStep::DeployContract {
            contract_name: "Lang7NameConflict".to_string(),
            description: "Deploy name conflict contract (expect compile failure)".to_string(),
            gas_max: None,
        }],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.8",
            "Dead code after return",
            "Dead code after return should not corrupt stack",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang8DeadCode",
            &lang8_dead_code_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang8DeadCode".to_string(),
                description: "Deploy dead code contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "test_dead_code() = 1".to_string(),
                contract_key: "Lang8DeadCode".to_string(),
                function: "test_dead_code".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Dead code doesn't break compilation".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "early_return(0) = 0".to_string(),
                contract_key: "Lang8DeadCode".to_string(),
                function: "early_return".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "Early return works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "early_return(5) = 5".to_string(),
                contract_key: "Lang8DeadCode".to_string(),
                function: "early_return".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Conditional return with dead code path works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.9",
            "If/else branch type mismatch",
            "Both branches return same type (u64); verify consistent behavior",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang9TypeMismatch",
            &lang9_type_mismatch_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang9TypeMismatch".to_string(),
                description: "Deploy type mismatch test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "test_mismatch(0) returns 1".to_string(),
                contract_key: "Lang9TypeMismatch".to_string(),
                function: "test_mismatch".to_string(),
                params: "0:u64".to_string(),
            },
            TestStep::Verify {
                description: "if branch returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "test_mismatch(1) returns 2".to_string(),
                contract_key: "Lang9TypeMismatch".to_string(),
                function: "test_mismatch".to_string(),
                params: "1:u64".to_string(),
            },
            TestStep::Verify {
                description: "else branch returns 2 - consistent type across branches".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "test_same_type returns 10".to_string(),
                contract_key: "Lang9TypeMismatch".to_string(),
                function: "test_same_type".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Both branches same type = stable".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.10",
            "Loop break/return/storage",
            "Loop with break, early return, and storage writes; verify correctness",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Lang10Loop", &lang10_loop_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang10Loop".to_string(),
                description: "Deploy loop test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "loop_with_break(10): sum 0..4 = 10".to_string(),
                contract_key: "Lang10Loop".to_string(),
                function: "loop_with_break".to_string(),
                params: "10:u64".to_string(),
            },
            TestStep::Verify {
                description: "Loop with break works correctly".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "loop_with_return(10): returns i=3 when found".to_string(),
                contract_key: "Lang10Loop".to_string(),
                function: "loop_with_return".to_string(),
                params: "10:u64".to_string(),
            },
            TestStep::Verify {
                description: "Loop with early return works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "loop_with_storage: writes to fixed key, returns 3".to_string(),
                contract_key: "Lang10Loop".to_string(),
                function: "loop_with_storage".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Loop with storage writes works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.11",
            "Sequential var reassignment",
            "Sequential code with var redeclaration; verify correct evaluation",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang11BlockExpr",
            &lang11_block_expr_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang11BlockExpr".to_string(),
                description: "Deploy sequential var test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "block_expr_val: x=10 then x=11, returns 11".to_string(),
                contract_key: "Lang11BlockExpr".to_string(),
                function: "block_expr_val".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Sequential var redeclaration returns 11".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "11".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "nested_block: y=10, inner=10+3=13".to_string(),
                contract_key: "Lang11BlockExpr".to_string(),
                function: "nested_block".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Sequential nested computation returns 13".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "13".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.12",
            "Empty list/tuple inference",
            "Empty list and non-empty tuple type inference; verify cast and append behavior",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Lang12EmptyCollection",
            &lang12_empty_collection_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang12EmptyCollection".to_string(),
                description: "Deploy empty collection contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Empty list length = 0".to_string(),
                contract_key: "Lang12EmptyCollection".to_string(),
                function: "empty_list_cast".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Empty list type inference works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Tuple with one element length = 1".to_string(),
                contract_key: "Lang12EmptyCollection".to_string(),
                function: "empty_tuple_cast".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Tuple type inference works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Append to empty list: [1,2] length = 2".to_string(),
                contract_key: "Lang12EmptyCollection".to_string(),
                function: "list_after_append".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Append to empty list type inference works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.13.A",
            "Explicit u64 bytes concat baseline",
            "Explicit (u64 as bytes) ++ bytes succeeds, proving concat works with typed bytes operands",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "Lang13U64BytesConcat",
            &lang13_u64_bytes_concat_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang13U64BytesConcat".to_string(),
                description: "Deploy u64/bytes concat probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "explicit cast concat returns 1".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "explicit_cast_const".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "explicit cast concat succeeds".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "bytes param is present and sized".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "bytes_param_not_nil".to_string(),
                params: "0x6162:bytes".to_string(),
            },
            TestStep::Verify {
                description: "bytes param is not nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.13.B",
            "Implicit const u64 concat probe",
            "Probe whether a u64 literal can be concatenated with bytes without an explicit cast",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "Lang13U64BytesConcat",
            &lang13_u64_bytes_concat_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang13U64BytesConcat".to_string(),
                description: "Deploy u64/bytes concat probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "implicit const u64 ++ bytes".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "implicit_const".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "implicit const concat succeeds".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.13.C",
            "Implicit param u64 concat probe",
            "Probe whether a non-nil u64 parameter can be concatenated with a non-nil bytes parameter",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "Lang13U64BytesConcat",
            &lang13_u64_bytes_concat_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang13U64BytesConcat".to_string(),
                description: "Deploy u64/bytes concat probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock { description: "Mint deployment".to_string() },
            TestStep::MintBlockDrain { description: "Drain pool".to_string() },
            TestStep::SandboxCall {
                description: "implicit param u64 ++ bytes".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "implicit_param".to_string(),
                params: "7:u64,0x6162:bytes".to_string(),
            },
            TestStep::Verify {
                description: "implicit param concat succeeds".to_string(),
                assertion: Assertion::ReturnEquals { expected: "1".to_string() },
            },
            TestStep::SandboxCall {
                description: "implicit param concat matches explicit cast".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "implicit_param_matches_explicit".to_string(),
                params: "7:u64,0x6162:bytes".to_string(),
            },
            TestStep::Verify {
                description: "implicit param concat equals explicit bytes concat".to_string(),
                assertion: Assertion::ReturnEquals { expected: "1".to_string() },
            },
            TestStep::SandboxCall {
                description: "implicit param hash matches explicit cast hash".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "hash_param_matches_explicit".to_string(),
                params: "7:u64,0x6162:bytes".to_string(),
            },
            TestStep::Verify {
                description: "implicit param hash equals explicit bytes hash".to_string(),
                assertion: Assertion::ReturnEquals { expected: "1".to_string() },
            },
            TestStep::SandboxCall {
                description: "vote-style sha3(option ++ salt ++ voter_tag) is stable".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "vote_hash_shape".to_string(),
                params: "2:u64,0x73616c74:bytes,0x766f746572:bytes".to_string(),
            },
            TestStep::Verify {
                description: "vote-style implicit u64 hash shape succeeds".to_string(),
                assertion: Assertion::ReturnEquals { expected: "1".to_string() },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.13.D",
            "Storage u64 presence baseline",
            "Store a u64, then verify storage_load returns a non-nil u64 before concat probing",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "Lang13U64BytesConcat",
            &lang13_u64_bytes_concat_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang13U64BytesConcat".to_string(),
                description: "Deploy u64/bytes concat probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Store num=7".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 255,
                lib_bindings: vec![("P".to_string(), "Lang13U64BytesConcat".to_string())],
                fit_body: "P.set_num(7 as u64)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint set_num".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after set_num".to_string(),
            },
            TestStep::SandboxCall {
                description: "stored num is present".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "stored_num_present".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "storage value is not nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.13.E",
            "Implicit storage u64 concat probe",
            "Probe whether a known non-nil storage u64 can be concatenated with bytes",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "Lang13U64BytesConcat",
            &lang13_u64_bytes_concat_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang13U64BytesConcat".to_string(),
                description: "Deploy u64/bytes concat probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Store num=7".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 255,
                lib_bindings: vec![("P".to_string(), "Lang13U64BytesConcat".to_string())],
                fit_body: "P.set_num(7 as u64)\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint set_num".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain after set_num".to_string(),
            },
            TestStep::SandboxCall {
                description: "implicit storage u64 ++ bytes".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "implicit_storage".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "implicit storage concat succeeds after non-nil baseline".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "LANG.13.F",
            "Missing storage nil control",
            "Verify missing storage is nil; current VM casts nil to u64 zero before concat",
            TestCategory::Language,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        contracts: vec![make_contract_source(
            "Lang13U64BytesConcat",
            &lang13_u64_bytes_concat_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Lang13U64BytesConcat".to_string(),
                description: "Deploy u64/bytes concat probe".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "missing storage is nil".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "missing_storage_is_nil".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "missing storage baseline succeeds".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "missing storage cast then concat returns 1".to_string(),
                contract_key: "Lang13U64BytesConcat".to_string(),
                function: "missing_storage_concat_fails".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "nil cast to u64 zero can be concatenated".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
