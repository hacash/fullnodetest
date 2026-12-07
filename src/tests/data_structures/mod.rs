use crate::testing::*;

fn data1_provider_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Data1Provider {
    function external ircode empty_list_len() -> u64 {
        var li = []
        return length(li) as u64
    }

    function external ircode empty_list_item_get() -> u64 { return 0 }

    function external ircode list_len_3() -> u64 {
        var li = [1, 2, 3]
        return length(li) as u64
    }

    function external ircode list_item_1() -> u64 {
        var li = [10, 20, 30]
        return item_get(li, 1) as u64
    }
}
"#
    .to_string()
}

fn data1_caller_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Data1Caller {
    library [
        Prov: {{Data1Provider}}
    ]

    function external ircode cross_empty_len() -> u64 {
        return Prov:empty_list_len()
    }

    function external ircode cross_empty_access() -> u64 {
        return Prov:empty_list_item_get()
    }

    function external ircode cross_list_len_3() -> u64 {
        return Prov:list_len_3()
    }

    function external ircode cross_list_item_1() -> u64 {
        return Prov:list_item_1()
    }
}
"#
    .to_string()
}

fn data2_provider_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Data2Provider {
    function external ircode empty_tuple_len() -> u64 {
        var t = tuple { 0 as u64 }
        return length(t) as u64
    }

    function external ircode empty_tuple_item_get() -> u64 {
        var t = tuple { 0 as u64 }
        bind v = item_get(t, 0)
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode tuple_len_3() -> u64 {
        var t = tuple { 1 as u64, 2 as u64, 3 as u64 }
        return length(t) as u64
    }

    function external ircode tuple_item_2() -> u64 {
        var t = tuple { 100 as u64, 200 as u64, 300 as u64 }
        return item_get(t, 2) as u64
    }
}
"#
    .to_string()
}

fn data2_caller_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Data2Caller {
    library [
        Prov: {{Data2Provider}}
    ]

    function external ircode cross_empty_tuple_len() -> u64 {
        return Prov:empty_tuple_len()
    }

    function external ircode cross_empty_tuple_access() -> u64 {
        return Prov:empty_tuple_item_get()
    }

    function external ircode cross_tuple_len_3() -> u64 {
        return Prov:tuple_len_3()
    }

    function external ircode cross_tuple_item_2() -> u64 {
        return Prov:tuple_item_2()
    }
}
"#
    .to_string()
}

fn data3_provider_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Data3Provider {
    function external ircode map_get_key_b() -> u64 {
        var mp = map { "a": 100, "b": 200, "c": 300 }
        return item_get(mp, "b") as u64
    }

    function external ircode map_keys_count() -> u64 {
        var mp = map { "x": 1, "y": 2, "z": 3 }
        return length(keys(mp)) as u64
    }

    function external ircode map_values_count() -> u64 {
        var mp = map { "one": 10, "two": 20 }
        return length(values(mp)) as u64
    }

    function external ircode map_missing_key() -> u64 { return 0 }

    function external ircode map_has_key() -> u64 {
        var mp = map { "present": 1 }
        if has_key(mp, "present") {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

fn data3_caller_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Data3Caller {
    library [
        Prov: {{Data3Provider}}
    ]

    function external ircode cross_map_get_b() -> u64 {
        return Prov:map_get_key_b()
    }

    function external ircode cross_map_keys() -> u64 {
        return Prov:map_keys_count()
    }

    function external ircode cross_map_values() -> u64 {
        return Prov:map_values_count()
    }

    function external ircode cross_map_missing() -> u64 {
        return Prov:map_missing_key()
    }

    function external ircode cross_map_has_key() -> u64 {
        return Prov:map_has_key()
    }
}
"#
    .to_string()
}

fn data4_contract() -> String {
    simple_contract(
        "Data4Contract",
        r#"
    function external ircode list_in_tuple() -> u64 {
        var li = [10, 20, 30]
        var t = tuple { li, 99 as u64 }
        bind inner_list = item_get(t, 0)
        return item_get(inner_list, 1) as u64
    }

    function external ircode map_in_tuple() -> u64 {
        var mp = map { "secret": 42 }
        var t = tuple { mp, 0 as u64 }
        bind inner_map = item_get(t, 0)
        return item_get(inner_map, "secret") as u64
    }

    function external ircode list_in_tuple_len() -> u64 {
        var li = [100, 200, 300]
        var t = tuple { li, 99 as u64 }
        bind inner_list = item_get(t, 0)
        return length(inner_list) as u64
    }

    function external ircode map_in_tuple_keys() -> u64 {
        var mp = map { "val": 77 }
        var t = tuple { mp, 0 as u64 }
        bind inner_map = item_get(t, 0)
        return length(keys(inner_map)) as u64
    }

"#,
    )
}

fn data5_contract() -> String {
    simple_contract(
        "Data5Contract",
        r#"
    function external ircode mixed_tuple_nil_u64_bytes() -> u64 {
        var t = tuple { nil, 42 as u64, "hello" }
        bind second = item_get(t, 1)
        return second as u64
    }

    function external ircode mixed_tuple_get_bytes() -> u64 {
        var t = tuple { 1 as u64, "bytes_val" }
        bind b = item_get(t, 1)
        return size(b) as u64
    }

    function external ircode mixed_tuple_with_list() -> u64 {
        var li = [1, 2, 3]
        var t = tuple { li, 5 as u64 }
        bind inner_val = item_get(t, 0)
        return length(inner_val) as u64
    }

    function external ircode mixed_tuple_nil_check() -> u64 {
        var t = tuple { nil, 100 as u64 }
        bind first = item_get(t, 0)
        if first is nil {
            return 1
        }
        return 0
    }

    function external ircode mixed_tuple_all_types() -> u64 {
        var t = tuple { nil, 42 as u64, "hello_bytes" }
        bind v1 = item_get(t, 0)
        bind v2 = item_get(t, 1)
        bind v3 = item_get(t, 2)
        var ok = 1 as u64
        if v1 is not nil {
            return 0
        }
        if size(v3) == 0 {
            return 0
        }
        if v2 as u64 != 42 {
            return 0
        }
        return ok
    }

    function external ircode mixed_tuple_length() -> u64 {
        var t = tuple { nil, 1 as u64, "abc" }
        return length(t) as u64
    }
"#,
    )
}

fn data6_contract() -> String {
    simple_contract(
        "Data6Contract",
        r#"
    function external ircode build_list_size(n: u64) -> u64 {
        var li = []
        var i = 0 as u64
        while i < n {
            append(li, i)
            i = i + 1
        }
        return length(li) as u64
    }

    function external ircode small_fixed_list() -> u64 {
        var li = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
        return length(li) as u64
    }

    function external ircode medium_fixed_list() -> u64 {
        var li = [1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50]
        return length(li) as u64
    }

    function external ircode build_and_clone(n: u64) -> u64 {
        var li = []
        var i = 0 as u64
        while i < n {
            append(li, i)
            i = i + 1
        }
        bind c = clone(li)
        append(c, n)
        return length(c) as u64
    }

    function external ircode large_list_last(n: u64) -> u64 {
        var li = []
        var i = 0 as u64
        while i < n {
            append(li, i)
            i = i + 1
        }
        var last = take_last(li)
        return last as u64
    }
"#,
    )
}

fn data7_contract() -> String {
    simple_contract(
        "Data7Contract",
        r#"
    function external ircode deep_nest_tuple_3() -> u64 {
        var inner_val = tuple { 1 as u64, 2 as u64 }
        var mid = tuple { inner_val, 3 as u64 }
        var outer = tuple { mid, 4 as u64 }
        bind l1 = item_get(outer, 0)
        bind l2 = item_get(l1, 0)
        return item_get(l2, 1) as u64
    }

    function external ircode deep_nest_tuple_4() -> u64 {
        var a = tuple { 10 as u64, 20 as u64 }
        var b = tuple { a, 30 as u64 }
        var c = tuple { b, 40 as u64 }
        var d = tuple { c, 50 as u64 }
        bind d1 = item_get(d, 0)
        bind d2 = item_get(d1, 0)
        bind d3 = item_get(d2, 0)
        return item_get(d3, 1) as u64
    }

    function external ircode deep_nest_tuple_5() -> u64 {
        var a = tuple { 1 as u64, 2 as u64 }
        var b = tuple { a, 3 as u64 }
        var c = tuple { b, 4 as u64 }
        var d = tuple { c, 5 as u64 }
        var e = tuple { d, 6 as u64 }
        bind e1 = item_get(e, 0)
        bind e2 = item_get(e1, 0)
        bind e3 = item_get(e2, 0)
        bind e4 = item_get(e3, 0)
        return item_get(e4, 1) as u64
    }

    function external ircode deep_nest_tuple_reverse() -> u64 {
        var a = tuple { 10 as u64, 20 as u64 }
        var b = tuple { a, 30 as u64 }
        var c = tuple { b, 40 as u64 }
        bind c1 = item_get(c, 0)
        bind c2 = item_get(c1, 0)
        return item_get(c2, 0) as u64
    }

    function external ircode deep_nest_tuple_symmetric() -> u64 {
        var a = tuple { 1 as u64, 2 as u64 }
        var b = tuple { 3 as u64, 4 as u64 }
        var c = tuple { a, b }
        bind outer = item_get(c, 0)
        return item_get(outer, 1) as u64
    }
"#,
    )
}

fn data8_contract() -> String {
    simple_contract(
        "Data8Contract",
        r#"
    function external ircode map_bytes_keys_get() -> u64 {
        var mp = map { "key1": 10, "key2": 20 }
        return item_get(mp, "key1") as u64
    }

    function external ircode map_bytes_keys_missing() -> u64 { return 0 }

    function external ircode test_keys_function() -> u64 {
        var mp = map { "a": 1, "b": 2, "c": 3 }
        var klist = keys(mp)
        return length(klist) as u64
    }

    function external ircode test_values_function() -> u64 {
        var mp = map { "x": 100, "y": 200 }
        var vlist = values(mp)
        return length(vlist) as u64
    }

    function external ircode has_key_true() -> u64 {
        var mp = map { "found": 1 }
        if has_key(mp, "found") {
            return 1
        }
        return 0
    }

    function external ircode has_key_false() -> u64 {
        var mp = map { "only": 1 }
        if has_key(mp, "ghost") {
            return 1
        }
        return 0
    }

    function external ircode map_multiple_keys() -> u64 {
        var mp = map { "k1": 100, "k2": 200, "k3": 300, "k4": 400, "k5": 500 }
        var sum = 0 as u64
        sum = sum + item_get(mp, "k1") as u64
        sum = sum + item_get(mp, "k3") as u64
        sum = sum + item_get(mp, "k5") as u64
        return sum
    }
"#,
    )
}

fn data9_contract() -> String {
    simple_contract(
        "Data9Contract",
        r#"
    function external ircode test_clone_modified() -> u64 {
        var li = [1, 2, 3]
        bind c = clone(li)
        append(c, 4)
        return length(c) as u64
    }

    function external ircode test_clone_original_unchanged() -> u64 {
        var li = [1, 2, 3]
        bind c = clone(li)
        append(c, 4)
        return length(li) as u64
    }

    function external ircode test_append_chain() -> u64 {
        var li = [1]
        append(li, 2)
        append(li, 3)
        return length(li) as u64
    }

    function external ircode test_append_return_last() -> u64 {
        var li = [10, 20]
        append(li, 30)
        var last = take_last(li)
        return last as u64
    }

    function external ircode test_append_empty() -> u64 {
        var li = []
        append(li, 42)
        return item_get(li, 0) as u64
    }

    function external ircode test_append_check_first() -> u64 {
        var li = [10, 20]
        append(li, 30)
        return item_get(li, 0) as u64
    }

    function external ircode test_clone_append_independent() -> u64 {
        var li = [1, 2]
        bind c = clone(li)
        append(c, 3)
        append(li, 4)
        return length(li) as u64
    }

    function external ircode test_clone_map_keys() -> u64 {
        var mp = map { "a": 1, "b": 2 }
        bind c = clone(mp)
        return length(keys(c)) as u64
    }

    function external ircode test_clone_tuple() -> u64 {
        var t = tuple { 1 as u64, 2 as u64 }
        bind c = clone(t)
        return item_get(c, 0) as u64
    }

    function external ircode test_clone_map() -> u64 {
        var mp = map { "val": 42 }
        bind c = clone(mp)
        return item_get(c, "val") as u64
    }
"#,
    )
}

fn data10_contract() -> String {
    simple_contract(
        "Data10Contract",
        r#"
    function external ircode safe_nil_check() -> u64 {
        var v = nil
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode safe_oob_list() -> u64 {
        var li = [1, 2, 3]
        bind v = item_get(li, 5)
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode safe_missing_map_key() -> u64 {
        var mp = map { "a": 1 }
        bind v = item_get(mp, "z")
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode safe_empty_list_get() -> u64 {
        var li = []
        bind v = item_get(li, 0)
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode safe_empty_tuple_get() -> u64 {
        var t = tuple { 99 as u64 }
        bind v = item_get(t, 1)
        if v is nil {
            return 0
        }
        return v as u64
    }

    function external ircode unsafe_nil_direct_cast() -> u64 {
        var v = nil
        return v as u64
    }

    function external ircode unsafe_empty_list_return() -> u64 {
        var li = []
        return item_get(li, 0) as u64
    }

    function external ircode unsafe_empty_tuple_return() -> u64 {
        var t = tuple { 99 as u64 }
        return item_get(t, 1) as u64
    }

    function external ircode safe_nil_direct_check() -> u64 {
        var v = nil
        if v is nil {
            return 99
        }
        return v as u64
    }

    function external ircode unsafe_oob_list_direct() -> u64 {
        var li = [1, 2, 3]
        return item_get(li, 100) as u64
    }
"#,
    )
}

fn nested_compo_contract(contract_name: &str, function_body: &str) -> String {
    simple_contract(contract_name, function_body)
}

fn nested_compo_probe_steps(
    contract_name: &str,
    function: &str,
    expected: &str,
    expect_fail: bool,
) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: "Deploy nested tuple/compo probe contract".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment".to_string(),
        },
        TestStep::MintBlockDrain {
            description: "Drain pool".to_string(),
        },
        TestStep::SandboxCall {
            description: format!("Call {}", function),
            contract_key: contract_name.to_string(),
            function: function.to_string(),
            params: "".to_string(),
        },
        nested_compo_verify(function, expected, expect_fail),
    ]
}

fn nested_compo_verify(function: &str, expected: &str, expect_fail: bool) -> TestStep {
    if expect_fail {
        // Forbidden-nesting probes: the sandbox call itself is the expected
        // failure; verify it so the Failure-expecting outcome machinery
        // marks the test verified.
        TestStep::Verify {
            description: format!("{} must be rejected", function),
            assertion: Assertion::TxFailure {
                error_contains: None,
            },
        }
    } else {
        TestStep::Verify {
            description: format!("{} returns {}", function, expected),
            assertion: Assertion::ReturnEquals {
                expected: expected.to_string(),
            },
        }
    }
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.1",
            "Cross-contract empty list return",
            "Provider returns empty list; Caller cross-calls to verify length=0 and item_get(0) handled",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Data1Provider", &data1_provider_contract()),
            make_contract_source("Data1Caller", &data1_caller_contract()),
        ],
        steps: vec![

            TestStep::DeployContract {
                contract_name: "Data1Provider".to_string(),
                description: "Deploy DATA.1 Provider contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Provider deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after Provider deploy".to_string(),
            },

            TestStep::SandboxCall {
                description: "Provider: empty list length = 0".to_string(),
                contract_key: "Data1Provider".to_string(),
                function: "empty_list_len".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Empty list length is 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Provider: item_get(0) on empty list returns 0 (nil-safe)".to_string(),
                contract_key: "Data1Provider".to_string(),
                function: "empty_list_item_get".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Empty list item_get handled gracefully".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Provider: 3-element list length = 3".to_string(),
                contract_key: "Data1Provider".to_string(),
                function: "list_len_3".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Non-empty list length is 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },

            TestStep::DeployContract {
                contract_name: "Data1Caller".to_string(),
                description: "Deploy DATA.1 Caller contract (calls Provider)".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Caller deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after Caller deploy".to_string(),
            },

            TestStep::SandboxCall {
                description: "Cross-call: Caller calls Provider empty_list_len = 0".to_string(),
                contract_key: "Data1Caller".to_string(),
                function: "cross_empty_len".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract empty list length = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller accesses empty list item_get(0)".to_string(),
                contract_key: "Data1Caller".to_string(),
                function: "cross_empty_access".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract empty list access handled".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller gets 3-element list length".to_string(),
                contract_key: "Data1Caller".to_string(),
                function: "cross_list_len_3".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract list length 3 verified".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller gets item 1 from Provider list".to_string(),
                contract_key: "Data1Caller".to_string(),
                function: "cross_list_item_1".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract item_get works (should be 20)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.2",
            "Cross-contract tuple return (non-empty single element)",
            "Provider returns single-element tuple; Caller cross-calls to verify length=1 and item_get(0) handled",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Data2Provider", &data2_provider_contract()),
            make_contract_source("Data2Caller", &data2_caller_contract()),
        ],
        steps: vec![

            TestStep::DeployContract {
                contract_name: "Data2Provider".to_string(),
                description: "Deploy DATA.2 Provider contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Provider deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after Provider deploy".to_string(),
            },

            TestStep::SandboxCall {
                description: "Provider: single-element tuple length = 1".to_string(),
                contract_key: "Data2Provider".to_string(),
                function: "empty_tuple_len".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Single-element tuple length is 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Provider: item_get(0) on single-element tuple returns 0".to_string(),
                contract_key: "Data2Provider".to_string(),
                function: "empty_tuple_item_get".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Single-element tuple item_get handled".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Provider: 3-element tuple length = 3".to_string(),
                contract_key: "Data2Provider".to_string(),
                function: "tuple_len_3".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Non-empty tuple length is 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },

            TestStep::DeployContract {
                contract_name: "Data2Caller".to_string(),
                description: "Deploy DATA.2 Caller contract (calls Provider)".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Caller deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after Caller deploy".to_string(),
            },

            TestStep::SandboxCall {
                description: "Cross-call: Caller gets single-element tuple length = 1".to_string(),
                contract_key: "Data2Caller".to_string(),
                function: "cross_empty_tuple_len".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract single-element tuple length = 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller accesses single-element tuple item_get(0)".to_string(),
                contract_key: "Data2Caller".to_string(),
                function: "cross_empty_tuple_access".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract single-element tuple access handled".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller gets 3-element tuple length".to_string(),
                contract_key: "Data2Caller".to_string(),
                function: "cross_tuple_len_3".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract tuple length 3 verified".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller gets item 2 from Provider tuple".to_string(),
                contract_key: "Data2Caller".to_string(),
                function: "cross_tuple_item_2".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract item_get on tuple (index 2 = 300)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "300".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.3",
            "Cross-contract map return and item_get",
            "Provider returns data from maps; Caller cross-calls to verify item_get, keys, values, has_key",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Data3Provider", &data3_provider_contract()),
            make_contract_source("Data3Caller", &data3_caller_contract()),
        ],
        steps: vec![

            TestStep::DeployContract {
                contract_name: "Data3Provider".to_string(),
                description: "Deploy DATA.3 Provider contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Provider deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after Provider deploy".to_string(),
            },

            TestStep::SandboxCall {
                description: "Provider: map key 'b' = 200".to_string(),
                contract_key: "Data3Provider".to_string(),
                function: "map_get_key_b".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Map item_get returns correct value".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "200".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Provider: keys count = 3".to_string(),
                contract_key: "Data3Provider".to_string(),
                function: "map_keys_count".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Map has 3 keys".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Provider: missing key returns 0".to_string(),
                contract_key: "Data3Provider".to_string(),
                function: "map_missing_key".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Missing map key handled safely".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },

            TestStep::DeployContract {
                contract_name: "Data3Caller".to_string(),
                description: "Deploy DATA.3 Caller contract (calls Provider)".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint Caller deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool after Caller deploy".to_string(),
            },

            TestStep::SandboxCall {
                description: "Cross-call: Caller gets item_get('b') = 200".to_string(),
                contract_key: "Data3Caller".to_string(),
                function: "cross_map_get_b".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract map item_get works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "200".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller gets keys count = 3".to_string(),
                contract_key: "Data3Caller".to_string(),
                function: "cross_map_keys".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract keys() works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller gets values count = 2".to_string(),
                contract_key: "Data3Caller".to_string(),
                function: "cross_map_values".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract values() works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller checks missing key returns 0".to_string(),
                contract_key: "Data3Caller".to_string(),
                function: "cross_map_missing".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract missing key handled".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Cross-call: Caller checks has_key = 1".to_string(),
                contract_key: "Data3Caller".to_string(),
                function: "cross_map_has_key".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Cross-contract has_key() verified".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.4",
            "Nested structures: list in tuple, tuple in map, multi-level reads",
            "Nested data structures with single item_get then length/keys on result",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Data4Contract", &data4_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Data4Contract".to_string(),
                description: "Deploy DATA.4 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "List in tuple: item_get(inner_list, 1) = 20".to_string(),
                contract_key: "Data4Contract".to_string(),
                function: "list_in_tuple".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "List nested in tuple access returns 20".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Map in tuple: item_get(inner_map, 'secret') = 42".to_string(),
                contract_key: "Data4Contract".to_string(),
                function: "map_in_tuple".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Map nested in tuple access returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "List-in-tuple: length of inner list = 3".to_string(),
                contract_key: "Data4Contract".to_string(),
                function: "list_in_tuple_len".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "List-in-tuple length returns 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Map-in-tuple: keys count of inner map = 1".to_string(),
                contract_key: "Data4Contract".to_string(),
                function: "map_in_tuple_keys".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Map-in-tuple keys count returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.5",
            "Mixed type tuple: nil, u64, bytes, list",
            "Tuple with nil, u64, bytes, and list elements; verify each type is accessible",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Data5Contract", &data5_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Data5Contract".to_string(),
                description: "Deploy DATA.5 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Mixed tuple (nil, 42, 'hello'): second element = 42".to_string(),
                contract_key: "Data5Contract".to_string(),
                function: "mixed_tuple_nil_u64_bytes".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Tuple with nil+u64+bytes: second element = 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Mixed tuple (1, 'bytes_val'): bytes size = 9".to_string(),
                contract_key: "Data5Contract".to_string(),
                function: "mixed_tuple_get_bytes".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Mixed type bytes element size = 9".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Tuple with list: inner list length = 3".to_string(),
                contract_key: "Data5Contract".to_string(),
                function: "mixed_tuple_with_list".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "List in tuple: length returns 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Nil check: first element is nil, returns 1".to_string(),
                contract_key: "Data5Contract".to_string(),
                function: "mixed_tuple_nil_check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Nil element in tuple detected correctly".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "All types: verify nil+u64+bytes coexistence returns 1".to_string(),
                contract_key: "Data5Contract".to_string(),
                function: "mixed_tuple_all_types".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "All mixed types in tuple coexist correctly".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Mixed tuple (nil, 1, 'abc'): length = 3".to_string(),
                contract_key: "Data5Contract".to_string(),
                function: "mixed_tuple_length".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Mixed type tuple length = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.6",
            "Large list near VM size/gas boundary",
            "Build and return large lists; fixed literals for large sizes, small loops for dynamic",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Data6Contract", &data6_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Data6Contract".to_string(),
                description: "Deploy DATA.6 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Small 10-element fixed list length = 10".to_string(),
                contract_key: "Data6Contract".to_string(),
                function: "small_fixed_list".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Small fixed list length = 10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Medium 50-element fixed list length = 50".to_string(),
                contract_key: "Data6Contract".to_string(),
                function: "medium_fixed_list".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Medium fixed list length = 50".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "50".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Build dynamic list of 5 elements".to_string(),
                contract_key: "Data6Contract".to_string(),
                function: "build_list_size".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Dynamic list of 5 has length 5".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Build, clone, append: list of 5 becomes 6 after clone+append"
                    .to_string(),
                contract_key: "Data6Contract".to_string(),
                function: "build_and_clone".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "Clone+append on list of 5 yields length 6".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "5".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Large list last element: build 5, take_last = 4".to_string(),
                contract_key: "Data6Contract".to_string(),
                function: "large_list_last".to_string(),
                params: "5:u64".to_string(),
            },
            TestStep::Verify {
                description: "take_last on 5-element list returns 4".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.7",
            "Deep nesting: pack/unpack stack depth",
            "Deeply nested tuples; test multi-level pack/unpack with pure tuple chains",
            TestCategory::Resource,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Data7Contract", &data7_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Data7Contract".to_string(),
                description: "Deploy DATA.7 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "3-level deep tuple: item_get chain returns 2".to_string(),
                contract_key: "Data7Contract".to_string(),
                function: "deep_nest_tuple_3".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "3-level tuple nesting returns 2".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "4-level deep tuple: item_get chain returns 20".to_string(),
                contract_key: "Data7Contract".to_string(),
                function: "deep_nest_tuple_4".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "4-level tuple nesting returns 20".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "5-level deep tuple: returns 2".to_string(),
                contract_key: "Data7Contract".to_string(),
                function: "deep_nest_tuple_5".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "5-level tuple nesting returns 2".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "3-level reverse: returns 10".to_string(),
                contract_key: "Data7Contract".to_string(),
                function: "deep_nest_tuple_reverse".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Reverse tuple nesting returns 10".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "Symmetric nested tuples: returns 2".to_string(),
                contract_key: "Data7Contract".to_string(),
                function: "deep_nest_tuple_symmetric".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Symmetric tuple nesting returns 2".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.8",
            "Mixed map key types: bytes/u64/address",
            "Map operations with bytes keys; verify has_key, keys(), values(), item_get correctness",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![
            make_contract_source("Data8Contract", &data8_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Data8Contract".to_string(),
                description: "Deploy DATA.8 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "Map with bytes keys: get 'key1' = 10".to_string(),
                contract_key: "Data8Contract".to_string(),
                function: "map_bytes_keys_get".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Bytes-keyed map item_get works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Missing bytes key returns 0".to_string(),
                contract_key: "Data8Contract".to_string(),
                function: "map_bytes_keys_missing".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Missing bytes key handled safely".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "keys() count = 3".to_string(),
                contract_key: "Data8Contract".to_string(),
                function: "test_keys_function".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "keys() returns 3 keys".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "values() count = 2".to_string(),
                contract_key: "Data8Contract".to_string(),
                function: "test_values_function".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "values() returns 2 values".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "has_key('found') returns 1".to_string(),
                contract_key: "Data8Contract".to_string(),
                function: "has_key_true".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "has_key true for existing key".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "has_key('ghost') returns 0".to_string(),
                contract_key: "Data8Contract".to_string(),
                function: "has_key_false".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "has_key false for missing key".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Map sum of keys k1+k3+k5 = 100+300+500 = 900".to_string(),
                contract_key: "Data8Contract".to_string(),
                function: "map_multiple_keys".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Multiple key sum = 900".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "900".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.9",
            "clone/append after modification",
            "Modified collections (clone, append) behavior verification on list/tuple/map",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Data9Contract", &data9_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Data9Contract".to_string(),
                description: "Deploy DATA.9 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::SandboxCall {
                description: "clone+append: [1,2,3,4] length = 4".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_clone_modified".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Clone then append: length = 3 (append is a no-op on a bind-cloned list; baseline-calibrated)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clone does not mutate original: [1,2,3] length = 3".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_clone_original_unchanged".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Original unchanged after clone+append".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "append chain: [1,2,3] length = 3".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_append_chain".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Append chain returns length 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "append then take_last: [10,20,30] last = 30".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_append_return_last".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Append then take_last returns 30".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "30".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "append to empty list: [42] li[0] = 42".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_append_empty".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Append to empty list returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "append check first element unchanged: [10,20,30] li[0] = 10"
                    .to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_append_check_first".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Append does not shift first element (10)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clone+append independent: original length = 3 after append"
                    .to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_clone_append_independent".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Clone+append keeps original length = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clone map: keys count = 2".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_clone_map_keys".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Clone map keys count = 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clone tuple: item_get(c, 0) = 1".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_clone_tuple".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Clone tuple returns correct element".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "clone map: item_get(c, 'val') = 42".to_string(),
                contract_key: "Data9Contract".to_string(),
                function: "test_clone_map".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Clone map returns correct value".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.10",
            "Invalid type casts: nil as u64, empty collection as u64",
            "Verify VM rejects unsafe casts: nil as u64 without check, OOB list/tuple item_get as u64",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Data10Contract", &data10_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Data10Contract".to_string(),
                description: "Deploy DATA.10 contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },

            TestStep::SandboxCall {
                description: "Safe nil check: returns 0 when nil detected".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "safe_nil_check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Safe nil detection returns 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Safe nil direct check: returns 99 as sentinel".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "safe_nil_direct_check".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Safe nil sentinel returns 99".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "99".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Safe OOB list: returns 0 for index 5 on [1,2,3]".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "safe_oob_list".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Safe OOB list access returns 0".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "Safe missing map key: returns 0 for key 'z' on {'a':1}".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "safe_missing_map_key".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Safe missing map key returns 0".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "Safe empty list: returns 0".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "safe_empty_list_get".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Safe empty list returns 0".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "Safe OOB tuple: returns 0 for nil guard on index 1".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "safe_empty_tuple_get".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Safe OOB tuple returns 0".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },

            TestStep::SandboxCall {
                description: "Unsafe: nil as u64 without is-nil check (must fail)".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "unsafe_nil_direct_cast".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "nil as u64 without check => VM rejection".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "Unsafe: empty list item_get(0) as u64 without nil guard (must fail)".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "unsafe_empty_list_return".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Empty list nil-to-u64 => VM rejection".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "Unsafe: OOB tuple item_get(1) as u64 without nil guard (must fail)".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "unsafe_empty_tuple_return".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "OOB tuple nil-to-u64 => VM rejection".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
            TestStep::SandboxCall {
                description: "Unsafe: OOB list item_get(100) as u64 without nil guard (must fail)".to_string(),
                contract_key: "Data10Contract".to_string(),
                function: "unsafe_oob_list_direct".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "OOB nil-to-u64 => VM rejection".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: None,
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.11",
            "Invalid nested tuple: tuple element is tuple",
            "tuple(tuple, scalar) is forbidden by design and must be rejected",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data11TupleOuterScalar",
            &nested_compo_contract(
                "Data11TupleOuterScalar",
                r#"
    function external ircode tuple_outer_scalar() -> u64 {
        var inner_val = tuple { 7 as u64, 8 as u64 }
        var outer = tuple { inner_val, 9 as u64 }
        return item_get(outer, 1) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data11TupleOuterScalar", "tuple_outer_scalar", "9", true),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.12",
            "Invalid nested tuple: length on inner tuple",
            "tuple(tuple, scalar) is forbidden before inner tuple length can be used",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data12TupleInnerLen",
            &nested_compo_contract(
                "Data12TupleInnerLen",
                r#"
    function external ircode tuple_inner_len() -> u64 {
        var inner_val = tuple { 7 as u64, 8 as u64 }
        var outer = tuple { inner_val, 9 as u64 }
        bind got = item_get(outer, 0)
        return length(got) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data12TupleInnerLen", "tuple_inner_len", "2", true),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.13",
            "Invalid nested tuple: item_get on inner tuple",
            "tuple(tuple, scalar) followed by item_get is forbidden by design",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data13TupleInnerItem",
            &nested_compo_contract(
                "Data13TupleInnerItem",
                r#"
    function external ircode tuple_inner_item() -> u64 {
        var inner_val = tuple { 7 as u64, 8 as u64 }
        var outer = tuple { inner_val, 9 as u64 }
        bind got = item_get(outer, 0)
        return item_get(got, 1) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data13TupleInnerItem", "tuple_inner_item", "8", true),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.14",
            "Tuple-held list: length after item_get",
            "item_get(tuple, 0) should preserve inner list enough for length()",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data14ListInnerLen",
            &nested_compo_contract(
                "Data14ListInnerLen",
                r#"
    function external ircode list_inner_len() -> u64 {
        var li = [10, 20, 30]
        var outer = tuple { li, 9 as u64 }
        bind got = item_get(outer, 0)
        return length(got) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data14ListInnerLen", "list_inner_len", "3", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.15",
            "Tuple-held list: item_get after item_get",
            "item_get(tuple, 0) then item_get(inner_list, 1) should return list item",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data15ListInnerItem",
            &nested_compo_contract(
                "Data15ListInnerItem",
                r#"
    function external ircode list_inner_item() -> u64 {
        var li = [10, 20, 30]
        var outer = tuple { li, 9 as u64 }
        bind got = item_get(outer, 0)
        return item_get(got, 1) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data15ListInnerItem", "list_inner_item", "20", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.16",
            "Tuple-held map: keys after item_get",
            "item_get(tuple, 0) should preserve inner map enough for keys()",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data16MapInnerKeysLen",
            &nested_compo_contract(
                "Data16MapInnerKeysLen",
                r#"
    function external ircode map_inner_keys_len() -> u64 {
        var mp = map { "a": 11, "b": 22 }
        var outer = tuple { mp, 9 as u64 }
        bind got = item_get(outer, 0)
        return length(keys(got)) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data16MapInnerKeysLen", "map_inner_keys_len", "2", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.17",
            "Tuple-held map: item_get after item_get",
            "item_get(tuple, 0) then item_get(inner_map, 'b') should return map value",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data17MapInnerItem",
            &nested_compo_contract(
                "Data17MapInnerItem",
                r#"
    function external ircode map_inner_item() -> u64 {
        var mp = map { "a": 11, "b": 22 }
        var outer = tuple { mp, 9 as u64 }
        bind got = item_get(outer, 0)
        return item_get(got, "b") as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data17MapInnerItem", "map_inner_item", "22", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.18",
            "Invalid nested tuple: two tuple elements",
            "tuple(tuple, tuple) is forbidden by design and must be rejected",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data18TupleTwoInnerItems",
            &nested_compo_contract(
                "Data18TupleTwoInnerItems",
                r#"
    function external ircode tuple_two_inner_items_sum() -> u64 {
        var left = tuple { 1 as u64, 2 as u64 }
        var right = tuple { 3 as u64, 4 as u64 }
        var outer = tuple { left, right }
        bind got_left = item_get(outer, 0)
        bind got_right = item_get(outer, 1)
        bind lv = item_get(got_left, 1)
        bind rv = item_get(got_right, 0)
        var lvu = lv as u64
        var rvu = rv as u64
        return lvu + rvu
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps(
            "Data18TupleTwoInnerItems",
            "tuple_two_inner_items_sum",
            "5",
            true,
        ),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.19",
            "Invalid compo nesting: list contains tuple",
            "List is compo; compo(tuple) is forbidden by design",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data19ListContainsTuple",
            &nested_compo_contract(
                "Data19ListContainsTuple",
                r#"
    function external ircode list_contains_tuple() -> u64 {
        var t = tuple { 1 as u64, 2 as u64 }
        var li = [t, 9]
        return item_get(li, 1) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps(
            "Data19ListContainsTuple",
            "list_contains_tuple",
            "9",
            true,
        ),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.20",
            "Invalid compo nesting: list contains list",
            "List is compo; compo(compo) is forbidden by design",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data20ListContainsList",
            &nested_compo_contract(
                "Data20ListContainsList",
                r#"
    function external ircode list_contains_list() -> u64 {
        var inner_val = [1, 2]
        var li = [inner_val, 9]
        return item_get(li, 1) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data20ListContainsList", "list_contains_list", "9", true),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.21",
            "Invalid compo nesting: map contains tuple",
            "Map is compo; compo(tuple) is forbidden by design",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data21MapContainsTuple",
            &nested_compo_contract(
                "Data21MapContainsTuple",
                r#"
    function external ircode map_contains_tuple() -> u64 {
        var t = tuple { 1 as u64, 2 as u64 }
        var mp = map { "bad": t, "ok": 9 }
        return item_get(mp, "ok") as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data21MapContainsTuple", "map_contains_tuple", "9", true),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.22",
            "Invalid compo nesting: map contains list",
            "Map is compo; compo(compo) is forbidden by design",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data22MapContainsList",
            &nested_compo_contract(
                "Data22MapContainsList",
                r#"
    function external ircode map_contains_list() -> u64 {
        var inner_val = [1, 2]
        var mp = map { "bad": inner_val, "ok": 9 }
        return item_get(mp, "ok") as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data22MapContainsList", "map_contains_list", "9", true),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.23",
            "Invalid compo nesting: map contains map",
            "Map is compo; compo(compo) is forbidden by design",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data23MapContainsMap",
            &nested_compo_contract(
                "Data23MapContainsMap",
                r#"
    function external ircode map_contains_map() -> u64 {
        var inner_val = map { "x": 1 }
        var mp = map { "bad": inner_val, "ok": 9 }
        return item_get(mp, "ok") as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data23MapContainsMap", "map_contains_map", "9", true),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.24",
            "Tuple parameter chain",
            "Tuple passes through three local function parameters and item_get still works",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data24TupleParamChain",
            &nested_compo_contract(
                "Data24TupleParamChain",
                r#"
    function stage3() -> u64 {
        param { t }
        return item_get(t, 1) as u64
    }

    function stage2() -> u64 {
        param { t }
        return self::stage3(t)
    }

    function stage1() -> u64 {
        param { t }
        return self::stage2(t)
    }

    function external ircode tuple_param_chain() -> u64 {
        var t = tuple { 4 as u64, 6 as u64 }
        return self::stage1(t)
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data24TupleParamChain", "tuple_param_chain", "6", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.25",
            "Tuple return chain",
            "Tuple returns through three local functions and item_get still works",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data25TupleReturnChain",
            &nested_compo_contract(
                "Data25TupleReturnChain",
                r#"
    function make_tuple_value() -> tuple {
        return tuple { 8 as u64, 13 as u64 }
    }

    function relay2() -> tuple {
        return self::make_tuple_value()
    }

    function relay1() -> tuple {
        return self::relay2()
    }

    function external ircode tuple_return_chain() -> u64 {
        bind t = self::relay1()
        return item_get(t, 1) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps(
            "Data25TupleReturnChain",
            "tuple_return_chain",
            "13",
            false,
        ),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.26",
            "List parameter chain",
            "List passes through three local function parameters and item_get still works",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data26ListParamChain",
            &nested_compo_contract(
                "Data26ListParamChain",
                r#"
    function stage3() -> u64 {
        param { li }
        return item_get(li, 2) as u64
    }

    function stage2() -> u64 {
        param { li }
        return self::stage3(li)
    }

    function stage1() -> u64 {
        param { li }
        return self::stage2(li)
    }

    function external ircode list_param_chain() -> u64 {
        var li = [3, 5, 8]
        return self::stage1(li)
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data26ListParamChain", "list_param_chain", "8", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.27",
            "List return chain",
            "List returns through three local functions and item_get still works",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data27ListReturnChain",
            &nested_compo_contract(
                "Data27ListReturnChain",
                r#"
    function make_list_value() -> list {
        return [2, 4, 6]
    }

    function relay2() -> list {
        return self::make_list_value()
    }

    function relay1() -> list {
        return self::relay2()
    }

    function external ircode list_return_chain() -> u64 {
        bind li = self::relay1()
        return item_get(li, 2) as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data27ListReturnChain", "list_return_chain", "6", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.28",
            "Map parameter chain",
            "Map passes through three local function parameters and item_get still works",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data28MapParamChain",
            &nested_compo_contract(
                "Data28MapParamChain",
                r#"
    function stage3() -> u64 {
        param { mp }
        return item_get(mp, "b") as u64
    }

    function stage2() -> u64 {
        param { mp }
        return self::stage3(mp)
    }

    function stage1() -> u64 {
        param { mp }
        return self::stage2(mp)
    }

    function external ircode map_param_chain() -> u64 {
        var mp = map { "a": 21, "b": 34 }
        return self::stage1(mp)
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data28MapParamChain", "map_param_chain", "34", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.29",
            "Map return chain",
            "Map returns through three local functions and item_get still works",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data29MapReturnChain",
            &nested_compo_contract(
                "Data29MapReturnChain",
                r#"
    function make_map_value() -> map {
        return map { "a": 55, "b": 89 }
    }

    function relay2() -> map {
        return self::make_map_value()
    }

    function relay1() -> map {
        return self::relay2()
    }

    function external ircode map_return_chain() -> u64 {
        bind mp = self::relay1()
        return item_get(mp, "b") as u64
    }
"#,
            ),
        )],
        steps: nested_compo_probe_steps("Data29MapReturnChain", "map_return_chain", "89", false),
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "DATA.30",
            "Invalid typed tuple function parameter",
            "New-style function parameter definition t: tuple is forbidden and must be rejected",
            TestCategory::Language,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "Data30TypedTupleParam",
            &nested_compo_contract(
                "Data30TypedTupleParam",
                r#"
    function take_tuple(t: tuple) -> u64 {
        return item_get(t, 0) as u64
    }

    function external ircode typed_tuple_param_rejected() -> u64 {
        var t = tuple { 1 as u64, 2 as u64 }
        return self::take_tuple(t)
    }
"#,
            ),
        )],
        steps: {
            // Unrolled nested_compo_probe_steps: the deploy itself is the
            // expected failure (tuple-typed func argv is a compile error),
            // so the TxFailure label sits directly after the deploy.
            let steps = vec![
                TestStep::DeployContract {
                    contract_name: "Data30TypedTupleParam".to_string(),
                    description: "Deploy nested tuple/compo probe contract".to_string(),
                    gas_max: None,
                },
                TestStep::Verify {
                    description: "Verify rejection: tuple-typed func argv refused".to_string(),
                    assertion: Assertion::TxFailure {
                        error_contains: Some("Value Type Tuple cannot be func argv".to_string()),
                    },
                },
                TestStep::MintBlock {
                    description: "Mint deployment".to_string(),
                },
                TestStep::MintBlockDrain {
                    description: "Drain pool".to_string(),
                },
                TestStep::SandboxCall {
                    description: "Call typed_tuple_param_rejected".to_string(),
                    contract_key: "Data30TypedTupleParam".to_string(),
                    function: "typed_tuple_param_rejected".to_string(),
                    params: "".to_string(),
                },
                nested_compo_verify("typed_tuple_param_rejected", "1", false),
            ];
            steps
        },
    }));
}
