#[cfg(test)]
mod bytecode_class_tests {
    use super::*;

    /// The whole classification is pinned: every valid opcode byte lands in
    /// exactly the intended class. A renumbering or a new opcode shows up here
    /// as a red line, not as a silent reclassification.
    #[test]
    fn every_valid_opcode_has_the_pinned_class() {
        for byte in 0u8..=255 {
            let Ok(op) = Bytecode::try_from_u8(byte) else {
                continue; // reserved byte: not an opcode, nothing to classify
            };
            let class = classify_bytecode(op);
            let expected = match byte {
                0xe0 | 0xe3 => JumpAbs,            // JMPL | BRL
                0xe1 | 0xe4 => JumpShort,          // JMPS | BRS
                0xe2 | 0xe5 | 0xe6 => JumpRelLong, // JMPSL | BRSL | BRSLN
                _ => NoDisp,
            };
            assert_eq!(class, expected, "0x{byte:02x} {:?}", op);
        }
    }

    /// Class geometry agrees with the decode table: jump classes carry exactly
    /// their displacement width in `metadata().param`, and the whitelist picks
    /// out exactly the three relative-long mnemonics.
    #[test]
    fn class_geometry_matches_metadata_and_whitelist() {
        for byte in 0u8..=255 {
            let Ok(op) = Bytecode::try_from_u8(byte) else {
                continue;
            };
            let meta = op.metadata();
            let width = jump_disp_width(op);
            match classify_bytecode(op) {
                JumpRelLong | JumpAbs => {
                    assert_eq!(width, Some(2), "0x{byte:02x} 2-byte displacement");
                    assert_eq!(meta.param, 2, "0x{byte:02x} metadata param");
                }
                JumpShort => {
                    assert_eq!(width, Some(1), "0x{byte:02x} 1-byte displacement");
                    assert_eq!(meta.param, 1, "0x{byte:02x} metadata param");
                }
                NoDisp => assert_eq!(width, None, "0x{byte:02x} must have no displacement"),
            }
            assert_eq!(
                is_burnable_jump(op),
                matches!(op, Bytecode::JMPSL | Bytecode::BRSL | Bytecode::BRSLN),
                "0x{byte:02x} whitelist"
            );
        }
    }

    /// The classifier and `jump_dest_of` must keep agreeing on displacement
    /// geometry: for every jump form, a stream decoded by `decode_bytecode`
    /// must produce the destination `jump_dest_of` computes from the class
    /// width (disp slot = opcode offset + 1; rel dest = disp_off + width + disp).
    #[test]
    fn geometry_agrees_with_jump_dest_of() {
        use crate::rt::{decode_bytecode, jump_dest_of};
        let forms: &[(Bytecode, i32)] = &[
            (Bytecode::JMPSL, 300),
            (Bytecode::JMPSL, -300),
            (Bytecode::BRSL, 7),
            (Bytecode::BRSLN, -7),
            (Bytecode::JMPS, 100),
            (Bytecode::BRS, -100),
        ];
        for &(op, disp) in forms {
            let width = jump_disp_width(op).unwrap();
            let mut codes = vec![op as u8];
            let disp_off = 1usize;
            let bytes = if width == 2 {
                (disp as i16).to_be_bytes().to_vec()
            } else {
                vec![disp as i8 as u8]
            };
            codes.extend_from_slice(&bytes);
            let insts = decode_bytecode(&codes).expect("decode");
            assert_eq!(insts.len(), 1);
            assert_eq!(insts[0].offset, 0);
            assert_eq!(insts[0].imm.len(), width);
            let dest = jump_dest_of(op, disp_off, &insts[0].imm).expect("dest");
            let expect = (disp_off as isize + width as isize + disp as isize) as usize;
            assert_eq!(dest, expect, "{:?} disp {}", op, disp);
        }
        // Absolute forms decode to a plain u16 target.
        for op in [Bytecode::JMPL, Bytecode::BRL] {
            let codes = {
                let mut c = vec![op as u8];
                c.extend_from_slice(&1234u16.to_be_bytes());
                c
            };
            let insts = decode_bytecode(&codes).expect("decode");
            assert_eq!(jump_dest_of(op, 1, &insts[0].imm), Some(1234));
        }
    }
}
