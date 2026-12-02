use crate::testing::*;

fn deploy_then_call(
    contract_name: &str,
    call_description: &str,
    function: &str,
    params: &str,
) -> Vec<TestStep> {
    vec![
        TestStep::DeployContract {
            contract_name: contract_name.to_string(),
            description: format!("Deploy {}", contract_name),
            gas_max: None,
        },
        TestStep::MintBlock {
            description: "Mint deployment transaction".to_string(),
        },
        TestStep::SandboxCall {
            description: call_description.to_string(),
            contract_key: contract_name.to_string(),
            function: function.to_string(),
            params: params.to_string(),
        },
    ]
}

fn success_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    contract_name: &str,
    contract_source: &str,
    steps: Vec<TestStep>,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            name,
            description,
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(contract_name, contract_source)],
        steps,
    }));
}

fn failure_case(
    registry: &mut TestRegistry,
    id: &str,
    name: &str,
    description: &str,
    contract_name: &str,
    contract_source: &str,
    mut steps: Vec<TestStep>,
    error_contains: &str,
) {
    steps.push(TestStep::Verify {
        description: "Verify the pinned fault".to_string(),
        assertion: Assertion::TxFailure {
            error_contains: Some(error_contains.to_string()),
        },
    });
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
        contracts: vec![make_contract_source(contract_name, contract_source)],
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    let bit = "BitwiseEdgeTest";
    let bit_src = bitwise_boundary_contract();

    failure_case(
        registry,
        "1.10.6",
        "BSHL rejects a shift at the u64 width",
        "u64 checked_shl faults when the shift amount reaches the bit width",
        bit,
        &bit_src,
        deploy_then_call(bit, "Call shl_u64(1, 64)", "shl_u64", "1:u64,64:u64"),
        "Arithmetic(90): bit left shift overflow between U64(1) and U64(64)",
    );
    failure_case(
        registry,
        "1.10.7",
        "BSHR rejects a shift at the u64 width",
        "u64 checked_shr faults when the shift amount reaches the bit width",
        bit,
        &bit_src,
        deploy_then_call(bit, "Call shr_u64(1, 64)", "shr_u64", "1:u64,64:u64"),
        "Arithmetic(90): bit right shift overflow between U64(1) and U64(64)",
    );
    success_case(
        registry,
        "1.10.8",
        "shift by zero is the identity",
        "a << 0 and a >> 0 both return a unchanged (runtime operands)",
        bit,
        &bit_src,
        {
            let mut steps =
                deploy_then_call(bit, "Call shift_zero(8, 0)", "shift_zero", "8:u64,0:u64");
            steps.push(TestStep::Verify {
                description: "Verify (8 << 0) + (8 >> 0) = 16".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "16".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.10.9",
        "BSHL keeps the u64 top bit and drops past it",
        "1 << 63 = 2^63 survives; 3 << 63 loses the overwritten bit without faulting",
        bit,
        &bit_src,
        {
            let mut steps = deploy_then_call(
                bit,
                "Call shl_high_bit(3, 63)",
                "shl_high_bit",
                "3:u64,63:u64",
            );
            steps.push(TestStep::Verify {
                description: "Verify 3 << 63 = 2^63 (the dropped bit does not fault)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9223372036854775808".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.10.10",
        "BSHL rejects a shift at the u128 width",
        "u128 checked_shl faults at shift 128",
        bit,
        &bit_src,
        deploy_then_call(bit, "Call shl_u128(1, 128)", "shl_u128", "1:u128,128:u128"),
        "Arithmetic(90): bit left shift overflow between U128(1) and U128(128)",
    );
    success_case(
        registry,
        "1.10.11",
        "u128 shifts carry the top bit",
        "u64range << 1 doubles within u128 and >> 1 returns, exercising the u128 shift path with u64-window results",
        bit,
        &bit_src,
        {
            let mut steps = deploy_then_call(
                bit,
                "Call shl_u128(u64max/2, 1)",
                "shl_u128",
                "9223372036854775807:u128,1:u128",
            );
            steps.push(TestStep::Verify {
                description: "Verify (2^63 - 1) << 1 = 2^64 - 2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "18446744073709551614".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call shr_u128(18446744073709551614, 1)".to_string(),
                contract_key: bit.to_string(),
                function: "shr_u128".to_string(),
                params: "18446744073709551614:u128,1:u128".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify (2^64 - 2) >> 1 = 2^63 - 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "9223372036854775807".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.10.12",
        "bitwise identities on u128 max",
        "a ^ a = 0, a | 0 == a, a & a == a through runtime operands (flag results)",
        bit,
        &bit_src,
        {
            let mut steps = deploy_then_call(
                bit,
                "Call bxor_self(u128max)",
                "bxor_self",
                "340282366920938463463374607431768211455:u128",
            );
            steps.push(TestStep::Verify {
                description: "Verify u128max ^ u128max = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call bor_zero(u128max, 0)".to_string(),
                contract_key: bit.to_string(),
                function: "bor_zero".to_string(),
                params: "340282366920938463463374607431768211455:u128,0:u128".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify u128max | 0 equals u128max".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call band_max(u128max, u128max)".to_string(),
                contract_key: bit.to_string(),
                function: "band_max".to_string(),
                params: "340282366920938463463374607431768211455:u128,340282366920938463463374607431768211455:u128".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify u128max & u128max equals u128max".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );

    let cmp = "CmpEdgeTest";
    let cmp_src = comparison_boundary_contract();
    success_case(
        registry,
        "1.9.13",
        "comparison false branches",
        "EQ / NEQ / GT / LE / GE / LT each answer false on the inverted operand order",
        cmp,
        &cmp_src,
        {
            let mut steps =
                deploy_then_call(cmp, "Call cmp_false_branches()", "cmp_false_branches", "");
            steps.push(TestStep::Verify {
                description: "Verify all inverted comparisons answered false".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.9.14",
        "u64 max boundary comparison",
        "MAX == MAX -> eq and ge true, lt false; the eq branch short-circuits to 1",
        cmp,
        &cmp_src,
        {
            let mut steps = deploy_then_call(
                cmp,
                "Call cmp_max_boundary(u64max, u64max)",
                "cmp_max_boundary",
                "18446744073709551615:u64,18446744073709551615:u64",
            );
            steps.push(TestStep::Verify {
                description: "Verify MAX vs MAX lands on the eq+ge branch".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.9.15",
        "u64 extremes comparison",
        "MAX > 0 is true and MAX <= 0 is false at the same time",
        cmp,
        &cmp_src,
        {
            let mut steps = deploy_then_call(
                cmp,
                "Call cmp_extremes(u64max, 0)",
                "cmp_extremes",
                "18446744073709551615:u64,0:u64",
            );
            steps.push(TestStep::Verify {
                description: "Verify MAX > 0 and not MAX <= 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.9.16",
        "cross-width u8 vs u16 comparison",
        "the comparison_type_cast fixture promotes u8 to u16: lt / eq / gt land on 1 / 2 / 3",
        "ComparisonTypeCastTest",
        &comparison_type_cast_contract(),
        {
            let mut steps = deploy_then_call(
                "ComparisonTypeCastTest",
                "Call cmp_u8_u16(5, 300)",
                "cmp_u8_u16",
                "5:u8,300:u16",
            );
            steps.push(TestStep::Verify {
                description: "Verify u8(5) < u16(300)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call cmp_u8_u16(200, 200)".to_string(),
                contract_key: "ComparisonTypeCastTest".to_string(),
                function: "cmp_u8_u16".to_string(),
                params: "200:u8,200:u16".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify u8(200) == u16(200) after promotion".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call cmp_u8_u16(255, 10)".to_string(),
                contract_key: "ComparisonTypeCastTest".to_string(),
                function: "cmp_u8_u16".to_string(),
                params: "255:u8,10:u16".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify u8(255) > u16(10)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.9.17",
        "cross-width u32 vs u64 comparison",
        "u32 promotes to u64: 5 < 5000000000 and MAX == MAX",
        "ComparisonTypeCastTest",
        &comparison_type_cast_contract(),
        {
            let mut steps = deploy_then_call(
                "ComparisonTypeCastTest",
                "Call cmp_u32_u64(5, 5000000000)",
                "cmp_u32_u64",
                "5:u32,5000000000:u64",
            );
            steps.push(TestStep::Verify {
                description: "Verify u32(5) < u64(5000000000)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call cmp_u32_u64(4294967295, 4294967295)".to_string(),
                contract_key: "ComparisonTypeCastTest".to_string(),
                function: "cmp_u32_u64".to_string(),
                params: "4294967295:u32,4294967295:u64".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify u32 max == u64(u32 max)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.9.18",
        "u8 max against a wider u16",
        "255 < 300 holds and 255 == 255 lands on equality",
        "ComparisonTypeCastTest",
        &comparison_type_cast_contract(),
        {
            let mut steps = deploy_then_call(
                "ComparisonTypeCastTest",
                "Call cmp_u8_max_u16(300)",
                "cmp_u8_max_u16",
                "300:u16",
            );
            steps.push(TestStep::Verify {
                description: "Verify u8max < u16(300)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call cmp_u8_max_u16(255)".to_string(),
                contract_key: "ComparisonTypeCastTest".to_string(),
                function: "cmp_u8_max_u16".to_string(),
                params: "255:u16".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify u8max == u16(255)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            });
            steps
        },
    );

    let cast = "CastEdgeTest";
    let cast_src = type_cast_boundary_contract();
    success_case(
        registry,
        "1.4.13",
        "narrowing at the exact boundary succeeds",
        "65535 as u16, 255 as u8 and u64max through u128->u64 / u64->u128 all keep their values",
        cast,
        &cast_src,
        {
            let mut steps = deploy_then_call(
                cast,
                "Call cast_boundary_successes()",
                "cast_boundary_successes",
                "",
            );
            steps.push(TestStep::Verify {
                description: "Verify every boundary narrowing held".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.4.14",
        "u64 -> u16 narrowing rejects overflow",
        "70000 does not fit u16 and the cast faults",
        cast,
        &cast_src,
        deploy_then_call(
            cast,
            "Call narrow_u64_u16(70000)",
            "narrow_u64_u16",
            "70000:u64",
        ),
        "CastFail(71): cannot cast U64(70000) to U16",
    );
    failure_case(
        registry,
        "1.4.15",
        "u64 -> u32 narrowing rejects overflow",
        "5000000000 does not fit u32 and the cast faults",
        cast,
        &cast_src,
        deploy_then_call(
            cast,
            "Call narrow_u64_u32(5000000000)",
            "narrow_u64_u32",
            "5000000000:u64",
        ),
        "CastFail(71): cannot cast U64(5000000000) to U32",
    );
    failure_case(
        registry,
        "1.4.16",
        "u128 -> u64 narrowing rejects overflow",
        "2^64 does not fit u64 and the cast faults",
        cast,
        &cast_src,
        deploy_then_call(
            cast,
            "Call narrow_u128_u64(2^64)",
            "narrow_u128_u64",
            "18446744073709551616:u128",
        ),
        "CastFail(71): cannot cast U128(18446744073709551616) to U64",
    );
    failure_case(
        registry,
        "1.4.17",
        "u128 -> u8 narrowing rejects overflow",
        "256 does not fit u8 and the cast faults",
        cast,
        &cast_src,
        deploy_then_call(
            cast,
            "Call narrow_u128_u8(256)",
            "narrow_u128_u8",
            "256:u128",
        ),
        "CastFail(71): cannot cast U128(256) to U8",
    );
    failure_case(
        registry,
        "1.4.18",
        "u32 -> u8 narrowing rejects overflow",
        "256 does not fit u8 and the cast faults",
        cast,
        &cast_src,
        deploy_then_call(cast, "Call narrow_u32_u8(256)", "narrow_u32_u8", "256:u32"),
        "CastFail(71): cannot cast U32(256) to U8",
    );
    success_case(
        registry,
        "1.4.19",
        "TIS answers false across types",
        "`a is u8` on a u64 runtime value answers false; `a is u64` answers true",
        cast,
        &cast_src,
        {
            let mut steps = deploy_then_call(
                cast,
                "Call tis_false_branch(5)",
                "tis_false_branch",
                "5:u64",
            );
            steps.push(TestStep::Verify {
                description: "Verify u64 value is not u8".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            });
            steps.push(TestStep::SandboxCall {
                description: "Call tis_true_branch(5)".to_string(),
                contract_key: cast.to_string(),
                function: "tis_true_branch".to_string(),
                params: "5:u64".to_string(),
            });
            steps.push(TestStep::Verify {
                description: "Verify u64 value is u64".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );

    let cnt = "ContainerEdgeTest";
    let cnt_src = container_edge_contract();
    success_case(
        registry,
        "1.6.14",
        "has_key answers both branches",
        "has_key is true for a present key and false for an absent one",
        cnt,
        &cnt_src,
        {
            let mut steps = deploy_then_call(
                cnt,
                "Call has_key_false_branch()",
                "has_key_false_branch",
                "",
            );
            steps.push(TestStep::Verify {
                description: "Verify both has_key branches held".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.6.15",
        "values and keys return independent lists",
        "values(mp) / keys(mp) each yield three items on a three-entry map",
        cnt,
        &cnt_src,
        {
            let mut steps = deploy_then_call(cnt, "Call values_count()", "values_count", "");
            steps.push(TestStep::Verify {
                description: "Verify keys and values both returned 3 items".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.6.16",
        "tuple_to_list converts and indexes",
        "tuple(10,20,30) becomes a 3-item list indexable from both ends",
        cnt,
        &cnt_src,
        {
            let mut steps = deploy_then_call(
                cnt,
                "Call tuple_to_list_roundtrip()",
                "tuple_to_list_roundtrip",
                "",
            );
            steps.push(TestStep::Verify {
                description: "Verify the tuple converted to an indexable list".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.6.17",
        "remove deletes a present map key and keeps the map",
        "remove(mp, a) returns the map minus the entry, still a map with the other key intact",
        cnt,
        &cnt_src,
        {
            let mut steps =
                deploy_then_call(cnt, "Call remove_present_key()", "remove_present_key", "");
            steps.push(TestStep::Verify {
                description: "Verify the map survived the missing-key remove".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.6.18",
        "storage_del on a missing key is a no-op",
        "deleting a never-written storage key succeeds silently with no rebate",
        cnt,
        &cnt_src,
        {
            let mut steps =
                deploy_then_call(cnt, "Call storage_del_missing()", "storage_del_missing", "");
            steps.push(TestStep::Verify {
                description: "Verify the missing-key delete succeeded".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.6.19",
        "memory_get on a missing key yields nil",
        "memory_get returns nil (not a fault) for an absent key",
        cnt,
        &cnt_src,
        {
            let mut steps =
                deploy_then_call(cnt, "Call memory_get_missing()", "memory_get_missing", "");
            steps.push(TestStep::Verify {
                description: "Verify the missing key read as nil".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.6.20",
        "take_first on an empty list faults",
        "take_first reverts with CompoOpOverflow instead of returning nil",
        cnt,
        &cnt_src,
        deploy_then_call(cnt, "Call take_first_empty()", "take_first_empty", ""),
        "CompoOpOverflow",
    );
    failure_case(
        registry,
        "1.6.21",
        "take_last on an empty list faults",
        "take_last reverts with CompoOpOverflow instead of returning nil",
        cnt,
        &cnt_src,
        deploy_then_call(cnt, "Call take_last_empty()", "take_last_empty", ""),
        "CompoOpOverflow",
    );
    failure_case(
        registry,
        "1.6.22",
        "append to a map faults",
        "append is a list-only operation; a map target reverts with CompoOpInvalid",
        cnt,
        &cnt_src,
        deploy_then_call(cnt, "Call append_to_map()", "append_to_map", ""),
        "CompoOpInvalid",
    );

    let heap = "HeapEdgeTest";
    let heap_src = heap_edge_contract();
    success_case(
        registry,
        "1.8.15",
        "heap read ending exactly at the segment boundary",
        "a 4-byte read at 252 covers bytes 252..256 of the one grown segment",
        heap,
        &heap_src,
        {
            let mut steps = deploy_then_call(
                heap,
                "Call heap_read_boundary_ok()",
                "heap_read_boundary_ok",
                "",
            );
            steps.push(TestStep::Verify {
                description: "Verify the boundary read succeeded".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.8.16",
        "heap read past the segment end faults",
        "a 4-byte read at 253 crosses the 256-byte segment and faults",
        heap,
        &heap_src,
        deploy_then_call(heap, "Call heap_read_overflow()", "heap_read_overflow", ""),
        "HeapError(44): read overflow",
    );
    failure_case(
        registry,
        "1.8.17",
        "typed heap read on an empty heap faults",
        "heap_read_uint(mark 0) at byte 0 of an empty heap faults",
        heap,
        &heap_src,
        deploy_then_call(
            heap,
            "Call heap_read_uint_empty()",
            "heap_read_uint_empty",
            "",
        ),
        "HeapError(44): read overflow",
    );
    success_case(
        registry,
        "1.8.18",
        "typed u64 heap read at the last full slot",
        "heap_read_uint(223) reads a u64 at byte 248, exactly filling the segment",
        heap,
        &heap_src,
        {
            let mut steps =
                deploy_then_call(heap, "Call heap_read_uint_ok()", "heap_read_uint_ok", "");
            steps.push(TestStep::Verify {
                description: "Verify the typed read returned 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.8.19",
        "typed u64 heap read past the segment faults",
        "heap_read_uint(255) starts a u64 at byte 504, beyond the grown segment",
        heap,
        &heap_src,
        deploy_then_call(
            heap,
            "Call heap_read_uint_overflow()",
            "heap_read_uint_overflow",
            "",
        ),
        "HeapError(44): read overflow",
    );
    failure_case(
        registry,
        "1.8.20",
        "heap_grow rejects more than 16 segments",
        "heap_grow(17) exceeds the per-grow segment cap",
        heap,
        &heap_src,
        deploy_then_call(heap, "Call heap_grow_over_max()", "heap_grow_over_max", ""),
        "HeapError(44): heap grow cannot exceed 16",
    );
    failure_case(
        registry,
        "1.8.21",
        "heap_grow rejects zero segments",
        "heap_grow(0) grows nothing and faults",
        heap,
        &heap_src,
        deploy_then_call(heap, "Call heap_grow_zero()", "heap_grow_zero", ""),
        "HeapError(44): heap grow cannot be empty",
    );
    success_case(
        registry,
        "1.8.22",
        "heap write ending exactly at the segment boundary",
        "heap_write_x(254, ab) fills bytes 254..256 and reads back",
        heap,
        &heap_src,
        {
            let mut steps = deploy_then_call(
                heap,
                "Call heap_write_boundary_ok()",
                "heap_write_boundary_ok",
                "",
            );
            steps.push(TestStep::Verify {
                description: "Verify the boundary write succeeded".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.8.23",
        "u8-offset heap write past the segment faults",
        "heap_write_x(255, ab) crosses the segment end and faults",
        heap,
        &heap_src,
        deploy_then_call(
            heap,
            "Call heap_write_x_overflow()",
            "heap_write_x_overflow",
            "",
        ),
        "HeapError(44): write overflow",
    );
    failure_case(
        registry,
        "1.8.24",
        "u16-offset heap write past the heap faults",
        "heap_write_xl at byte 300 is beyond the grown segment and faults",
        heap,
        &heap_src,
        deploy_then_call(
            heap,
            "Call heap_write_xl_overflow()",
            "heap_write_xl_overflow",
            "",
        ),
        "HeapError(44): write overflow",
    );

    let ca = "CompoundAssignTest";
    let ca_src = compound_assign_contract();

    success_case(
        registry,
        "1.11.48",
        "runtime u8 ADD boundary without folding",
        "254 + 1 = 255 executes the real u8 ADD check because the operands are parameters",
        ca,
        &ca_src,
        {
            let mut steps = deploy_then_call(
                ca,
                "Call add_u8_runtime(254, 1)",
                "add_u8_runtime",
                "254:u8,1:u8",
            );
            steps.push(TestStep::Verify {
                description: "Verify 254 + 1 = 255 at runtime".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "255".to_string(),
                },
            });
            steps
        },
    );
    success_case(
        registry,
        "1.11.49",
        "runtime u8 MUL boundary without folding",
        "15 * 17 = 255 executes the real u8 MUL check because the operands are parameters",
        ca,
        &ca_src,
        {
            let mut steps = deploy_then_call(
                ca,
                "Call mul_u8_runtime(15, 17)",
                "mul_u8_runtime",
                "15:u8,17:u8",
            );
            steps.push(TestStep::Verify {
                description: "Verify 15 * 17 = 255 at runtime".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "255".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.11.50",
        "u64 MUL overflow",
        "u64max * 2 faults the checked multiply",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call mul_u64_overflow(u64max, 2)",
            "mul_u64_overflow",
            "18446744073709551615:u64,2:u64",
        ),
        "Arithmetic(90): arithmetic mul check failed with U64(18446744073709551615) and U64(2)",
    );
    failure_case(
        registry,
        "1.11.51",
        "u16 POW overflow",
        "300 ** 3 = 27000000 exceeds u16",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call pow_u16_overflow(300, 3)",
            "pow_u16_overflow",
            "300:u16,3:u16",
        ),
        "Arithmetic(90): arithmetic pow check failed with U16(300) and U16(3)",
    );
    failure_case(
        registry,
        "1.11.52",
        "u32 POW overflow",
        "100000 ** 3 exceeds u32",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call pow_u32_overflow(100000, 3)",
            "pow_u32_overflow",
            "100000:u32,3:u32",
        ),
        "Arithmetic(90): arithmetic pow check failed with U32(100000) and U32(3)",
    );
    failure_case(
        registry,
        "1.11.53",
        "u64 POW overflow",
        "u64max ** 2 exceeds u64",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call pow_u64_overflow(u64max, 2)",
            "pow_u64_overflow",
            "18446744073709551615:u64,2:u64",
        ),
        "Arithmetic(90): arithmetic pow check failed with U64(18446744073709551615) and U64(2)",
    );
    failure_case(
        registry,
        "1.11.54",
        "u16 SUB underflow",
        "0 - 1 faults the checked u16 subtract",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call sub_u16_underflow(0, 1)",
            "sub_u16_underflow",
            "0:u16,1:u16",
        ),
        "Arithmetic(90): arithmetic sub check failed with U16(0) and U16(1)",
    );
    failure_case(
        registry,
        "1.11.55",
        "u128 ADD overflow",
        "u128max + 1 faults the checked u128 add",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call add_u128_overflow(u128max, 1)",
            "add_u128_overflow",
            "340282366920938463463374607431768211455:u128,1:u128",
        ),
        "Arithmetic(90): arithmetic add check failed with U128(340282366920938463463374607431768211455) and U128(1)",
    );
    failure_case(
        registry,
        "1.11.56",
        "u128 MUL overflow",
        "u128max * 2 faults the checked u128 multiply",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call mul_u128_overflow(u128max, 2)",
            "mul_u128_overflow",
            "340282366920938463463374607431768211455:u128,2:u128",
        ),
        "Arithmetic(90): arithmetic mul check failed with U128(340282366920938463463374607431768211455) and U128(2)",
    );
    success_case(
        registry,
        "1.13.8",
        "compound -= assigns through the XOP path",
        "x -= b computes 10 - 4 = 6 through the local compound-assign opcode",
        ca,
        &ca_src,
        {
            let mut steps = deploy_then_call(
                ca,
                "Call compound_sub(10, 4)",
                "compound_sub",
                "10:u64,4:u64",
            );
            steps.push(TestStep::Verify {
                description: "Verify 10 -= 4 = 6".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "6".to_string(),
                },
            });
            steps
        },
    );
    failure_case(
        registry,
        "1.13.9",
        "compound += rejects a u8 overflow",
        "255 += 1 faults the checked XOP add",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call compound_add_u8(255, 1)",
            "compound_add_u8",
            "255:u8,1:u8",
        ),
        "Arithmetic(90): arithmetic add check failed with U8(255) and U8(1)",
    );
    failure_case(
        registry,
        "1.13.10",
        "compound -= rejects a u8 underflow",
        "0 -= 1 faults the checked XOP subtract",
        ca,
        &ca_src,
        deploy_then_call(
            ca,
            "Call compound_sub_u8(0, 1)",
            "compound_sub_u8",
            "0:u8,1:u8",
        ),
        "Arithmetic(90): arithmetic sub check failed with U8(0) and U8(1)",
    );
}
