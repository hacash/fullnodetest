use vm::fitshc::Rv64imBodyMeta;
use vm::ir::rv64::Rv64Mode;

use super::census;
use super::harness::{self, DEFAULT_RUST_OBS, Obs, assert3, assert3_full};

const ARITH: u32 = 90;

const B_CHAIN_TRAP: u32 = 155;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum W {
    U8,
    U16,
    U32,
    U64,
    U128,
}

impl W {
    const ALL: [W; 5] = [W::U8, W::U16, W::U32, W::U64, W::U128];

    fn ty(self) -> &'static str {
        match self {
            W::U8 => "u8",
            W::U16 => "u16",
            W::U32 => "u32",
            W::U64 => "u64",
            W::U128 => "u128",
        }
    }

    fn nbytes(self) -> usize {
        match self {
            W::U8 => 1,
            W::U16 => 2,
            W::U32 => 4,
            W::U64 => 8,
            W::U128 => 16,
        }
    }

    fn bits(self) -> u32 {
        match self {
            W::U8 => 8,
            W::U16 => 16,
            W::U32 => 32,
            W::U64 => 64,
            W::U128 => 128,
        }
    }

    fn max(self) -> u128 {
        if self == W::U128 {
            u128::MAX
        } else {
            (1u128 << self.bits()) - 1
        }
    }
}

fn be_bytes(v: u128, n: usize) -> Vec<u8> {
    let all = v.to_be_bytes();
    all[16 - n..].to_vec()
}

fn rep(w: W, b: u8) -> u128 {
    let mut v = 0u128;
    for _ in 0..w.nbytes() {
        v = (v << 8) | b as u128;
    }
    v
}

fn read_lines(v: &str, off: usize, w: W) -> String {
    match w {
        W::U8 => format!("var {v} = byte(data, {off})"),
        W::U16 => format!(
            "var {v} = byte(data, {off}) * 256 + byte(data, {})",
            off + 1
        ),
        W::U32 => format!(
            "var {v} = byte(data, {off}) * 16777216 + byte(data, {o1}) * 65536 + byte(data, {o2}) * 256 + byte(data, {o3})",
            o1 = off + 1,
            o2 = off + 2,
            o3 = off + 3
        ),
        W::U64 => format!(
            "var {v} = byte(data, {off}) * 72057594037927936 + byte(data, {o1}) * 281474976710656 + byte(data, {o2}) * 1099511627776 + byte(data, {o3}) * 4294967296 + byte(data, {o4}) * 16777216 + byte(data, {o5}) * 65536 + byte(data, {o6}) * 256 + byte(data, {o7})",
            o1 = off + 1,
            o2 = off + 2,
            o3 = off + 3,
            o4 = off + 4,
            o5 = off + 5,
            o6 = off + 6,
            o7 = off + 7
        ),
        W::U128 => format!(
            "var {v} = 0u128\nvar i_{v} = 0u64\nwhile i_{v} < 16 {{ {v} = {v} * 256u128 + (byte(data, i_{v} + {off}) as u128)\ni_{v} += 1 }}"
        ),
    }
}

fn bin_body(w: W, op: &str) -> String {
    format!(
        "{}\n{}\nreturn ((a {op} b) as bytes)",
        read_lines("a", 0, w),
        read_lines("b", w.nbytes(), w)
    )
}

fn fin2_body(w: W, f: &str) -> String {
    format!(
        "{}\n{}\nreturn (({f}(a, b)) as bytes)",
        read_lines("a", 0, w),
        read_lines("b", w.nbytes(), w)
    )
}

fn clamp_body(w: W) -> String {
    let n = w.nbytes();
    format!(
        "{}\n{}\n{}\nreturn ((clamp(a, lo, hi)) as bytes)",
        read_lines("a", 0, w),
        read_lines("lo", n, w),
        read_lines("hi", 2 * n, w)
    )
}

struct Case {
    input: Vec<u8>,

    want: Result<u128, u32>,
}

fn ab(w: W, a: u128, b: u128, want: Result<u128, u32>) -> Case {
    let n = w.nbytes();
    let mut input = be_bytes(a, n);
    input.extend(be_bytes(b, n));
    Case { input, want }
}

fn tri(w: W, a: u128, lo: u128, hi: u128, want: Result<u128, u32>) -> Case {
    let n = w.nbytes();
    let mut input = be_bytes(a, n);
    input.extend(be_bytes(lo, n));
    input.extend(be_bytes(hi, n));
    Case { input, want }
}

const ALL3: [Rv64Mode; 3] = [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap];

fn run3(case_id: &str, op_tag: &str, body: &str, w: W, cases: &[Case]) {
    let modes: &[Rv64Mode] = if w == W::U64 {
        &ALL3
    } else {
        &[Rv64Mode::ImcRemap]
    };
    for mode in modes {
        let meta = Rv64imBodyMeta {
            mode: *mode,
            ..Default::default()
        };
        for (i, c) in cases.iter().enumerate() {
            let got = assert3_full(body, &c.input, None, &meta, DEFAULT_RUST_OBS);
            let want = match c.want {
                Ok(v) => Obs::Ok(be_bytes(v, w.nbytes())),
                Err(_) => Obs::Trap(B_CHAIN_TRAP),
            };
            assert_eq!(
                got,
                want,
                "g1 divergence: {case_id}[{i}] width {} mode {mode:?}",
                w.ty()
            );
        }
        census::record_case(&format!("op:{op_tag}:{mode:?}"), case_id);
    }
}

fn sweep(
    op_tag: &str,
    case_id: &str,
    body_of: impl Fn(W) -> String,
    cases_of: impl Fn(W) -> Vec<Case>,
) {
    for w in W::ALL {
        let body = body_of(w);
        let cases = cases_of(w);
        run3(&format!("{case_id}.{w:?}"), op_tag, &body, w, &cases);
    }
}

fn run_mixed(case_id: &str, body: &str, out_n: usize, cases: &[(&[u8], Result<u128, u32>)]) {
    for (i, (input, want)) in cases.iter().enumerate() {
        let got = assert3(body, input, None);
        let want_obs = match want {
            Ok(v) => Obs::Ok(be_bytes(*v, out_n)),
            Err(_) => Obs::Trap(B_CHAIN_TRAP),
        };
        assert_eq!(
            got, want_obs,
            "g1 mixed divergence: {case_id}[{i}] input {input:?}"
        );
    }
}

fn pow_ovf_exp(w: W) -> u128 {
    match w {
        W::U8 => 6,
        W::U16 => 11,
        W::U32 => 21,
        W::U64 => 41,
        W::U128 => 81,
    }
}

#[test]
fn g1_add() {
    sweep(
        "ADD",
        "g1.add",
        |w| bin_body(w, "+"),
        |w| {
            vec![
                ab(w, 0, 0, Ok(0)),
                ab(w, 1, 2, Ok(3)),
                ab(w, w.max(), 0, Ok(w.max())),
                ab(w, w.max(), 1, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:add-ovf-90", "g1.add");

    census::record_case("g:narrow-width-d5", "g1.add.u8");
}

#[test]
fn g1_sub() {
    sweep(
        "SUB",
        "g1.sub",
        |w| bin_body(w, "-"),
        |w| {
            vec![
                ab(w, 5, 3, Ok(2)),
                ab(w, w.max(), w.max(), Ok(0)),
                ab(w, 3, 5, Err(ARITH)),
                ab(w, 0, 1, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:sub-ovf-90", "g1.sub");
}

#[test]
fn g1_mul() {
    sweep(
        "MUL",
        "g1.mul",
        |w| bin_body(w, "*"),
        |w| {
            vec![
                ab(w, 0, 5, Ok(0)),
                ab(w, 3, 7, Ok(21)),
                ab(w, w.max(), 0, Ok(0)),
                ab(w, w.max(), 2, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:mul-ovf-90", "g1.mul");
}

#[test]
fn g1_div() {
    sweep(
        "DIV",
        "g1.div",
        |w| bin_body(w, "/"),
        |w| {
            vec![
                ab(w, 7, 2, Ok(3)),
                ab(w, 0, 5, Ok(0)),
                ab(w, w.max(), 1, Ok(w.max())),
                ab(w, 7, 0, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:div-zero-90", "g1.div");
}

#[test]
fn g1_mod() {
    sweep(
        "MOD",
        "g1.mod",
        |w| bin_body(w, "%"),
        |w| {
            vec![
                ab(w, 7, 2, Ok(1)),
                ab(w, 7, 3, Ok(1)),
                ab(w, w.max(), 1, Ok(0)),
                ab(w, 7, 0, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:mod-zero-90", "g1.mod");
}

#[test]
fn g1_band() {
    sweep(
        "BAND",
        "g1.band",
        |w| bin_body(w, "&"),
        |w| {
            vec![
                ab(w, w.max(), w.max(), Ok(w.max())),
                ab(w, w.max(), 0, Ok(0)),
                ab(w, rep(w, 0xF0), rep(w, 0x0F), Ok(0)),
                ab(w, w.max(), 1, Ok(1)),
            ]
        },
    );
}

#[test]
fn g1_bor() {
    sweep(
        "BOR",
        "g1.bor",
        |w| bin_body(w, "|"),
        |w| {
            vec![
                ab(w, 0, 1, Ok(1)),
                ab(w, w.max(), 0, Ok(w.max())),
                ab(w, rep(w, 0xF0), rep(w, 0x0F), Ok(rep(w, 0xFF))),
                ab(w, w.max(), w.max(), Ok(w.max())),
            ]
        },
    );
}

#[test]
fn g1_bxor() {
    sweep(
        "BXOR",
        "g1.bxor",
        |w| bin_body(w, "^"),
        |w| {
            vec![
                ab(w, 0, 1, Ok(1)),
                ab(w, w.max(), 1, Ok(w.max() ^ 1)),
                ab(w, rep(w, 0xAA), rep(w, 0x55), Ok(rep(w, 0xFF))),
                ab(w, w.max(), w.max(), Ok(0)),
            ]
        },
    );
}

#[test]
fn g1_bshl() {
    sweep(
        "BSHL",
        "g1.bshl",
        |w| bin_body(w, "<<"),
        |w| {
            vec![
                ab(w, 1, 0, Ok(1)),
                ab(w, w.max(), 1, Ok((w.max() << 1) & w.max())),
                ab(w, 1, w.bits() as u128 - 1, Ok(1u128 << (w.bits() - 1))),
                ab(w, 1, w.bits() as u128, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:shift-mask-d1", "g1.bshl");
}

#[test]
fn g1_bshr() {
    sweep(
        "BSHR",
        "g1.bshr",
        |w| bin_body(w, ">>"),
        |w| {
            vec![
                ab(w, w.max(), 0, Ok(w.max())),
                ab(w, w.max(), 1, Ok(w.max() >> 1)),
                ab(w, w.max(), w.bits() as u128 - 1, Ok(1)),
                ab(w, 1, w.bits() as u128, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:shift-mask-d1", "g1.bshr");
}

#[test]
fn g1_pow() {
    sweep(
        "POW",
        "g1.pow",
        |w| bin_body(w, "**"),
        |w| {
            vec![
                ab(w, 0, 0, Ok(1)),
                ab(w, 2, 3, Ok(8)),
                ab(w, 3, 5, Ok(243)),
                ab(w, 3, pow_ovf_exp(w), Err(ARITH)),
            ]
        },
    );
    census::record_case("g:pow-ovf-90", "g1.pow");
}

#[test]
fn g1_pow_exp_u32_divergence() {
    let a = harness::fitsh_hvm_obs(
        "var a = (byte(data, 0) as u64)\nvar b = 4294967296u64\nreturn ((a ** b) as bytes)",
        "run",
        &[1],
    );
    assert_eq!(a, Obs::Trap(90), "interpreter face drifted");
}

#[test]
fn g1_max() {
    sweep(
        "MAX",
        "g1.max",
        |w| fin2_body(w, "max"),
        |w| {
            vec![
                ab(w, 5, 3, Ok(5)),
                ab(w, 3, 5, Ok(5)),
                ab(w, w.max(), 0, Ok(w.max())),
                ab(w, 0, w.max(), Ok(w.max())),
                ab(w, w.max(), w.max(), Ok(w.max())),
            ]
        },
    );
}

#[test]
fn g1_min() {
    sweep(
        "MIN",
        "g1.min",
        |w| fin2_body(w, "min"),
        |w| {
            vec![
                ab(w, 5, 3, Ok(3)),
                ab(w, 3, 5, Ok(3)),
                ab(w, w.max(), 0, Ok(0)),
                ab(w, 0, w.max(), Ok(0)),
                ab(w, w.max(), w.max(), Ok(w.max())),
            ]
        },
    );
}

#[test]
fn g1_clamp() {
    sweep("CLAMP", "g1.clamp", clamp_body, |w| {
        vec![
            tri(w, 5, 1, 10, Ok(5)),
            tri(w, 0, 1, 10, Ok(1)),
            tri(w, 15, 1, 10, Ok(10)),
            tri(w, 7, 7, 7, Ok(7)),
            tri(w, 5, 10, 1, Err(ARITH)),
        ]
    });
    census::record_case("g:clamp-lohi-90", "g1.clamp");
}

#[test]
fn g1_absdiff() {
    sweep(
        "ABSDIFF",
        "g1.absdiff",
        |w| fin2_body(w, "abs_diff"),
        |w| {
            vec![
                ab(w, 5, 3, Ok(2)),
                ab(w, 3, 5, Ok(2)),
                ab(w, w.max(), 0, Ok(w.max())),
                ab(w, 0, w.max(), Ok(w.max())),
                ab(w, w.max(), w.max(), Ok(0)),
            ]
        },
    );
}

#[test]
fn g1_divup() {
    sweep(
        "DIVUP",
        "g1.divup",
        |w| fin2_body(w, "div_up"),
        |w| {
            vec![
                ab(w, 7, 2, Ok(4)),
                ab(w, 8, 2, Ok(4)),
                ab(w, 0, 5, Ok(0)),
                ab(w, 10, 3, Ok(4)),
                ab(w, 7, 0, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:divup-zero-90", "g1.divup");
}

#[test]
fn g1_divexact() {
    sweep(
        "DIVEXACT",
        "g1.divexact",
        |w| fin2_body(w, "div_exact_op"),
        |w| {
            vec![
                ab(w, 10, 2, Ok(5)),
                ab(w, 9, 3, Ok(3)),
                ab(w, 10, 3, Err(ARITH)),
                ab(w, 7, 0, Err(ARITH)),
            ]
        },
    );
    census::record_case("g:divexact-zero-90", "g1.divexact");
    census::record_case("g:divexact-inexact-90", "g1.divexact");
}

#[test]
fn g1_mixed_widen_ints() {
    run_mixed(
        "g1.mixed.add.u8u64",
        "var a = byte(data, 0)\nvar b = (byte(data, 1) as u64)\nreturn ((a + b) as bytes)",
        8,
        &[
            (&[255, 1], Ok(256)),
            (&[0, 0], Ok(0)),
            (&[200, 55], Ok(255)),
            (&[255, 255], Ok(510)),
        ],
    );

    run_mixed(
        "g1.mixed.sub.u8u64",
        "var a = byte(data, 0)\nvar b = (byte(data, 1) as u64)\nreturn ((a - b) as bytes)",
        8,
        &[
            (&[5, 3], Ok(2)),
            (&[255, 255], Ok(0)),
            (&[3, 5], Err(ARITH)),
            (&[0, 255], Err(ARITH)),
        ],
    );

    run_mixed(
        "g1.mixed.mul.u8u64",
        "var a = byte(data, 0)\nvar b = (byte(data, 1) as u64)\nreturn ((a * b) as bytes)",
        8,
        &[
            (&[255, 2], Ok(510)),
            (&[0, 200], Ok(0)),
            (&[15, 15], Ok(225)),
            (&[200, 100], Ok(20000)),
        ],
    );

    run_mixed(
        "g1.mixed.div.u8u128",
        "var a = byte(data, 0)\nvar b = (byte(data, 1) as u128)\nreturn ((a / b) as bytes)",
        16,
        &[
            (&[9, 3], Ok(3)),
            (&[255, 1], Ok(255)),
            (&[200, 255], Ok(0)),
            (&[255, 0], Err(ARITH)),
        ],
    );
    census::record_case("op:ADD:ImcRemap", "g1.mixed.add.u8u64");
    census::record_case("op:SUB:ImcRemap", "g1.mixed.sub.u8u64");
    census::record_case("op:MUL:ImcRemap", "g1.mixed.mul.u8u64");
    census::record_case("op:DIV:ImcRemap", "g1.mixed.div.u8u128");
}

#[test]
fn g1_mixed_bitwise_shift() {
    run_mixed(
        "g1.mixed.band.u64u8",
        "var a = (byte(data, 0) as u64)\nreturn ((a & 255u8) as bytes)",
        8,
        &[(&[170], Ok(170)), (&[255], Ok(255)), (&[0], Ok(0))],
    );

    run_mixed(
        "g1.mixed.bor.u64u128",
        "var a = (byte(data, 0) as u64)\nreturn ((a | 18446744073709551615u128) as bytes)",
        16,
        &[
            (&[0], Ok(18446744073709551615)),
            (&[255], Ok(18446744073709551615)),
        ],
    );

    run_mixed(
        "g1.mixed.bxor.u128u32",
        "var a = (byte(data, 0) as u128)\nreturn ((a ^ 7u32) as bytes)",
        16,
        &[(&[255], Ok(248)), (&[0], Ok(7)), (&[7], Ok(0))],
    );

    run_mixed(
        "g1.mixed.bshl.u8u16",
        "var a = 1u8\nvar b = (byte(data, 0) as u16)\nreturn ((a << b) as bytes)",
        // The u16 count does not widen the u8 left operand.
        1,
        &[
            (&[0], Ok(1)),
            (&[7], Ok(128)),
            (&[8], Err(ARITH)),
            (&[9], Err(ARITH)),
            (&[15], Err(ARITH)),
            (&[16], Err(ARITH)),
            (&[200], Err(ARITH)),
        ],
    );

    run_mixed(
        "g1.mixed.bshr.u128u8",
        "var a = ((byte(data, 0) as u128) * 65536u128)\nreturn ((a >> 4u8) as bytes)",
        16,
        &[(&[255], Ok(1044480)), (&[1], Ok(4096)), (&[0], Ok(0))],
    );
    census::record_case("op:BAND:ImcRemap", "g1.mixed.band.u64u8");
    census::record_case("op:BOR:ImcRemap", "g1.mixed.bor.u64u128");
    census::record_case("op:BXOR:ImcRemap", "g1.mixed.bxor.u128u32");
    census::record_case("op:BSHL:ImcRemap", "g1.mixed.bshl.u8u16");
    census::record_case("op:BSHR:ImcRemap", "g1.mixed.bshr.u128u8");
}

#[test]
fn g1_mixed_fin_ops() {
    run_mixed(
        "g1.mixed.max.u128u64",
        "var a = ((byte(data, 0) as u128) * 18446744073709551616u128)\nvar b = (byte(data, 1) as u64)\nreturn ((max(a, b)) as bytes)",
        16,
        &[
            (&[0, 5], Ok(5)),
            (&[1, 200], Ok(18446744073709551616)),
            (&[255, 255], Ok(255u128 << 64)),
            (&[0, 0], Ok(0)),
        ],
    );

    run_mixed(
        "g1.mixed.min.u128u64",
        "var a = ((byte(data, 0) as u128) * 18446744073709551616u128)\nvar b = (byte(data, 1) as u64)\nreturn ((min(a, b)) as bytes)",
        16,
        &[
            (&[0, 5], Ok(0)),
            (&[1, 200], Ok(200)),
            (&[255, 255], Ok(255)),
        ],
    );

    run_mixed(
        "g1.mixed.absdiff.u128",
        "var a = ((byte(data, 0) as u128) * 18446744073709551616u128)\nvar b = (byte(data, 1) as u128)\nreturn ((abs_diff(a, b)) as bytes)",
        16,
        &[
            (&[1, 0], Ok(18446744073709551616)),
            (&[0, 5], Ok(5)),
            (&[0, 0], Ok(0)),
        ],
    );

    run_mixed(
        "g1.mixed.clamp.narrow-bounds",
        "var a = (byte(data, 0) as u128)\nreturn ((clamp(a, 3u64, 200u8)) as bytes)",
        16,
        &[(&[0], Ok(3)), (&[100], Ok(100)), (&[255], Ok(200))],
    );

    run_mixed(
        "g1.mixed.clamp.lohi",
        "var a = (byte(data, 0) as u128)\nreturn ((clamp(a, 200u8, 100u64)) as bytes)",
        16,
        &[(&[1], Err(ARITH)), (&[255], Err(ARITH))],
    );

    run_mixed(
        "g1.mixed.pow.u64u128",
        "var a = (byte(data, 0) as u64)\nvar e = (byte(data, 1) as u128)\nreturn (((a ** e) / 3u128) as bytes)",
        16,
        &[
            (&[5, 3], Ok(41)),
            (&[2, 4], Ok(5)),
            (&[1, 100], Ok(0)),
            (&[255, 2], Ok(21675)),
        ],
    );

    run_mixed(
        "g1.mixed.divup.u128u64",
        "var a = ((byte(data, 0) as u128) * 4294967296u128)\nreturn ((div_up(a, 3u64)) as bytes)",
        16,
        &[
            (&[0], Ok(0)),
            (&[1], Ok(1431655766)),
            (&[255], Ok(365072220160)),
        ],
    );

    run_mixed(
        "g1.mixed.xop.u128",
        "var a = (byte(data, 0) as u128)\na += 1u8\na *= 3u64\nreturn (a as bytes)",
        16,
        &[(&[0], Ok(3)), (&[100], Ok(303)), (&[255], Ok(768))],
    );
    census::record_case("op:MAX:ImcRemap", "g1.mixed.max.u128u64");
    census::record_case("op:MIN:ImcRemap", "g1.mixed.min.u128u64");
    census::record_case("op:ABSDIFF:ImcRemap", "g1.mixed.absdiff.u128");
    census::record_case("op:CLAMP:ImcRemap", "g1.mixed.clamp.narrow-bounds");
    census::record_case("op:POW:ImcRemap", "g1.mixed.pow.u64u128");
    census::record_case("op:DIVUP:ImcRemap", "g1.mixed.divup.u128u64");
}
