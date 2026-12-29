//! The assert_lines switch lowers both assert and abort to a require trap
//! carrying the source line. With the switch off the two opcodes retain
//! distinct trap kinds, even though both report ThrowAbort.

#![cfg(test)]

use crate::rt::{Bytecode, ItrErrCode};
use crate::value::Value;
use hvm::diag::{ExitKind, TrapKind, VmDiagLevel};

use super::compile_body::BodyOptions;
use crate::lang::Tokenizer;

/// Compile a function body through the shared entry with the switch at
/// `assert_lines`, returning the runtime bytecode (same shared entry as
/// `wp5_assert_lines_tests`).
fn compile_with_switch(src: &str, assert_lines: bool) -> Vec<u8> {
    let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    BodyOptions {
        spans: &spans,
        assert_mode: assert_lines.into(),
        ..Default::default()
    }
    .bytecode(tokens, &crate::test_address_policy())
    .expect("body compiles")
    .bytes
}

/// The compiled body's one-slot parameter prelude consumes PNIL.
fn run_body(
    src: &str,
    assert_lines: bool,
) -> (sys::Ret<Value>, Option<hvm::diag::ExitObservation>) {
    let mut codes = vec![Bytecode::PNIL as u8];
    codes.extend_from_slice(&compile_with_switch(src, assert_lines));
    crate::test_vm::sandbox_with_diag(codes, None, VmDiagLevel::Full)
}

fn check_trap(src: &str, assert_lines: bool, kind: TrapKind, value: Option<Value>) {
    let (result, observation) = run_body(src, assert_lines);
    let err = result.unwrap_err();
    let expected = if assert_lines {
        ItrErrCode::UserAbort
    } else {
        ItrErrCode::ThrowAbort
    }
    .sys_code();
    assert!(
        err.is_fault() && !err.is_revert() && !err.is_fatal(),
        "{err}"
    );
    assert_eq!(err.code, expected);
    let obs = observation.expect("failed sandbox entry");
    assert_eq!(obs.kind, ExitKind::Fault);
    assert_eq!(obs.code, expected);
    let trap = obs.trap.expect("instruction trap");
    assert_eq!(trap.code, expected);
    assert_eq!(trap.kind, kind);
    assert_eq!(trap.value, value);
}

fn decoded_ops(codes: &[u8]) -> Vec<(Bytecode, Vec<u8>)> {
    crate::rt::decode_bytecode(codes)
        .expect("decodable")
        .into_iter()
        .map(|inst| (inst.op, inst.imm))
        .collect()
}

/// Line 7 fits in PU8. The trap must preserve that width.
#[test]
fn assert_lines_assert_runs_as_require_with_the_line_value() {
    let codes = compile_with_switch("\n\n\n\n\n\nassert 1 == 2\nend\n", true);
    assert_eq!(
        decoded_ops(&codes),
        vec![
            (Bytecode::POP, vec![]),
            (Bytecode::PU8, vec![7]),
            (Bytecode::P1, vec![]),
            (Bytecode::P2, vec![]),
            (Bytecode::EQ, vec![]),
            (Bytecode::REQ, vec![]),
            (Bytecode::END, vec![]),
        ],
        "assert_lines must lower `assert` to `REQ <line>, <cond>`"
    );
    check_trap(
        "\n\n\n\n\n\nassert 1 == 2\nend\n",
        true,
        TrapKind::Require,
        Some(Value::U8(7)),
    );

    // A passing assert still succeeds end to end (sandbox face returns the
    // body's own value).
    let rv = run_body("assert 1 == 1\nreturn 3\nend\n", true).0.unwrap();
    assert_eq!(rv, Value::U8(3));
}

/// Line 9 becomes a failing require with an explicit false condition.
#[test]
fn assert_lines_abort_runs_as_require_false_with_the_line_value() {
    let codes = compile_with_switch("\n\n\n\n\n\n\n\nabort\nend\n", true);
    assert_eq!(
        decoded_ops(&codes),
        vec![
            (Bytecode::POP, vec![]),
            (Bytecode::PU8, vec![9]),
            (Bytecode::PFALSE, vec![]),
            (Bytecode::REQ, vec![]),
            (Bytecode::END, vec![]),
        ],
        "assert_lines must lower `abort` to `REQ <line>, false`"
    );
    check_trap(
        "\n\n\n\n\n\n\n\nabort\nend\n",
        true,
        TrapKind::Require,
        Some(Value::U8(9)),
    );
}

#[test]
fn assert_lines_off_keeps_the_plain_ast_abort_face() {
    let codes = compile_with_switch("\n\n\n\n\n\nassert 1 == 2\nend\n", false);
    assert_eq!(
        decoded_ops(&codes),
        vec![
            (Bytecode::POP, vec![]),
            (Bytecode::P1, vec![]),
            (Bytecode::P2, vec![]),
            (Bytecode::EQ, vec![]),
            (Bytecode::AST, vec![]),
            (Bytecode::END, vec![]),
        ],
    );
    check_trap(
        "\n\n\n\n\n\nassert 1 == 2\nend\n",
        false,
        TrapKind::Assert,
        None,
    );
    check_trap("\n\n\n\n\n\n\n\nabort\nend\n", false, TrapKind::Abort, None);
}
