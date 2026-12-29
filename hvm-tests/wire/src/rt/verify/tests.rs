use super::*;

/// The mainnet P2SH lockbox shape verifies under the ported verifier
/// (entry stack optional argv, push buf cap 1280).
#[test]
fn p2sh_lockbox_verifies() {
    let codes = decode_hex("7f0107027c00070122030bba7c32a7e5001f80221500b11f3f59601a0da2e0c471e460fb03bf156f46f33709a2ebe2001c8022150039e26861b8743434b95a1af10cb7051a429a9ce73709a2eb24ee");
    let table = verify_bytecodes_with_limits(&codes, 1280, VerifyEntryStack::OptionalArgv)
        .expect("mainnet lockbox must verify");
    assert_eq!(table.len(), codes.len());
    assert_eq!(table[0], 1, "first byte is an instruction start");
}

#[test]
fn verifies_host_id_after_terminal_instruction() {
    let codes = [
        Bytecode::END as u8,
        Bytecode::ACTENV as u8,
        255,
        Bytecode::END as u8,
    ];
    assert!(verify_bytecodes(&codes).is_ok());
    let err = verify_bytecodes_for_cap_with_actions(&codes, 1280, &mut |opcode, id| {
        assert_eq!((opcode, id), (Bytecode::ACTENV, 255));
        itr_err_code!(ItrErrCode::InstParamsErr)
    })
    .unwrap_err();
    assert_eq!(err.0, ItrErrCode::InstParamsErr);
}

/// Rejections: empty code, unknown opcode, missing terminal, jump into
/// data segment, definite stack underflow, oversized PBUF.
#[test]
fn reject_paths() {
    assert_eq!(verify_bytecodes(&[]).unwrap_err().0, ItrErrCode::CodeEmpty);

    // Unknown opcode.
    assert_eq!(
        verify_bytecodes(&[0x01]).unwrap_err().0,
        ItrErrCode::InstInvalid
    );

    // Missing terminal instruction: a lone P0 has no RET/END after it.
    assert_eq!(
        verify_bytecodes(&[0x24]).unwrap_err().0,
        ItrErrCode::CodeNotWithEnd
    );

    // Jump into data segment: PBUF payload byte addressed by JMPSL.
    // layout: JMPSL(+2) then PBUF carrying bytes.
    let mut codes = vec![0xe2u8, 0x00, 0x03, 0x22, 0x04, 1, 2, 3, 4, 0xee];
    assert!(verify_bytecodes(&codes).is_err());
    codes[2] = 0x00; // jump to 0
    assert!(verify_bytecodes(&codes).is_ok());

    // Definite underflow: SUB with empty entry stack.
    let sub_only = [0xb1u8, 0xee];
    let e = verify_bytecodes_with_limits(&sub_only, 1280, VerifyEntryStack::Empty).unwrap_err();
    assert_eq!(e.0, ItrErrCode::StackError);

    // Oversized PBUF over the 1280 cap.
    let mut big = vec![0x22u8, 200];
    big.extend_from_slice(&[0u8; 200]);
    big.push(0xee);
    let e = verify_bytecodes_with_limits(&big, 128, VerifyEntryStack::OptionalArgv).unwrap_err();
    assert!(matches!(e.0, ItrErrCode::InstParamsErr));
}

fn decode_hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// MAX_FUNC_PARAM_LEN stays 15 (module-level pin from the old tree).
#[test]
fn max_func_param_len_pinned() {
    assert_eq!(crate::rt::MAX_FUNC_PARAM_LEN, 15);
    assert_eq!(crate::rt::ValueTy::U8 as u8, 2);
}

#[test]
fn payload_boundaries_and_action_rejection_precede_pending_jumps() {
    use crate::rt::bytecode::instructions;
    use crate::rt::ItrErr;
    use Bytecode::*;

    // The first jump points into a payload. Bytes inside it are never actions.
    let code = [
        JMPS as u8,
        3,
        PBUFL as u8,
        0,
        2,
        ACTION as u8,
        99,
        ACTENV as u8,
        7,
        ACTVIEW as u8,
        8,
        ACTION as u8,
        9,
        END as u8,
    ];
    let decoded = instructions(&code).collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(decoded[0].jump_target(), Some(5));
    assert_eq!(decoded[1].payload, &[ACTION as u8, 99]);
    assert_eq!(
        decoded.iter().map(|i| i.end()).collect::<Vec<_>>(),
        [2, 7, 9, 11, 13, 14]
    );

    let mut calls = Vec::new();
    let err = verify_bytecodes_for_cap_with_actions(&code, 2, &mut |op, id| {
        calls.push((op, id));
        if id == 8 {
            return Err(ItrErr::new(ItrErrCode::InstParamsErr, "catalog rejected"));
        }
        Ok(())
    })
    .unwrap_err();
    assert_eq!(calls, [(ACTENV, 7), (ACTVIEW, 8)]);
    assert_eq!(
        (err.0, err.1.as_str()),
        (ItrErrCode::InstParamsErr, "catalog rejected")
    );
    assert_eq!(
        verify_bytecodes_for_cap(&code, 2).unwrap_err().0,
        ItrErrCode::JumpInDataSeg
    );

    // Size limit errors still win over short payload errors.
    let short = &code[2..6];
    let err = verify_bytecodes_for_cap(short, 1).unwrap_err();
    assert_eq!(
        (err.0, err.1.as_str()),
        (ItrErrCode::InstParamsErr, "PBUFL size 2 too large")
    );
    assert!(verify_bytecodes_for_cap(short, 2).unwrap_err().1.is_empty());
}
