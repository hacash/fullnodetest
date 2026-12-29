use super::*;

#[test]
fn dispatch_top_consumes_exactly_one_resolved_transfer() {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut probe = Probe::default();
    let action = PayLike::pay(intent(Some(contract(2)), Some(contract(3)), 77));
    let out = top_with_probe(&mut ctx, &mut probe, &action).unwrap();
    assert!(out.op.is_none());
    assert_eq!(
        probe.transfers,
        vec![ResolvedTransfer {
            from: contract(2),
            to: contract(3),
            asset: hac(77),
            action_kind: KIND
        }]
    );
}

#[test]
fn dispatch_ast_executes_hooks_before_extra_gas() {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut probe = Probe::default();
    let writer = PayLike::pay(intent(Some(contract(2)), Some(contract(3)), 9));
    let mut session = ctx.session_with(&mut probe);
    let out = crate::action_runtime::select(&mut session, &[writer], 1, 1, 1, 5).unwrap();
    assert_eq!(out, ActOut::none());
    assert_eq!(session.gas().used(), 5 + 3 * 9);
    assert_eq!(probe.charged, [5]);
    assert_eq!(probe.transfers.len(), 1);
}

#[test]
fn dispatch_resolves_ptr_endpoints() {
    let mut ctx = TestContext::new(crate::test_policy());
    ctx.env.tx.main = privkey(1);
    ctx.env.tx.addrs = vec![contract(4)];
    let mut probe = Probe::default();
    let action = PayLike::pay(TransferIntent {
        from: None,
        to: Some(AddrOrPtr::from_ptr(0)),
        asset: hac(11),
    });
    let out = top_with_probe(&mut ctx, &mut probe, &action).unwrap();
    assert!(out.op.is_none());
    assert_eq!(
        probe.transfers,
        vec![ResolvedTransfer {
            from: privkey(1),
            to: contract(4),
            asset: hac(11),
            action_kind: KIND
        }]
    );
}

#[test]
fn only_extensions_decide_which_addresses_require_hooks() {
    let mut ctx = TestContext::new(crate::test_policy());
    let mut probe = Probe::default();
    for from in [privkey(2), contract(2), scriptmh_addr(2)] {
        for to in [privkey(3), contract(3), scriptmh_addr(3)] {
            let action = PayLike::pay(intent(Some(from), Some(to), 5));
            let out = top_with_probe(&mut ctx, &mut probe, &action).unwrap();
            assert!(out.op.is_none());
            assert_eq!(
                probe.transfers.pop(),
                Some(ResolvedTransfer {
                    from,
                    to,
                    asset: hac(5),
                    action_kind: KIND
                })
            );
            assert!(probe.transfers.is_empty());
        }
    }
}

#[test]
fn empty_extension_rejects_nonprivate_payers() {
    let mut ctx = TestContext::new(crate::test_policy());
    for from in [privkey(2), contract(2), scriptmh_addr(2)] {
        let op = AccountOperation::Transfer(ResolvedTransfer {
            from,
            to: privkey(4),
            asset: hac(7),
            action_kind: KIND,
        });
        let (ledger, gas) = ctx.split();
        assert_eq!(
            ().on_account_op(ledger, gas, &op).is_ok(),
            crate::test_policy().is_signer(&from)
        );
    }
}
