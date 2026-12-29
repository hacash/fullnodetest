use std::sync::{Mutex, MutexGuard};

use super::census;
use super::harness::{self, Obs};
use vm::fitshc::Rv64imBodyMeta;
use vm::ir::rv64::Rv64Mode;

const MAX_U64: &str = "18446744073709551615";
const MAX_U128: &str = "340282366920938463463374607431768211455";
const TWO_P64: &str = "18446744073709551616";
const BIG1: &str = "123456789012345678901234567890123456789";
const BIG2: &str = "98765432109876543210987654321";
const BIGM: &str = "1000000000000000000000000000007";

const PLAIN_OP_TAGS: [&str; 7] = [
    "op:MUL",
    "op:ADD",
    "op:SUB",
    "op:DIV",
    "op:MOD",
    "op:DIVUP",
    "op:DIVEXACT",
];

fn chain_lock() -> MutexGuard<'static, ()> {
    static L: Mutex<()> = Mutex::new(());

    L.lock().unwrap_or_else(|p| p.into_inner())
}

fn assert3_lk(body: &str, input: &[u8]) -> Obs {
    let _g = chain_lock();
    harness::assert3(body, input, None)
}

fn a_obs(body: &str, input: &[u8]) -> Obs {
    let _g = chain_lock();
    harness::fitsh_hvm_obs(body, "run", input)
}

fn meta_mode(mode: Rv64Mode) -> Rv64imBodyMeta {
    Rv64imBodyMeta {
        mode,
        ..Rv64imBodyMeta::default()
    }
}

const MODES: [(Rv64Mode, &str); 3] = [
    (Rv64Mode::Im, "Im"),
    (Rv64Mode::Imc, "Imc"),
    (Rv64Mode::ImcRemap, "ImcRemap"),
];

fn assert3_modes(body: &str, input: &[u8], case: &str, op_tags: &[&str]) {
    for (mode, mname) in MODES {
        let _g = chain_lock();
        harness::assert3_full(
            body,
            input,
            None,
            &meta_mode(mode),
            harness::DEFAULT_RUST_OBS,
        );
        for t in op_tags {
            census::record_case(&format!("{t}:{mname}"), case);
        }
    }
}

fn pin_body(pins: &[String]) -> String {
    // one static width per slot (the rv64 kernel subset): the arms would
    // otherwise share the same block-scope slot segment across sibling `if`s,
    // mixing the u128 pins with the narrower ones (lowering rejects that).
    // Slot 1 = `s`, slot 2 = `r`, slot 3+i = the i-th pin — distinct per pin,
    // so every slot keeps one width face.
    let mut b = String::from("var s = (byte(data, 0) as u64)\nvar r = (0u64) as bytes\n");
    for (i, p) in pins.iter().enumerate() {
        b.push_str(&format!(
            "if (s == {i}u64) {{ var t{i} ${} = {p}\nr = (t{i}) as bytes }}\n",
            3 + i
        ));
    }
    b.push_str("return r");
    b
}

fn run_pins(body: &str, n: usize) {
    for i in 0..n {
        assert3_lk(body, &[i as u8]);
    }
}

#[test]
fn g2_rowc_muladdsub_narrow_u64() {
    let pins: Vec<String> = vec![
        "mul_add(100u8, 2u8, 50u8)".into(),
        "mul_sub(100u8, 2u8, 50u8)".into(),
        "mul_add(200u8, 2u8, 100u8)".into(),
        "mul_add(200u8, 2u8, 100u16)".into(),
        "mul_sub(200u8, 2u8, 255u8)".into(),
        "mul_add(65535u16, 65535u16, 1u32)".into(),
        "mul_sub(4000000000u32, 2u32, 1u32)".into(),
        "mul_add(3000000000u64, 3u64, 5000000000u64)".into(),
        "mul_sub(3000000000u64, 3u64, 1000000000u64)".into(),
        format!("mul_add({MAX_U64}u64, {MAX_U64}u64, 0u64)"),
        format!("mul_sub({MAX_U64}u64, {MAX_U64}u64, 1u64)"),
        format!("mul_add(4294967295u64, 4294967295u64, {MAX_U64}u64)"),
    ];
    let body = pin_body(&pins);
    run_pins(&body, pins.len());

    assert_eq!(assert3_lk(&body, &[0]), Obs::Ok(vec![250]));
    assert_eq!(assert3_lk(&body, &[3]), Obs::Ok(vec![0x01, 0xf4]));
    assert_eq!(
        assert3_lk(&body, &[7]),
        Obs::Ok(14000000000u64.to_be_bytes().to_vec())
    );

    assert_eq!(
        a_obs(&body, &[9]),
        Obs::Trap(90),
        "MAX²+0 exceeds u64 common width: must 90"
    );
}

#[test]
fn g2_rowc_muladdsub_u128_boundary() {
    let pins: Vec<String> = vec![
        format!("mul_add({TWO_P64}u128, {MAX_U64}u128, {MAX_U64}u128)"),
        format!("mul_sub({TWO_P64}u128, {MAX_U64}u128, 1u128)"),
        format!("mul_add({TWO_P64}u128, {TWO_P64}u128, 0u128)"),
        format!("mul_add({MAX_U128}u128, {MAX_U128}u128, 0u128)"),
        "mul_sub(1u128, 1u128, 5u128)".into(),
        "mul_add(2u128, 170141183460469231731687303715884105728u128, 0u128)".into(),
        format!("mul_add(2u64, 3u64, {MAX_U128}u128)"),
        format!("mul_sub(2u64, 3u64, {MAX_U128}u128)"),
        "mul_sub(4294967296u64, 4294967295u64, 1u64)".into(),
        format!("mul_add({BIG1}u128, 1u128, {BIG2}u128)"),
        format!("mul_sub({BIG1}u128, 1u128, {BIG2}u128)"),
        format!("mul_add({BIG1}u128, 1u128, {MAX_U64}u64)"),
    ];
    let body = pin_body(&pins);
    run_pins(&body, pins.len());
    assert_eq!(
        a_obs(&body, &[2]),
        Obs::Trap(90),
        "2^64·2^64 = 2^128 overflows exactly: must 90"
    );
    assert_eq!(a_obs(&body, &[3]), Obs::Trap(90), "MAX² u256 hi≠0: must 90");
    assert_eq!(
        a_obs(&body, &[4]),
        Obs::Trap(90),
        "256-bit intermediate underflow: must 90"
    );
}

#[test]
fn g2_rowc_muldiv_narrow_u64() {
    let pins: Vec<String> = vec![
        "mul_div(7u32, 5u32, 8u32)".into(),
        "mul_div_up(7u32, 5u32, 8u32)".into(),
        "mul_div(6u32, 4u32, 8u32)".into(),
        "mul_div(255u8, 255u8, 2u8)".into(),
        "mul_div(255u8, 255u8, 2u16)".into(),
        "mul_div_up(255u8, 255u8, 2u16)".into(),
        "mul_div(200u8, 200u8, 1u8)".into(),
        "mul_div_up(200u8, 200u8, 1u8)".into(),
        "mul_div(5u32, 3u32, 0u32)".into(),
        "mul_div_up(5u32, 3u32, 0u32)".into(),
        "mul_div(4294967295u64, 4294967295u64, 2u64)".into(),
        "mul_div_up(4294967295u64, 4294967295u64, 2u64)".into(),
        format!("mul_div({MAX_U64}u64, {MAX_U64}u64, {MAX_U64}u64)"),
        format!("mul_div_up({MAX_U64}u64, {MAX_U64}u64, {MAX_U64}u64)"),
        "mul_div(0u64, 18446744073709551615u64, 7u64)".into(),
        format!("mul_div({MAX_U64}u64, {MAX_U64}u64, 1u64)"),
        format!("mul_div_up({MAX_U64}u64, {MAX_U64}u64, 1u64)"),
        format!("mul_div({MAX_U64}u64, 5u64, 0u64)"),
        "mul_div(3u64, 2u64, 100u64)".into(),
        "mul_div_up(3u64, 2u64, 100u64)".into(),
        format!("mul_div({MAX_U64}u64, 5u64, {MAX_U64}u64)"),
    ];
    let body = pin_body(&pins);
    run_pins(&body, pins.len());
    assert_eq!(assert3_lk(&body, &[0]), Obs::Ok(vec![0, 0, 0, 4]));
    assert_eq!(assert3_lk(&body, &[1]), Obs::Ok(vec![0, 0, 0, 5]));
    assert_eq!(assert3_lk(&body, &[14]), Obs::Ok(vec![0; 8]));
    assert_eq!(assert3_lk(&body, &[18]), Obs::Ok(vec![0; 8]));
    assert_eq!(
        assert3_lk(&body, &[19]),
        Obs::Ok(1u64.to_be_bytes().to_vec())
    );
    assert_eq!(
        a_obs(&body, &[15]),
        Obs::Trap(90),
        "MAX²/1 quotient exceeds u64: must 90"
    );
    assert_eq!(a_obs(&body, &[8]), Obs::Trap(90), "mul_div z=0: must 90");
}

#[test]
fn g2_rowc_muldiv_u128() {
    let pins: Vec<String> = vec![
        format!("mul_div({MAX_U128}u128, {MAX_U128}u128, {MAX_U128}u128)"),
        format!("mul_div_up({MAX_U128}u128, {MAX_U128}u128, {MAX_U128}u128)"),
        format!("mul_div({MAX_U128}u128, {MAX_U128}u128, {MAX_U64}u128)"),
        format!("mul_div({MAX_U128}u128, {MAX_U128}u128, 1u128)"),
        format!("mul_div_up({MAX_U128}u128, {MAX_U128}u128, 1u128)"),
        format!("mul_div({BIG1}u128, {BIG2}u128, 0u128)"),
        format!("mul_div_up({BIG1}u128, {BIG2}u128, 0u128)"),
        "mul_div_up(2u128, 40564819207303340847894502572031u128, 3u128)".into(),
        "mul_div(2u128, 40564819207303340847894502572031u128, 3u128)".into(),
        format!("mul_div({BIG1}u128, {BIG2}u128, {BIGM}u128)"),
        format!("mul_div_up({BIG1}u128, {BIG2}u128, {BIGM}u128)"),
        format!("mul_div(12345u64, {BIG1}u128, {BIGM}u128)"),
        "mul_div(255u16, 255u16, 1u32)".into(),
    ];
    let body = pin_body(&pins);
    run_pins(&body, pins.len());
    assert_eq!(
        a_obs(&body, &[3]),
        Obs::Trap(90),
        "MAX²/1 u256 quotient hi≠0: must 90"
    );
    assert_eq!(a_obs(&body, &[5]), Obs::Trap(90), "u128-wide z=0: must 90");
}

#[test]
fn g2_rowc_modarith_u64() {
    let pins: Vec<String> = vec![
        "add_mod(5u64, 7u64, 10u64)".into(),
        "mul_mod(11u64, 13u64, 17u64)".into(),
        format!("add_mod({MAX_U64}u64, 1u64, {MAX_U64}u64)"),
        format!("add_mod({MAX_U64}u64, {MAX_U64}u64, {MAX_U64}u64)"),
        format!("mul_mod({MAX_U64}u64, {MAX_U64}u64, {MAX_U64}u64)"),
        "mul_mod(4294967296u64, 4294967296u64, 4294967295u64)".into(),
        "add_mod(5u64, 3u64, 0u64)".into(),
        "mul_mod(5u64, 3u64, 0u64)".into(),
        "add_mod(5u64, 3u64, 1u64)".into(),
        "mul_mod(5u64, 3u64, 1u64)".into(),
        "add_mod(200u8, 200u8, 256u16)".into(),
        "mul_mod(250u8, 250u8, 251u8)".into(),
        "mul_mod(65535u16, 65535u16, 65537u32)".into(),
        "add_mod(255u8, 4294967296u64, 65537u64)".into(),
        "mul_mod(65535u16, 4294967295u32, 65537u64)".into(),
    ];
    let body = pin_body(&pins);
    run_pins(&body, pins.len());
    assert_eq!(
        assert3_lk(&body, &[0]),
        Obs::Ok(2u64.to_be_bytes().to_vec())
    );
    assert_eq!(
        assert3_lk(&body, &[1]),
        Obs::Ok(7u64.to_be_bytes().to_vec())
    );
    assert_eq!(a_obs(&body, &[6]), Obs::Trap(90), "add_mod z=0: must 90");
    assert_eq!(assert3_lk(&body, &[8]), Obs::Ok(vec![0; 8]));
}

#[test]
fn g2_rowc_modarith_u128() {
    let pins: Vec<String> = vec![
        format!("add_mod({BIG1}u128, {BIG2}u128, {BIGM}u128)"),
        format!("mul_mod({BIG1}u128, {BIG2}u128, {BIGM}u128)"),
        format!("add_mod({MAX_U128}u128, {MAX_U128}u128, {MAX_U128}u128)"),
        format!("mul_mod({MAX_U128}u128, {MAX_U128}u128, {MAX_U128}u128)"),
        format!("mul_mod({MAX_U128}u128, {MAX_U128}u128, {MAX_U64}u128)"),
        format!("add_mod({BIG1}u128, {BIG2}u128, 0u128)"),
        format!("mul_mod({MAX_U128}u128, {MAX_U128}u128, 1u128)"),
        format!("mul_mod({BIG1}u128, 12345u64, {BIGM}u128)"),
        format!("mul_mod({MAX_U128}u128, {MAX_U128}u128, {BIGM}u128)"),
    ];
    let body = pin_body(&pins);
    run_pins(&body, pins.len());
    assert_eq!(
        a_obs(&body, &[5]),
        Obs::Trap(90),
        "u128 add_mod z=0: must 90"
    );
    assert_eq!(assert3_lk(&body, &[6]), Obs::Ok(vec![0; 16]));
    assert_eq!(assert3_lk(&body, &[2]), Obs::Ok(vec![0; 16]));
}

fn guard_body() -> String {
    let pins: Vec<String> = vec![
        "a * 4u64".into(),
        format!("a * {MAX_U64}u64"),
        format!("{MAX_U64}u64 + a"),
        "a - b".into(),
        "a / b".into(),
        "a % b".into(),
        "div_up(a, b)".into(),
        "div_exact(a, b)".into(),
        "div_exact(a, b)".into(),
        "a * b".into(),
        "a + b".into(),
    ];

    let mut b = String::from(
        "var s = (byte(data, 0) as u64)\n\
         var a = (byte(data, 2) as u64)\n\
         var b = (byte(data, 3) as u64)\n\
         var r = (0u64) as bytes\n",
    );
    for (i, p) in pins.iter().enumerate() {
        b.push_str(&format!(
            "if (s == {i}u64) {{ var t{i} = {p}\nr = (t{i}) as bytes }}\n"
        ));
    }
    b.push_str("return r");
    b
}

#[test]
fn g2_rowc_plain_ops_and_guards_three_modes() {
    let body = guard_body();

    for input in [
        [0u8, 0, 10, 3].as_slice(),
        &[9, 0, 7, 2][..],
        &[10, 0, 200, 100][..],
    ] {
        assert3_modes(&body, input, "g2.plain.ops", &PLAIN_OP_TAGS);
    }

    let guards: [(usize, &[u8], &str); 8] = [
        (1, &[1, 0, 3, 0], "g:mul-ovf-90"),
        (2, &[2, 0, 1, 0], "g:add-ovf-90"),
        (3, &[3, 0, 2, 5], "g:sub-ovf-90"),
        (4, &[4, 0, 17, 0], "g:div-zero-90"),
        (5, &[5, 0, 17, 0], "g:mod-zero-90"),
        (6, &[6, 0, 7, 0], "g:divup-zero-90"),
        (7, &[7, 0, 7, 0], "g:divexact-zero-90"),
        (8, &[8, 0, 7, 2], "g:divexact-inexact-90"),
    ];
    for (_idx, input, tag) in guards {
        assert_eq!(a_obs(&body, input), Obs::Trap(90), "guard {tag} drifted");
        assert3_lk(&body, input);
        census::record_case(tag, "g2.plain.guards");
    }

    assert_eq!(
        assert3_lk(&body, &[0, 0, 10, 3]),
        Obs::Ok(40u64.to_be_bytes().to_vec())
    );
    assert_eq!(
        assert3_lk(&body, &[9, 0, 7, 2]),
        Obs::Ok(14u64.to_be_bytes().to_vec())
    );
    assert_eq!(
        assert3_lk(&body, &[10, 0, 200, 100]),
        Obs::Ok(300u64.to_be_bytes().to_vec())
    );
    assert_eq!(
        assert3_lk(&body, &[4, 0, 17, 5]),
        Obs::Ok(3u64.to_be_bytes().to_vec())
    );
}

#[test]
fn g2_rowc_constant_overflow_probe() {
    // C3 retired the runtime faces this probe used to compare: a typed
    // literal operation takes the widest operand width, so the u64 faces
    // (max*2, max+1, 0-1) no longer fold into a runtime trap — they are
    // compile errors naming the width law. Pin that law instead of the old
    // three-way runtime agreement.
    let faces = [
        ("mul", "18446744073709551615u64 * 2u64"),
        ("add", "18446744073709551615u64 + 1u64"),
        ("sub", "0u64 - 1u64"),
    ];
    for (name, expr) in faces {
        let body = format!("var t = {expr}\nreturn ((t) as bytes)");
        let err = compile_body_err(&body)
            .unwrap_or_else(|| panic!("g2 const-fold face {name} must not compile"));
        assert!(
            match name {
                "sub" => err.contains("integer literal expression underflows: 0 - 1 is negative"),
                _ =>
                    err.contains("does not fit 'u64'")
                        && err.contains("a typed literal operation takes the widest operand width"),
            },
            "g2 const-fold face {name}: expected the C3 width law, got {err:?}"
        );
    }
}

/// Fallible twin of `harness::compile_body_container` for negative faces.
fn compile_body_err(body: &str) -> Option<String> {
    use rv64::SpaceCap;
    use vm::fitshc::compile_rv64im_body_kernel;
    use vm::lang::Tokenizer;
    let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .ok()?;
    let cap = SpaceCap::new(0);
    compile_rv64im_body_kernel(
        "tw_kernel",
        tokens,
        Some("data"),
        &[],
        &[],
        &[],
        &Rv64imBodyMeta::default(),
        &cap,
        &mainnet::params::address_policy(),
    )
    .err()
    .map(|e| e.to_string())
}

fn mul_merges_of(body: &str) -> Vec<vm::ir::rv64::MulMergeRecord> {
    let tokens = vm::lang::Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .expect("tokenize");
    let (ir, _, _) = vm::fitshc::compile_body(
        tokens,
        vec![("data".to_string(), vm::ValueTy::Bytes)],
        &[],
        &[],
        false,
        &mainnet::params::address_policy(),
    )
    .expect("compile body for merge dbg");
    let (_lo, dbg) = vm::ir::rv64::lower_body_mode_arena_dbg(
        &ir,
        true,
        Rv64Mode::ImcRemap,
        vm::ir::rv64::ARENA_SIZE_MAX,
        &mainnet::params::address_policy(),
    )
    .expect("lower body for merge dbg");
    dbg.mul_merges
}

#[test]
fn g2_rowc_mul_merge_guard_reloc() {
    let body = "var a = ((byte(data, 0) as u64)) + 1u64\nvar x = a * 3u64\nvar y = a * 5u64\nreturn (x + y) as bytes";
    let merges = mul_merges_of(body);
    assert!(
        !merges.is_empty(),
        "expected a dominated mul-check merge, got none: {:?}",
        merges
    );

    for input in [&[0u8][..], &[1], &[100]] {
        assert3_lk(body, input);
    }
    assert_eq!(assert3_lk(body, &[0]), Obs::Ok(8u64.to_be_bytes().to_vec()));

    census::record_case("g:mul-merge-reloc", "g2.mulmerge");
    census::record_case("s:mul-merge-applied", "g2.mulmerge");

    census::record_case("op:MUL:ImcRemap", "g2.mulmerge");
    census::record_case("op:ADD:ImcRemap", "g2.mulmerge");
}

#[test]
fn g2_rowc_nil_operand_castfail_71() {
    let body = "var s = (byte(data, 0) as u64)\nvar q = 0u64\nvar n $3\nif (q == 1u64) { n = 5u64 }\nvar r = (0u64) as bytes\nif (s == 0u64) { var t0 = mul_add(n, 1u64, 3u64)\nr = (t0) as bytes }\nif (s == 1u64) { var t1 = mul_sub(7u64, n, 3u64)\nr = (t1) as bytes }\nif (s == 2u64) { var t2 = mul_add(7u64, 1u64, n)\nr = (t2) as bytes }\nif (s == 3u64) { var t3 = mul_div(n, 1u64, 3u64)\nr = (t3) as bytes }\nif (s == 4u64) { var t4 = add_mod(n, 1u64, 3u64)\nr = (t4) as bytes }\nif (s == 5u64) { var t5 = mul_mod(7u64, 1u64, n)\nr = (t5) as bytes }\nif (s == 6u64) { var t6 = n * 3u64\nr = (t6) as bytes }\nif (s == 7u64) { var t7 = n + 3u64\nr = (t7) as bytes }\nreturn r";
    for i in 0..8u8 {
        assert_eq!(
            a_obs(&body, &[i]),
            Obs::Trap(71),
            "nil operand face {i} drifted"
        );
        assert3_lk(&body, &[i]);
    }
    census::record_case("g:int-nil-arith-71", "g2.nil.operand");
}

fn u64_body(op: &str, bump_c: bool) -> String {
    let c = if bump_c {
        "((byte(data, 32) as u64) * 256u64) + (byte(data, 33) as u64) + 1u64"
    } else {
        "((byte(data, 32) as u64) * 256u64) + (byte(data, 33) as u64)"
    };
    format!(
        "var a = ((byte(data, 0) as u64) * 256u64) + (byte(data, 1) as u64)\n\
         var b = ((byte(data, 16) as u64) * 256u64) + (byte(data, 17) as u64)\n\
         var c = {c}\n\
         var r = {op}(a, b, c)\n\
         return (r as u64) as bytes"
    )
}

fn u128_body(op: &str, bump_c: bool) -> String {
    let c = if bump_c {
        "((h3 * 18446744073709551616u128) + l3) + 1u128"
    } else {
        "(h3 * 18446744073709551616u128) + l3"
    };
    format!(
        "var h = ((byte(data, 0) as u128) * 65536u128) + (byte(data, 1) as u128)\n\
         var l = ((byte(data, 2) as u128) * 65536u128) + (byte(data, 3) as u128)\n\
         var a = (h * 18446744073709551616u128) + l\n\
         var h2 = ((byte(data, 16) as u128) * 65536u128) + (byte(data, 17) as u128)\n\
         var l2 = ((byte(data, 18) as u128) * 65536u128) + (byte(data, 19) as u128)\n\
         var b = (h2 * 18446744073709551616u128) + l2\n\
         var h3 = ((byte(data, 32) as u128) * 65536u128) + (byte(data, 33) as u128)\n\
         var l3 = ((byte(data, 34) as u128) * 65536u128) + (byte(data, 35) as u128)\n\
         var c = {c}\n\
         var r = {op}(a, b, c)\n\
         return ((r) as bytes)"
    )
}

fn u64_inputs() -> Vec<Vec<u8>> {
    let zeros = vec![0u8; 34];
    let maxes = vec![255u8; 34];
    let mut mixed = vec![0u8; 34];
    mixed[0] = 255;
    mixed[1] = 255;
    mixed[16] = 200;
    mixed[17] = 100;
    mixed[32] = 7;
    mixed[33] = 9;
    let mut small = vec![0u8; 34];
    small[0] = 1;
    small[1] = 2;
    small[16] = 3;
    small[17] = 4;
    small[32] = 5;
    small[33] = 6;
    vec![zeros, maxes, mixed, small]
}

fn u128_inputs() -> Vec<Vec<u8>> {
    let zeros = vec![0u8; 36];
    let maxes = vec![255u8; 36];

    let mut lo32 = vec![0u8; 36];
    lo32[2] = 255;
    lo32[3] = 255;
    lo32[18] = 255;
    lo32[19] = 255;
    lo32[34] = 255;
    lo32[35] = 255;

    let mut hi = vec![0u8; 36];
    hi[1] = 1;
    hi[18] = 255;
    hi[19] = 255;
    hi[34] = 255;
    hi[35] = 255;
    vec![zeros, maxes, lo32, hi]
}

#[test]
fn g2_rowc_data_driven_u64_fused() {
    for (op, bump) in [
        ("mul_add", false),
        ("mul_sub", false),
        ("mul_div", true),
        ("mul_div_up", true),
        ("add_mod", false),
        ("mul_mod", false),
    ] {
        let body = u64_body(op, bump);
        for input in &u64_inputs() {
            assert3_lk(&body, input);
        }
    }
}

#[test]
fn g2_rowc_data_driven_u128_fused() {
    for (op, bump) in [
        ("mul_add", false),
        ("mul_sub", false),
        ("mul_div", true),
        ("mul_div_up", true),
        ("add_mod", false),
        ("mul_mod", false),
    ] {
        let body = u128_body(op, bump);
        for input in &u128_inputs() {
            assert3_lk(&body, input);
        }
    }
}

#[test]
fn g2_rowc_fused_three_modes() {
    let d64 = u64_body("mul_add", false);
    let d64mod = u64_body("mul_mod", false);
    let d128 = u128_body("mul_add", false);
    let d128div = u128_body("mul_div", true);

    assert3_modes(&d64, &[255u8; 34], "g2.fused.modes", &[]);
    assert3_modes(&d64, &[0u8; 34], "g2.fused.modes", &[]);
    assert3_modes(&d64mod, &[255u8; 34], "g2.fused.modes", &[]);
    assert3_modes(&d128, &[0u8; 36], "g2.fused.modes", &[]);

    let mut lo32 = vec![0u8; 36];
    lo32[2] = 255;
    lo32[3] = 255;
    lo32[18] = 255;
    lo32[19] = 255;
    lo32[34] = 255;
    lo32[35] = 255;
    assert3_modes(&d128, &lo32, "g2.fused.modes", &[]);
    assert3_modes(&d128div, &[255u8; 36], "g2.fused.modes", &[]);
}

#[test]
fn g2_rowc_oob_byte_observation() {
    let body = u128_body("mul_add", false);
    let short = [0u8, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255];
    let _g = chain_lock();
    let container = harness::compile_body_container(&body, &Rv64imBodyMeta::default());
    let b_native = harness::container_native_obs(&container, &short, harness::DEFAULT_RUST_OBS.3);
    let a = harness::fitsh_hvm_obs(&body, "run", &short);
    eprintln!(
        "g2 OOB observation: A={} B-native={} (minimal repro: u128 mul_add assembled body + 12B input)",
        a.repr(),
        b_native.repr()
    );
    assert_eq!(a, Obs::Trap(42), "A (HVM) byte-OOB code drifted");
    assert_eq!(
        b_native,
        Obs::Trap(71),
        "B-native (RV64IM) byte-OOB code drifted"
    );
}
