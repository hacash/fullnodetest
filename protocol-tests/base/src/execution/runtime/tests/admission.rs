use super::*;

/// signature configured, admit fails before any execution.
#[test]
fn dispatch_admit_signature_gate() {
    let mut ctx = TestContext::new(crate::test_policy());
    // With no sign configured the TestLedger check_sign fails.
    let e = Dispatcher::admit(&mut ctx, ActScope::CALL, 1, 0, &[privkey(7)], ExecFrom::Top)
        .unwrap_err();
    assert!(!e.msg.is_empty(), "got {:?}", e);
    assert!(
        Dispatcher::admit(&mut ctx, ActScope::CALL, 1, 0, &[], ExecFrom::Top).is_ok(),
        "empty req_sign passes"
    );
}

/// Check 4 details: duplicates dedup, non-privkey targets skip the
/// check even with no signature configured.
#[test]
fn dispatch_admit_req_sign_dedup_and_version_skip() {
    let mut ctx = TestContext::new(crate::test_policy()); // no sign: check_sign fails for privkey
    let dup = [privkey(7), privkey(7), contract(8), scriptmh_addr(9)];
    // The privkey addr fails first.
    assert!(Dispatcher::admit(&mut ctx, ActScope::CALL, 1, 0, &dup, ExecFrom::Top).is_err());
    // Contract + scriptmh targets are silently skipped.
    assert!(Dispatcher::admit(
        &mut ctx,
        ActScope::CALL,
        1,
        0,
        &[contract(8), scriptmh_addr(9)],
        ExecFrom::Top
    )
    .is_ok());
    // A good signature makes the privkey check pass.
    ctx.sign = Some(dummy_sign());
    assert!(Dispatcher::admit(&mut ctx, ActScope::CALL, 1, 0, &dup, ExecFrom::Top).is_ok());
}

/// Check order: scope failure is reported before min-tx-type, which is
/// reported before flags, which is reported before signatures.
#[test]
fn dispatch_admit_check_order() {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.env.tx.ty = 1;
    ctx.env.flags = crate::upgrade::UpgradeFlags(0);
    // Wrong scope (CALL_ONLY from Top) even though tx type and flags
    // would also fail: scope must be the reported failure.
    let e =
        Dispatcher::admit(&mut ctx, ActScope::CALL_ONLY, 3, 0b11, &[], ExecFrom::Top).unwrap_err();
    assert!(
        e.msg.contains("does not allow execution from TOP"),
        "got {:?}",
        e
    );

    // Right scope from Call; tx type too low even though flags also
    // fail: min-tx-type must be reported next.
    let e =
        Dispatcher::admit(&mut ctx, ActScope::CALL_ONLY, 3, 0b11, &[], ExecFrom::Call).unwrap_err();
    assert!(e.msg.contains("tx type >= 3"), "got {:?}", e);

    // Type OK now; flags missing: flags must be reported before any
    // signature work.
    ctx.env.tx.ty = 3;
    let e =
        Dispatcher::admit(&mut ctx, ActScope::CALL_ONLY, 3, 0b11, &[], ExecFrom::Call).unwrap_err();
    assert!(e.msg.contains("not activated"), "got {:?}", e);

    // Flags satisfied: passes (no req_sign entries).
    ctx.env.flags = crate::upgrade::UpgradeFlags(0b11);
    assert!(Dispatcher::admit(&mut ctx, ActScope::CALL_ONLY, 3, 0b11, &[], ExecFrom::Call).is_ok());
}

/// min_tx_type gate on the top path.
#[test]
fn dispatch_top_min_tx_type_gate() {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.env.tx.ty = 1;
    let e = Dispatcher::admit(&mut ctx, ActScope::CALL, 3, 0, &[], ExecFrom::Top).unwrap_err();
    assert!(e.msg.contains("tx type >= 3"), "got {:?}", e);
    ctx.env.tx.ty = 3;
    assert!(Dispatcher::admit(&mut ctx, ActScope::CALL, 3, 0, &[], ExecFrom::Top).is_ok());
}

/// Scope gates through the full top helper. Scope is a per-type const
/// (like the macro-generated list), so distinct types carry distinct
/// scopes.
#[test]
fn dispatch_scope_gates() {
    let mut ctx = TestContext::new(crate::test_policy());
    let call_only = CallOnlyAction {
        intent: None,
        req: Vec::new(),
        flags: 0,
    };
    assert!(
        top(&mut ctx, &call_only).is_err(),
        "CALL_ONLY never runs from TOP"
    );
    let top_act = TopAction {
        intent: None,
        req: Vec::new(),
        flags: 0,
    };
    assert!(top(&mut ctx, &top_act).is_ok());
    // And the failing admission did not touch the origin.
    assert_eq!(ctx.exec_from(), ExecFrom::Top);
}

/// Call path: checks run but NO hooks are triggered (the interpreter
/// drives them in-machine).
#[test]
fn dispatch_call_no_hooks() {
    let mut ctx = TestContext::new(crate::test_policy());
    let action = PayLike::pay(intent(Some(privkey(1)), Some(contract(3)), 9));
    let out = crate::action_runtime::host(&mut ctx, &action, PayLike::execute).unwrap();
    let Some(AccountOperation::Transfer(t)) = out.op else {
        panic!("missing transfer")
    };
    assert_eq!(
        (t.from, t.to, t.action_kind),
        (privkey(1), contract(3), KIND)
    );
    assert_eq!(out.gas, 27);
    assert_eq!(ctx.exec_from(), ExecFrom::Top);
}

/// The exec-origin guard restores the previous origin even when the
/// execute fails (old dispatcher semantics).
#[test]
fn exec_from_guard_restores_on_error() {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.set_exec_from(ExecFrom::Top);
    let r: Ret<()> = with_exec_from(&mut ctx, ExecFrom::Call, |_ledger| {
        Err(sys::errc(codes::LEDGER_RULE, "action failed"))
    });
    assert!(r.is_err());
    assert_eq!(
        ctx.exec_from(),
        ExecFrom::Top,
        "guard restored the origin on error"
    );

    // And on success.
    let ok: Ret<()> = with_exec_from(&mut ctx, ExecFrom::Ast, |ledger| {
        assert_eq!(ledger.exec_from(), ExecFrom::Ast);
        Ok(())
    });
    ok.unwrap();
    assert_eq!(ctx.exec_from(), ExecFrom::Top);
}

/// with_admission composes the five checks: admit failure leaves the
/// origin untouched; success wraps the execute in the origin.
#[test]
fn with_admission_wraps_execute() {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.sign = Some(dummy_sign());

    // Admit failure: execute never runs, origin unchanged.
    let mut ran = false;
    let r: Ret<()> = Dispatcher::with_admission(
        &mut ctx,
        ActScope::CALL_ONLY,
        1,
        0,
        &[],
        ExecFrom::Top,
        |_ledger| {
            ran = true;
            Ok(())
        },
    );
    assert!(r.is_err());
    assert!(!ran);
    assert_eq!(ctx.exec_from(), ExecFrom::Top);

    // Success: execute sees the origin, restore afterwards.
    let r: Ret<()> = Dispatcher::with_admission(
        &mut ctx,
        ActScope::CALL_ONLY,
        1,
        0,
        &[],
        ExecFrom::Call,
        |ledger| {
            assert_eq!(ledger.exec_from(), ExecFrom::Call);
            Ok(())
        },
    );
    r.unwrap();
    assert_eq!(ctx.exec_from(), ExecFrom::Top);
}

/// The trait-method surface compile-probe: the §8.8 defaults on a
/// minimal action type.
#[test]
fn action_conf_downcast_defaults() {
    let a = PayLike::pay(intent(None, None, 0));
    assert!(a.repeat_expand().is_none());
    assert!(a
        .extra_signers(&[], &crate::test_policy())
        .unwrap()
        .is_empty());
    assert!(a.message_bytes().is_none());
    assert!(a.blob_bytes().is_none());
    assert!(a.nested().is_none());
    assert!(!TopAction {
        intent: None,
        req: vec![],
        flags: 0
    }
    .extra9());
    assert_eq!(a.required_flags(), 0);
    assert_eq!(<PayLike as ActionConf>::KIND, KIND);
    let shape = RepeatShape {
        repeats: 2,
        cells: 3,
    };
    assert_eq!(
        shape,
        RepeatShape {
            repeats: 2,
            cells: 3
        }
    );
    // NestedActions shape (generic over the action type).
    let branch: Vec<&PayLike> = vec![&a];
    let nested = NestedActions {
        depth_inc: 1,
        branches: vec![branch],
    };
    assert_eq!(nested.flatten().len(), 1);
    assert_eq!(nested.depth_inc, 1);
}

/// Cursor-based decode_in default ignores depth (behavior probe with a
/// wire-capable probe type).
#[test]
fn decode_in_default_reads_value() {
    struct DepthProbe(field::Uint4);
    impl ActionWire for DepthProbe {
        const NAME: &'static str = "depth_probe";
    }
    impl field::Encode for DepthProbe {
        fn size(&self) -> usize {
            self.0.size()
        }
        fn encode_to(&self, out: &mut Vec<u8>) {
            self.0.encode_to(out);
        }
    }
    impl<C: Copy> field::Decode<C> for DepthProbe {
        fn validate(&self, _ctx: C) -> sys::Ret<()> {
            Ok(())
        }
        fn decode(buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
            let (v, used) = field::Uint4::decode(buf, ())?;
            Ok((DepthProbe(v), used))
        }
    }

    let mut buf = Vec::new();
    field::Uint4::from(7u32).encode_to(&mut buf);
    let policy_snapshot = crate::test_policy();
    let mut cur = Cursor::new(&buf, policy_snapshot.context());
    // The default ignores depth (only AST containers override it).
    let v = <DepthProbe as ActionWire>::decode_in(&mut cur, 63).unwrap();
    assert_eq!(v.0.uint(), 7);
    assert_eq!(cur.remaining(), 0);
}
