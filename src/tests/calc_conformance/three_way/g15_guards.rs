use std::sync::{Mutex, MutexGuard};

use super::census;
use super::harness::{self, Obs};
use vm::calc::{CalcFnObj, CalcHostConfig, CalcRunLimits, SpaceCap};
use vm::fitshc::Rv64imBodyMeta;

static G15_GUARDS_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    G15_GUARDS_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

fn be(v: u64) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

const IN16: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

fn b_native_abort_class(
    container: &[u8],
    input: &[u8],
    cycles: u64,
) -> Result<Vec<u8>, &'static str> {
    let cap = SpaceCap::new(0);
    let (c, _) = vm::calc::container::CalcContainer::decode(container).expect("container decodes");
    let fno = CalcFnObj::build(c, &cap, CalcHostConfig::new()).expect("verify+build");
    let ex = fno.run(
        input,
        CalcRunLimits {
            cycles,
            resource: -1,
            deadline: None,
        },
    );
    match ex.result {
        Ok(o) => Ok(o),
        Err(e) => Err(match e {
            vm::calc::CalcAbort2::OutOfGas => "OutOfGas",
            vm::calc::CalcAbort2::Trap => "Trap",
            vm::calc::CalcAbort2::Deadline => "Deadline",
            vm::calc::CalcAbort2::OutOfResource => "OutOfResource",
            vm::calc::CalcAbort2::EngineMismatch => "EngineMismatch",
        }),
    }
}

#[test]
fn g15_nil_xop_old_71() {
    let _g = lock();
    const BODY: &str =
        "var q = 0u64\nvar n $2\nif (q == 1u64) { n = 5u64 }\nn += 1u64\nreturn (n) as bytes";
    let out = harness::assert3(BODY, &[0], None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "nil xop-old must trap: {}",
        out.repr()
    );
    assert_eq!(harness::fitsh_hvm_obs(BODY, "run", &[0]), Obs::Trap(71));
    census::record_case("g:nil-xop-old-71", "g15.nil_xop_old");
    census::record_case("s:nil-arm-xopold", "g15.nil_xop_old");
}

#[test]
fn g15_nil_param_72() {
    let _g = lock();
    const BODY: &str = "var q = 0u64\nvar n $2\nif (q == 1u64) { n = 5u64 }\nvar s1 = buf_left(8, data)\nvar r = buf_cut(s1, n, 2u64)\nreturn r";
    let out = harness::assert3(BODY, &IN16, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "nil param must trap: {}",
        out.repr()
    );
    assert_eq!(harness::fitsh_hvm_obs(BODY, "run", &IN16), Obs::Trap(72));
    census::record_case("g:nil-param-72", "g15.nil_param");
    census::record_case("s:nil-arm-param72", "g15.nil_param");
}

#[test]
fn g15_nil_arm_arith() {
    let _g = lock();
    const BODY: &str = "var q = 0u64\nvar n $2\nif (q == 1u64) { n = 5u64 }\nvar r = (n + 1u64)\nreturn (r) as bytes";
    let out = harness::assert3(BODY, &[0], None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "int-nil arith must trap: {}",
        out.repr()
    );
    assert_eq!(harness::fitsh_hvm_obs(BODY, "run", &[0]), Obs::Trap(71));
    census::record_case("s:nil-arm-arith", "g15.nil_arm_arith");
}

#[test]
fn g15_nil_arm_req76() {
    let _g = lock();
    const BODY: &str = "var q = 0u64\nvar n $2\nif (q == 1u64) { n = 5u64 }\nrequire n, (q == 0u64)\nreturn (q) as bytes";
    let out = harness::assert3(BODY, &[0], None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "nil require value must trap: {}",
        out.repr()
    );
    assert_eq!(harness::fitsh_hvm_obs(BODY, "run", &[0]), Obs::Trap(76));
    census::record_case("s:nil-arm-req76", "g15.nil_arm_req76");
}

#[test]
fn g15_require_user_150() {
    let _g = lock();
    const BODY: &str =
        "var a = (byte(data,0) as u64)\nrequire 42u64, (a == 999u64)\nreturn (a) as bytes";
    assert_eq!(
        harness::fitsh_hvm_obs(BODY, "run", &[3]),
        Obs::Trap(150),
        "A user-value face"
    );
    let container = harness::compile_body_container(BODY, &Rv64imBodyMeta::default());
    assert_eq!(
        harness::container_native_obs(&container, &[3], harness::DEFAULT_RUST_OBS.3),
        Obs::Trap(42),
        "B native guest exit = the user value (AgreeUserValue ABI face)"
    );
    assert_eq!(
        harness::fitsh_rv64_obs(BODY, &[3]),
        Obs::Trap(155),
        "B chain channel class"
    );

    const PASS: &str =
        "var a = (byte(data,0) as u64)\nrequire 42u64, (a < 200u64)\nreturn (a) as bytes";
    assert_eq!(harness::assert3(PASS, &[3], None), Obs::Ok(be(3)));
    census::record_case("g:require-user-150", "g15.require_user");
}

#[test]
fn g15_throw_user_151() {
    let _g = lock();
    const BODY: &str =
        "var a = (byte(data,0) as u64)\nif (a == 3u64) { throw 7u64 }\nreturn (a) as bytes";
    assert_eq!(
        harness::fitsh_hvm_obs(BODY, "run", &[3]),
        Obs::Trap(151),
        "A user-value face"
    );
    let container = harness::compile_body_container(BODY, &Rv64imBodyMeta::default());
    assert_eq!(
        harness::container_native_obs(&container, &[3], harness::DEFAULT_RUST_OBS.3),
        Obs::Trap(7),
        "B native guest exit = the thrown value"
    );
    assert_eq!(
        harness::fitsh_rv64_obs(BODY, &[3]),
        Obs::Trap(155),
        "B chain channel class"
    );
    assert_eq!(harness::assert3(BODY, &[1], None), Obs::Ok(be(1)));
    census::record_case("g:throw-user-151", "g15.throw_user");
}

#[test]
fn g15_assert_abort_d3() {
    let _g = lock();
    const BODY: &str = "var a = (byte(data,0) as u64)\nassert (a == 999u64)\nreturn (a) as bytes";
    assert_eq!(
        harness::fitsh_hvm_obs(BODY, "run", &[3]),
        Obs::Trap(151),
        "A assert-abort face"
    );
    let container = harness::compile_body_container(BODY, &Rv64imBodyMeta::default());
    assert_eq!(
        harness::container_native_obs(&container, &[3], harness::DEFAULT_RUST_OBS.3),
        Obs::Trap(1),
        "B native abort face (pinned D3 deviation family)"
    );
    assert_eq!(
        harness::fitsh_rv64_obs(BODY, &[3]),
        Obs::Trap(155),
        "B chain channel class"
    );

    const PASS: &str = "var a = (byte(data,0) as u64)\nassert (a < 200u64)\nreturn (a) as bytes";
    assert_eq!(harness::assert3(PASS, &[3], None), Obs::Ok(be(3)));
    census::record_case("g:assert-abort-d3", "g15.assert_abort");
}

#[test]
fn g15_arena_churn_d4() {
    let _g = lock();
    const BODY: &str = "var cb = buf_left(200, data)\nvar ci = 0u64\nwhile ci < 60 { cb = cb ++ buf_left(200, data)\nci += 1 }\nreturn (size(cb) as u64) as bytes";
    let input = [0x61u8; 1280];

    assert_eq!(
        harness::fitsh_hvm_obs(BODY, "run", &input),
        Obs::Trap(39),
        "A interp churn band face"
    );

    let container = harness::compile_body_container(BODY, &Rv64imBodyMeta::default());
    assert_eq!(
        harness::container_native_obs(&container, &input, harness::DEFAULT_RUST_OBS.3),
        Obs::Trap(71),
        "B native churn face (pinned D4 deviation family)"
    );

    assert_eq!(
        harness::fitsh_rv64_obs(BODY, &input),
        Obs::Trap(155),
        "B chain channel class"
    );

    const SMALL: &str = "var cb = buf_left(200, data)\nvar ci = 0u64\nwhile ci < 3 { cb = cb ++ buf_left(200, data)\nci += 1 }\nreturn (size(cb) as u64) as bytes";
    let out = harness::assert3(SMALL, &[0x61u8; 1280], None);
    assert_eq!(out, Obs::Ok(be(800)), "sub-band churn agrees");
    census::record_case("g:arena-churn-d4", "g15.churn");
}

#[test]
fn g15_and_chain_pure() {
    let _g = lock();

    const PURE: &str = "var a = (byte(data,0) as u64)\nif (a > 2u64) && (a < 200u64) { a = a + 1u64 }\nreturn (a) as bytes";
    assert_eq!(harness::assert3(PURE, &[3], None), Obs::Ok(be(4)));
    assert_eq!(harness::assert3(PURE, &[0], None), Obs::Ok(be(0)));
    assert_eq!(harness::assert3(PURE, &[255], None), Obs::Ok(be(255)));

    const IMPURE: &str = "var a = (byte(data,0) as u64)\nvar z = (a - a)\nif (a > 2u64) && (7u64 / z > 0u64) { a = a + 1u64 }\nreturn (a) as bytes";
    let out = harness::assert3(IMPURE, &[3], None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "impure chain must trap eagerly: {}",
        out.repr()
    );
    assert_eq!(harness::fitsh_hvm_obs(IMPURE, "run", &[3]), Obs::Trap(90));
    census::record_case("g:and-chain-pure", "g15.and_chain_pure");
}

#[test]
fn g15_rt_budget_exhaustion() {
    let _g = lock();
    const BODY: &str = "var i = 0u64\nwhile i == 0u64 { i = 0u64 }\nreturn (i) as bytes";
    let a = harness::fitsh_hvm_obs(BODY, "run", &[1]);
    assert_eq!(a, Obs::Trap(31), "A chain OutOfGas(31): {}", a.repr());
    let b = harness::fitsh_rv64_obs(BODY, &[1]);
    assert_eq!(b, Obs::Trap(31), "B chain OutOfGas(31): {}", b.repr());
    let container = harness::compile_body_container(BODY, &Rv64imBodyMeta::default());
    assert_eq!(
        b_native_abort_class(&container, &[1], 100_000),
        Err("OutOfGas"),
        "B native abort class"
    );
    census::record_case("rt:budget-exhaustion", "g15.rt_budget");
}

#[test]
fn g15_needs_zero() {
    let _g = lock();
    const SIZE_FACE: &str = "var q = 0u64\nvar s1 $2\nif (q == 1u64) { s1 = buf_left(2, data) }\nvar r = (size(s1) as u64)\nreturn (r) as bytes";
    assert_eq!(
        harness::assert3(SIZE_FACE, &[0], None),
        Obs::Ok(be(0)),
        "uninit slot reads are zero-filled"
    );

    const BODY: &str = "var q = 0u64\nvar s1 $2\nvar n $3\nif (q == 1u64) { s1 = buf_left(2, data) }\nif (q == 1u64) { n = 5u64 }\nvar r = (size(s1) as u64)\nvar w = ((n == 0u64) || (q == 0u64))\nreturn ((r + (w as u64))) as bytes";
    let out = harness::assert3(BODY, &[0], None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "nil-guarded AND face traps: {}",
        out.repr()
    );
    census::record_case("s:needs-zero", "g15.needs_zero");
}

#[test]
fn g15_output_copy_wide() {
    let _g = lock();
    const BODY: &str = "return buf_left(64, data)";
    let meta = Rv64imBodyMeta {
        output_max: 64,
        ..Default::default()
    };
    let out64 = harness::assert3_full(BODY, &[0xA5u8; 64], None, &meta, harness::DEFAULT_RUST_OBS);
    assert_eq!(
        out64,
        Obs::Ok(vec![0xA5u8; 64]),
        "full-envelope wide copy drifted"
    );
    let out65 = harness::assert3_full(BODY, &[0xA5u8; 65], None, &meta, harness::DEFAULT_RUST_OBS);
    assert_eq!(
        out65,
        Obs::Ok(vec![0xA5u8; 64]),
        "over-envelope truncation drifted"
    );
    census::record_case("s:output-copy-wide", "g15.output_copy_wide");
}
