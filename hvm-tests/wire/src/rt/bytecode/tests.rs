use super::*;
use crate::rt::ItrErrCode;

/// The mainnet P2SH lockboxes (old/vm/src/rt/bytecode.rs
/// `onchain_p2sh_lockboxes_keep_their_deployed_encoding`): the bytecode
/// map must decode these exact bytes to the same instruction sequence.
#[test]
fn onchain_p2sh_lockboxes_keep_their_deployed_encoding() {
    const LOCKBOXES: &[&str] = &[
        "7f0107027c00070122030bba7c32a7e5001f80221500b11f3f59601a0da2e0c471e460fb03bf156f46f33709a2ebe2001c8022150039e26861b8743434b95a1af10cb7051a429a9ce73709a2eb24ee",
    ];
    const EXPECTED: &[&str] = &[
        "ALLOC", "ACTENV", "PUT", "ACTENV", "PBUF", "CU32", "GE", "BRSL", "GET0", "PBUF", "CTO",
        "EQ", "AST", "JMPSL", "GET0", "PBUF", "CTO", "EQ", "AST", "P0", "RET",
    ];
    for hex_lockbox in LOCKBOXES {
        let codes = decode_hex(hex_lockbox);
        let mut got = Vec::new();
        let mut pc = 0usize;
        while pc < codes.len() {
            let inst = Bytecode::try_from_u8(codes[pc])
                .unwrap_or_else(|e| panic!("0x{:02x} is not an opcode: {}", codes[pc], e));
            got.push(format!("{:?}", inst));
            let len = Bytecode::inst_len_at(&codes, pc).expect("stream ends on a boundary");
            pc += len;
        }
        assert_eq!(pc, codes.len());
        assert_eq!(codes.len(), 79);
        assert_eq!(got, EXPECTED);
    }
}

/// Reserved and free bytes stay invalid; the named set round-trips and
/// the family range helpers agree with the old tree.
#[test]
fn reserved_slots_are_invalid_and_named_slots_round_trip() {
    let mut named = 0usize;
    for op in 0u8..=255 {
        match Bytecode::try_from_u8(op) {
            Ok(inst) => {
                named += 1;
                assert_eq!(inst as u8, op);
                assert!(inst.metadata().valid);
                assert_eq!(Bytecode::parse(&format!("{inst:?}")), Some(inst));
                assert_eq!(Bytecode::parse_intro(inst.metadata().intro), Some(inst));
            }
            Err(e) => assert_eq!(e.0, ItrErrCode::InstInvalid),
        }
    }
    assert_eq!(
        named, 190,
        "184 existing opcodes + MPATCH + ITEMSET/BUFSET/ITEMCAT + IRLEAVE + IRLIST"
    );
    for op in [
        0x01u8, 0x04, 0x05, 0x10, 0x11, 0x77, 0x84, 0x85, 0x86, 0x87, 0x88, 0xbe, 0xc8, 0xd0, 0xdf,
    ] {
        assert!(
            Bytecode::try_from_u8(op).is_err(),
            "0x{op:02x} must stay free/reserved"
        );
    }
    assert!(Bytecode::CODE_CALL.is_user_call_inst());
    assert!(Bytecode::CALLSELFPURE.is_user_call_inst());
    assert!(!Bytecode::CALL.is_fin_family());
    assert!(Bytecode::FIN2.is_fin_family());
    assert!(Bytecode::FINPOW3.is_fin_family());
    assert!(Bytecode::IRBYTECODE.is_ir_node());
    assert!(Bytecode::IRCONTINUE.is_ir_node());
    assert!(!Bytecode::NOP.is_ir_node());
}

/// Gas-table spot checks ported from the old tree (MPATCH tier).
#[test]
fn mpatch_metadata_gas() {
    let meta = Bytecode::MPATCH.metadata();
    assert!(meta.valid);
    assert_eq!((meta.param, meta.input, meta.output), (0, 3, 1));
    assert_eq!(meta.intro, "memory_patch");
    let spatch = Bytecode::SPATCH.metadata();
    assert_eq!(
        (meta.param, meta.input, meta.output),
        (spatch.param, spatch.input, spatch.output)
    );
    let gst = crate::rt::GasTable::new(0);
    assert_eq!(gst.gas(Bytecode::MPATCH as u8), 12);
    assert!(gst.gas(Bytecode::MPATCH as u8) >= gst.gas(Bytecode::MPUT as u8));
}

fn decode_hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn instructions_borrow_length_operands_and_skip_opcode_like_payloads() {
    use Bytecode::*;
    let bytes = [
        PBUF as u8,
        1,
        IRLEAVE as u8,
        PBUFL as u8,
        0,
        2,
        CALL as u8,
        0,
        END as u8,
    ];
    let all = instructions(&bytes).collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].payload, &bytes[2..3]);
    assert_eq!(all[1].operands, &[0, 2]);
    assert_eq!(all[1].payload, &bytes[6..8]);
    assert_eq!(all[2].opcode, END);
    assert_eq!(all[2].end(), bytes.len());
    for inst in all {
        assert_eq!(
            inst.len(),
            Bytecode::inst_len_at(&bytes, inst.offset).unwrap()
        );
        for trunc in inst.offset..inst.end() {
            assert_eq!(Bytecode::inst_len_at(&bytes[..trunc], inst.offset), None);
        }
    }
    assert_eq!(Bytecode::inst_len_at(&bytes, usize::MAX), None);
}

#[test]
fn malformed_streams_stop_at_the_failed_boundary() {
    use Bytecode::*;
    for (data, expected, start, end) in [
        (vec![PBUFL as u8, 0], false, 1, 3),
        (vec![PBUF as u8, 8], true, 2, 10),
        (vec![PBUFL as u8, 0, 5, 0], true, 3, 8),
        (vec![PU16 as u8, 0], false, 1, 3),
    ] {
        assert!(
            matches!(Instruction::decode(&data,0),Err(DecodeError::Truncated{start:s,end:e,payload,..}) if (s,e,payload)==(start,end,expected))
        );
        let mut iter = instructions(&data);
        assert_eq!(
            iter.next().unwrap().unwrap_err().0,
            ItrErrCode::InstParamsErr
        );
        assert!(iter.next().is_none());
    }
    assert_eq!(
        decode_instruction(&[0x01], 0).unwrap_err().0,
        ItrErrCode::InstInvalid
    );
}

#[test]
fn leave_is_only_an_ir_opcode() {
    use Bytecode::*;
    assert!(IRLEAVE.is_ir_node());
    assert_eq!(IRLEAVE as u8, 0xf9);
    // The invalid opcode in executable code takes precedence over a missing depth.
    for data in [vec![IRLEAVE as u8], vec![IRLEAVE as u8, 0, END as u8]] {
        assert_eq!(
            crate::rt::verify::verify_bytecodes(&data).unwrap_err().0,
            ItrErrCode::InstInvalid
        );
        assert_eq!(
            crate::rt::ir::verify_ir_bytecode_stream_fragment(&data)
                .unwrap_err()
                .0,
            ItrErrCode::InstInvalid
        );
    }
    let data = [PBUF as u8, 1, IRLEAVE as u8, END as u8];
    crate::rt::verify::verify_bytecodes(&data).unwrap();
}
