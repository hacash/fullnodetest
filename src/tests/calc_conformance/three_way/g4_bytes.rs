use std::path::Path;

use super::census;
use super::harness::{self, Obs};
use vm::fitshc::Rv64imBodyMeta;
use vm::ir::rv64::Rv64Mode;

const NO_ELF: Option<&Path> = None;

fn bounds_divergence_probe(body: &str, input: &[u8], case: &str) {
    let a = harness::fitsh_hvm_obs(body, "run", input);
    assert_eq!(
        a,
        Obs::Trap(42),
        "[{case}] HVM StackError=42 drifted: {}",
        a.repr()
    );
    let container = harness::compile_body_container(body, &Rv64imBodyMeta::default());
    let b_native = harness::container_native_obs(&container, input, harness::DEFAULT_RUST_OBS.3);
    assert_eq!(
        b_native,
        Obs::Trap(71),
        "[{case}] rv64 bounds=71 drifted: {}",
        b_native.repr()
    );
    let b_chain = harness::fitsh_rv64_obs(body, input);
    assert_eq!(
        b_chain,
        Obs::Trap(155),
        "[{case}] B chain must surface CalcTrap(155): {}",
        b_chain.repr()
    );
}

fn meta_mode(mode: Rv64Mode) -> Rv64imBodyMeta {
    Rv64imBodyMeta {
        mode,
        ..Default::default()
    }
}

fn assert3_three_modes(body: &str, input: &[u8], case: &str, tags: &[&str]) -> Obs {
    let mut out = None;
    for (mode, suffix) in [
        (Rv64Mode::Im, "Im"),
        (Rv64Mode::Imc, "Imc"),
        (Rv64Mode::ImcRemap, "ImcRemap"),
    ] {
        let o = harness::assert3_full(
            body,
            input,
            NO_ELF,
            &meta_mode(mode),
            harness::DEFAULT_RUST_OBS,
        );
        for t in tags {
            census::record_case(&format!("{t}:{suffix}"), case);
        }
        out = Some(o);
    }
    out.expect("at least one mode ran")
}

fn pattern_byte(i: usize, salt: u32) -> u8 {
    (((i as u32).wrapping_mul(7) + salt) & 0xFF) as u8
}

fn pattern_bytes(n: usize, salt: u32) -> Vec<u8> {
    (0..n).map(|i| pattern_byte(i, salt)).collect()
}

fn pattern_hex(n: usize, salt: u32) -> String {
    (0..n)
        .map(|i| format!("{:02x}", pattern_byte(i, salt)))
        .collect()
}

#[test]
fn g4_omnibus_bytes_ops_three_modes() {
    const BODY_HEAD: &str = "var h = buf_left(3, data)\n\
                             var t = buf_right(2, data)\n\
                             var ld = buf_left_drop(1, data)\n\
                             var rd = buf_right_drop(1, data)\n\
                             var c = buf_cut(data, 1, 3)\n\
                             var n = size(c)\n\
                             var lit = \"K7\"\n";
    let body = format!(
        "{BODY_HEAD}var big = 0x{}\n\
         var emp = \"\"\n\
         var b0 = byte(data, 0)\n\
         return h ++ t ++ ld ++ rd ++ c ++ lit ++ big ++ emp ++ (n as bytes) ++ (b0 as bytes)",
        pattern_hex(300, 0xA3),
    );

    let input: Vec<u8> = (10u8..20u8).collect();
    let big = pattern_bytes(300, 0xA3);
    let expected: Vec<u8> = [
        input[0..3].to_vec(),
        input[8..10].to_vec(),
        input[1..10].to_vec(),
        input[0..9].to_vec(),
        input[1..4].to_vec(),
        b"K7".to_vec(),
        big,
        vec![0, 3],
        vec![10],
    ]
    .concat();

    let tags = [
        "op:PBUF",
        "op:PBUFL",
        "op:PNBUF",
        "op:CBYTES",
        "op:CAT",
        "op:BYTE",
        "op:CUT",
        "op:LEFT",
        "op:RIGHT",
        "op:LDROP",
        "op:RDROP",
        "op:SIZE",
        "s:join-bytes",
    ];
    let out = assert3_three_modes(&body, &input, "g4.omni", &tags);
    assert_eq!(out, Obs::Ok(expected), "omnibus pin drifted (ImcRemap)");

    census::record_case("s:bank-bytes:ImcRemap", "g4.omni");
}

#[test]
fn g4_slice_boundaries() {
    const BODY: &str = "var f = buf_cut(data, 0, 1)\n\
                        var l = buf_cut(data, byte(data, 0), 1)\n\
                        var z = buf_left(0, data)\n\
                        var all = buf_cut(data, 0, size(data))\n\
                        var k = buf_right(0, data)\n\
                        var d0 = buf_left_drop(0, data)\n\
                        var d9 = buf_right_drop(0, data)\n\
                        return f ++ l ++ z ++ all ++ k ++ d0 ++ d9";

    let input = [2u8, 5, 6];
    let out = harness::assert3(BODY, &input, NO_ELF);
    assert_eq!(
        out,
        Obs::Ok(vec![2, 6, 2, 5, 6, 2, 5, 6, 2, 5, 6]),
        "boundary slices pin drifted"
    );

    let out1 = harness::assert3(BODY, &[0u8], NO_ELF);
    assert_eq!(
        out1,
        Obs::Ok(vec![0, 0, 0, 0, 0]),
        "single-byte pin drifted"
    );

    for (tag, case) in [
        ("op:CUT:ImcRemap", "g4.slb"),
        ("op:LEFT:ImcRemap", "g4.slb"),
        ("op:RIGHT:ImcRemap", "g4.slb"),
        ("op:LDROP:ImcRemap", "g4.slb"),
        ("op:RDROP:ImcRemap", "g4.slb"),
        ("op:SIZE:ImcRemap", "g4.slb"),
        ("op:BYTE:ImcRemap", "g4.slb"),
        ("op:CBYTES:ImcRemap", "g4.slb"),
    ] {
        census::record_case(tag, case);
    }
}

#[test]
fn g4_byte_oob_faces() {
    const BODY: &str = "var v = byte(data, 42)\n\
                        var w = byte(data, 90)\n\
                        return (v as bytes) ++ (w as bytes)";

    bounds_divergence_probe(BODY, &[1u8, 2], "g4.byte-oob");

    let input90: Vec<u8> = pattern_bytes(90, 0x11);
    bounds_divergence_probe(BODY, &input90, "g4.byte-oob-90");

    let input100: Vec<u8> = pattern_bytes(100, 0x22);
    let ok = harness::assert3(BODY, &input100, NO_ELF);
    assert_eq!(
        ok,
        Obs::Ok(vec![pattern_byte(42, 0x22), pattern_byte(90, 0x22)]),
        "in-bounds 42/90 pin drifted"
    );

    census::mark_unreachable(
        "g:byte-oob-d2",
        "slice-OOB faces carry fullnode's pinned PinD2BoundsClass divergence (A/HVM consensus StackError=42 vs rv64=71; pinned in fullnode vm/tests/c3lib/mod.rs:2423 and rv64_assign_paths.rs:189) — three-way trap-code agreement is unattainable; divergence status pinned by g4_byte_oob_faces / g4_cut_oob_faces / g4_drop_oob_faces probes",
    );
    census::record_case("op:BYTE:ImcRemap", "g4.byte-oob");
}

#[test]
fn g4_cut_oob_faces() {
    const BODY: &str = "var c = buf_cut(data, 7, 4)\nreturn c";

    bounds_divergence_probe(BODY, &pattern_bytes(10, 0x33), "g4.cut-oob");

    let ok = harness::assert3(BODY, &pattern_bytes(11, 0x33), NO_ELF);
    assert_eq!(
        ok,
        Obs::Ok(pattern_bytes(11, 0x33)[7..11].to_vec()),
        "cut boundary-legal face pin drifted"
    );

    census::mark_unreachable(
        "g:slice-cut-oob-d2",
        "PinD2BoundsClass pinned divergence (HVM 42 vs rv64 71) — see g:byte-oob-d2 unreachable note; probe in g4_cut_oob_faces",
    );
    census::record_case("op:CUT:ImcRemap", "g4.cut-oob");
}

#[test]
fn g4_cut_oob_dynamic_len() {
    const BODY: &str = "var c = buf_cut(data, byte(data, 1), byte(data, byte(data, 0)))\nreturn c";

    let input = [2u8, 3, 9, 4, 5, 6, 7];
    bounds_divergence_probe(BODY, &input, "g4.cut-oob-dyn");
}

#[test]
fn g4_drop_oob_faces() {
    const BODY: &str = "var a = buf_left_drop(11, data)\n\
                        var b = buf_right_drop(11, data)\n\
                        return a ++ b";

    bounds_divergence_probe(BODY, &pattern_bytes(10, 0x44), "g4.drop-oob");

    let ok = harness::assert3(BODY, &pattern_bytes(11, 0x44), NO_ELF);
    assert_eq!(
        ok,
        Obs::Ok(vec![]),
        "drop-all boundary face must be empty bytes"
    );

    census::mark_unreachable(
        "g:slice-drop-oob-d2",
        "PinD2BoundsClass pinned divergence (HVM 42 vs rv64 71) — see g:byte-oob-d2 unreachable note; probe in g4_drop_oob_faces",
    );
    census::record_case("op:LDROP:ImcRemap", "g4.drop-oob");
    census::record_case("op:RDROP:ImcRemap", "g4.drop-oob");
    census::record_case("op:CAT:ImcRemap", "g4.drop-oob");
}

#[test]
fn g4_push_literals_and_empty() {
    let body = format!(
        "var e = \"\"\n\
         var s = \"K7\"\n\
         var l = 0x{}\n\
         return s ++ l ++ e ++ s ++ (l ++ s)",
        pattern_hex(300, 0x5A),
    );

    let expected: Vec<u8> = [
        b"K7".to_vec(),
        pattern_bytes(300, 0x5A),
        b"K7".to_vec(),
        pattern_bytes(300, 0x5A),
        b"K7".to_vec(),
    ]
    .concat();
    assert_eq!(expected.len(), 606);

    let out_empty = harness::assert3(&body, &[], NO_ELF);
    assert_eq!(
        out_empty,
        Obs::Ok(expected.clone()),
        "empty-input literal pin drifted"
    );

    let out_small = harness::assert3(&body, &[1u8, 2], NO_ELF);
    assert_eq!(
        out_small,
        Obs::Ok(expected),
        "small-input literal pin drifted"
    );

    for tag in [
        "op:PNBUF:ImcRemap",
        "op:PBUF:ImcRemap",
        "op:PBUFL:ImcRemap",
        "op:CAT:ImcRemap",
    ] {
        census::record_case(tag, "g4.lit");
    }
}

#[test]
fn g4_wide_concat() {
    const BODY: &str = "var a = buf_cut(data, 0, 300)\nreturn a ++ a ++ a";
    let input = pattern_bytes(480, 0x77);
    let a = &input[0..300];
    let expected: Vec<u8> = [a.to_vec(), a.to_vec(), a.to_vec()].concat();
    assert_eq!(expected.len(), 900);

    let out = harness::assert3(BODY, &input, NO_ELF);
    assert_eq!(out, Obs::Ok(expected), "wide concat pin drifted");

    census::record_case("op:CAT:ImcRemap", "g4.wide");
    census::record_case("op:LEFT:ImcRemap", "g4.wide");
}

#[test]
fn g4_bytes_compare_three_modes() {
    const BODY: &str = "var eq = (buf_left(2, data) == buf_left(2, data))\n\
                        var ne = (buf_left(1, data) != buf_right(1, data))\n\
                        var eq2 = (data == buf_cut(data, 0, size(data)))\n\
                        return ((eq as u64) as bytes) ++ ((ne as u64) as bytes) ++ ((eq2 as u64) as bytes)";

    let ones8 = vec![0u8, 0, 0, 0, 0, 0, 0, 1];
    let zeros8 = vec![0u8; 8];

    let input = [5u8, 6, 7, 8];
    let out = assert3_three_modes(&BODY, &input, "g4.cmp", &["op:EQ", "op:NEQ"]);
    assert_eq!(
        out,
        Obs::Ok([ones8.clone(), ones8.clone(), ones8.clone()].concat())
    );

    let out2 = harness::assert3(BODY, &[5u8, 5], NO_ELF);
    assert_eq!(
        out2,
        Obs::Ok([ones8.clone(), zeros8, ones8.clone()].concat()),
        "compare false-face pin drifted"
    );

    for tag in ["op:SIZE:ImcRemap", "op:CUT:ImcRemap", "op:CBYTES:ImcRemap"] {
        census::record_case(tag, "g4.cmp");
    }
}

#[test]
fn g4_data_read_family() {
    const BODY: &str = "var i = byte(data, byte(data, 0))\n\
                        var c = buf_cut(data, 1, byte(data, byte(data, 1)))\n\
                        var s = size(data)\n\
                        var l = size(buf_cut(data, 0, byte(data, 2)))\n\
                        return (i as bytes) ++ c ++ (s as bytes) ++ (l as bytes)";

    let input = [0u8, 2, 2, 9, 8, 7];
    let out = harness::assert3(BODY, &input, NO_ELF);
    assert_eq!(
        out,
        Obs::Ok(vec![0, 2, 2, 0, 6, 0, 2]),
        "data-read pin drifted"
    );

    let out2 = harness::assert3(BODY, &[0u8, 0, 2], NO_ELF);
    assert_eq!(
        out2,
        Obs::Ok(vec![0, 0, 3, 0, 2]),
        "zero-width cut pin drifted"
    );

    for tag in [
        "op:BYTE:ImcRemap",
        "op:CUT:ImcRemap",
        "op:SIZE:ImcRemap",
        "op:CBYTES:ImcRemap",
    ] {
        census::record_case(tag, "g4.read");
    }
}

#[test]
fn g4_nil_bytes_ops() {
    // one static face per slot: the bytes face is pinned at slot 1 (the
    // `local_x(1)` read below is the point of the case), so the int `r`
    // cannot take over the same slot after the block.
    const BODY_SIZE: &str = "var u $1\n\
                             if byte(data, 0) == 1u64 { u = buf_left(2, data) }\n\
                             var r = size(local_x(1))\n\
                             return (r as bytes)";

    let out = harness::assert3(BODY_SIZE, &[0u8], NO_ELF);
    assert_eq!(
        out,
        Obs::Ok(vec![0, 0]),
        "size(nil) must be aligned Ok 0: {}",
        out.repr()
    );

    let out2 = harness::assert3(BODY_SIZE, &[1u8, 5, 6], NO_ELF);
    assert_eq!(
        out2,
        Obs::Ok(vec![0, 2]),
        "size(after nil write) pin drifted"
    );

    const BODY_BYTE: &str = "var u $1\n\
                             if byte(data, 0) == 1u64 { u = buf_left(2, data) }\n\
                             var r = byte(local_x(1), 0)\n\
                             return (r as bytes)";
    let b_chain = harness::assert3(BODY_BYTE, &[0u8], NO_ELF);
    assert!(
        matches!(b_chain, Obs::Trap(_)),
        "byte(nil,0) must trap: {}",
        b_chain.repr()
    );
    let a_code = harness::fitsh_hvm_obs(BODY_BYTE, "run", &[0u8]);
    assert_eq!(
        a_code,
        Obs::Trap(91),
        "byte(nil,0) native consensus code drifted: {}",
        a_code.repr()
    );

    let out3 = harness::assert3(BODY_BYTE, &[1u8, 5, 6], NO_ELF);
    assert_eq!(out3, Obs::Ok(vec![1]), "byte(after write) pin drifted");

    census::record_case("g:bytes-nil-91", "g4.nil91");
    census::record_case("s:nil-arm-bytes", "g4.nil91");
    census::record_case("op:BYTE:ImcRemap", "g4.nil91");
    census::record_case("op:SIZE:ImcRemap", "g4.nil91");
}

#[test]
fn g4_nil_cbytes_trap() {
    const BODY: &str = "if byte(data, 0) == 1u64 { var u = buf_left(2, data) }\n\
                        var r = (local_x(1) as bytes)\n\
                        return r";

    let b_chain = harness::assert3(BODY, &[0u8], NO_ELF);
    assert_eq!(
        b_chain,
        Obs::Trap(155),
        "nil as bytes chain face must be CalcTrap(155): {}",
        b_chain.repr()
    );
    let a_code = harness::fitsh_hvm_obs(BODY, "run", &[0u8]);
    assert_eq!(
        a_code,
        Obs::Trap(71),
        "nil as bytes native consensus code drifted: {}",
        a_code.repr()
    );

    let out = harness::assert3(BODY, &[1u8, 5, 6], NO_ELF);
    assert_eq!(out, Obs::Ok(vec![1, 5]), "cbytes(after write) pin drifted");

    census::record_case("g:nil-cbytes-71", "g4.nilcb");
    census::record_case("s:nil-arm-cbytes", "g4.nilcb");
    census::record_case("op:CBYTES:ImcRemap", "g4.nilcb");
}

#[test]
fn g4_choose_bytes_three_modes() {
    const BODY: &str = "var r = if byte(data, 0) == 1u64 { buf_left(1, data) } else { buf_right(1, data) }\n\
                        return r";

    let out = assert3_three_modes(
        BODY,
        &[1u8, 9],
        "g4.choose",
        &["op:CHOOSE", "s:choose-eager-bytes"],
    );
    assert_eq!(out, Obs::Ok(vec![1]), "choose true-arm pin drifted");

    let out2 = harness::assert3(BODY, &[0u8, 9], NO_ELF);
    assert_eq!(out2, Obs::Ok(vec![9]), "choose false-arm pin drifted");

    let out3 = harness::assert3(BODY, &[1u8], NO_ELF);
    assert_eq!(out3, Obs::Ok(vec![1]), "choose single-byte pin drifted");
}

#[test]
fn g4_length_of_list_value_pin() {
    const BODY: &str = "var l = [1u64, 2u64]\n\
                        var n = length(l)\n\
                        return (n as u64) as bytes";
    let mut expected = vec![0u8; 8];
    expected[7] = 2;
    let out = harness::assert3(BODY, &[], NO_ELF);
    assert_eq!(out, Obs::Ok(expected), "length(list) pin drifted");
}
