use super::*;

/// REQ with a failing condition aborts UserAbort with the scalar text.
#[test]
fn require_failure_aborts() {
    // PBUF "bad" (error value) P0 (false condition) REQ RET
    let codes = [0x22u8, 0x03, b'b', b'a', b'd', 0x24, 0xea, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap_err();
    assert_eq!(e.0, ItrErrCode::UserAbort);
    assert!(e.1.contains("require failed"), "got {}", e.1);
}

/// Reproduce / pin the old Fitsh opcode window: ITEMSET/BUFSET/ITEMCAT
/// refuse with InstDisabled when the injected enable flag is off.
#[test]
fn fitsh_opcodes_refuse_when_upgrade_flag_off() {
    // NEWLIST ; PU8 0 ; PU8 1 ; ITEMSET ; RET
    let itemset = [0x58u8, 0x20, 0x00, 0x20, 0x01, 0x6c, 0xee];
    // PBUF 4 bytes ; PU8 1 ; PBUF 0xff ; BUFSET ; RET
    let bufset = [
        0x22u8, 0x04, 1, 2, 3, 4, 0x20, 0x01, 0x22, 0x01, 0xff, 0x52, 0xee,
    ];
    // NEWLIST ; ITEMCAT ; RET
    let itemcat = [0x58u8, 0x6d, 0xee];

    for codes in [&itemset[..], &bufset[..], &itemcat[..]] {
        verify::verify_bytecodes(codes).unwrap();
        let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
        host.flags = base::upgrade::UpgradeFlags(0);
        let e = run_body(&mut host, arc(codes), None, EffectMode::Edit).unwrap_err();
        assert_eq!(e.0, ItrErrCode::InstDisabled, "flag off {codes:?}: {e:?}");

        let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
        host.flags = base::upgrade::UpgradeFlags(0).with(crate::UPGRADE_FITSH_OPCODES);
        if let Err(e) = run_body(&mut host, arc(codes), None, EffectMode::Edit) {
            assert_ne!(
                e.0,
                ItrErrCode::InstDisabled,
                "flag on must not apply the Fitsh window {codes:?}: {e:?}"
            );
        }
    }
}

/// Pure mode refuses writes; view mode refuses writes but allows reads.
#[test]
fn effect_mode_gates() {
    let codes = [
        0x22u8, 0x01, b'k', 0x25, 0x72, 0xee, // key P1 MPUT RET
    ];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes), None, EffectMode::Pure).unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstDisabled);

    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes), None, EffectMode::View).unwrap_err();
    assert_eq!(e.0, ItrErrCode::InstDisabled);

    // A read (MGET) is fine in View mode.
    let codes = [0x22u8, 0x01, b'k', 0x73, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::View).unwrap();
    assert_eq!(out, Value::Nil);
}

/// Regression cases for CALLSELF, exact division, and native lookup.
#[test]
fn defer_markers_fire() {
    // An outer MAIN frame cannot run a non-context-switching call.
    let codes = [0x28u8, 0x19, 1, 2, 3, 4, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap_err();
    assert_eq!(e.0, ItrErrCode::CallOtherInMain, "got {}", e.1);

    // FIN2/0 div_exact runs 37/37 = 1 exactly (result casts to the
    // sample width U8).
    let codes = [0x20u8, 0x25, 0x20, 0x25, 0xcf, 0x00, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(1));

    // FIN2/0 (div_exact) faults on a remainder: 7/2 would be Floor 3,
    // but the Exact policy rejects (old spec-name tip).
    let codes = [0x20u8, 0x07, 0x20, 0x02, 0xcf, 0x00, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap_err();
    assert_eq!(e.0, ItrErrCode::Arithmetic, "got {}", e.1);
    assert!(e.1.contains("div_exact check failed"), "got {}", e.1);

    // The DIVEXACT opcode itself (survey finding 4): Exact policy with
    // the old `div_exact_op` tip — 7/2 faults while 6/2 accepts.
    let codes = [0x20u8, 0x07, 0x20, 0x02, 0xc5, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap_err();
    assert_eq!(e.0, ItrErrCode::Arithmetic, "got {}", e.1);
    assert!(e.1.contains("div_exact_op"), "got {}", e.1);
    let codes = [0x20u8, 0x06, 0x20, 0x02, 0xc5, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(3));

    // NTFUNC keccak256 (idx 4) now hashes the empty concat body.
    let codes = [0x28u8, 0x0a, 0x04, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    match out {
        Value::Bytes(b) => assert_eq!(b.len(), 32),
        other => panic!("keccak256 result: {other:?}"),
    }

    // Admission rejects an undefined native index.
    let codes = [0x28u8, 0x0a, 0x00, 0xee];
    let e = verify::verify_bytecodes(&codes).unwrap_err();
    assert!(
        e.1.contains("idx 0"),
        "undefined native idx must fail verify: {}",
        e.1
    );
}
