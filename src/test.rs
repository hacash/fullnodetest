#[cfg(test)]
mod test {

    use field::*;
    use sys::*;

    fn compile_contract(source: &str) -> sys::Ret<vm::fitshc::compiler::FitshCompileOutput> {
        // Snapshot snippets: `inherit [<name>]` / `library [<name>]` compile
        // against the simulation placeholder addresses (addresses are not
        // allowed in source). Same helper the rest of the corpus uses.
        crate::testing::compile_fitsh_contract(source)
    }

    #[test]
    fn amm_contract_compiles() {
        let code = crate::testing::contracts::amm_contract();
        let result = compile_contract(&code);
        assert!(
            result.is_ok(),
            "AMM contract should compile: {:?}",
            result.err()
        );
        let (contract, _, name) = result.unwrap();
        if !name.is_empty() {
            assert_eq!(name, "HacSatAMM");
        }
        assert!(contract.into_sto().encode().len() > 0);
    }

    #[test]
    fn hacd_frac_contract_compiles() {
        let code = crate::testing::contracts::hacd_frac_contract();
        let result = compile_contract(&code);
        assert!(
            result.is_ok(),
            "HacdFrac contract should compile: {:?}",
            result.err()
        );
        let (contract, _, name) = result.unwrap();
        if !name.is_empty() {
            assert_eq!(name, "HacdFrac");
        }
        assert!(contract.into_sto().encode().len() > 0);
    }

    fn compile_contract_code(code: String, expected_name: &str) {
        let result = compile_contract(&code);
        assert!(
            result.is_ok(),
            "{} should compile: {:?}",
            expected_name,
            result.err()
        );
        let (contract, _, name) = result.unwrap();
        if !name.is_empty() {
            assert_eq!(name, expected_name);
        }
        assert!(contract.into_sto().encode().len() > 0);
    }

    fn replace_contract_refs(mut code: String, names: &[&str]) -> String {
        let seed = Account::create_by_password("compile_lib_contract_addr_seed")
            .expect("generate seed account for lib addresses");
        let base_addr = Address::from(*seed.address());
        for (idx, name) in names.iter().enumerate() {
            let nonce = Uint4::from((idx as u32) + 1);
            let lib_addr = vm::ContractAddress::calculate(
                &base_addr,
                &nonce,
                &mainnet::params::address_policy(),
            )
            .unwrap()
            .to_readable();
            code = code.replace(&format!("{{{{{}}}}}", name), &lib_addr);
        }
        code
    }

    #[test]
    fn asset_hac_contract_family_compiles() {
        compile_contract_code(
            crate::testing::contracts::asset_codec_lib_contract(),
            "AssetCodecLib",
        );
        compile_contract_code(
            crate::testing::contracts::amm_math_lib_contract(),
            "AmmMathLib",
        );
        compile_contract_code(
            crate::testing::contracts::rent_guard_lib_contract(),
            "RentGuardLib",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::asset_hac_rent_mixin_contract(),
                &["RentGuardLib"],
            ),
            "AssetHacRentMixin",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::asset_hac_pool_core_contract(),
                &["AssetCodecLib", "AmmMathLib", "RentGuardLib"],
            ),
            "AssetHacPoolCore",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::asset_hac_pair_template_contract(),
                &["AssetHacPoolCore", "AssetHacRentMixin"],
            ),
            "AssetHacPairTemplate",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::asset_1001_hac_pair_contract(),
                &["AssetHacPoolCore", "AssetHacRentMixin"],
            ),
            "Asset1001HacPair",
        );
    }

    #[test]
    fn stable_asset_contract_family_compiles() {
        compile_contract_code(
            crate::testing::contracts::stable_asset_math_lib_contract(),
            "StableAssetMathLib",
        );
        compile_contract_code(
            crate::testing::contracts::rent_guard_lib_contract(),
            "RentGuardLib",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::stable_asset_rent_mixin_contract(),
                &["RentGuardLib"],
            ),
            "StableAssetRentMixin",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::stable_asset_pool_core_contract(),
                &["StableAssetMathLib", "RentGuardLib"],
            ),
            "StableAssetPoolCore",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::stable_asset_pair_template_contract(),
                &["StableAssetPoolCore", "StableAssetRentMixin"],
            ),
            "StableAssetPairTemplate",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::stable_usd_1001_1012_pair_contract(),
                &["StableAssetPoolCore", "StableAssetRentMixin"],
            ),
            "StableUSD1001_1012Pair",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::stable_usd_1001_1020_pair_contract(),
                &["StableAssetPoolCore", "StableAssetRentMixin"],
            ),
            "StableUSD1001_1020Pair",
        );
    }

    #[test]
    fn share_managed_account_contract_family_compiles() {
        compile_contract_code(
            crate::testing::contracts::share_threshold_codecall_lib_contract(),
            "ShareThresholdCodecallLib",
        );
        const SHARES: [u64; 21] = [
            1, 2, 3, 4, 5, 6, 7, 2, 3, 7, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 5,
        ];
        let managers = (1..=21)
            .map(|idx| {
                let acc = Account::create_by_password(&format!("compile_share_manager_{idx:02}"))
                    .unwrap();
                (Address::from(*acc.address()).to_readable(), SHARES[idx - 1])
            })
            .collect::<Vec<_>>();
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::share_managed_asset_account_contract(&managers),
                &["ShareThresholdCodecallLib"],
            ),
            "ShareManagedAssetAccount",
        );
    }

    #[test]
    fn string_map_parser_contract_family_compiles() {
        compile_contract_code(
            crate::testing::contracts::string_map_parser_contract(),
            "StringMapParser",
        );
        compile_contract_code(
            replace_contract_refs(
                crate::testing::contracts::string_map_parser_harness_contract(),
                &["StringMapParser"],
            ),
            "StringMapParserHarness",
        );
    }

    #[test]
    fn append_list_item_no_compo_op_not_match() {
        let script = r##"
param { _ }
var li = [1, 2, 3]
append(li, 4)
return length(li) as u64
"##;
        let result = crate::testing::vm_exec::execute_lang_with_params(script, "0:u64");
        if let Err(e) = &result {
            panic!("append failed: {e:?}");
        }
        let v = result.expect("append(list, item) must not fault");

        assert_eq!(
            format!("{:?}", v),
            "U64(4)",
            "append should yield a 4-element list, got {:?}",
            v
        );
    }

    #[test]
    fn back_list_returns_last() {
        let result = crate::testing::vm_exec::execute_lang_with_params(
            "param { a b } var last = take_last([10, 20, 30]) return last as u64",
            "0:u64,0:u64",
        );
        match &result {
            Ok(v) => {
                let s = format!("{:?}", v);
                assert!(
                    s.contains("U64(30)"),
                    "Expected take_last([10,20,30])=30, got {}",
                    s
                );
            }
            Err(e) => panic!("take_last(list) should succeed, got {e:?}"),
        }
    }

    #[test]
    fn cast_fail_u8_overflow() {
        let result = crate::testing::vm_exec::execute_lang_with_params(
            "param { a } return a as u8",
            "256:u64",
        );

        let err = result.expect_err("casting 256 to u8 must fault, not succeed");
        let text = format!("{:?}", err);
        assert!(
            text.contains("CastFail(501)") && text.contains("cannot cast U64(256)"),
            "expected a CastFail(501) narrowing fault, got {}",
            text
        );
    }

    #[test]
    fn recent_vm_opcodes_and_native_slots_have_frozen_layout() {
        let req = vm::Bytecode::REQ;
        assert_eq!(req as u8, 0xea);
        assert_eq!(
            (
                req.metadata().param,
                req.metadata().input,
                req.metadata().output
            ),
            (0, 2, 0)
        );
        assert_eq!(vm::Bytecode::parse("REQ"), Some(req));
        assert_eq!(vm::Bytecode::parse("PRINT"), None);

        let monce = vm::Bytecode::MONCE;
        assert_eq!(monce as u8, 0x74);
        assert_eq!(vm::Bytecode::parse("MONCE"), Some(monce));
        let mpatch = vm::Bytecode::MPATCH;
        assert_eq!(mpatch as u8, 0x76);
        assert_eq!(vm::Bytecode::parse("MPATCH"), Some(mpatch));

        let codes = vm::lang::lang_to_bytecode(
            "require \"denied\", true\nreturn 1",
            &mainnet::params::address_policy(),
        )
        .expect("require must compile");
        assert!(codes.contains(&(req as u8)), "expected REQ in {codes:02x?}");

        let init_codes =
            vm::lang::lang_to_bytecode("return memory_init(0)", &mainnet::params::address_policy())
                .expect("memory_init must compile");
        assert!(
            init_codes
                .windows(2)
                .any(|w| w == [vm::Bytecode::NTCTL as u8, 81]),
            "expected NTCTL memory_init(81) in {init_codes:02x?}"
        );
    }

    #[test]
    fn map_compo_pack_error_repro() {
        let code = crate::testing::contracts::container_contract();
        let compile_ok = compile_contract(&code);
        assert!(
            compile_ok.is_ok(),
            "MapCompoTest should compile: {:?}",
            compile_ok.err()
        );

        let script = r##"
param { _ }
var mp = map { "key": "value" }
return mp["key"]
"##;
        let v = crate::testing::vm_exec::execute_lang_with_params(script, "0:u64")
            .expect("map literal pack + lookup must succeed");

        assert_eq!(
            format!("{:?}", v),
            "Bytes([118, 97, 108, 117, 101])",
            "mp[\"key\"] should return the packed value bytes, got {:?}",
            v
        );
    }

    #[test]
    fn map_compo_itemget_repro() {
        let script = r##"
param { _ }
var mp = map { "name": "test", "value": "123" }
return mp["name"]
"##;
        let v = crate::testing::vm_exec::execute_lang_with_params(script, "0:u64")
            .expect("map key lookup must succeed");

        assert_eq!(
            format!("{:?}", v),
            "Bytes([116, 101, 115, 116])",
            "mp[\"name\"] should return the \"test\" bytes, got {:?}",
            v
        );
    }

    #[test]
    fn hacd_protocol_parser_contract_compiles() {
        let code = crate::testing::contracts::hacd_protocol_parser_contract();
        let result = compile_contract(&code);
        assert!(
            result.is_ok(),
            "HacdProtocolParser should compile: {:?}",
            result.err()
        );
        let (contract, _, name) = result.unwrap();
        if !name.is_empty() {
            assert_eq!(name, "HacdProtocolParser");
        }
        assert!(contract.into_sto().encode().len() > 0);
    }

    #[test]
    fn control_flow_contract_compiles() {
        let code = crate::testing::contracts::control_flow_contract();
        let result = compile_contract(&code);
        assert!(
            result.is_ok(),
            "ControlFlowTest should compile: {:?}",
            result.err()
        );
        let (contract, _, name) = result.unwrap();
        if !name.is_empty() {
            assert_eq!(name, "ControlFlowTest");
        }
        assert!(contract.into_sto().encode().len() > 0);
    }

    #[test]
    fn dynamic_pack_requires_bytecode_and_rejects_unproved_ir_arity() {
        use vm::Bytecode::*;

        let source = crate::testing::contracts::compo_deep_contract();
        let (contract, _, _) = compile_contract(&source).unwrap();
        let sto = contract.into_sto();
        for (name, op) in [
            ("op_packlist_zero", PACKLIST),
            ("op_packtuple_zero", PACKTUPLE),
            ("op_packmap_dup_key", PACKMAP),
        ] {
            let entry = sto
                .userfuncs
                .as_list()
                .iter()
                .find(|f| f.sign.to_vec() == vm::calc_func_sign(name).to_vec())
                .expect("missing dynamic PACK probe");
            let pkg = vm::CodePkg::try_from(&entry.code_stuff).unwrap();
            assert_eq!(pkg.code_type().unwrap(), vm::CodeType::Bytecode);
            let mut expected = if op == PACKMAP {
                vec![
                    ALLOC as u8,
                    4,
                    ROLL0 as u8,
                    P0 as u8,
                    UNPACK as u8,
                    GET as u8,
                    0,
                    GET as u8,
                    1,
                    GET as u8,
                    0,
                    GET as u8,
                    2,
                    GET as u8,
                    3,
                ]
            } else {
                vec![ALLOC as u8, 1, ROLL0 as u8, PUT as u8, 0, GET as u8, 0]
            };
            expected.extend([op as u8, RET as u8]);
            assert_eq!(pkg.data, expected, "{name}");

            let ir = format!(
                "use pragma 0.1.0\ncontract Probe {{ function external ircode f(n: u64) -> u64 \
                 {{ bytecode {{ GET 0 {op:?} RET }} }} }}"
            );
            let err = compile_contract(&ir)
                .err()
                .expect("unknown PACK arity in IR");
            assert!(
                err.to_string().contains("unknown stack effect"),
                "{name}: {err}"
            );
        }
    }

    #[test]
    fn coverage_gap_contracts_compile() {
        let sources = [
            (
                "FinMathTest",
                crate::testing::contracts::fin_math_contract(),
            ),
            (
                "BitwiseEdgeTest",
                crate::testing::contracts::bitwise_boundary_contract(),
            ),
            (
                "CmpEdgeTest",
                crate::testing::contracts::comparison_boundary_contract(),
            ),
            (
                "CastEdgeTest",
                crate::testing::contracts::type_cast_boundary_contract(),
            ),
            (
                "ContainerEdgeTest",
                crate::testing::contracts::container_edge_contract(),
            ),
            (
                "HeapEdgeTest",
                crate::testing::contracts::heap_edge_contract(),
            ),
            (
                "StackRawTest",
                crate::testing::contracts::stack_raw_contract(),
            ),
            (
                "CompoundAssignTest",
                crate::testing::contracts::compound_assign_contract(),
            ),
            (
                "CompoDeepTest",
                crate::testing::contracts::compo_deep_contract(),
            ),
            ("KvDeepTest", crate::testing::contracts::kv_deep_contract()),
            (
                "LocalRawTest",
                crate::testing::contracts::local_raw_contract(),
            ),
            (
                "HeapDeepTest",
                crate::testing::contracts::heap_deep_contract(),
            ),
            (
                "LogEdgeTest",
                crate::testing::contracts::log_edge_contract(),
            ),
            (
                "MathEdgeTest",
                crate::testing::contracts::math_edge_contract(),
            ),
            (
                "AsciiEdgeTest",
                crate::testing::contracts::ascii_edge_contract(),
            ),
            (
                "RawMiscTest",
                crate::testing::contracts::raw_misc_contract(),
            ),
            (
                "PermIntentGate",
                crate::testing::contracts::perm_intent_gates_contract(),
            ),
            (
                "PermDeferGate",
                crate::testing::contracts::perm_defer_gates_contract(),
            ),
            (
                "PermCallEdges",
                crate::testing::contracts::perm_call_edges_contract(),
            ),
            (
                "PermSpliceLib",
                crate::testing::contracts::perm_splice_lib_contract(),
            ),
            (
                "PermUpperGrand",
                crate::testing::contracts::perm_upper_grand_contract(),
            ),
            (
                "PermTransferWitness",
                crate::testing::contracts::perm_transfer_witness_contract(),
            ),
            (
                "PermUpdateSpare",
                crate::testing::contracts::perm_update_spare_contract(),
            ),
            (
                "PermUpdateLocked",
                crate::testing::contracts::perm_update_locked_contract(),
            ),
            (
                "PermEffectMatrix",
                crate::testing::contracts::perm_effect_matrix_contract(),
            ),
        ];
        for (name, code) in sources {
            let result = compile_contract(&code);
            assert!(
                result.is_ok(),
                "{} should compile: {:?}",
                name,
                result.err()
            );
            let (contract, _, compiled_name) = result.unwrap();
            if !compiled_name.is_empty() {
                assert_eq!(compiled_name, name);
            }
            assert!(contract.into_sto().encode().len() > 0);
        }
    }

    #[test]
    fn sixteen_argument_function_panics_the_compiler() {
        let normalized = crate::testing::contracts::normalize_fitsh_source(
            &crate::testing::contracts::perm_call_sixteen_contract(),
        );
        let result = std::panic::catch_unwind(|| {
            let _ = vm::fitshc::compile(&normalized, &mainnet::params::address_policy());
        });
        assert!(
            result.is_err(),
            "16-param function must not compile cleanly; if this fails the compiler was fixed"
        );
    }

    #[test]
    fn hostile_compile_inputs_do_not_panic_the_compiler() {
        let cases: Vec<(&str, String)> = vec![

            (
                "deep_parens",
                format!(
                    "contract T {{ function external f() -> u64 {{ return {}1{} }} }}",
                    "(".repeat(120),
                    ")".repeat(120)
                ),
            ),

            (
                "long_chain",
                format!(
                    "contract T {{ function external f() -> u64 {{ return 1{} }} }}",
                    " + 1".repeat(5000)
                ),
            ),

            (
                "huge_literal",
                "contract T { function external f() -> u64 { return 99999999999999999999999 } }"
                    .to_string(),
            ),

            (
                "duplicate_fn",
                "contract T { function external f() -> u64 { return 1 } function external f() -> u64 { return 2 } }"
                    .to_string(),
            ),

            (
                "native_named_fn",
                "contract T { function external sha256() -> u64 { return 1 } }".to_string(),
            ),

            ("empty_contract", "contract T { }".to_string()),
        ];
        for (name, src) in cases {
            let normalized = crate::testing::contracts::normalize_fitsh_source(&src);
            // Match the compiler CLI's larger stack for deeply nested source in debug builds.
            let result = std::thread::Builder::new()
                .stack_size(32 * 1024 * 1024)
                .spawn(move || {
                    let _ = vm::fitshc::compile(&normalized, &mainnet::params::address_policy());
                })
                .expect("spawn compiler thread")
                .join();
            assert!(
                result.is_ok(),
                "compiler must not panic on {} (panic: {:?})",
                name,
                result.err()
            );
        }
    }

    #[test]
    fn advanced_perm_linked_contracts_compile() {
        let stand_in = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
        let sources = [
            (
                "PermIntentOwner",
                crate::testing::contracts::perm_intent_owner_contract()
                    .replace("{{PermIntentForeign}}", stand_in),
            ),
            (
                "PermSpliceHost",
                crate::testing::contracts::perm_splice_host_contract()
                    .replace("{{PermSpliceLib}}", stand_in),
            ),
            (
                "PermUpperParent",
                crate::testing::contracts::perm_upper_parent_contract()
                    .replace("{{PermUpperGrand}}", stand_in),
            ),
            (
                "PermUpperChild",
                crate::testing::contracts::perm_upper_child_contract()
                    .replace("{{PermUpperParent}}", stand_in),
            ),
            (
                "PermUpdateGate",
                crate::testing::contracts::perm_update_gate_contract()
                    .replace("{{PermUpdateSpare}}", stand_in),
            ),
            (
                "PermDeferPeerB",
                crate::testing::contracts::perm_defer_peer_b_contract()
                    .replace("{{PermDeferDeepA}}", stand_in),
            ),
            (
                "PermIntentCross",
                crate::testing::contracts::perm_intent_cross_contract()
                    .replace("{{PermIntentPeer}}", stand_in),
            ),
            (
                "PermIntentUpdGate",
                crate::testing::contracts::perm_intent_upd_contract()
                    .replace("{{PermUpdateSpare}}", stand_in),
            ),
        ];
        for (name, code) in sources {
            let result = compile_contract(&code);
            assert!(
                result.is_ok(),
                "{} should compile: {:?}",
                name,
                result.err()
            );
            let (contract, _, compiled_name) = result.unwrap();
            if !compiled_name.is_empty() {
                assert_eq!(compiled_name, name);
            }
            assert!(contract.into_sto().encode().len() > 0);
        }
    }

    #[test]
    fn call_perm_usecode_targets_do_not_emit_param_unpack_prologue() {
        use vm::{Bytecode, calc_func_sign};

        let code = crate::testing::contracts::call_perm_callee_contract();
        let result = compile_contract(&code);
        assert!(
            result.is_ok(),
            "CallPermCallee should compile: {:?}",
            result.err()
        );
        let (contract, _, _) = result.unwrap();
        let sto = contract.into_sto();

        let mut found = false;
        for func in sto.userfuncs.as_list() {
            if func.sign.to_vec() == calc_func_sign("cc_pure_op").to_vec() {
                found = true;
                let pkg = vm::CodePkg::try_from(&func.code_stuff).unwrap();
                let bytes = pkg.data;
                assert!(
                    bytes.len() >= 2,
                    "cc_pure_op bytecode unexpectedly short: {}",
                    hex::encode(&bytes)
                );
                assert_ne!(
                    bytes[0],
                    Bytecode::UNPACK as u8,
                    "cc_pure_op should not start with UNPACK prologue: {}",
                    hex::encode(&bytes)
                );
                assert!(
                    !bytes.windows(3).any(|w| {
                        w[0] == Bytecode::UNPACK as u8
                            || (w[0] == Bytecode::ROLL0 as u8 && w[1] == Bytecode::P0 as u8)
                    }),
                    "cc_pure_op unexpectedly contains param-unpack markers: {}",
                    hex::encode(&bytes)
                );
            }
        }

        assert!(found, "cc_pure_op not found in compiled CallPermCallee");
    }
}
