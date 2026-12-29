use super::*;

/// Wire layouts of every call body shape.
#[test]
fn call_body_layouts() {
    let spec = decode_user_call_site(Bytecode::CALL, &[0x00, 0x00, 1, 2, 3, 4]).unwrap();
    assert_eq!(
        spec,
        CallSpec::invoke(CallTarget::This, EffectMode::Edit, [1, 2, 3, 4])
    );

    // View effect bit (0b1000) + Ext target tag (4) with lib idx 7.
    let spec = decode_user_call_site(Bytecode::CALL, &[0x0c, 0x07, 1, 2, 3, 4]).unwrap();
    assert_eq!(
        spec,
        CallSpec::invoke(CallTarget::Ext(7), EffectMode::View, [1, 2, 3, 4])
    );

    // Reserved high bits reject.
    assert_eq!(
        decode_user_call_site(Bytecode::CALL, &[0x20, 0x00, 1, 2, 3, 4])
            .unwrap_err()
            .0,
        ItrErrCode::CallInvalid
    );

    // CODE_CALL splice: lib idx + sign.
    let spec = decode_user_call_site(Bytecode::CODE_CALL, &[3, 9, 9, 9, 9]).unwrap();
    assert_eq!(spec, CallSpec::splice(3, [9, 9, 9, 9]));

    // CALLTHIS shortcut body is the bare 4-byte sign.
    let spec = decode_user_call_site(Bytecode::CALLTHIS, &[1, 2, 3, 4]).unwrap();
    assert_eq!(
        spec,
        CallSpec::invoke(CallTarget::This, EffectMode::Edit, [1, 2, 3, 4])
    );

    // Wrong widths reject.
    assert!(decode_user_call_site(Bytecode::CALLTHIS, &[1, 2, 3]).is_err());
    assert!(decode_user_call_site(Bytecode::CALL, &[1, 2, 3, 4, 5]).is_err());
}

/// calc_func_sign matches the old derivation (sha3 first 4 bytes).
#[test]
fn func_sign_derivation() {
    let s = calc_func_sign("open");
    let full = sys::calculate_hash(b"open");
    assert_eq!(s, [full[0], full[1], full[2], full[3]]);
    assert_eq!(FN_SIGN_WIDTH, 4);
    assert!(checked_func_sign(&[0; 4]).is_ok());
    assert!(checked_func_sign(&[0; 3]).is_err());
}
