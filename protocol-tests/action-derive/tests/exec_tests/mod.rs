//! Feature-gated execution checks for the enum in baseline.rs.

use super::*;

/// Default tx type 3: AST containers only appear in type 3 transactions.
pub struct TestLedger {
    pub log: Vec<String>,
    pub gas: base::GasMeter,
    pub from: base::ExecFrom,
    pub sign_ok: bool,
    pub chunks_opened: usize,
    pub chunks_committed: usize,
    env: base::Env,
}

impl TestLedger {
    fn with_tx_type(mut self, ty: u8) -> Self {
        self.env.tx.ty = ty;
        self
    }
}

impl Default for TestLedger {
    fn default() -> Self {
        TestLedger {
            log: Vec::new(),
            gas: base::GasMeter::default(),
            from: base::ExecFrom::Top,
            sign_ok: false,
            chunks_opened: 0,
            chunks_committed: 0,
            env: base::Env {
                height: 0,
                flags: base::UpgradeFlags(0),
                // Default tx type 3: AST containers only appear in
                // type 3 transactions.
                tx: base::TxEnv {
                    ty: 3,
                    ..base::TxEnv::default()
                },
                ..base::Env::default()
            },
        }
    }
}

impl base::TxView for TestLedger {
    fn env(&self) -> &base::Env {
        &self.env
    }
    fn exec_params(&self) -> base::ExecParams {
        base::ExecParams {
            ast_snapshot_try_gas: 5,
            tx_actions_max: 8,
        }
    }
    fn exec_from(&self) -> base::ExecFrom {
        self.from
    }
}

impl base::Ledger for TestLedger {
    fn set_exec_from(&mut self, f: base::ExecFrom) {
        self.from = f;
    }
    fn is_signer(&self, addr: &Address) -> bool {
        addr.as_bytes()[0] == 0
    }
    fn check_sign(&mut self, _addr: &Address) -> sys::Rerr {
        if self.sign_ok {
            Ok(())
        } else {
            Err(sys::errc(sys::codes::INVALID_FORMAT, "signature missing"))
        }
    }
    fn begin_ast(&mut self) -> sys::Rerr {
        self.chunks_opened += 1;
        Ok(())
    }
    fn end_ast(&mut self, commit: bool) -> sys::Rerr {
        if commit {
            self.chunks_committed += 1;
        }
        Ok(())
    }
    fn log(&mut self, entry: String) {
        self.log.push(entry);
    }
}

fn with_session<T>(
    ledger: &mut TestLedger,
    f: impl FnOnce(&mut base::ExecSession<'_, ()>) -> T,
) -> T {
    let mut meter = std::mem::take(&mut ledger.gas);
    let out = f(&mut base::ExecSession::new(ledger, &mut meter, &mut ()));
    ledger.gas = meter;
    out
}

#[test]
fn top_admits_then_runs_top_level() {
    let mut ledger = TestLedger::default();
    ledger.sign_ok = true;
    let action = Action::Pay(pay());
    let out = with_session(&mut ledger, |s| base::action_runtime::top(s, &action, &[])).unwrap();
    assert_eq!(out.ret, vec![1]);
    assert_eq!(ledger.log, vec!["pay from=TOP"]);
    assert_eq!(ledger.from, base::ExecFrom::Top, "exec source restored");
    assert_eq!(ledger.gas.charged, 0, "no gas charged by the entry itself");
}

#[test]
fn top_rejects_on_scope_and_min_tx_type() {
    // Guarded is CALL_ONLY: no top-level admission.
    let mut ledger = TestLedger::default();
    let action = Action::Guarded(Guarded { n: Uint2(1) });
    let err =
        with_session(&mut ledger, |s| base::action_runtime::top(s, &action, &[])).unwrap_err();
    assert!(err.msg.contains("scope does not allow TOP"), "{}", err.msg);
    assert_eq!(ledger.log.len(), 0, "nothing executed");

    // AstChild requires tx type >= 3.
    let mut ledger = TestLedger::default().with_tx_type(2);
    let action = child(1, 0);
    let err =
        with_session(&mut ledger, |s| base::action_runtime::top(s, &action, &[])).unwrap_err();
    assert!(err.msg.contains("requires tx type >= 3"), "{}", err.msg);
}

#[test]
fn top_checks_signatures_of_required_addrs() {
    let mut ledger = TestLedger::default();
    ledger.sign_ok = false;
    let action = Action::Pay(pay());
    let err =
        with_session(&mut ledger, |s| base::action_runtime::top(s, &action, &[])).unwrap_err();
    assert!(err.msg.contains("signature missing"), "{}", err.msg);

    let mut ledger = TestLedger::default();
    ledger.sign_ok = true;
    let action = Action::Pay(pay());
    assert!(with_session(&mut ledger, |s| base::action_runtime::top(s, &action, &[])).is_ok());
}

#[test]
fn host_runs_action_and_fn_arms() {
    let mut ledger = TestLedger::default();
    ledger.sign_ok = true;
    let action = Action::AstChild(AstChild::new(Uint1(1), Uint1(0)));
    let out = Action::host_fn(action.kind()).unwrap()(&mut ledger, &action.encode()[2..]).unwrap();
    assert_eq!(out.gas, 0, "no extra9: host path returns 0 gas");
    assert_eq!(ledger.log, vec!["ast_child mode=1 from=CALL"]);

    // The external function goes through the same admission path.
    let guarded = Action::Guarded(Guarded { n: Uint2(6) });
    let out =
        Action::host_fn(guarded.kind()).unwrap()(&mut ledger, &guarded.encode()[2..]).unwrap();
    assert_eq!(out.ret, Vec::<u8>::new());
    assert_eq!(
        ledger.log,
        vec!["ast_child mode=1 from=CALL", "guarded:6"],
        "CALL_ONLY binding ran after admission"
    );

    // extra9 host settlement: gas x9 rides back in ActOut.
    let extra = Action::AstChild(AstChild::new(Uint1(1), Uint1(1)));
    let out = Action::host_fn(extra.kind()).unwrap()(&mut ledger, &extra.encode()[2..]).unwrap();
    assert_eq!(out.gas, 4 * 9, "extra9 = gas x 9 for the interpreter");
}

#[test]
fn host_rejects_ast_arms() {
    let action = select(0, 0, vec![]);
    assert!(Action::host_fn(action.kind()).is_none());
}

#[test]
fn run_ast_admits_children_with_the_ast_origin() {
    let mut ledger = TestLedger::default();
    let action = child(1, 0);
    let out = with_session(&mut ledger, |s| base::action_runtime::ast(s, &action)).unwrap();
    assert_eq!(out.ret, vec![1]);
    assert!(ledger.log[0].contains("from=AST"), "{}", ledger.log[0]);
    assert_eq!(
        ledger.chunks_opened, 0,
        "the enum entry opens no chunk itself"
    );
    assert_eq!(ledger.gas.charged, 0, "extra9 = false: no settlement");
}

#[test]
fn run_ast_settles_extra9_gas() {
    let mut ledger = TestLedger::default();
    let action = child(1, 1);
    with_session(&mut ledger, |s| base::action_runtime::ast(s, &action)).unwrap();
    assert_eq!(ledger.gas.charged, 4 * 9);
}

#[test]
fn run_ast_rejects_actions_that_cannot_be_ast_children() {
    let mut ledger = TestLedger::default();
    let action = Action::Pay(pay());
    let err = with_session(&mut ledger, |s| base::action_runtime::ast(s, &action)).unwrap_err();
    assert!(err.msg.contains("scope does not allow AST"), "{}", err.msg);
}

#[test]
fn ast_select_tries_children_in_order_and_skips_reverts() {
    let mut ledger = TestLedger::default();
    let ast = select(2, 2, vec![child(1, 0), child(2, 0), child(1, 0)]);
    let out = with_session(&mut ledger, |s| base::action_runtime::top(s, &ast, &[])).unwrap();
    assert_eq!(out.gas, 0, "containers return gas 0");
    assert_eq!(out.ret, vec![1], "last successful child's ret");
    assert_eq!(ledger.log.len(), 3, "reverted child skipped, all tried");
    assert_eq!(
        ledger.gas.charged,
        3 * 5,
        "snapshot gas charged for every attempted child"
    );
    assert_eq!(ledger.chunks_opened, 3);
    assert_eq!(ledger.chunks_committed, 2, "revert discards its chunk");
}

#[test]
fn ast_select_stops_at_exe_max_and_reverts_below_exe_min() {
    let mut ledger = TestLedger::default();
    let ast = select(1, 1, vec![child(1, 0), child(1, 0), child(1, 0)]);
    let out = with_session(&mut ledger, |s| base::action_runtime::top(s, &ast, &[])).unwrap();
    assert_eq!(out.ret, vec![1]);
    assert_eq!(ledger.log.len(), 1, "stopped after exe_max successes");
    assert_eq!(ledger.gas.charged, 5);

    let mut ledger = TestLedger::default();
    let ast = select(2, 2, vec![child(2, 0), child(2, 0)]);
    let err = with_session(&mut ledger, |s| base::action_runtime::top(s, &ast, &[])).unwrap_err();
    assert!(err.is_revert(), "below exe_min reverts: {}", err.msg);
    assert_eq!(ledger.chunks_committed, 0);
}

#[test]
fn ast_select_fails_the_tx_on_fault_children() {
    // Only reverts are skipped: a child whose admission faults (Pay is
    // TOP-scope, not an AST child) fails the whole select. sign_ok is
    // needed because the select's req_sign already collects the child's
    // signer (AST signature collection, like the old registry flow).
    let mut ledger = TestLedger::default();
    ledger.sign_ok = true;
    let ast = select(1, 1, vec![Action::Pay(pay())]);
    let err = with_session(&mut ledger, |s| base::action_runtime::top(s, &ast, &[])).unwrap_err();
    assert!(!err.is_revert(), "{}", err.msg);
    assert!(err.msg.contains("scope does not allow AST"), "{}", err.msg);
}

#[test]
fn ast_select_validates_min_max_and_actions_cap() {
    let mut ledger = TestLedger::default();
    let bad_min = select(5, 1, vec![]);
    let err =
        with_session(&mut ledger, |s| base::action_runtime::top(s, &bad_min, &[])).unwrap_err();
    assert!(
        err.msg.contains("max cannot be less than min"),
        "{}",
        err.msg
    );

    let bad_max = select(1, 3, vec![child(1, 0)]);
    let err =
        with_session(&mut ledger, |s| base::action_runtime::top(s, &bad_max, &[])).unwrap_err();
    assert!(
        err.msg.contains("max cannot exceed list num"),
        "{}",
        err.msg
    );

    let mut over = Vec::new();
    for _ in 0..9 {
        over.push(child(1, 0));
    }
    let too_many = select(1, 9, over);
    let err = with_session(&mut ledger, |s| {
        base::action_runtime::top(s, &too_many, &[])
    })
    .unwrap_err();
    assert!(err.msg.contains("cannot exceed 8"), "{}", err.msg);
}

#[test]
fn ast_if_runs_the_condition_and_the_taken_branch() {
    let mut ledger = TestLedger::default();
    let cond = AstSelect::new(1, 1, vec![child(1, 0)]).unwrap();
    let ast = Action::AstIf(AstIf::new(
        cond,
        AstSelect::new(1, 1, vec![child(1, 0)]).unwrap(),
        AstSelect::new(0, 0, vec![]).unwrap(),
    ));
    let out = with_session(&mut ledger, |s| base::action_runtime::top(s, &ast, &[])).unwrap();
    assert_eq!(out.gas, 0);
    assert_eq!(
        ledger.log,
        vec!["ast_child mode=1 from=AST", "ast_child mode=1 from=AST"],
        "cond ok -> br_if ran"
    );

    let mut ledger = TestLedger::default();
    let cond = AstSelect::new(1, 1, vec![child(2, 0)]).unwrap();
    let ast = Action::AstIf(AstIf::new(
        cond,
        AstSelect::new(1, 1, vec![child(1, 0)]).unwrap(),
        AstSelect::new(1, 1, vec![child(1, 0)]).unwrap(),
    ));
    let out = with_session(&mut ledger, |s| base::action_runtime::top(s, &ast, &[])).unwrap();
    assert_eq!(out.ret, vec![1], "cond reverted -> br_else ran");
    assert_eq!(ledger.log.len(), 2);
}

#[test]
fn containers_charge_snapshot_gas_per_child_run() {
    let mut ledger = TestLedger::default();
    // AstIf: cond child (snap) + branch child (snap) = 2 charges.
    let cond = AstSelect::new(1, 1, vec![child(1, 0)]).unwrap();
    let ast = Action::AstIf(AstIf::new(
        cond,
        AstSelect::new(1, 1, vec![child(1, 0)]).unwrap(),
        AstSelect::new(0, 0, vec![]).unwrap(),
    ));
    with_session(&mut ledger, |s| base::action_runtime::top(s, &ast, &[])).unwrap();
    // Four charges: the wrapper before the cond select, the cond select
    // before its child, the wrapper before br_if, and br_if before its
    // child. Each parent charges for each child it runs.
    assert_eq!(ledger.gas.charged, 4 * 5);
}
