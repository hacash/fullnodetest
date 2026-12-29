//! O4 tests ( O4, /§2.8/§2.9): the `test.fail_kind /
//! fail_code / fail_value` hooks, the structural `code` feed, and the
//! failure report's appended call path. Every hook fact goes through the
//! REAL DSL path: a root submits a failing transaction, then asserts the
//! hooks against the receipt tuple — a wrong projection fails the root with
//! the assertion error, so the assertions are pinned end to end (the same
//! negative-test form the corpus uses).

#![cfg(test)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::vm::{Value, calc_func_sign};

use crate::runner::ExecChain;
use crate::simexec::SimExec;
use crate::testrt_front;

use super::backend::run_root;
use super::guards::GuardConfig;

use super::*;

const INNER: &str = r#"pragma fitsh 1.0.0

contract Inner {
    function external need(n: u64) -> u64 {
        require 404, n < 10
        return n
    }

    function external boom() {
        throw "no way"
    }

    function external fine() -> u64 {
        return 7
    }
}
"#;

const HOOKED: &str = r#"pragma fitsh 1.0.0

// The receive hook fails inside the transfer's own Abst entry — the TRUE
// nested-entry carrier shape (ActCallError(604) on the way back).
contract Hooked {
    abstract PayableHAC(from_addr: address, hacash: bytes) {
        require 404, false
    }
}
"#;

const STATE: &str = r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": {
        "alice": { "hac": "100:248" },
        "bob": { "hac": "10:248" }
    },
    "storage": {}
}"#;

const SRC: &str = r#"pragma fitsh 1.0.0
debug hooks {
    lib main = 255
    lib test = 254
    account alice = "hooks-alice"
    account bob = "hooks-bob"
    deploy Inner = { by: alice, gas_max: 99 }
    deploy Hooked = { by: alice, gas_max: 99 }

    function direct_require(n: u64) {
        require 404, n > 100
    }

    function cross_throw(n: u64) {
        Inner.boom()
    }

    function cross_ok(n: u64) {
        var v = Inner.fine()
        assert v == 7
    }

    function cross_hook_permit(n: u64) {
        transfer_hac_to(Hooked, zhu_to_hac(n))
    }

    function tx_precheck(n: u64) {
        var v = Inner.fine()
        assert v == 7
    }

    // Top-level require: the hooks read the STRUCTURED facts (no text
    // parsing), `code` keeps its numeric face (the O4 differential: the
    // structural feed compares equal to the old text parse under the
    // DSL's value-based `==`).
    function hooks_top_require() {
        test.by(alice); test.gas(99)
        var r = main.direct_require(0)
        assert r["ok"] == false
        assert r["code"] == 404
        assert test.fail_stage(r) == "vm"
        assert test.fail_cause(r) == 651
        assert test.fail_host(r) is nil
        assert test.fail_kind(r) == "require"
        assert test.fail_code(r) == 651
        assert test.fail_value(r) == 404
    }

    // expanded six-value form is retired — map form is the only receipt shape.
    function hooks_expanded_shape() {
        test.by(alice); test.gas(99)
        var r = main.direct_require(0)
        assert r["ok"] == false
        assert test.fail_kind(r) == "require"
        assert test.fail_value(r) == 404
    }

    // Nested require (transfer-hook Abst entry): the hooks PENETRATE —
    // kind/code/value are the inner truth (651 / 404), not the ActCallError
    // carrier (604) the text shows. `code` stays nil: the structural feed
    // applies only at trap depth 0 .
    function hooks_nested_require() {
        test.by(alice); test.gas(99)
        var r = main.cross_hook_permit(2)
        assert r["ok"] == false
        assert r["code"] is nil
        assert test.fail_stage(r) == "host"
        assert test.fail_cause(r) == 651
        assert test.fail_host(r) == 1
        assert test.fail_kind(r) == "require"
        assert test.fail_code(r) == 651
        assert test.fail_value(r) == 404
    }

    // Throw: kind/code/value (652 / the thrown bytes).
    function hooks_throw() {
        test.by(alice); test.gas(99)
        var r = main.cross_throw(0)
        assert r["ok"] == false
        assert test.fail_kind(r) == "throw"
        assert test.fail_code(r) == 652
        assert test.fail_value(r) == "no way"
    }

    // A successful transaction yields NIL on all three (and so does a
    // receipt whose tx never reached a VM entry — the precheck failure's
    // dust balance below).
    function hooks_success_is_nil() {
        test.by(alice); test.gas(99)
        var r = main.cross_ok(0)
        assert r["ok"]
        assert test.fail_stage(r) is nil
        assert test.fail_host(r) is nil
        assert test.fail_cause(r) is nil
        assert test.fail_kind(r) is nil
        assert test.fail_code(r) is nil
        assert test.fail_value(r) is nil
    }

    // Precheck failure (the fee alone exceeds the dust balance): the tx
    // never entered a VM, so the hooks read nil.
    function hooks_precheck_is_nil() {
        test.set_hac(bob, zhu_to_hac(1))
        test.by(bob); test.gas(99)
        var r = main.tx_precheck(0)
        assert test.fail_stage(r) == "transaction"
        assert test.fail_cause(r) is nil
        assert r["ok"] == false
        assert test.fail_kind(r) is nil
        assert test.fail_code(r) is nil
        assert test.fail_value(r) is nil
    }

    // A receipt that was never submitted in this root: the directed
    // expect_log-style error (same lookup law, hook-named message). The
    // forged receipt = the real one with one status value changed (the
    // gas_compute slot), so no history entry can match.
    function hooks_unknown_receipt_directed() {
        test.by(alice); test.gas(99)
        var r = main.cross_ok(0)
        assert r["ok"]
        // six-value expansion is retired (directed error).
        var forged = test.fail_kind(r["ok"], r["error"], r["code"], 123456789, r["gas_resource"], r["gas_storage"])
        assert forged is nil
    }

    // The root's own assert failure feeds the report's call path (this
    // root FAILS — run through run_one below with expect_err).
    function root_assert_fail() {
        test.by(alice); test.gas(99)
        var r = main.cross_ok(0)
        assert r["ok"]
        assert 1 == 2
    }
}
"#;

// A root that submits a FAILING tx whose receipt the hooks then misread on
// purpose fails with the hook's own directed error (see the
// hooks_unknown_receipt_directed root) — the assertion error IS the
// projection pin ('s "the root itself is expected to fail" form).

// ---------------------------------------------------------------------------
// Harness (same shape as exit_obs_tests.rs).
// ---------------------------------------------------------------------------

fn scratch_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("testrt-failhooks-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn prepare_in(
    dir_name: &str,
    policy: &chain_policy::ChainPolicy,
) -> (PathBuf, testrt_front::PreparedFile, SimExec) {
    let dir = scratch_dir(dir_name);
    let entry = dir.join("hooks.test.fitsh");
    std::fs::write(&entry, SRC).unwrap();
    std::fs::write(dir.join("Inner.fitsh"), INNER).unwrap();
    std::fs::write(dir.join("Hooked.fitsh"), HOOKED).unwrap();
    let prepared = testrt_front::prepare_file(&entry, STATE, policy).expect("prepare_file");
    let sec = &prepared.sections[0];
    let k = sec
        .prelude_steps
        .iter()
        .fold(0u64, |acc, d| acc + (d.code.is_none() as u64));
    let mut exec = SimExec::from_state_json_at(
        Some(STATE),
        &sec.state_names,
        prepared.state.height.saturating_sub(k + 1),
        policy,
    )
    .expect("base chain");
    testrt_front::execute_prelude(
        &mut exec,
        &sec.prelude_steps,
        &sec.names,
        &prepared.fee,
        false,
    )
    .expect("prelude steps");
    (entry, prepared, exec)
}

/// Run ONE root through the full backend path and return its outcome.
fn run_one(
    dir: &Path,
    prepared: &testrt_front::PreparedFile,
    exec: SimExec,
    root: &str,
) -> Result<(), String> {
    let sec = &prepared.sections[0];
    let entry = dir.join("hooks.test.fitsh");
    let mut host = TestRtHost::new(
        exec.fork(),
        &sec.names,
        sec,
        sec.deploy_nonces.clone(),
        sec.default_by.clone(),
        prepared.fee.clone(),
        GuardConfig::default(),
        false,
        false,
        format!("sec::{root}"),
        entry.display().to_string(),
    )
    .expect("host");
    let root_p = sec
        .roots
        .iter()
        .find(|r| r.name == root)
        .unwrap_or_else(|| panic!("root '{root}' not found"));
    run_root(&mut host, Arc::from(root_p.codes.clone())).0
}

// ---------------------------------------------------------------------------
// The three hooks over the real DSL path (roots above assert every fact).
// ---------------------------------------------------------------------------

#[test]
fn top_level_require_hooks_hold_through_the_dsl() {
    let (dir, prepared, exec) = prepare_in("fh_top", &crate::test_address_policy());
    run_one(&dir, &prepared, exec, "hooks_top_require")
        .unwrap_or_else(|e| panic!("the hook assertions must hold: {e}"));
}

#[test]
fn expanded_six_item_shape_uses_the_same_lookup() {
    let (dir, prepared, exec) = prepare_in("fh_expanded", &crate::test_address_policy());
    run_one(&dir, &prepared, exec, "hooks_expanded_shape")
        .unwrap_or_else(|e| panic!("the expanded shape must match: {e}"));
}

#[test]
fn nested_require_hooks_penetrate_the_carrier() {
    let (dir, prepared, exec) = prepare_in("fh_nested", &crate::test_address_policy());
    run_one(&dir, &prepared, exec, "hooks_nested_require")
        .unwrap_or_else(|e| panic!("the hooks must penetrate the carrier: {e}"));
}

#[test]
fn throw_hooks_carry_kind_code_value() {
    let (dir, prepared, exec) = prepare_in("fh_throw", &crate::test_address_policy());
    run_one(&dir, &prepared, exec, "hooks_throw")
        .unwrap_or_else(|e| panic!("the throw hooks must hold: {e}"));
}

#[test]
fn success_and_precheck_yield_nil() {
    let (dir, prepared, exec) = prepare_in("fh_nil", &crate::test_address_policy());
    run_one(&dir, &prepared, exec, "hooks_success_is_nil")
        .unwrap_or_else(|e| panic!("success must read nil: {e}"));
    let (dir, prepared, exec) = prepare_in("fh_precheck", &crate::test_address_policy());
    run_one(&dir, &prepared, exec, "hooks_precheck_is_nil")
        .unwrap_or_else(|e| panic!("precheck must read nil: {e}"));
}

#[test]
fn unknown_receipt_is_a_directed_hook_error() {
    let (dir, prepared, exec) = prepare_in("fh_unknown", &crate::test_address_policy());
    let err = run_one(&dir, &prepared, exec, "hooks_unknown_receipt_directed")
        .expect_err("the deliberate misread must fail the root");
    assert!(
        err.contains("test.fail_kind"),
        "the directed error names the hook: {err}"
    );
    assert!(
        err.contains("receipt must be the map form")
            || err.contains("never submitted in this root"),
        "directed receipt-shape or unknown-receipt error: {err}"
    );
}

// ---------------------------------------------------------------------------
// `fail_kind == "return"`: the rejected non-zero return. No DSL surface can
// produce one (maincall templates must end returning nil — the main-call
// entry check), so the projection is pinned Rust-side through the SAME
// dispatch arm the DSL drives: a synthetic receipt record lands in the
// history exactly like `record_receipt` puts one, then the hook dispatches.
// The end-to-end deploy-Construct face is the golden suite's job.
// ---------------------------------------------------------------------------

#[test]
fn nonzero_return_projects_kind_return_and_the_value() {
    let (dir, prepared, exec) = prepare_in("fh_return", &crate::test_address_policy());
    let sec = &prepared.sections[0];
    let entry = dir.join("hooks.test.fitsh");
    let mut host = TestRtHost::new(
        exec.fork(),
        &sec.names,
        sec,
        sec.deploy_nonces.clone(),
        sec.default_by.clone(),
        prepared.fee.clone(),
        GuardConfig::default(),
        false,
        false,
        "sec::return_probe".to_string(),
        entry.display().to_string(),
    )
    .expect("host");

    // A rejected-return observation, packaged the way record_receipt does.
    let receipt = crate::runner::Receipt {
        failure: None,
        tx_id: Default::default(),
        ok: false,
        error: Some("main call return error code 7".to_string()),
        reverted: false,
        gas_compute: 12,
        gas_resource: 0,
        gas_storage: 0,
        successful_call_gas: Default::default(),
        logs: vec![],
        changes: vec![],
        exit_obs: Some(crate::vm::diag::ExitObservation {
            host: None,
            kind: crate::vm::diag::ExitKind::Revert,
            code: crate::vm::diag::DIAG_CODE_NONE,
            trap: None,
            returned: Some(Value::U8(7)),
            gas: None,
            chain: Vec::new(),
        }),
    };
    let param = super::dispatch::receipt_value(&receipt);
    host.receipt_history.push(super::ReceiptRecord {
        stage: Some("vm"),
        identity: Some(param.clone()),
        items: super::dispatch::receipt_items(&receipt),
        logs: vec![],
        error: receipt.error.clone(),
        obs: receipt.exit_obs.clone(),
    });

    let key = super::diagnostic::failure_key(&receipt);
    let mut translated = receipt.clone();
    translated.error = Some("rejected return, localized text".into());
    assert_eq!(key, super::diagnostic::failure_key(&translated));
    translated.exit_obs.as_mut().unwrap().code = vmwire::rt::ItrErrCode::CastFail.sys_code();
    assert_ne!(key, super::diagnostic::failure_key(&translated));
    translated.exit_obs.as_mut().unwrap().code = 0;
    translated.exit_obs.as_mut().unwrap().returned = Some(Value::U16(7));
    assert_ne!(key, super::diagnostic::failure_key(&translated));
    // A later transaction can have the same six public fields. Original
    // maps retain their own observations and a copy uses the newest match.
    let second = super::dispatch::receipt_value(&receipt);
    host.receipt_history.push(super::ReceiptRecord {
        stage: Some("transaction"),
        identity: Some(second.clone()),
        items: super::dispatch::receipt_items(&receipt),
        logs: vec![],
        error: receipt.error.clone(),
        obs: None,
    });
    for (map, stage) in [
        (param.clone(), "vm"),
        (second, "transaction"),
        (super::dispatch::receipt_value(&receipt), "transaction"),
    ] {
        let observed = host
            .dispatch(
                &calc_func_sign("fail_stage"),
                map,
                &crate::test_address_policy(),
            )
            .unwrap();
        assert_eq!(observed, Value::Bytes(stage.as_bytes().to_vec()));
    }
    let kind = host
        .dispatch(
            &calc_func_sign("fail_kind"),
            param.clone(),
            &crate::test_address_policy(),
        )
        .expect("fail_kind dispatches");
    assert_eq!(kind, Value::Bytes(b"return".to_vec()), "kind = return");
    let code = host
        .dispatch(
            &calc_func_sign("fail_code"),
            param.clone(),
            &crate::test_address_policy(),
        )
        .expect("fail_code dispatches");
    assert_eq!(
        code,
        Value::U16(crate::vm::diag::DIAG_CODE_NONE),
        "a textual rejection carries the DIAG_CODE_NONE sentinel (documented: \
         fail_code reads 0, not nil — the receipt WAS observed)"
    );
    let value = host
        .dispatch(
            &calc_func_sign("fail_value"),
            param,
            &crate::test_address_policy(),
        )
        .expect("fail_value dispatches");
    assert_eq!(value, Value::U8(7), "the rejected original value");
}

// ---------------------------------------------------------------------------
// The failure report: assert positioning stays verbatim, the call path is
// appended after it, and the lock's result line stays raw .
// ---------------------------------------------------------------------------

#[test]
fn root_failure_report_appends_the_call_path() {
    let (dir, prepared, exec) = prepare_in("fh_report", &crate::test_address_policy());
    let sec = &prepared.sections[0];
    let entry = dir.join("hooks.test.fitsh");
    let root_p = sec
        .roots
        .iter()
        .find(|r| r.name == "root_assert_fail")
        .expect("root");
    let mut host = TestRtHost::new(
        exec.fork(),
        &sec.names,
        sec,
        sec.deploy_nonces.clone(),
        sec.default_by.clone(),
        prepared.fee.clone(),
        GuardConfig::default(),
        false,
        false,
        "sec::root_assert_fail".to_string(),
        entry.display().to_string(),
    )
    .expect("host");
    let (raw_res, raw_obs) = run_root(&mut host, Arc::from(root_p.codes.clone()));
    let raw = raw_res.expect_err("root must fail");
    // observation rides the run_root return value.
    let obs = raw_obs.expect("the failed root records an observation");
    let report = root_p.assertions.render(&raw, Some(&obs));
    let names = super::trace::FnNameIndex::default();
    let path = super::trace::render_call_path(&obs, &sec.render_names, &names);
    let err = format!("{report}\n{path}");
    // The assert positioning (file, line, assert text) keeps its form — the
    // root's own body HAS the assert in its table, so the require value
    // (the rewritten line number) resolves to the site. The file label is
    // the entry path as given (here the scratch dir's absolute path).
    assert!(
        err.contains("hooks.test.fitsh:") && err.contains(": assert failed: assert 1 == 2"),
        "the assert positioning keeps its form: {err}"
    );
    let path = err
        .lines()
        .nth(1)
        .unwrap_or_else(|| panic!("the call path must be appended after the positioning: {err}"));
    assert!(
        path.starts_with("  at ") && path.contains("pc "),
        "the appended path leads with the trap site + pc: {path:?}"
    );
    assert!(
        path.contains("main call body"),
        "the root's own body is the trap site (non-contract code): {path:?}"
    );
    assert_eq!(
        err.lines().count(),
        2,
        "positioning + one site line for a flat root: {err:?}"
    );
    // Consume-once : the report's read above was the only one.
    assert!(
        host.take_root_exit_obs().is_none(),
        "the read is consuming (once)"
    );
}

#[test]
fn assert_reports_require_an_exact_observation() {
    use crate::runner::{AssertMap, AssertSite};
    let codes = [42; 10];
    let site = AssertSite {
        text: "assert x == 1".into(),
        file: "t.fitsh".into(),
        line: 37,
    };
    let assertions = AssertMap::new(&codes, std::collections::BTreeMap::from([(4, site)]));
    let obs = |value: Option<Value>| crate::vm::diag::ExitObservation {
        host: None,
        kind: crate::vm::diag::ExitKind::Fault,
        code: 651,
        trap: value.map(|v| crate::vm::diag::TrapObservation {
            kind: crate::vm::diag::TrapKind::Require,
            code: 651,
            value: Some(v),
            depth: 0,
            contract: None,
            code_id: sys::calculate_hash(codes),
            pc: 4,
        }),
        returned: None,
        gas: None,
        chain: Vec::new(),
    };
    let trap = obs(Some(Value::U8(37)));
    assert_eq!(
        assertions.render("irrelevant text", Some(&trap)),
        "t.fitsh:37: assert failed: assert x == 1"
    );
    let err = "require failed: 37u8";
    assert_eq!(assertions.render(err, None), err);
    for miss in [
        obs(None),
        obs(Some(Value::U16(99))),
        obs(Some(Value::Bytes(vec![37]))),
    ] {
        assert_eq!(assertions.render(err, Some(&miss)), err);
    }
    for i in 0..4 {
        let mut miss = trap.clone();
        let t = miss.trap.as_mut().unwrap();
        match i {
            0 => t.pc += 1,
            1 => t.depth = 1,
            2 => t.code_id[0] ^= 1,
            _ => t.kind = crate::vm::diag::TrapKind::Throw,
        }
        assert_eq!(assertions.render(err, Some(&miss)), err);
    }
}
