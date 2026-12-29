#[cfg(test)]
mod annotate_tests {
    use super::{Bytecode, annotate_backend_reject, rv64::LowerReject};

    fn render(reason: LowerReject) -> String {
        let error = sys::Error::fault("backend detail").with_value(std::sync::Arc::new(reason));
        annotate_backend_reject(&error)
    }

    #[test]
    fn nesting_reject_appends_split_hint() {
        let m = render(LowerReject::RegisterDepth);
        assert!(
            m.starts_with("backend detail; hint: split the expression with intermediate"),
            "{m}"
        );
    }

    #[test]
    fn itemget_reject_is_translated_with_prefix_kept() {
        let tokens =
            super::tokenize_body("return data[0] as bytes", &crate::test_address_policy()).unwrap();
        let m = super::compile_rv64im_body_kernel(
            "fold",
            tokens,
            Some("data"),
            &[],
            &[],
            &[],
            &Default::default(),
            &super::format_space_cap(),
            &crate::test_address_policy(),
        )
        .unwrap_err()
        .to_string();
        assert!(m.starts_with("rv64im kernel 'fold': "), "{m}");
        assert!(m.contains("not a list variable"), "{m}");
        assert!(m.contains("hint: read fixed byte positions"), "{m}");
        assert!(!m.contains("opcode"), "{m}");
    }

    #[test]
    fn list_escape_rows_translate_with_reason() {
        for (op, needle) in [
            (Bytecode::PACKLIST, "escapes the supported list shapes"),
            (Bytecode::NEWLIST, "used as a value instead of bound"),
            (Bytecode::APPEND, "not a list variable"),
            (Bytecode::CLEAR, "not a list variable"),
            (Bytecode::LENGTH, "not a list variable"),
            (Bytecode::HASKEY, "not a list variable"),
            (Bytecode::INSERT, "an insertion"),
            (Bytecode::PACKTUPLE, "tuple construction"),
            (Bytecode::CALL, "calling another contract function"),
        ] {
            let m = render(LowerReject::Opcode(op));
            assert!(m.contains(needle), "{op:?}: {m}");
            assert!(!m.contains("opcode"), "{op:?}: {m}");
        }
    }

    #[test]
    fn unmapped_opcodes_pass_through_verbatim() {
        assert_eq!(
            render(LowerReject::Opcode(Bytecode::CU128)),
            "backend detail"
        );
    }

    #[test]
    fn unknown_messages_pass_through() {
        for raw in [
            "rv64 lower: value stack not empty at function end",
            "rv64 lower: opcode ITEMGET is outside the translatable kernel subset",
            "rv64 lower: expression nesting exceeds the 8-value register pool (kernel subset limit)",
        ] {
            assert_eq!(annotate_backend_reject(&sys::Error::fault(raw)), raw);
        }
    }

    /// Golden C8 (misuse proof): a mem_kib above the container format's
    /// engine ceiling is NOT rejected by a compile-time pre-check anymore —
    /// it rides into packing and the pack/verify stage rejects it
    /// deterministically (decode invariants inside `pack_container`).
    #[test]
    fn t7_c8_oversized_mem_kib_rejected_at_pack_verify() {
        use super::{
            Rv64imBodyMeta, compile_rv64im_body_kernel_at, format_space_cap, tokenize_body,
        };
        let body = tokenize_body("return data", &crate::test_address_policy()).unwrap();
        let meta = Rv64imBodyMeta {
            mem_kib: 4_000_000,
            ..Default::default()
        };
        let err = match compile_rv64im_body_kernel_at(
            "k",
            body,
            &[],
            Some("data"),
            &[],
            &[],
            &[],
            &meta,
            &format_space_cap(),
            None,
            &Default::default(), // empty struct table (no struct grammar here)
            &crate::test_address_policy(),
        ) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("mem_kib above the engine ceiling must fail"),
        };
        assert!(
            err.contains("calc container mem_kib out of range"),
            "pack/verify rejection expected, got: {err}"
        );
        assert!(
            !err.contains("outside ["),
            "no pre-check wording may remain: {err}"
        );
    }

    /// Golden C8 (misuse proof): `output_max = 0` lands at the pack/verify
    /// stage too (`io size invalid` from the container invariants).
    #[test]
    fn t7_c8_zero_output_max_rejected_at_pack_verify() {
        use super::{
            Rv64imBodyMeta, compile_rv64im_body_kernel_at, format_space_cap, tokenize_body,
        };
        let body = tokenize_body("return data", &crate::test_address_policy()).unwrap();
        let meta = Rv64imBodyMeta {
            output_max: 0,
            ..Default::default()
        };
        let err = match compile_rv64im_body_kernel_at(
            "k",
            body,
            &[],
            Some("data"),
            &[],
            &[],
            &[],
            &meta,
            &format_space_cap(),
            None,
            &Default::default(), // empty struct table (no struct grammar here)
            &crate::test_address_policy(),
        ) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("output_max = 0 must fail"),
        };
        assert!(
            err.contains("calc container io size invalid"),
            "pack/verify rejection expected, got: {err}"
        );
    }
}
