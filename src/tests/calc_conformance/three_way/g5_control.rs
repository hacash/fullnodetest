use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

use super::census;
use super::harness::{self, Obs};
use vm::fitshc::Rv64imBodyMeta;
use vm::ir::rv64::Rv64Mode;

static G5_CONTROL_LOCK: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    G5_CONTROL_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

const MODES: [Rv64Mode; 3] = [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap];

fn mode_name(m: Rv64Mode) -> &'static str {
    match m {
        Rv64Mode::Im => "Im",
        Rv64Mode::Imc => "Imc",
        Rv64Mode::ImcRemap => "ImcRemap",
    }
}

fn meta(m: Rv64Mode) -> Rv64imBodyMeta {
    Rv64imBodyMeta {
        mode: m,
        ..Default::default()
    }
}

fn be8(v: u64) -> Obs {
    Obs::Ok(v.to_be_bytes().to_vec())
}

fn scan_tiers(body: &str, m: Rv64Mode) -> BTreeSet<String> {
    use vm::calc::decode::{Inst, decode_at};
    let mmeta = meta(m);
    let container = harness::compile_body_container(body, &mmeta);
    let (c, _) = vm::calc::container::CalcContainer::decode(&container).expect("container decodes");
    let code = c.first_rx_data();
    let profile = mmeta.profile_byte();
    let mn = mode_name(m);
    let mut off = 0usize;
    let mut out = BTreeSet::new();
    while off < code.len() {
        let (inst, len) = decode_at(code, off, profile).expect("code decodes");
        match inst {
            Inst::Branch { .. } => {
                if len == 2 {
                    out.insert(format!("t:cbranch2:{mn}"));
                } else {
                    out.insert(format!("t:branch4:{mn}"));
                }
            }
            Inst::Jal { target, .. } => {
                if len == 2 {
                    out.insert(format!("t:cjump2:{mn}"));
                } else {
                    out.insert(format!("t:jal:{mn}"));
                }
                if target.abs() > 4096 {
                    out.insert(format!("t:trampoline:{mn}"));
                }
            }
            _ => {}
        }
        off += len as usize;
    }
    out
}

fn run_case(case: &str, body: &str, input: &[u8], ops: &[&str]) -> Obs {
    let mut last = None;
    for m in MODES {
        let mn = mode_name(m);
        let b = harness::assert3_full(body, input, None, &meta(m), harness::DEFAULT_RUST_OBS);
        census::record_case(&format!("op:IRBLOCK:{mn}"), case);
        for op in ops {
            census::record_case(&format!("op:{op}:{mn}"), case);
        }
        for t in scan_tiers(body, m) {
            census::record_case(&t, case);
        }
        last = Some(b);
    }
    last.expect("at least one mode")
}

#[test]
fn g5_control_if_stmt_arms() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar s = 0u64\nif (a > 10u64) {\ns = a * 2u64\n}\nif (a > 20u64) {\ns = s + 1u64\n} else {\ns = s + 2u64\n}\nreturn (s as u64) as bytes";
    assert_eq!(run_case("g5.if.stmt", BODY, &[5], &["IRIF"]), be8(2));
    assert_eq!(run_case("g5.if.stmt", BODY, &[15], &["IRIF"]), be8(32));
    assert_eq!(run_case("g5.if.stmt", BODY, &[25], &["IRIF"]), be8(51));
}

#[test]
fn g5_control_if_value_arms() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar r = if (a > 10u64) { a * 2u64 } else { a + 1u64 }\nreturn (r as u64) as bytes";
    assert_eq!(
        run_case("g5.if.value", BODY, &[5], &["IRIFR", "IRBLOCKR"]),
        be8(6)
    );
    assert_eq!(
        run_case("g5.if.value", BODY, &[15], &["IRIFR", "IRBLOCKR"]),
        be8(30)
    );
}

#[test]
fn g5_control_if_stmt_nest_2_4_8() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar s = 0u64\nif (a > 1u64) {\nif (a > 2u64) {\ns += 1u64\n}\n}\nif (a > 3u64) {\nif (a > 4u64) {\nif (a > 5u64) {\nif (a > 6u64) {\ns += 2u64\n}\n}\n}\n}\nif (a > 7u64) {\nif (a > 8u64) {\nif (a > 9u64) {\nif (a > 10u64) {\nif (a > 11u64) {\nif (a > 12u64) {\nif (a > 13u64) {\nif (a > 14u64) {\ns += 4u64\n}\n}\n}\n}\n}\n}\n}\n}\nreturn (s as u64) as bytes";
    assert_eq!(run_case("g5.if.nest", BODY, &[0], &["IRIF"]), be8(0));
    assert_eq!(run_case("g5.if.nest", BODY, &[2], &["IRIF"]), be8(0));
    assert_eq!(run_case("g5.if.nest", BODY, &[3], &["IRIF"]), be8(1));
    assert_eq!(run_case("g5.if.nest", BODY, &[7], &["IRIF"]), be8(3));
    assert_eq!(run_case("g5.if.nest", BODY, &[15], &["IRIF"]), be8(7));
}

#[test]
fn g5_control_if_value_nest_2_4() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar r2 = if (a > 1u64) { if (a > 2u64) { 20u64 } else { 21u64 } } else { 22u64 }\nvar r4 = if (a > 3u64) { if (a > 4u64) { if (a > 5u64) { if (a > 6u64) { 40u64 } else { 41u64 } } else { 42u64 } } else { 43u64 } } else { 44u64 }\nreturn ((r2 + r4) as u64) as bytes";
    assert_eq!(
        run_case("g5.if.vnest", BODY, &[1], &["IRIFR", "IRBLOCKR"]),
        be8(66)
    );
    assert_eq!(
        run_case("g5.if.vnest", BODY, &[2], &["IRIFR", "IRBLOCKR"]),
        be8(65)
    );
    assert_eq!(
        run_case("g5.if.vnest", BODY, &[6], &["IRIFR", "IRBLOCKR"]),
        be8(61)
    );
    assert_eq!(
        run_case("g5.if.vnest", BODY, &[7], &["IRIFR", "IRBLOCKR"]),
        be8(60)
    );
}

#[test]
fn g5_control_if_value_nest_8() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar r = if (a > 1u64) { if (a > 2u64) { if (a > 3u64) { if (a > 4u64) { if (a > 5u64) { if (a > 6u64) { if (a > 7u64) { if (a > 8u64) { 80u64 } else { 81u64 } } else { 82u64 } } else { 83u64 } } else { 84u64 } } else { 85u64 } } else { 86u64 } } else { 87u64 } } else { 88u64 }\nreturn (r as u64) as bytes";
    assert_eq!(
        run_case("g5.if.vnest8", BODY, &[0], &["IRIFR", "IRBLOCKR"]),
        be8(88)
    );
    assert_eq!(
        run_case("g5.if.vnest8", BODY, &[8], &["IRIFR", "IRBLOCKR"]),
        be8(81)
    );
    assert_eq!(
        run_case("g5.if.vnest8", BODY, &[9], &["IRIFR", "IRBLOCKR"]),
        be8(80)
    );
}

#[test]
fn g5_control_ternary_arms() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar r = (a > 10u64) ? (a * 2u64) : (a + 7u64)\nreturn (r as u64) as bytes";
    assert_eq!(
        run_case("g5.choose.ternary", BODY, &[5], &["CHOOSE"]),
        be8(12)
    );
    assert_eq!(
        run_case("g5.choose.ternary", BODY, &[15], &["CHOOSE"]),
        be8(30)
    );
}

#[test]
fn g5_control_choose_arms() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar r = choose((a > 10u64), (a * 3u64), (a + 5u64))\nreturn (r as u64) as bytes";
    assert_eq!(
        run_case("g5.choose.builtin", BODY, &[5], &["CHOOSE"]),
        be8(10)
    );
    assert_eq!(
        run_case("g5.choose.builtin", BODY, &[15], &["CHOOSE"]),
        be8(45)
    );
}

#[test]
fn g5_control_choose_eager_trap_arm() {
    let _g = serial();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar z = (a - a)\nvar r = choose((a > 0u64), (7u64 / z), 42u64)\nreturn (r as u64) as bytes";
    for input in [[0u8], [9u8]] {
        let b = run_case("g5.choose.eager", BODY, &input, &["CHOOSE"]);

        assert_eq!(b, Obs::Trap(155), "B chain surface: {b:?}");
        let a = harness::fitsh_hvm_obs(BODY, "run", &input);
        assert_eq!(a, Obs::Trap(90), "A consensus trap code: {a:?}");
    }
}

#[test]
fn g5_control_while_break() {
    let _g = serial();
    const BODY: &str = "var n = (byte(data, 0) as u64)\nvar i = 0u64\nvar s = 0u64\nwhile (i < n) {\nif (i == 4u64) {\nbreak\n}\ns += i\ni += 1u64\n}\nreturn (s as u64) as bytes";
    assert_eq!(
        run_case("g5.while.break", BODY, &[0], &["IRWHILE", "IRBREAK"]),
        be8(0)
    );
    assert_eq!(
        run_case("g5.while.break", BODY, &[1], &["IRWHILE", "IRBREAK"]),
        be8(0)
    );
    assert_eq!(
        run_case("g5.while.break", BODY, &[5], &["IRWHILE", "IRBREAK"]),
        be8(6)
    );
    assert_eq!(
        run_case("g5.while.break", BODY, &[255], &["IRWHILE", "IRBREAK"]),
        be8(6)
    );
}

#[test]
fn g5_control_while_continue() {
    let _g = serial();
    const BODY: &str = "var n = (byte(data, 0) as u64)\nvar i = 0u64\nvar s = 0u64\nwhile (i < n) {\ni += 1u64\nif ((i % 2u64) == 0u64) {\ncontinue\n}\ns += i\n}\nreturn (s as u64) as bytes";
    assert_eq!(
        run_case("g5.while.cont", BODY, &[0], &["IRWHILE", "IRCONTINUE"]),
        be8(0)
    );
    assert_eq!(
        run_case("g5.while.cont", BODY, &[4], &["IRWHILE", "IRCONTINUE"]),
        be8(4)
    );
    assert_eq!(
        run_case("g5.while.cont", BODY, &[5], &["IRWHILE", "IRCONTINUE"]),
        be8(9)
    );
}

#[test]
fn g5_control_while_trap_propagation() {
    let _g = serial();
    const BODY: &str = "var n = (byte(data, 0) as u64)\nvar i = 0u64\nvar s = 0u64\nwhile (i < n) {\ni += 1u64\nif (i == 3u64) {\ns += (9u64 / (i - i))\n}\ns += 1u64\n}\nreturn (s as u64) as bytes";
    let ok0 = run_case("g5.while.trap", BODY, &[0], &["IRWHILE"]);
    assert_eq!(ok0, be8(0), "0-iteration loop must skip the trap site");
    let ok1 = run_case("g5.while.trap", BODY, &[1], &["IRWHILE"]);
    assert_eq!(ok1, be8(1), "1-iteration loop must skip the trap site");
    for n in [3u8, 255u8] {
        let b = run_case("g5.while.trap", BODY, &[n], &["IRWHILE"]);
        assert_eq!(b, Obs::Trap(155), "B chain surface: {b:?}");
        let a = harness::fitsh_hvm_obs(BODY, "run", &[n]);
        assert_eq!(a, Obs::Trap(90), "A consensus trap code: {a:?}");
    }
}

#[test]
fn g5_control_while_break_only_exit() {
    let _g = serial();
    const BODY: &str = "var n = (byte(data, 0) as u64)\nvar i = 0u64\nwhile (n == n) {\nif (i >= n) {\nbreak\n}\ni += 1u64\n}\nreturn (i as u64) as bytes";
    assert_eq!(
        run_case("g5.while.breakonly", BODY, &[0], &["IRWHILE", "IRBREAK"]),
        be8(0)
    );
    assert_eq!(
        run_case("g5.while.breakonly", BODY, &[7], &["IRWHILE", "IRBREAK"]),
        be8(7)
    );
}

#[test]
fn g5_control_while_boundary_count() {
    let _g = serial();
    const BODY: &str = "var n = (byte(data, 0) as u64)\nvar i = 0u64\nwhile (i != n) {\ni += 1u64\n}\nreturn (i as u64) as bytes";
    assert_eq!(run_case("g5.while.count", BODY, &[0], &["IRWHILE"]), be8(0));
    assert_eq!(run_case("g5.while.count", BODY, &[1], &["IRWHILE"]), be8(1));
    assert_eq!(
        run_case("g5.while.count", BODY, &[255], &["IRWHILE"]),
        be8(255)
    );
}

#[test]
fn g5_control_branch_trampoline_bulk() {
    let _g = serial();
    let body = bulk_body(BULK_STMTS);
    let expected = bulk_expected(3, BULK_STMTS);
    let b = run_case("g5.ctl.bulk", &body, &[3], &["IRIF"]);
    assert_eq!(b, be8(expected), "bulk arithmetic drifted");

    let skipped = bulk_expected(255, BULK_STMTS);
    let b2 = run_case("g5.ctl.bulk", &body, &[255], &["IRIF"]);
    assert_eq!(b2, be8(skipped), "bulk skip-arm drifted");

    let tiers = scan_tiers(&body, Rv64Mode::Im);
    assert!(
        tiers.contains("t:trampoline:Im"),
        "trampoline tier not triggered in Im; tiers = {tiers:?}"
    );

    census::mark_unreachable(
        "t:trampoline:ImcRemap",
        "trampoline needs a >4KiB B-type branch span; ImcRemap is the densest tier and the densest <=4KB body we measured maxes at ~4030B total code (div/mod-heavy ~1.0B-per-body-char ceiling; big-literal/byte() shapes 0.77-0.89B/char), so no <=4KB body can span past +-4KiB in remapped mode. Im/Imc hit t:trampoline via g5_control_branch_trampoline_bulk.",
    );
}

const BULK_STMTS: usize = 200;

fn bulk_body(stmts: usize) -> String {
    let mut s = String::from(
        "var a = (byte(data, 0) as u64)\nvar b = (a + 1u64)\nvar c = (b + 1u64)\nvar d = (c + 1u64)\nvar e = (d + 1u64)\nvar f = (e + 1u64)\nvar g = (f + 1u64)\nvar h = (g + 1u64)\n",
    );
    s.push_str("if (a != 255u64) {\n");
    let vars = ["a", "b", "c", "d", "e", "f", "g", "h"];
    for i in 0..stmts {
        s.push_str(&format!("{} += 999999999u64\n", vars[i % 8]));
    }
    s.push_str("}\n");
    s.push_str("return (((a + b) + (c + d)) + ((e + f) + (g + h))) as u64 as bytes");
    s
}

fn bulk_expected(a0: u64, stmts: usize) -> u64 {
    let mut v = [a0, a0 + 1, a0 + 2, a0 + 3, a0 + 4, a0 + 5, a0 + 6, a0 + 7];
    if a0 != 255 {
        for i in 0..stmts {
            v[i % 8] = v[i % 8].wrapping_add(999_999_999);
        }
    }
    v.iter().fold(0u64, |acc, &x| acc.wrapping_add(x))
}

#[test]
fn g5_control_compile_scan_unit() {
    for m in MODES {
        let nest8 = "var a = (byte(data, 0) as u64)\nvar r = if (a > 1u64) { if (a > 2u64) { if (a > 3u64) { if (a > 4u64) { if (a > 5u64) { if (a > 6u64) { if (a > 7u64) { if (a > 8u64) { 80u64 } else { 81u64 } } else { 82u64 } } else { 83u64 } } else { 84u64 } } else { 85u64 } } else { 86u64 } } else { 87u64 } } else { 88u64 }\nreturn (r as u64) as bytes";
        let body = bulk_body(BULK_STMTS);
        assert!(
            body.len() <= 4096,
            "bulk body exceeds the 4KB body cap: {}",
            body.len()
        );
        let container = harness::compile_body_container(&body, &meta(m));
        assert!(
            container.len() <= 8192,
            "bulk container exceeds the 8KB cap: {}",
            container.len()
        );
        let tiers = scan_tiers(&body, m);
        eprintln!(
            "g5 bulk {}: {} B container, tiers = {:?}",
            mode_name(m),
            container.len(),
            tiers
        );
        let _ = harness::compile_body_container(nest8, &meta(m));

        let small = "var n = (byte(data, 0) as u64)\nvar i = 0u64\nwhile (i != n) {\ni += 1u64\n}\nreturn (i as u64) as bytes";
        let t2 = scan_tiers(small, m);
        assert!(
            t2.iter().any(|t| t.starts_with("t:")),
            "small loop body produced no branch/jal tier in {}: {t2:?}",
            mode_name(m)
        );
    }
}
