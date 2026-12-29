#[cfg(test)]
fn pick_action_func(id: &str) -> Option<(bool, Bytecode, u8, usize, ValueTy)> {
    let b = vmwire::catalog::HostInterface::mainnet().by_name(id)?;
    let op = Bytecode::try_from_u8(b.row.family).ok()?;
    Some((
        op != Bytecode::ACTION,
        op,
        b.row.id,
        b.source_arity,
        b.row.ret,
    ))
}

#[cfg(test)]
mod r8_builtin_return_table_tests {
    use super::*;
    use crate::ir::L1Ty;

    #[test]
    fn ir_fn_table_matches_vm_opcodes() {
        // the table is exhaustive over IrFn; these asserts pin the bucket
        // boundaries (precise / Dynamic residents / Opaque).
        let l1_of_fn = |name: &str| -> (IrFn, crate::ir::L1Ty) {
            let (f, _, _, _, _) = IrFn::from_name(name).expect("IrFn variant");
            (f, ir_fn_return_l1(f))
        };
        assert_eq!(l1_of_fn("size"), (IrFn::size, L1Ty::Scalar(ValueTy::U16)));
        assert_eq!(
            l1_of_fn("length"),
            (IrFn::length, L1Ty::Scalar(ValueTy::U32))
        );
        assert_eq!(l1_of_fn("byte").1, L1Ty::Scalar(ValueTy::U8));
        assert_eq!(l1_of_fn("type_id").1, L1Ty::Scalar(ValueTy::U8));
        assert_eq!(l1_of_fn("type_is").1, L1Ty::Scalar(ValueTy::Bool));
        assert_eq!(l1_of_fn("has_key").1, L1Ty::Scalar(ValueTy::Bool));
        for name in [
            "buf_cut",
            "buf_set",
            "buf_left",
            "buf_right",
            "buf_left_drop",
            "buf_right_drop",
            "heap_read",
            // C2 precise-model additions (executor-verified):
            "item_concat",   // ITEMCAT: list -> bytes
            "memory_patch",  // MPATCH: sha2(final)
            "storage_patch", // SPATCH: sha2 digest (was mis-tabled Nil pre-C2)
        ] {
            let (f, l1) = l1_of_fn(name);
            assert_eq!(l1, L1Ty::Scalar(ValueTy::Bytes), "IrFn::{f:?}");
        }
        for name in [
            "new_list",
            "new_map",
            "tuple_to_list",
            "keys",
            "values",
            "clone",
            "insert",
            "remove",
            "clear",
            "merge",
            "append",
            "item_set",
        ] {
            let (f, l1) = l1_of_fn(name);
            assert_eq!(l1, L1Ty::Scalar(ValueTy::Compo), "IrFn::{f:?}");
        }
        for name in [
            "storage_new",
            "storage_del",
            "storage_edit",
            "storage_rent",
            "storage_recv",
            "global_put",
            "memory_put",
            "status_put",
            "heap_write",
            "heap_write_x",
            "heap_write_xl",
            "heap_grow",
            "unpack",
            "local_alloc",
            "local_x_put",
            "memory_once",
        ] {
            let (f, l1) = l1_of_fn(name);
            assert_eq!(l1, L1Ty::Scalar(ValueTy::Nil), "IrFn::{f:?}");
        }
        // Permanent Dynamic residents (C2 negative list: storage_load etc.).
        for name in [
            "storage_load",
            "storage_stat",
            "global_get",
            "memory_get",
            "memory_take",
            "status_get",
            "heap_read_uint",
            "heap_read_uint_long",
        ] {
            let (f, l1) = l1_of_fn(name);
            assert!(matches!(l1, L1Ty::Dynamic), "IrFn::{f:?} must stay Dynamic");
        }
        // Table-unmodeled shapes: Opaque (Dynamic treatment).
        for name in [
            "cast_to",
            "roll_0",
            "roll",
            "choose",
            "item_get",
            "take_first",
            "take_last",
            "local",
            "local_x",
            "increase",
            "decrease",
            "div_up",
            "div_exact_op",
            "add_mod",
            "mul_mod",
            "mul_div",
            "mul_div_up",
            "mul_add",
            "mul_sub",
            "clamp",
            "abs_diff",
            "max",
            "min",
        ] {
            let (f, l1) = l1_of_fn(name);
            assert!(matches!(l1, L1Ty::Opaque), "IrFn::{f:?} must be Opaque");
        }
    }

    /// every IrFn variant maps to a distinct bytecode and back; the
    /// OPCODE_TABLE covers the whole enum (macro-generated over the same
    /// `irfn_define!` list).
    #[test]
    fn ir_fn_opcode_table_roundtrips() {
        let mut seen = std::collections::HashSet::new();
        for (f, b) in IrFn::OPCODE_TABLE {
            assert!(seen.insert(*b as u8), "duplicate opcode {b:?}");
            assert_eq!(IrFn::from_bytecode(*b), Some(*f));
        }
        assert_eq!(seen.len(), IrFn::OPCODE_TABLE.len());
        // Non-IrFn protocol opcodes answer None (not a modeling debt).
        assert_eq!(IrFn::from_bytecode(Bytecode::ADD), None);
        assert_eq!(IrFn::from_bytecode(Bytecode::RET), None);
        assert_eq!(IrFn::from_bytecode(Bytecode::PACKLIST), None);
    }

    #[test]
    fn native_and_action_catalog_return_types() {
        assert_eq!(
            value_ty_to_builtin_l1(NativeFunc::sha2.rty_of(), false),
            L1Ty::Scalar(ValueTy::Bytes)
        );
        assert_eq!(
            value_ty_to_builtin_l1(NativeFunc::verify_signature.rty_of(), false),
            L1Ty::Scalar(ValueTy::Bool)
        );
        assert_eq!(
            value_ty_to_builtin_l1(NativeFunc::hac_to_mei.rty_of(), false),
            L1Ty::Scalar(ValueTy::U64)
        );
        assert_eq!(
            value_ty_to_builtin_l1(NativeFunc::hac_to_zhu.rty_of(), false),
            L1Ty::Scalar(ValueTy::U128)
        );
        assert_eq!(
            value_ty_to_builtin_l1(NativeFunc::buf_address.rty_of(), false),
            L1Ty::Scalar(ValueTy::Address)
        );
        assert!(matches!(
            value_ty_to_builtin_l1(NativeFunc::asset_meta_fields.rty_of(), false),
            L1Ty::Dynamic
        ));
        assert_eq!(
            value_ty_to_builtin_l1(NativeEnv::context_address.rty_of(), false),
            L1Ty::Scalar(ValueTy::Address)
        );
        assert_eq!(
            value_ty_to_builtin_l1(NativeCtl::intent_len.rty_of(), true),
            L1Ty::Scalar(ValueTy::U64)
        );
        assert_eq!(
            value_ty_to_builtin_l1(NativeCtl::intent_has.rty_of(), true),
            L1Ty::Scalar(ValueTy::Bool)
        );
        assert!(matches!(
            value_ty_to_builtin_l1(NativeCtl::intent_get.rty_of(), true),
            L1Ty::Dynamic
        ));
        assert!(matches!(
            value_ty_to_builtin_l1(NativeCtl::intent_new.rty_of(), true),
            L1Ty::Dynamic
        ));
        let (_, _, _, _, ty) = pick_action_func("block_height").unwrap();
        assert_eq!(
            value_ty_to_builtin_l1(ty, false),
            L1Ty::Scalar(ValueTy::U64)
        );
        let (_, _, _, _, ty) = pick_action_func("tx_main_addr").unwrap();
        assert_eq!(
            value_ty_to_builtin_l1(ty, false),
            L1Ty::Scalar(ValueTy::Address)
        );
        let (_, _, _, _, ty) = pick_action_func("balance_asset").unwrap();
        assert_eq!(
            value_ty_to_builtin_l1(ty, false),
            L1Ty::Scalar(ValueTy::U64)
        );
        let (_, _, _, _, ty) = pick_action_func("check_signature").unwrap();
        assert_eq!(
            value_ty_to_builtin_l1(ty, false),
            L1Ty::Scalar(ValueTy::Bool)
        );
        let (_, _, _, _, ty) = pick_action_func("transfer_hac_to").unwrap();
        assert_eq!(
            value_ty_to_builtin_l1(ty, false),
            L1Ty::Scalar(ValueTy::Nil)
        );
    }

    #[cfg(feature = "compiler")]
    #[test]
    fn a5_framed_same_cluster_zero_byte_and_splice_exact() {
        // framed `self.f(1)` against `x: u64` passes with zero extra bytes
        // (same-cluster uint->uint handled by VM cast_param).
        let framed_src = r#"
pragma fitsh 1.0.0
contract M {
    function f(x: u64) -> u64 { return x }
    function external g() -> u64 { return self.f(1) }
}
"#;
        let (c1, ..) = crate::fitshc::compile(framed_src, &crate::test_address_policy())
            .expect("framed self.f(1) compiles");
        let g_bytes = c1.into_sto().userfuncs[1].code_stuff.data.to_vec();
        assert!(
            !g_bytes.contains(&(Bytecode::CU64 as u8)),
            "framed same-cluster call must emit zero extra CU64 cast bytes: {g_bytes:?}"
        );

        // framed cross-cluster (`bool` -> `u64`) is rejected at compile time.
        let framed_bad = r#"
pragma fitsh 1.0.0
contract M {
    function f(x: u64) -> u64 { return x }
    function external g() -> u64 { return self.f(true) }
}
"#;
        let err = crate::fitshc::compile(framed_bad, &crate::test_address_policy())
            .err()
            .expect("framed bool->u64 must fail")
            .to_string();
        assert!(err.contains("cross-cluster"), "{err}");

        // splice `d2(1)` -> error suggesting `1u64`; `d2(1u64)` -> ok.
        let splice_bad = r#"
pragma fitsh 1.0.0
contract M {
    function inline d2(x: u64) -> u64 { return x * 2 }
    function external g() -> u64 { return d2(1) }
}
"#;
        let err = crate::fitshc::compile(splice_bad, &crate::test_address_policy())
            .err()
            .expect("splice d2(1) must fail")
            .to_string();
        assert!(err.contains("1u64"), "{err}");

        let splice_ok = r#"
pragma fitsh 1.0.0
contract M {
    function inline d2(x: u64) -> u64 { return x * 2 }
    function external g() -> u64 { return d2(1u64) }
}
"#;
        crate::fitshc::compile(splice_ok, &crate::test_address_policy())
            .expect("splice d2(1u64) compiles");
    }

    #[cfg(feature = "compiler")]
    #[test]
    fn g8_a9_cross_contract_nominal_and_layout_fingerprint() {
        let lib_header = r#"
pragma fitsh 1.0.0
contract VecLib {
    struct Point { x: u64, y: u64 }
    function external scale(p: Point) -> bytes { return p }
}
"#;
        let headers = vec![crate::fitshc::ExternalHeader {
            name: "VecLib".to_string(),
            file: "VecLib.fitsh".to_string(),
            text: lib_header.to_string(),
        }];

        let addr1 = crate::value::ContractAddress::calculate(
            &field::Address::default(),
            &field::Uint4::from(1),
            &crate::test_address_policy(),
        )
        .unwrap()
        .to_addr();
        let addr2 = crate::value::ContractAddress::calculate(
            &field::Address::default(),
            &field::Uint4::from(2),
            &crate::test_address_policy(),
        )
        .unwrap()
        .to_addr();
        let addrs = vec![
            ("VecLib".to_string(), addr1),
            ("LegacyLib".to_string(), addr2),
        ];
        let compile_hdr = |src: &str, hdrs: &[crate::fitshc::ExternalHeader]| {
            crate::fitshc::compile_with_rv64im_flavor_at_opts(
                None,
                src,
                &[],
                &[],
                hdrs,
                false,
                &addrs,
                false,
                crate::lang::syntax::GuardLevel::L2,
                false,
                &[],
                &crate::test_address_policy(),
            )
        };

        // 1. Same name + identical layout -> passes.
        let ok_src = r#"
pragma fitsh 1.0.0
contract Caller {
    library [VecLib]
    struct Point { x: u64, y: u64 }
    function external run() -> bytes {
        var p = Point { x: 1, y: 2 }
        return VecLib.scale(p)
    }
}
"#;
        compile_hdr(ok_src, &headers).expect("matching nominal + layout passes");

        // 2. Cross-nominal (`Vec2` vs `Point`, same layout) -> compile error.
        let cross_nom_src = r#"
pragma fitsh 1.0.0
contract Caller {
    library [VecLib]
    struct Vec2 { x: u64, y: u64 }
    function external run() -> bytes {
        var v = Vec2 { x: 1, y: 2 }
        return VecLib.scale(v)
    }
}
"#;
        let err = compile_hdr(cross_nom_src, &headers)
            .err()
            .expect("cross-nominal VecLib.scale(v) must fail")
            .to_string();
        assert!(err.contains("cross-nominal"), "{err}");

        // 3. Same name (`Point`), different layout (`u32` vs `u64`) -> compile error.
        let diff_layout_src = r#"
pragma fitsh 1.0.0
contract Caller {
    library [VecLib]
    struct Point { x: u32, y: u32 }
    function external run() -> bytes {
        var p = Point { x: 1, y: 2 }
        return VecLib.scale(p)
    }
}
"#;
        let err = compile_hdr(diff_layout_src, &headers)
            .err()
            .expect("same-name different-layout must fail")
            .to_string();
        assert!(err.contains("layout fingerprint"), "{err}");

        // 4. Legacy header without struct definitions -> degrades to Bytes check (passes).
        let legacy_header = r#"
pragma fitsh 1.0.0
contract LegacyLib {
    function external scale(p: bytes) -> bytes { return p }
}
"#;
        let legacy_headers = vec![crate::fitshc::ExternalHeader {
            name: "LegacyLib".to_string(),
            file: "LegacyLib.fitsh".to_string(),
            text: legacy_header.to_string(),
        }];
        let legacy_caller = r#"
pragma fitsh 1.0.0
contract Caller {
    library [LegacyLib]
    struct Point { x: u64, y: u64 }
    function external run() -> bytes {
        var p = Point { x: 1, y: 2 }
        return LegacyLib.scale(p)
    }
}
"#;
        compile_hdr(legacy_caller, &legacy_headers).expect("legacy header degrades to Bytes check");
    }

    #[cfg(feature = "compiler")]
    #[test]
    fn a9_concat_ntfunc_and_action_reject_bare_ref_struct() {
        let ntfunc_bad = r#"
pragma fitsh 1.0.0
contract M {
    struct Point { x: u64, y: u64 }
    function external f() -> bytes {
        var q = ref Point { x: 1, y: 2 }
        return sha2(q)
    }
}
"#;
        let err = crate::fitshc::compile(ntfunc_bad, &crate::test_address_policy())
            .err()
            .expect("Concat-NTFUNC must reject bare ref Point")
            .to_string();
        assert!(err.contains("non-frame flattening boundary"), "{err}");

        let ntfunc_ok = r#"
pragma fitsh 1.0.0
contract M {
    struct Point { x: u64, y: u64 }
    function external f() -> bytes {
        var q = ref Point { x: 1, y: 2 }
        return sha2(q as bytes)
    }
}
"#;
        crate::fitshc::compile(ntfunc_ok, &crate::test_address_policy())
            .expect("Concat-NTFUNC accepts q as bytes");
    }
}

#[cfg(test)]
mod diagnostics;
