use super::*;
#[test]
fn assembler_requires_serializable_ir() {
    let node = VmIR::Empty(IRNodeEmpty {});
    let error = ir_parts(&node)
        .err()
        .expect("an empty placeholder is not an assembly node");
    assert!(
        error
            .to_string()
            .contains("unsupported IR node for assembler print")
    );
}

#[test]
fn block_exit_text_and_assembly_preserve_targets_and_values() {
    use crate::lang::asm::{assemble_ircode, disassemble_ircode_asm, disassemble_ircode_raw};
    use crate::lang::{format_ircode_to_lang, format_ircode_to_review};
    for (bytes, text) in [
        (
            vec![IRBLOCK as u8, 0, 1, IRLEAVE as u8, 0, END as u8],
            "ir_leave(0)",
        ),
        (
            vec![
                IRBLOCKR as u8,
                0,
                2,
                IRBLOCK as u8,
                0,
                1,
                IRLEAVE as u8,
                1,
                P1 as u8,
                P2 as u8,
                END as u8,
            ],
            "ir_leave(1, 1)",
        ),
    ] {
        let asm = disassemble_ircode_asm(&bytes).unwrap();
        assert_eq!(assemble_ircode_asm(&asm).unwrap(), bytes, "{asm}");
        let raw = disassemble_ircode_raw(&bytes).unwrap();
        assert_eq!(assemble_ircode(&raw).unwrap(), bytes, "{raw}");
        for src in [
            format_ircode_to_lang(&bytes, None, &crate::test_address_policy()).unwrap(),
            format_ircode_to_review(&bytes, &crate::test_address_policy()).unwrap(),
        ] {
            assert!(src.contains(text), "{src}");
        }
    }
    for src in [
        "ir_block { ir_leave 0 }",
        "ir_block { ir_block { ir_leave 0 { push_1 } } }",
        "ir_block { ir_block_expr { ir_leave 0 push_1 } }",
        "ir_block { ir_block { ir_leave 1 } }",
    ] {
        assert!(assemble_ircode_asm(src).is_err(), "{src}");
    }
}
