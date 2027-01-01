use super::*;
#[test]
fn assembler_requires_serializable_ir() {
    use crate::lang::asm::disassemble_ircode_asm;
    // A stack-only operation must be wrapped in an IRBYTECODE fragment.
    assert!(assemble_ircode_asm("ir_block { dup }").is_err());
    let wire = [IRBYTECODE as u8, 0, 1, DUP as u8];
    let asm = disassemble_ircode_asm(&wire).unwrap();
    assert_eq!(assemble_ircode_asm(&asm).unwrap(), wire);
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

#[test]
fn list_assembly_preserves_result_flag_and_leave_depth() {
    use crate::lang::asm::{assemble_ircode, disassemble_ircode_asm, disassemble_ircode_raw};
    for (opcode, intro) in [(0xf1, "ir_list_expr"), (0xfa, "ir_list")] {
        let bytes = [
            IRBLOCK as u8,
            0,
            1,
            opcode,
            0,
            2,
            IRLEAVE as u8,
            0,
            if opcode == 0xf1 { P1 as u8 } else { NOP as u8 },
            END as u8,
        ];
        let asm = disassemble_ircode_asm(&bytes).unwrap();
        assert!(asm.contains(&format!("{intro} {{")), "{asm}");
        assert_eq!(assemble_ircode_asm(&asm).unwrap(), bytes);
        let raw = disassemble_ircode_raw(&bytes).unwrap();
        assert_eq!(assemble_ircode(&raw).unwrap(), bytes);
    }
}
