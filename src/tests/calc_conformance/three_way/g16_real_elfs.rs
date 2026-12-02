use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use super::census;
use super::harness::{self, Obs};

static TIER1_LOCK: Mutex<()> = Mutex::new(());

fn tier1_lock() -> MutexGuard<'static, ()> {
    match TIER1_LOCK.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn workload_elf(name: &str) -> PathBuf {
    harness::workload_elf(name)
}

fn tier1_elf(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/tests/calc_conformance/three_way/fixtures")
        .join(name)
}

fn hex_bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn mode_wire(mode: u8, fields: &[u64]) -> Vec<u8> {
    let mut w = vec![mode];
    for v in fields {
        w.extend_from_slice(&v.to_be_bytes());
    }
    w
}

fn rand_bytes(seed: u64, n: usize) -> Vec<u8> {
    let mut s = seed | 1;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        s = s.wrapping_mul(0x2545F4914F6CDD1D);
        out.push((s >> 33) as u8);
    }
    out
}

enum Expect {
    Bytes(Vec<u8>),

    Trap90,
}

fn kernel_case(body: &str, elf: &std::path::Path, input: &[u8], expect: &Expect, case: &str) {
    let out = harness::assert3_full(
        body,
        input,
        Some(elf),
        &Default::default(),
        (0, 128, 32, 20_000_000),
    );
    match expect {
        Expect::Bytes(want) => assert_eq!(
            out,
            Obs::Ok(want.clone()),
            "g16 {case}: THREE-WAY OK but host-reference pin drifted (input 0x{})",
            hex::encode(input)
        ),
        Expect::Trap90 => {
            assert!(
                matches!(out, Obs::Trap(_)),
                "g16 {case}: expected trap class, got {}",
                out.repr()
            );

            let a = harness::fitsh_hvm_obs(body, "run", input);
            assert_eq!(a, Obs::Trap(90), "g16 {case}: consensus code drifted");
            census::record_case("g:mul-ovf-90", case);
        }
    }
}

fn uni_v2_fitsh() -> String {
    "var one = 1000000000000000000u128
var r = 1000000000000000000000000u128
var fee = mul_div_floor(one, 997u128, 1000u128)
var den = r + fee
var amt = mul_div_floor(fee, r, den)
return (0u128 as bytes) ++ (0u64 as bytes) ++ ((amt as u64) as bytes)
"
    .to_string()
}

const UNI_V2_PIN: &str = "0000000000000000000000000000000000000000000000000dd60d504991f6f1";

#[test]
fn g16_uni_v2_real_elf() {
    let _g = tier1_lock();
    let body = uni_v2_fitsh();
    assert!(body.len() <= 4096, "uni_v2 body {} > 4KB", body.len());

    let rust_obs = (0u32, 128u16, 32u16, 5_000_000u64);

    let inputs: Vec<Vec<u8>> = vec![
        vec![],
        vec![0u8],
        vec![0xffu8; 64],
        rand_bytes(0x16C0_ffee, 96),
    ];
    for input in &inputs {
        let out = harness::assert3_full(
            &body,
            input,
            Some(&workload_elf("uni_v2.elf")),
            &Default::default(),
            rust_obs,
        );
        assert_eq!(out, Obs::Ok(hex_bytes(UNI_V2_PIN)), "uni_v2 pin drifted");
    }
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:ADD:ImcRemap",
        "op:CAT:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g16.uni_v2");
    }
}

fn rpow_fitsh() -> String {
    "var base = 1000000000000000000u128
var x = base + mul_div_floor(base, 5u128, 31536000u128)
var n = 31536000u64
var z = base
n = n / 2u64
while n > 0u64 {
    x = mul_div_floor(x, x, base)
    if n % 2u64 == 1u64 {
        z = mul_div_floor(z, x, base)
    }
    n = n / 2u64
}
return (0u128 as bytes) ++ (z as bytes)
"
    .to_string()
}

const RPOW_PIN: &str = "0000000000000000000000000000000000000000000000080ba5405e65a32482";

#[test]
fn g16_rpow_real_elf() {
    let _g = tier1_lock();
    let body = rpow_fitsh();
    assert!(body.len() <= 4096, "rpow body {} > 4KB", body.len());

    let rust_obs = (0u32, 128u16, 32u16, 100_000_000u64);
    let inputs: Vec<Vec<u8>> = vec![
        vec![],
        vec![0x00, 0x01],
        vec![0xffu8; 32],
        rand_bytes(0x5eed_0002, 64),
    ];
    for input in &inputs {
        let out = harness::assert3_full(
            &body,
            input,
            Some(&workload_elf("rpow.elf")),
            &Default::default(),
            rust_obs,
        );
        assert_eq!(out, Obs::Ok(hex_bytes(RPOW_PIN)), "rpow pin drifted");
    }
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:MOD:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g16.rpow");
    }
}

fn bpow_fitsh() -> String {
    "var one = 1000000000000000000u128
var base = one + one / 2u128
var expv = one / 2u128

var z = base
var k = 0u64
var two = one + one
var done1 = 0u64
while done1 == 0u64 {
    if z >= two {
        if k < 64u64 {
            z = z / 2u128
            k += 1u64
        } else {
            done1 = 1u64
        }
    } else {
        done1 = 1u64
    }
}
var y = z - one
var term = y
var lsum = 0u128
var i = 1u64
var add = 1u64
while i <= 16u64 {
    if add == 1u64 {
        lsum = lsum + term / (i as u128)
    } else {
        lsum = lsum - term / (i as u128)
    }
    term = mul_div_floor(term, y, one)
    add = 1u64 - add
    i += 1u64
}
var ln2 = 693147180559945309u128
var ln_base = lsum + (k as u128) * ln2

var xarg = mul_div_floor(expv, ln_base, one)
var kk = xarg / ln2
var rr = xarg - kk * ln2
var esum = one
var eterm = one
var j = 1u64
while j <= 16u64 {
    eterm = mul_div_floor(eterm, rr, (j as u128) * one)
    esum = esum + eterm
    j += 1u64
}
var sh = 0u128
while sh < kk {
    if sh < 64u128 {
        esum = esum + esum
        sh += 1u128
    } else {
        sh = kk
    }
}
return (0u128 as bytes) ++ (0u64 as bytes) ++ ((esum as u64) as bytes)
"
    .to_string()
}

const BPOW_PIN: &str = "00000000000000000000000000000000000000000000000010ff2acd3d7de823";

#[test]
fn g16_bpow_real_elf() {
    let _g = tier1_lock();
    let body = bpow_fitsh();
    assert!(body.len() <= 4096, "bpow body {} > 4KB", body.len());

    let rust_obs = (0u32, 128u16, 32u16, 100_000_000u64);
    let inputs: Vec<Vec<u8>> = vec![
        vec![],
        vec![0x80],
        vec![0xa5u8; 48],
        rand_bytes(0x5eed_0003, 64),
    ];
    for input in &inputs {
        let out = harness::assert3_full(
            &body,
            input,
            Some(&workload_elf("bpow.elf")),
            &Default::default(),
            rust_obs,
        );
        assert_eq!(out, Obs::Ok(hex_bytes(BPOW_PIN)), "bpow pin drifted");
    }
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:SUB:ImcRemap",
        "op:ADD:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g16.bpow");
    }
}

fn curve_getd_fitsh() -> String {
    "var m = 255u64
if size(data) > 0u64 {
    m = byte(data, 0) as u64
}
var e24 = 1000000000000000000000000u128
var n = 2u128
var ann = 200u128
var x2 = 0u128
if m == 1u64 {
    n = 3u128
    ann = 300u128
    x2 = e24
}
var s = e24 + e24 + x2
var d = s
var done = 0u64
var iter = 0u64
while done == 0u64 {
    var dp = mul_div_floor(d, d, e24 * n)
    dp = mul_div_floor(dp, d, e24 * n)
    if m == 1u64 {
        dp = mul_div_floor(dp, d, x2 * n)
    }
    var dprev = d
    var num = ann * s + dp * n
    var den = (ann - 1u128) * d + (n + 1u128) * dp
    d = mul_div_floor(num, d, den)
    var diff = 0u128
    if d > dprev {
        diff = d - dprev
    }
    if d < dprev {
        diff = dprev - d
    }
    if diff <= 1u128 {
        done = 1u64
    }
    iter += 1u64
    if iter >= 255u64 {
        done = 1u64
    }
}
return (0u128 as bytes) ++ (d as bytes)
"
    .to_string()
}

const CURVE_D2_PIN: &str = "00000000000000000000000000000000000000000001a784379d99db42000000";
const CURVE_D3_PIN: &str = "000000000000000000000000000000000000000000027b46536c66c8e3000000";

#[test]
fn g16_curve_getd_real_elf() {
    let _g = tier1_lock();
    let body = curve_getd_fitsh();
    assert!(body.len() <= 4096, "curve body {} > 4KB", body.len());
    let rust_obs = (0u32, 128u16, 32u16, 20_000_000u64);

    let inputs: Vec<Vec<u8>> = vec![
        vec![0x00],
        vec![0x01],
        vec![0xff],
        vec![],
        {
            let mut v = vec![0x00u8];
            v.extend(rand_bytes(0x5eed_0004, 31));
            v
        },
        {
            let mut v = vec![0x01u8];
            v.extend(rand_bytes(0x5eed_0005, 63));
            v
        },
    ];
    for input in &inputs {
        let want = if input.first().copied().unwrap_or(0) == 1 {
            CURVE_D3_PIN
        } else {
            CURVE_D2_PIN
        };
        let out = harness::assert3_full(
            &body,
            input,
            Some(&workload_elf("curve.elf")),
            &Default::default(),
            rust_obs,
        );
        assert_eq!(
            out,
            Obs::Ok(hex_bytes(want)),
            "curve pin drifted (mode 0x{:02x})",
            input.first().copied().unwrap_or(0)
        );
    }
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:ADD:ImcRemap",
        "op:SUB:ImcRemap",
        "op:LT:ImcRemap",
        "op:GT:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g16.curve");
    }
}

fn asset_codec_fitsh() -> String {
    "if size(data) == 0 {
    return 0u64 as bytes
}
var m = byte(data, 0) as u64
if m == 0 {
    if size(data) < 17 {
        return 0u128 as bytes
    }
    var serial = 0u64
    var i = 0u64
    while i < 8u64 {
        serial = serial * 256u64 + byte(data, 1 + i)
        i += 1u64
    }
    var amt = 0u64
    var j = 0u64
    while j < 8u64 {
        amt = amt * 256u64 + byte(data, 9 + j)
        j += 1u64
    }
    return (serial as bytes) ++ (amt as bytes)
}
if m == 1 {
    if size(data) < 9 {
        return 0u64 as bytes
    }
    var amt2 = 0u64
    var k = 0u64
    while k < 8u64 {
        amt2 = amt2 * 256u64 + byte(data, 1 + k)
        k += 1u64
    }
    return amt2 as bytes
}
if m == 2 {
    if size(data) != 17 {
        return 0u64 as bytes
    }
    return (buf_cut(data, 1, 8) as u64) as bytes
}
if m == 3 {
    if size(data) != 17 {
        return 0u64 as bytes
    }
    return (buf_cut(data, 9, 8) as u64) as bytes
}
if m == 4 {
    if size(data) != 25 {
        return 0u32 as bytes
    }
    var serial2 = 0u64
    var p = 0u64
    while p < 8u64 {
        serial2 = serial2 * 256u64 + byte(data, 1 + p)
        p += 1u64
    }
    var exp = 0u64
    var q = 0u64
    while q < 8u64 {
        exp = exp * 256u64 + byte(data, 17 + q)
        q += 1u64
    }
    var r = 0u32
    if serial2 == exp {
        r = 1u32
    }
    return r as bytes
}
return 0u64 as bytes
"
    .to_string()
}

fn ref_be64(b: &[u8]) -> u64 {
    let mut v = [0u8; 8];
    v.copy_from_slice(b);
    u64::from_be_bytes(v)
}

#[test]
fn g16_asset_codec_three_way() {
    let _g = tier1_lock();
    let body = asset_codec_fitsh();
    assert!(body.len() <= 4096, "asset_codec body {} > 4KB", body.len());
    let elf = tier1_elf("asset_codec.elf");
    let b = |m: u8, f: &[u64]| mode_wire(m, f);
    let zeros = |n: usize| vec![0u8; n];

    let cases: Vec<(&str, Vec<u8>, Expect)> = vec![
        (
            "pack.normal",
            b(0, &[7, 3]),
            Expect::Bytes({
                let mut v = 7u64.to_be_bytes().to_vec();
                v.extend(3u64.to_be_bytes());
                v
            }),
        ),
        (
            "pack.zero-max",
            b(0, &[0, u64::MAX]),
            Expect::Bytes({
                let mut v = 0u64.to_be_bytes().to_vec();
                v.extend(u64::MAX.to_be_bytes());
                v
            }),
        ),
        (
            "pack.short-guard",
            vec![0u8, 1, 2, 3, 4, 5, 6, 7, 8],
            Expect::Bytes(zeros(16)),
        ),
        (
            "pack.random",
            {
                let mut v = vec![0u8];
                v.extend(rand_bytes(0x5eed_0011, 16));
                v
            },
            Expect::Bytes({
                let r = rand_bytes(0x5eed_0011, 16);
                let mut v = ref_be64(&r[0..8]).to_be_bytes().to_vec();
                v.extend(ref_be64(&r[8..16]).to_be_bytes());
                v
            }),
        ),
        (
            "amount.normal",
            b(1, &[42]),
            Expect::Bytes(42u64.to_be_bytes().to_vec()),
        ),
        ("amount.short-guard", vec![1u8], Expect::Bytes(zeros(8))),
        (
            "read_serial.normal",
            b(2, &[0x0102_0304_0506_0708, 0xdead_beef]),
            Expect::Bytes(0x0102_0304_0506_0708u64.to_be_bytes().to_vec()),
        ),
        (
            "read_serial.len-guard",
            mode_wire(2, &[1]),
            Expect::Bytes(zeros(8)),
        ),
        (
            "read_amount.normal",
            b(3, &[0x1122_3344_5566_7788, 9]),
            Expect::Bytes(9u64.to_be_bytes().to_vec()),
        ),
        ("read_amount.len-guard", vec![3u8], Expect::Bytes(zeros(8))),
        (
            "verify.eq",
            b(4, &[0xabcd_ef01, 0x1234_5678, 0xabcd_ef01]),
            Expect::Bytes(vec![0, 0, 0, 1]),
        ),
        ("verify.neq", b(4, &[1, 2, 3]), Expect::Bytes(zeros(4))),
        (
            "verify.short-guard",
            vec![4u8, 9, 9],
            Expect::Bytes(zeros(4)),
        ),
        ("unknown-mode", vec![9u8], Expect::Bytes(zeros(8))),
        ("empty-input", vec![], Expect::Bytes(zeros(8))),
    ];
    for (name, input, expect) in &cases {
        kernel_case(
            &body,
            &elf,
            input,
            expect,
            &format!("g16.asset_codec.{name}"),
        );
    }
    for t in [
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:CAT:ImcRemap",
        "op:MUL:ImcRemap",
        "op:ADD:ImcRemap",
        "op:EQ:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g16.asset_codec");
    }
}

fn amm_math_fitsh() -> String {
    "if size(data) < 25 {
    return 0u64 as bytes
}
var m = byte(data, 0) as u64
var a = 0u64
var i = 0u64
while i < 8u64 {
    a = a * 256u64 + byte(data, 1 + i)
    i += 1u64
}
var b = 0u64
var j = 0u64
while j < 8u64 {
    b = b * 256u64 + byte(data, 9 + j)
    j += 1u64
}
var c = 0u64
var k = 0u64
while k < 8u64 {
    c = c * 256u64 + byte(data, 17 + k)
    k += 1u64
}
if m == 0 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    if c == 0u64 {
        return 0u64 as bytes
    }
    var q0 = (a as u128) * (c as u128) / (b as u128)
    if q0 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (q0 as u64) as bytes
}
if m == 1 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    if c == 0u64 {
        return 0u64 as bytes
    }
    var q1 = (a as u128) * (b as u128) / (c as u128)
    if q1 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (q1 as u64) as bytes
}
if m == 2 {
    if b <= a {
        return 0u64 as bytes
    }
    if c == 0u64 {
        return 0u64 as bytes
    }
    var den2 = ((b - a) as u128) * 997u128
    var q2 = mul3_div_floor(c as u128, a as u128, 1000u128, den2)
    if q2 > 18446744073709551614u128 {
        return 0u64 as bytes
    }
    // one static width per slot: the u128 temps of the sibling arms share the
    // 8.. segment (block-scope rollback), so the narrower u64 temps are pinned
    // into slot 10 (u64-only) instead of taking over a u128 cell.
    var w $10 = (q2 as u64) + 1u64
    return w as bytes
}
if m == 3 {
    var sum $10 = b + a
    var den3 = (sum as u128) * 1000u128
    if den3 == 0u128 {
        return 0u64 as bytes
    }
    var q3 = mul3_div_floor(c as u128, a as u128, 997u128, den3)
    if q3 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (q3 as u64) as bytes
}
if m == 4 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    var q4 = (a as u128) * (c as u128) / (b as u128)
    if q4 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (q4 as u64) as bytes
}
return 0u64 as bytes
"
    .to_string()
}

fn ref_amm(mode: u8, a: u64, b: u64, c: u64) -> Option<u64> {
    match mode {
        0 => {
            if b == 0 || c == 0 {
                return None;
            }
            let q = a as u128 * c as u128 / b as u128;
            u64::try_from(q).ok()
        }
        1 => {
            if b == 0 || c == 0 {
                return None;
            }
            let q = a as u128 * b as u128 / c as u128;
            u64::try_from(q).ok()
        }
        2 => {
            if b <= a || c == 0 {
                return None;
            }
            let den = (b - a) as u128 * 997;

            let p = c as u128 * a as u128;
            let q1 = p / den;
            let r1 = p % den;
            let q = q1 * 1000 + r1 * 1000 / den;
            if q > (u64::MAX - 1) as u128 {
                return None;
            }
            Some(q as u64 + 1)
        }
        3 => {
            let sum = b.checked_add(a)?;
            let den = sum as u128 * 1000;
            if den == 0 {
                return None;
            }
            let p = c as u128 * a as u128;
            let q1 = p / den;
            let r1 = p % den;
            let q = q1 * 997 + r1 * 997 / den;
            u64::try_from(q).ok()
        }
        4 => {
            if b == 0 {
                return None;
            }
            let q = a as u128 * c as u128 / b as u128;
            u64::try_from(q).ok()
        }
        _ => None,
    }
}

#[test]
fn g16_amm_math_three_way() {
    let _g = tier1_lock();
    let body = amm_math_fitsh();
    assert!(body.len() <= 4096, "amm_math body {} > 4KB", body.len());
    let elf = tier1_elf("amm_math.elf");
    let mut cases: Vec<(&str, Vec<u8>, Expect)> = vec![
        (
            "add_zhu.normal",
            mode_wire(0, &[1_000_000, 1_000_000_000, 500_000_000]),
            Expect::Bytes(500_000u64.to_be_bytes().to_vec()),
        ),
        (
            "add_zhu.zero-in",
            mode_wire(0, &[0, 7, 9]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "add_zhu.guard-b0",
            mode_wire(0, &[5, 0, 9]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "add_zhu.guard-c0",
            mode_wire(0, &[5, 9, 0]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "add_zhu.wide-sentinel",
            mode_wire(0, &[1u64 << 63, 1, 1u64 << 63]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "add_zhu.random",
            {
                let r = rand_bytes(0x5eed_0021, 24);
                let a = ref_be64(&r[0..8]) / 3;
                let mut v = vec![0u8];
                v.extend(a.to_be_bytes());
                v.extend(1_000_003u64.to_be_bytes());
                v.extend(999_983u64.to_be_bytes());
                v
            },
            Expect::Bytes({
                let a = {
                    let r = rand_bytes(0x5eed_0021, 24);
                    ref_be64(&r[0..8]) / 3
                };
                ref_amm(0, a, 1_000_003, 999_983)
                    .unwrap()
                    .to_be_bytes()
                    .to_vec()
            }),
        ),
        (
            "lp.normal",
            mode_wire(1, &[10_000, 5_000_000, 2_500_000]),
            Expect::Bytes(20_000u64.to_be_bytes().to_vec()),
        ),
        (
            "lp.guard-c0",
            mode_wire(1, &[10, 10, 0]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "buy_in.normal",
            mode_wire(2, &[1_000_000, 1_000_000_000, 1_000_000_000]),
            Expect::Bytes(
                {
                    let den = (1_000_000_000u64 - 1_000_000) as u128 * 997;
                    let p = 1_000_000_000u128 * 1_000_000;
                    (p * 1000 / den) as u64 + 1
                }
                .to_be_bytes()
                .to_vec(),
            ),
        ),
        (
            "buy_in.guard-ao>=ra",
            mode_wire(2, &[2_000_000, 1_000_000, 5]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "buy_in.guard-c0",
            mode_wire(2, &[1, 2, 0]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "sell_out.normal",
            mode_wire(3, &[1_000_000, 1_000_000_000, 1_000_000_000]),
            Expect::Bytes(
                {
                    let den = (1_000_000_000u64 + 1_000_000) as u128 * 1000;
                    let p = 1_000_000_000u128 * 1_000_000;
                    (p * 997 / den) as u64
                }
                .to_be_bytes()
                .to_vec(),
            ),
        ),
        (
            "sell_out.add-ovf-90",
            mode_wire(3, &[1, u64::MAX, 12345]),
            Expect::Trap90,
        ),
        (
            "sell_out.den0-guard",
            mode_wire(3, &[0, 0, 55]),
            Expect::Bytes(vec![0; 8]),
        ),
        (
            "share.normal",
            mode_wire(4, &[3_000_000, 100_000_000, 50_000_000]),
            Expect::Bytes(1_500_000u64.to_be_bytes().to_vec()),
        ),
        (
            "share.guard-b0",
            mode_wire(4, &[1, 0, 1]),
            Expect::Bytes(vec![0; 8]),
        ),
        ("unknown-mode", vec![7u8], Expect::Bytes(vec![0; 8])),
        ("short-input", vec![0u8, 1, 2], Expect::Bytes(vec![0; 8])),
    ];
    let _ = &mut cases;
    for (name, input, expect) in &cases {
        kernel_case(&body, &elf, input, expect, &format!("g16.amm_math.{name}"));
    }
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:ADD:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:LT:ImcRemap",
        "op:EQ:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:CU64:ImcRemap",
        "g:mul-ovf-90",
        "g:add-ovf-90",
    ] {
        census::record_case(t, "g16.amm_math");
    }
}

fn stable_asset_math_fitsh() -> String {
    "if size(data) < 41 {
    return 0u64 as bytes
}
var m = byte(data, 0) as u64
var a = 0u64
var i = 0u64
while i < 8u64 {
    a = a * 256u64 + byte(data, 1 + i)
    i += 1u64
}
var b = 0u64
var j = 0u64
while j < 8u64 {
    b = b * 256u64 + byte(data, 9 + j)
    j += 1u64
}
var c = 0u64
var k = 0u64
while k < 8u64 {
    c = c * 256u64 + byte(data, 17 + k)
    k += 1u64
}
var d = 0u64
var p = 0u64
while p < 8u64 {
    d = d * 256u64 + byte(data, 25 + p)
    p += 1u64
}
var e = 0u64
var q = 0u64
while q < 8u64 {
    e = e * 256u64 + byte(data, 33 + q)
    q += 1u64
}
if m == 0 {
    if a < b {
        return a as bytes
    }
    return b as bytes
}
if m == 1 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    if c == 0u64 {
        return 0u64 as bytes
    }
    var q1 = (a as u128) * (c as u128) / (b as u128)
    if q1 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (q1 as u64) as bytes
}
if m == 2 {
    if a < b {
        return a as bytes
    }
    return b as bytes
}
if m == 3 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    if c == 0u64 {
        return 0u64 as bytes
    }
    var q3 = (a as u128) * (b as u128) / (c as u128)
    if q3 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (q3 as u64) as bytes
}
if m == 4 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    if c == 0u64 {
        return 0u64 as bytes
    }
    if d >= 10000u64 {
        return 0u64 as bytes
    }
    if e == 0u64 {
        return 0u64 as bytes
    }
    var in_eff = (a as u128) * ((10000 - d) as u128) / 10000u128
    var vin = (b as u128) * (e as u128)
    var vout = (c as u128) * (e as u128)
    var new_vin = vin + in_eff * (e as u128)
    if new_vin <= vin {
        return 0u64 as bytes
    }
    var kk = vin * vout
    var new_vout = kk / new_vin
    if vout <= new_vout {
        return 0u64 as bytes
    }
    var out_v = vout - new_vout
    var res = out_v / (e as u128)
    if res > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (res as u64) as bytes
}
if m == 5 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    if c <= a {
        return 0u64 as bytes
    }
    if d >= 10000u64 {
        return 0u64 as bytes
    }
    if e == 0u64 {
        return 0u64 as bytes
    }
    var vin5 = (b as u128) * (e as u128)
    var vout5 = (c as u128) * (e as u128)
    var out_v5 = (a as u128) * (e as u128)
    var new_vout5 = vout5 - out_v5
    var kk5 = vin5 * vout5
    var n5 = kk5 + (new_vout5 - 1u128)
    var new_vin5 = n5 / new_vout5
    if new_vin5 <= vin5 {
        return 0u64 as bytes
    }
    var iev = new_vin5 - vin5
    var in_eff5 = iev / (e as u128)
    if in_eff5 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    var den5 = (10000 - d) as u128
    var res5 = mul_div_ceil(in_eff5, 10000u128, den5)
    if res5 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (res5 as u64) as bytes
}
if m == 6 {
    if b == 0u64 {
        return 0u64 as bytes
    }
    var q6 = (a as u128) * (c as u128) / (b as u128)
    if q6 > 18446744073709551615u128 {
        return 0u64 as bytes
    }
    return (q6 as u64) as bytes
}
return 0u64 as bytes
"
    .to_string()
}

fn ref_stable(mode: u8, a: u64, b: u64, c: u64, d: u64, e: u64) -> Result<Option<u64>, ()> {
    Ok(match mode {
        0 | 2 => Some(if a < b { a } else { b }),

        1 => {
            if b == 0 || c == 0 {
                return Ok(None);
            }
            let q = a as u128 * c as u128 / b as u128;
            Some(u64::try_from(q).map_err(|_| ())?)
        }
        3 => {
            if b == 0 || c == 0 {
                return Ok(None);
            }
            let q = a as u128 * b as u128 / c as u128;
            Some(u64::try_from(q).map_err(|_| ())?)
        }
        4 => {
            if b == 0 || c == 0 || d >= 10000 || e == 0 {
                return Ok(None);
            }
            let in_eff = a as u128 * (10000 - d) as u128 / 10000;
            let vin = (b as u128).checked_mul(e as u128).ok_or(())?;
            let vout = (c as u128).checked_mul(e as u128).ok_or(())?;
            let new_vin = vin
                .checked_add(in_eff.checked_mul(e as u128).ok_or(())?)
                .ok_or(())?;
            if new_vin <= vin {
                return Ok(None);
            }
            let k = vin.checked_mul(vout).ok_or(())?;
            let new_vout = k / new_vin;
            if vout <= new_vout {
                return Ok(None);
            }
            let res = (vout - new_vout) / e as u128;
            match u64::try_from(res) {
                Ok(v) => Some(v),
                Err(_) => return Ok(None),
            }
        }
        5 => {
            if b == 0 || c <= a || d >= 10000 || e == 0 {
                return Ok(None);
            }
            let vin = (b as u128).checked_mul(e as u128).ok_or(())?;
            let vout = (c as u128).checked_mul(e as u128).ok_or(())?;
            let out_v = (a as u128).checked_mul(e as u128).ok_or(())?;
            let new_vout = vout - out_v;
            let k = vin.checked_mul(vout).ok_or(())?;
            let new_vin = (k + (new_vout - 1)) / new_vout;
            if new_vin <= vin {
                return Ok(None);
            }
            let in_eff = (new_vin - vin) / e as u128;

            let in_eff = match u64::try_from(in_eff) {
                Ok(v) => v,
                Err(_) => return Ok(None),
            };
            let den = (10000 - d) as u128;
            let res = (in_eff as u128 * 10000 + den - 1) / den;
            match u64::try_from(res) {
                Ok(v) => Some(v),
                Err(_) => return Ok(None),
            }
        }
        6 => {
            if b == 0 {
                return Ok(None);
            }
            let q = a as u128 * c as u128 / b as u128;
            Some(u64::try_from(q).map_err(|_| ())?)
        }
        _ => None,
    })
}

#[test]
fn g16_stable_math_three_way() {
    let _g = tier1_lock();
    let body = stable_asset_math_fitsh();
    assert!(body.len() <= 4096, "stable body {} > 4KB", body.len());
    let elf = tier1_elf("stable_asset_math.elf");

    let mk = |mode: u8, f: [u64; 5]| mode_wire(mode, &f);
    let refcase = |mode: u8, f: [u64; 5]| -> Expect {
        match ref_stable(mode, f[0], f[1], f[2], f[3], f[4]) {
            Ok(Some(v)) => Expect::Bytes(v.to_be_bytes().to_vec()),
            Ok(None) => Expect::Bytes(vec![0; 8]),
            Err(()) => Expect::Trap90,
        }
    };
    let cases: Vec<(&str, Vec<u8>, Expect)> = vec![
        (
            "min.normal",
            mk(0, [5, 9, 0, 0, 0]),
            refcase(0, [5, 9, 0, 0, 0]),
        ),
        (
            "min.eq",
            mk(0, [7, 7, 0, 0, 0]),
            refcase(0, [7, 7, 0, 0, 0]),
        ),
        (
            "min.max",
            mk(0, [u64::MAX, 0, 0, 0, 0]),
            refcase(0, [u64::MAX, 0, 0, 0, 0]),
        ),
        (
            "add_need_b.normal",
            mk(1, [1_000_000, 2_000_000, 4_000_000, 0, 0]),
            refcase(1, [1_000_000, 2_000_000, 4_000_000, 0, 0]),
        ),
        (
            "add_need_b.guard-b0",
            mk(1, [1, 0, 5, 0, 0]),
            refcase(1, [1, 0, 5, 0, 0]),
        ),
        (
            "lp_first.normal",
            mk(2, [30, 40, 0, 0, 0]),
            refcase(2, [30, 40, 0, 0, 0]),
        ),
        (
            "lp_reserve.normal",
            mk(3, [1_000, 1_000_000, 500_000, 0, 0]),
            refcase(3, [1_000, 1_000_000, 500_000, 0, 0]),
        ),
        (
            "lp_reserve.guard-c0",
            mk(3, [1, 2, 0, 0, 0]),
            refcase(3, [1, 2, 0, 0, 0]),
        ),
        (
            "swap_out.normal",
            mk(4, [1_000_000, 1_000_000_000, 2_000_000_000, 30, 100]),
            refcase(4, [1_000_000, 1_000_000_000, 2_000_000_000, 30, 100]),
        ),
        (
            "swap_out.guard-b0",
            mk(4, [1, 0, 2, 0, 1]),
            refcase(4, [1, 0, 2, 0, 1]),
        ),
        (
            "swap_out.guard-c0",
            mk(4, [1, 2, 0, 0, 1]),
            refcase(4, [1, 2, 0, 0, 1]),
        ),
        (
            "swap_out.guard-fee",
            mk(4, [1, 2, 3, 10000, 1]),
            refcase(4, [1, 2, 3, 10000, 1]),
        ),
        (
            "swap_out.guard-amp0",
            mk(4, [1, 2, 3, 0, 0]),
            refcase(4, [1, 2, 3, 0, 0]),
        ),
        (
            "swap_out.mul-ovf-90",
            mk(4, [1_000_000, u64::MAX, u64::MAX, 0, 1u64 << 32]),
            Expect::Trap90,
        ),
        (
            "swap_out.random",
            {
                let r = rand_bytes(0x5eed_0031, 40);
                let f = [
                    ref_be64(&r[0..8]) % 5_000_000 + 1,
                    ref_be64(&r[8..16]) % 1_000_000_000 + 1,
                    ref_be64(&r[16..24]) % 1_000_000_000 + 1_000_000_000,
                    (ref_be64(&r[24..32]) % 9999),
                    ref_be64(&r[32..40]) % 1000 + 1,
                ];
                mk(4, f)
            },
            refcase(4, {
                let r = rand_bytes(0x5eed_0031, 40);
                [
                    ref_be64(&r[0..8]) % 5_000_000 + 1,
                    ref_be64(&r[8..16]) % 1_000_000_000 + 1,
                    ref_be64(&r[16..24]) % 1_000_000_000 + 1_000_000_000,
                    (ref_be64(&r[24..32]) % 9999),
                    ref_be64(&r[32..40]) % 1000 + 1,
                ]
            }),
        ),
        (
            "swap_in.normal",
            mk(5, [1_000_000, 1_000_000_000, 2_000_000_000, 30, 100]),
            refcase(5, [1_000_000, 1_000_000_000, 2_000_000_000, 30, 100]),
        ),
        (
            "swap_in.wide-sentinel",
            mk(5, [u64::MAX - 1, u64::MAX, u64::MAX, 0, 1]),
            refcase(5, [u64::MAX - 1, u64::MAX, u64::MAX, 0, 1]),
        ),
        (
            "swap_in.mul-ovf-90",
            mk(5, [0, u64::MAX, u64::MAX, 0, 1u64 << 32]),
            Expect::Trap90,
        ),
        (
            "swap_in.guard-c<=a",
            mk(5, [5, 1, 5, 0, 1]),
            refcase(5, [5, 1, 5, 0, 1]),
        ),
        (
            "swap_in.guard-b0",
            mk(5, [1, 0, 2, 0, 1]),
            refcase(5, [1, 0, 2, 0, 1]),
        ),
        (
            "swap_in.guard-fee",
            mk(5, [1, 2, 3, 10000, 1]),
            refcase(5, [1, 2, 3, 10000, 1]),
        ),
        (
            "swap_in.guard-amp0",
            mk(5, [1, 2, 3, 0, 0]),
            refcase(5, [1, 2, 3, 0, 0]),
        ),
        (
            "share.normal",
            mk(6, [2_500_000, 100_000_000, 40_000_000, 0, 0]),
            refcase(6, [2_500_000, 100_000_000, 40_000_000, 0, 0]),
        ),
        (
            "share.guard-b0",
            mk(6, [1, 0, 3, 0, 0]),
            refcase(6, [1, 0, 3, 0, 0]),
        ),
        ("unknown-mode", vec![8u8], Expect::Bytes(vec![0; 8])),
        ("short-input", vec![0u8, 1], Expect::Bytes(vec![0; 8])),
    ];
    for (name, input, expect) in &cases {
        kernel_case(&body, &elf, input, expect, &format!("g16.stable.{name}"));
    }
    for t in [
        "op:MUL:ImcRemap",
        "op:DIV:ImcRemap",
        "op:ADD:ImcRemap",
        "op:SUB:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:LT:ImcRemap",
        "op:GT:ImcRemap",
        "op:EQ:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:CU64:ImcRemap",
        "g:mul-ovf-90",
    ] {
        census::record_case(t, "g16.stable");
    }
}

fn options_fitsh() -> String {
    "if size(data) < 25 {
    return 0u64 as bytes
}
var m = byte(data, 0) as u64
var spot = 0u64
var i = 0u64
while i < 8u64 {
    spot = spot * 256u64 + byte(data, 1 + i)
    i += 1u64
}
var strike = 0u64
var j = 0u64
while j < 8u64 {
    strike = strike * 256u64 + byte(data, 9 + j)
    j += 1u64
}
var iscall = 0u64
var k = 0u64
while k < 8u64 {
    iscall = iscall * 256u64 + byte(data, 17 + k)
    k += 1u64
}
if m == 0 {
    if iscall == 1u64 {
        if spot > strike {
            return (spot - strike) as bytes
        }
        return 0u64 as bytes
    }
    if strike > spot {
        return (strike - spot) as bytes
    }
    return 0u64 as bytes
}
return 0u64 as bytes
"
    .to_string()
}

#[test]
fn g16_options_three_way() {
    let _g = tier1_lock();
    let body = options_fitsh();
    assert!(body.len() <= 4096, "options body {} > 4KB", body.len());
    let elf = tier1_elf("options.elf");
    let intr = |spot: u64, strike: u64, iscall: u64| -> u64 {
        if iscall == 1 {
            if spot > strike {
                return spot - strike;
            }
            return 0;
        }
        if strike > spot {
            return strike - spot;
        }
        0
    };
    let cases: Vec<(&str, u64, u64, u64)> = vec![
        ("call-itm", 150, 100, 1),
        ("call-otm", 100, 150, 1),
        ("call-tie", 100, 100, 1),
        ("put-itm", 80, 120, 0),
        ("put-otm", 120, 80, 0),
        ("put-flag2", 50, 70, 2),
        ("call-max-pay", u64::MAX, 0, 1),
        ("call-zero-spot", 0, u64::MAX, 1),
        ("put-max-pay", 0, u64::MAX, 0),
        ("put-max-strike-tie", u64::MAX, u64::MAX, 0),
        (
            "random",
            {
                let r = rand_bytes(0x5eed_0041, 24);
                ref_be64(&r[0..8])
            },
            {
                let r = rand_bytes(0x5eed_0041, 24);
                ref_be64(&r[8..16])
            },
            {
                let r = rand_bytes(0x5eed_0041, 24);
                ref_be64(&r[16..24])
            },
        ),
    ];
    for (name, spot, strike, iscall) in &cases {
        let input = mode_wire(0, &[*spot, *strike, *iscall]);
        let expect = Expect::Bytes(intr(*spot, *strike, *iscall).to_be_bytes().to_vec());
        kernel_case(&body, &elf, &input, &expect, &format!("g16.options.{name}"));
    }

    for (name, input) in [
        ("unknown-mode", vec![5u8]),
        ("short-input", vec![0u8, 1, 2]),
    ] {
        kernel_case(
            &body,
            &elf,
            &input,
            &Expect::Bytes(vec![0; 8]),
            &format!("g16.options.{name}"),
        );
    }
    for t in [
        "op:SUB:ImcRemap",
        "op:GT:ImcRemap",
        "op:EQ:ImcRemap",
        "op:BYTE:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:IRWHILE:ImcRemap",
        "op:IRIF:ImcRemap",
        "op:CU64:ImcRemap",
    ] {
        census::record_case(t, "g16.options");
    }
}

#[test]
fn g16_body_size_ledger() {
    let sizes = [
        ("uni_v2", uni_v2_fitsh().len()),
        ("rpow", rpow_fitsh().len()),
        ("bpow", bpow_fitsh().len()),
        ("curve_getd", curve_getd_fitsh().len()),
        ("asset_codec", asset_codec_fitsh().len()),
        ("amm_math", amm_math_fitsh().len()),
        ("stable_asset_math", stable_asset_math_fitsh().len()),
        ("options", options_fitsh().len()),
    ];
    for (name, n) in &sizes {
        assert!(n <= &4096, "g16 body {name} = {n}B > 4096");
    }
    eprintln!(
        "g16 body sizes: {}",
        sizes
            .iter()
            .map(|(n, s)| format!("{n}={s}B"))
            .collect::<Vec<_>>()
            .join(" ")
    );

    for name in ["asset_codec", "amm_math", "stable_asset_math", "options"] {
        let n = std::fs::metadata(tier1_elf(&format!("{name}.elf")))
            .expect("elf present")
            .len();
        assert!(n <= 16 * 1024, "g16 elf {name} = {n}B > 16KB");
        eprintln!("g16 elf {name} = {n}B");
    }
}
