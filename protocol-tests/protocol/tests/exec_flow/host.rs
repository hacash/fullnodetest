use super::*;

/// The CALL_ONLY admission law through the enum entries: Top refused,
/// host-call (Call) admitted.
#[test]
fn call_only_scope_admission() {
    let mut ctx = flow_ctx(&addr_of(&acc(1)), 0);
    ctx.sign = Some(field::Sign::default());
    let env_h = Action::CallOnlyProbe(CallOnlyProbe {});

    // Top path refused by scope.
    {
        let mut session = ctx.session();
        let e = base::action_runtime::top(&mut session, &env_h, &[]).unwrap_err();
        assert!(
            e.msg.contains("does not allow execution from TOP"),
            "{}",
            e.msg
        );
    }
    // Host-call path admitted; the height rides the injected env. (The
    // enum's host-call entry zeroes ActOut.gas for non-extra9 arms — the
    // interpreter settles its own burn — so the wire-size gas law is pinned
    // on the ledger-level trait path.)
    let out = Action::host_fn(CallOnlyProbe::KIND).unwrap()(&mut ctx, &[]).unwrap();
    assert_eq!(out.ret, 1u64.to_be_bytes().to_vec());
    let out = base::ActionExec::execute(&CallOnlyProbe {}, &mut ctx).unwrap();
    assert_eq!(out.ret, 1u64.to_be_bytes().to_vec());
    assert_eq!(
        out.gas as usize,
        field::Encode::size(&CallOnlyProbe {}),
        "syscall gas = wire size"
    );

    // Direct admission check parity: Dispatcher::admit with Call passes.
    let addrs = Vec::new();
    Dispatcher::admit(
        &mut ctx,
        base::ActScope::CALL_ONLY,
        3,
        0,
        &addrs,
        base::ExecFrom::Call,
    )
    .unwrap();
}

#[derive(Default)]
pub struct Probe(Vec<&'static str>);

impl base::TxExtension for Probe {
    fn on_account_op(
        &mut self,
        _: &mut dyn base::Ledger,
        _: base::Gas<'_>,
        _: &base::AccountOperation,
    ) -> Rerr {
        unreachable!()
    }
    fn begin_scope(&mut self) -> Rerr {
        Ok(())
    }
    fn end_scope(&mut self, _: Result<(), sys::ErrorKind>) -> Rerr {
        Ok(())
    }
    fn after_actions(&mut self, _: &mut dyn base::Ledger, mut gas: base::Gas<'_>) -> Rerr {
        if gas.remaining() > 0 {
            gas.charge(1)?;
            self.0.push("drain");
        } else {
            self.0.push("cold close");
        }
        Ok(())
    }
}

#[action_derive::action(kind = 0x0503, tx_min = 3, scope = TOP)]
pub struct Invoke {}

fn invoke(
    _: &Invoke,
    _: &mut dyn base::Ledger,
    _: base::Gas<'_>,
    probe: &mut Probe,
) -> sys::Ret<base::ActOut> {
    if probe.0.last() == Some(&"fail") {
        return Err(sys::Error::revert("entry failed"));
    }
    probe.0.push("main");
    Ok(base::ActOut::none())
}

protocol::compose_actions! {
    groups: [],
    tx_ext: Probe,
    exec_params: protocol::exec::exec_params,
    enum: Extended,
    bindings: ExtendedBinding,
    items: {
        action Invoke scope = TOP extended = invoke,
    },
}

#[test]
fn unavailable_extension_is_rejected_at_decode() {
    let raw = Invoke {}.encode();
    assert!(Action::decode(
        &raw,
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0)
        )
        .unwrap()
        .context()
    )
    .is_err());
    assert!(Extended::decode(
        &raw,
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0)
        )
        .unwrap()
        .context()
    )
    .is_ok());
}

#[test]
fn type3_drains_the_active_extension_once_before_gas_settlement() {
    let main = acc(1);
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(1),
        200,
        vec![Extended::Invoke(Invoke {})],
        &[&main],
    );
    let mut probe = Probe::default();
    let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
    ctx.sign = Some(field::Sign::default());
    ctx.env.tx.addrs = tx.addrs();
    ctx.env.tx.fee = tx.fee().clone();
    protocol::exec::execute_standard(&tx, &mut ctx.session_with(&mut probe)).unwrap();
    assert!(ctx.gas.settled());
    assert_eq!(probe.0, ["main", "drain"]);
}

pub(super) fn decode_error(kind: u16, mut err: sys::Error) -> sys::Error {
    err.msg = format!("decode {kind}: {}", err.msg);
    err
}

#[test]
fn host_decodes_only_the_body_and_preserves_error_order() {
    let mut ctx = flow_ctx(&addr_of(&acc(1)), 0);
    let kind = Extra9Probe::KIND;
    let normal = Action::host_fn(kind).unwrap();
    let diagnostic = Action::diagnostic_host_fn(kind).unwrap();
    assert!(Action::HOST_ACTIONS.contains(&(kind, Extra9Probe::NAME)));
    assert!(Action::host_fn(TexCellRepeat::KIND).is_none());
    let out = normal(&mut ctx, &[7]).unwrap();
    assert_eq!(out.ret, vec![7]);
    assert_eq!(out.gas, 27);
    let plain = normal(&mut ctx, &[]).unwrap_err();
    let mapped = diagnostic(&mut ctx, &[]).unwrap_err();
    assert_eq!(mapped.msg, format!("decode {kind}: {}", plain.msg));
    assert_eq!(mapped.kind, plain.kind);
    let extra = diagnostic(&mut ctx, &[7, 8]).unwrap_err();
    assert_eq!(
        extra.msg,
        "action parse length mismatch: consumed 3 but body length is 4"
    );
    assert_eq!(ctx.exec_from(), base::ExecFrom::Top);
}

#[test]
fn type3_with_no_budget_closes_after_success_only() {
    let main = acc(1);
    let tx = build_tx(
        3,
        &addr_of(&main),
        Amount::zhu(1),
        0,
        vec![Extended::Invoke(Invoke {})],
        &[&main],
    );
    for fail in [false, true] {
        let mut ctx = flow_ctx(&addr_of(&main), 1_000_000_000);
        ctx.sign = Some(field::Sign::default());
        ctx.env.tx.addrs = tx.addrs();
        ctx.env.tx.fee = tx.fee().clone();
        let mut probe = Probe::default();
        if fail {
            probe.0.push("fail");
        }
        let result = protocol::exec::execute_standard(&tx, &mut ctx.session_with(&mut probe));
        if fail {
            assert_eq!(result.unwrap_err().msg, "entry failed");
            assert_eq!(probe.0, ["fail"]);
        } else {
            result.unwrap();
            assert_eq!(probe.0, ["main", "cold close"]);
        }
        assert!(!ctx.gas.running() && !ctx.gas.settled());
    }
}
