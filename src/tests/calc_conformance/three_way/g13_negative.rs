use std::sync::{Mutex, MutexGuard};

use super::census;
use rv64::SpaceCap;
use vm::ValueTy;
use vm::fitshc::{Rv64imBodyMeta, compile_rv64im_body_kernel};
use vm::ir::rv64::Rv64Mode;
use vm::lang::Tokenizer;

static G13_NEG_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    G13_NEG_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

fn frontend_compile_first_err(body: &str) -> Result<String, String> {
    let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .map_err(|e| first_line(&e.to_string()))?;
    match vm::fitshc::compile_body(
        tokens,
        vec![("data".to_string(), ValueTy::Bytes)],
        &[],
        &[],
        false,
        &mainnet::params::address_policy(),
    ) {
        Ok(_) => Ok(String::new()),
        Err(e) => Err(first_line(&e.to_string())),
    }
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or(s).to_string()
}

fn kernel_must_reject(body: &str) -> String {
    kernel_must_reject_mode(body, Rv64Mode::ImcRemap)
}

/// Same, at an explicit lowering mode. The depth-9 reject is a fixed-pool
/// (Im/Imc) face: E10's ImcRemap bank holds hot int locals as zero-cost
/// Refs (which never trip the materializing push's `vregs.len()` guard), so
/// that mode now lowers the shape — a deliberate capability extension.
fn kernel_must_reject_mode(body: &str, mode: Rv64Mode) -> String {
    let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy()).parse();
    let cap = SpaceCap::new(0);
    let res = match tokens {
        Err(e) => Err(e),
        Ok(t) => compile_rv64im_body_kernel(
            "tw_g13",
            t,
            Some("data"),
            &[],
            &[],
            &[],
            &Rv64imBodyMeta {
                mode,
                ..Rv64imBodyMeta::default()
            },
            &cap,
            &mainnet::params::address_policy(),
        ),
    };
    match res {
        Err(e) => first_line(&e.to_string()),
        Ok(_) => panic!("rv64 kernel must reject: {body}"),
    }
}

const FE_CASES: &[(&str, &str, &str)] = &[
    (
        "truncated-var",
        "var x =",
        "var initializer must be expressions",
    ),
    ("var-name-integer", "var 7 = 3", "var name format invalid"),
    (
        "unclosed-brace",
        "var x = 1u64\nif (x == 1u64) {\nreturn x as bytes",
        "block format invalid",
    ),
    (
        "as-missing-type",
        "var x = 1u64\nvar y = (x) as\nreturn 0u64 as bytes",
        "<as> expression format invalid",
    ),
    (
        "require-no-cond",
        "require 5u64\nreturn 0u64 as bytes",
        "require needs ',' between error value and condition",
    ),
    ("prefix-operator", "** 3", "cannot start expression"),
    ("bind-no-name", "bind = 3", "expected bind name"),
    (
        "break-outside-loop",
        "break",
        "break can only be used inside while loop",
    ),
    (
        "continue-outside-loop",
        "continue",
        "continue can only be used inside while loop",
    ),
    (
        "literal-overflows-u8",
        "var x = 1000u8\nreturn 0u64 as bytes",
        "overflows u8",
    ),
    (
        "literal-overflows-u64",
        "var x = 18446744073709551616u64\nreturn 0u64 as bytes",
        "overflows u64",
    ),
    (
        "bytecode-unknown-op",
        "bytecode { TOTALLY_BOGUS_OP }",
        "bytecode TOTALLY_BOGUS_OP not found",
    ),
    (
        "cast-to-src-form",
        "var a = (byte(data, 0) as u64)\nvar r = cast_to(a, u8)\nreturn (r as u64) as bytes",
        "unsupported token 'u8'",
    ),
    (
        "unknown-function",
        "var x = frobnicate(1u64)\nreturn 0u64 as bytes",
        "not found: frobnicate",
    ),
    (
        "if-expr-missing-else",
        "var x = 1u64\nvar y = if (x == 1u64) { 2u64 }\nreturn 0u64 as bytes",
        "must have else branch",
    ),
    (
        "macro-unknown-invocation",
        "var x = nosuchmacro(1u64)\nreturn 0u64 as bytes",
        "not found: nosuchmacro",
    ),
    (
        "macro-unterminated-invocation",
        "var x = 1u64\nvar y = (x + nosuchmacro(2u64\nreturn 0u64 as bytes",
        "not found: nosuchmacro",
    ),
];

#[test]
fn g13_fe_frontend_rejects() {
    let _g = lock();
    for (name, body, frag) in FE_CASES {
        let err = frontend_compile_first_err(body)
            .err()
            .unwrap_or_else(|| panic!("fe:{name} must frontend-reject"));
        assert!(
            err.contains(frag),
            "fe:{name}: error text {err:?} must mention {frag:?}"
        );

        let kerr = kernel_must_reject(body);
        assert!(!kerr.is_empty(), "fe:{name}: kernel entry must also reject");
        census::record_case(&format!("fe:{name}"), &format!("g13.fe.{name}"));
    }
}

fn rx_cases() -> Vec<(&'static str, String, &'static str)> {
    let mut depth9 = String::new();
    for k in 0..8 {
        depth9.push_str(&format!("var v{k} = (byte(data, {k}) as u64)\n"));
    }
    depth9.push_str("var v8 = (byte(data, 8) as u64)\nvar r = (v0 + (v1 + (v2 + (v3 + (v4 + (v5 + (v6 + (v7 + v8))))))))\nreturn r as bytes");
    vec![
        (
            "depth-9",
            depth9,
            "nesting exceeds",
        ),

        (
            "log-op",
            "log(data, 1)\nreturn 0u64 as bytes".into(),
            "LOG",
        ),
        (
            "choose-mixed-arm",
            "var c = (byte(data, 0) as u64)\nvar q = choose(((c % 2u64) == 0u64), 1u64, buf_left(3, data))\nreturn (c) as bytes".into(),
            "choose arms must have the same result type",
        ),
        (
            "bytecode-splice",
            "bytecode { P0 P1 }\nreturn 0u64 as bytes".into(),
            "IRBYTECODE",
        ),
    ]
}

#[test]
fn g13_rx_compile_rejects() {
    let _g = lock();
    for (name, body, frag) in rx_cases() {
        let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
            .parse()
            .expect("tokenize");
        vm::fitshc::compile_body(
            tokens.clone(),
            vec![("data".to_string(), ValueTy::Bytes)],
            &[],
            &[],
            false,
            &mainnet::params::address_policy(),
        )
        .unwrap_or_else(|e| panic!("rx:{name}: frontend must accept, got: {e}"));

        // E10 split (codegen minimization): the 8-value pool still binds the
        // fixed-register modes, so depth-9 keeps rejecting there; ImcRemap
        // banks the hot locals and lowers the same shape (pinned below).
        let mode = Rv64Mode::Im;
        let err = if name == "depth-9" {
            assert!(
                compile_rv64im_body_kernel(
                    "tw_g13",
                    Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
                        .parse()
                        .expect("tokenize"),
                    Some("data"),
                    &[],
                    &[],
                    &[],
                    &Rv64imBodyMeta::default(),
                    &SpaceCap::new(0),
                    &mainnet::params::address_policy()
                )
                .is_ok(),
                "rx:depth-9 must lower in ImcRemap after E10's bank"
            );
            kernel_must_reject_mode(&body, mode)
        } else {
            kernel_must_reject(&body)
        };
        assert!(
            err.contains(frag),
            "rx:{name}: {err:?} must mention {frag:?}"
        );
        census::record_case(&format!("rx:{name}"), &format!("g13.rx.{name}"));
    }
}

#[test]
fn g13_rx_mirror_overflow() {
    let _g = lock();

    let mut body = String::from("var acc = (byte(data, 0) as u64)\n");
    for k in 0..2200 {
        body.push_str(&format!(
            "if (byte(data, 0) as u64) != {k}u64 {{ acc += {}u64 }}\n",
            k % 97
        ));
    }
    body.push_str("return acc as bytes\n");
    let err = kernel_must_reject(&body);
    assert!(
        err.contains("calcfunc size overflow"),
        "mirror overflow reject text: {err}"
    );
    census::record_case("rx:mirror-overflow", "g13.rx.mirror_overflow");
}
