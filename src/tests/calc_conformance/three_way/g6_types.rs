use std::sync::{Mutex, MutexGuard};

use super::census;
use super::harness::{self, Obs};

use rv64::SpaceCap;
use vm::fitshc::{Rv64imBodyMeta, compile_rv64im_body_kernel};
use vm::ir::rv64::Rv64Mode;
use vm::lang::Tokenizer;

static G6_TYPES_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    G6_TYPES_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

fn be(v: u64) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn hexs(b: &[u8]) -> String {
    hex::encode(b)
}

fn assert3_pin(body: &str, input: &[u8], want: &[u8], case: &str) {
    let out = harness::assert3(body, input, None);
    assert_eq!(
        out,
        Obs::Ok(want.to_vec()),
        "pin drift (case {case})\nbody: {body}\ninput: 0x{}",
        hexs(input)
    );
}

fn assert3_trap(body: &str, input: &[u8], code: u32, case: &str) {
    let out = harness::assert3(body, input, None);
    assert!(
        matches!(out, Obs::Trap(_)),
        "expected trap, got {} (case {case})\nbody: {body}\ninput: 0x{}",
        out.repr(),
        hexs(input)
    );
    let a = harness::fitsh_hvm_obs(body, "run", input);
    assert_eq!(
        a,
        Obs::Trap(code),
        "trap code drift (case {case})\nbody: {body}\ninput: 0x{}",
        hexs(input)
    );
}

fn assert3_all_modes(body: &str, input: &[u8]) {
    for m in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
        let meta = Rv64imBodyMeta {
            mode: m,
            ..Default::default()
        };
        harness::assert3_full(body, input, None, &meta, harness::DEFAULT_RUST_OBS);
    }
}

fn hit(tags: &[&str], case: &str) {
    for t in tags {
        census::record_case(t, case);
    }
}

fn must_reject(body: &str) -> String {
    let tokens = Tokenizer::new(body.as_bytes(), mainnet::params::address_policy())
        .parse()
        .expect("tokenize");
    let cap = SpaceCap::new(0);
    match compile_rv64im_body_kernel(
        "tw_g6",
        tokens,
        Some("data"),
        &[],
        &[],
        &[],
        &Rv64imBodyMeta::default(),
        &cap,
        &mainnet::params::address_policy(),
    ) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("rv64 must reject: {body}"),
    }
}

const A_V1: &str = "RtqvBaudCALQXgZRiRUT8kuYCsjxPFk8P";
const A_V1B: &str = "WZZiQSmNEFiApJydbgwMADGGJj8Sny6bq";

fn addr_v1() -> Vec<u8> {
    let mut v = vec![1u8];
    v.extend([0x11; 20]);
    v
}

fn addr_v5() -> Vec<u8> {
    let mut v = vec![5u8];
    v.extend([0x22; 20]);
    v
}

fn addr_z15() -> Vec<u8> {
    let mut v = vec![0u8; 6];
    v.extend([0x77; 15]);
    v
}

fn addr_u64sz() -> Vec<u8> {
    let mut v = vec![0u8; 13];
    v.extend([0x77; 8]);
    v
}

#[test]
fn g6_types_is_predicates_bitmask() {
    let _g = lock();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar r = 0u64\nif (a is nil) { r += 1u64 }\nif (a is u64) { r += 2u64 }\nif (a is u8) { r += 4u64 }\nif (a is bool) { r += 8u64 }\nif (a is bytes) { r += 16u64 }\nif (a is address) { r += 32u64 }\nif (a is list) { r += 64u64 }\nif (a is map) { r += 128u64 }\nvar nb = ((data is not bytes) as u64)\nvar lb = ((data is list) as u64)\nvar mb = ((data is map) as u64)\nreturn (r + nb * 256u64 + lb * 512u64 + mb * 1024u64) as bytes";

    assert3_pin(BODY, &[7], &be(2), "is_pred");
    hit(&["op:CU64:ImcRemap"], "g6.is_pred");
}

#[test]
fn g6_types_type_id_widths() {
    let _g = lock();
    const BODY: &str = "var w = (byte(data, 0) % 5u64)\nvar b = byte(data, 1)\nvar t = 0u8\nif (w == 0u64) { t = type_id(b as u8) }\nif (w == 1u64) { t = type_id(b as u16) }\nif (w == 2u64) { t = type_id(b as u32) }\nif (w == 3u64) { t = type_id(b as u64) }\nif (w == 4u64) { t = type_id(b as u128) }\nreturn ((t as u64) + (type_id(data) as u64) * 16u64 + (type_id(b < b) as u64) * 256u64) as bytes";
    for w in 0u8..5 {
        let want = (w as u64 + 2) + 8 * 16 + 256;
        assert3_pin(BODY, &[w, 9], &be(want), "type_id_widths");
    }
    hit(&["op:CU64:ImcRemap"], "g6.type_id_widths");
}

#[test]
fn g6_types_choose_type_id() {
    let _g = lock();
    const BODY: &str = "var c = (byte(data, 0) % 2u64)\nvar t = choose(c == 0u64, type_id(byte(data, 1) as u8), type_id(byte(data, 1) as u128))\nreturn ((t as u64) + (type_id(data) as u64) * 16u64 + (type_id(data == data) as u64) * 256u64) as bytes";

    assert3_all_modes(BODY, &[0, 9]);
    assert3_all_modes(BODY, &[1, 9]);
    let out = harness::fitsh_rv64_obs(BODY, &[0, 9]);
    assert_eq!(out, Obs::Ok(be(386)), "choose pin drifted");
    assert_eq!(harness::fitsh_rv64_obs(BODY, &[1, 9]), Obs::Ok(be(390)));
    hit(
        &[
            "op:CHOOSE:Im",
            "op:CHOOSE:Imc",
            "op:CHOOSE:ImcRemap",
            "op:CU64:Im",
            "op:CU64:Imc",
            "op:CU64:ImcRemap",
        ],
        "g6.choose_type_id",
    );
}

#[test]
fn g6_types_type_id_address_inline_reject() {
    let _g = lock();
    const BODY: &str = "return ((type_id(data as address)) as u64) as bytes";

    assert3_all_modes(BODY, &addr_v1());
    let a = harness::fitsh_hvm_obs(BODY, "run", &addr_v1());
    assert_eq!(
        a,
        Obs::Ok(be(9)),
        "A inline type_id(address) face: {}",
        a.repr()
    );
}

#[test]
fn g6_types_bug_type_id_address_slot_stain() {
    let _g = lock();
    const TID: &str = "var ad = (data as address)\nreturn ((type_id(ad)) as u64) as bytes";
    assert3_pin(TID, &addr_v1(), &be(9), "type_id_addr_slot");
    const IS_ADDR: &str =
        "var ad = (data as address)\nvar r = ((ad is address) as u64)\nreturn (r) as bytes";
    assert3_pin(IS_ADDR, &addr_v1(), &be(1), "is_addr_slot");
}

#[test]
fn g6_types_tnil_maynil_slots() {
    let _g = lock();

    const U64: &str = "var u $1\nif byte(data, 0) == 1u64 { u = 5u64 }\nvar e = ((u is nil) as u64)\nvar v = ((u is u64) as u64)\nvar i = ((type_id(u)) as u64)\nreturn (e + v * 2u64 + i * 4u64) as bytes";
    assert3_pin(U64, &[1], &be(0 + 2 + 20), "tnil_u64_taken");
    assert3_pin(U64, &[0], &be(1), "tnil_u64_skipped");

    const U128: &str = "var u $1\nif byte(data, 0) == 1u64 { u = 7u128 }\nvar e = ((u is nil) as u64)\nvar i = ((type_id(u)) as u64)\nreturn (e + i * 2u64) as bytes";
    assert3_pin(U128, &[1], &be(12), "tnil_u128_taken");
    assert3_pin(U128, &[0], &be(1), "tnil_u128_skipped");

    const BYT: &str = "var s $1\nif byte(data, 0) == 1u64 { s = buf_left(2, data) }\nvar e = ((s is nil) as u64)\nvar i = ((type_id(s)) as u64)\nvar t = ((s is bytes) as u64)\nreturn (e + i * 2u64 + t * 16u64) as bytes";
    assert3_pin(BYT, &[1, 9, 9], &be(0 + 16 + 16), "tnil_bytes_taken");
    assert3_pin(BYT, &[2, 9, 9], &be(1), "tnil_bytes_skipped");
}

#[test]
fn g6_types_tlist_definite_list_reject() {
    let _g = lock();
    const BODY: &str = "var k = [7u64, 8u64]\nvar r = ((k is list) as u64)\nreturn (r) as bytes";
    let err = must_reject(BODY);
    assert!(
        err.contains("container value") || err.contains("TLIST") || err.contains("type"),
        "unexpected reject text: {err}"
    );

    let a = harness::fitsh_hvm_obs(BODY, "run", &[0]);
    assert_eq!(
        a,
        Obs::Ok(be(1)),
        "A TLIST-on-list face drifted: {}",
        a.repr()
    );
}

#[test]
fn g6_types_logic_matrix_u64() {
    let _g = lock();
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar b = (byte(data, 1) as u64)\nvar r = 0u64\nif (a == b) { r += 1u64 }\nif (a != b) { r += 2u64 }\nif (a < b) { r += 4u64 }\nif (a > b) { r += 8u64 }\nif (a <= b) { r += 16u64 }\nif (a >= b) { r += 32u64 }\nif (a > 1u64) && (b > 1u64) { r += 64u64 }\nif (a == 0u64) || (b == 0u64) { r += 128u64 }\nvar q = (!(a > b))\nif q { r += 256u64 }\nreturn (r) as bytes";
    for (input, want) in [
        ([5u8, 9], 342u64),
        ([5, 5], 369),
        ([0, 9], 406),
        ([255, 1], 42),
    ] {
        assert3_all_modes(BODY, &input);
        let out = harness::fitsh_rv64_obs(BODY, &input);
        assert_eq!(
            out,
            Obs::Ok(be(want)),
            "logic matrix pin drifted on {input:?}"
        );
    }
    hit(
        &[
            "op:EQ:Im",
            "op:EQ:Imc",
            "op:EQ:ImcRemap",
            "op:NEQ:Im",
            "op:NEQ:Imc",
            "op:NEQ:ImcRemap",
            "op:LT:Im",
            "op:LT:Imc",
            "op:LT:ImcRemap",
            "op:GT:Im",
            "op:GT:Imc",
            "op:GT:ImcRemap",
            "op:LE:Im",
            "op:LE:Imc",
            "op:LE:ImcRemap",
            "op:GE:Im",
            "op:GE:Imc",
            "op:GE:ImcRemap",
            "op:AND:Im",
            "op:AND:Imc",
            "op:AND:ImcRemap",
            "op:OR:Im",
            "op:OR:Imc",
            "op:OR:ImcRemap",
            "op:NOT:Im",
            "op:NOT:Imc",
            "op:NOT:ImcRemap",
        ],
        "g6.logic_u64",
    );
}

#[test]
fn g6_types_logic_u8_narrow() {
    let _g = lock();
    const BODY: &str = "var a = byte(data, 0)\nvar b = byte(data, 1)\nvar r = 0u64\nif (a == b) { r += 1u64 }\nif (a < b) { r += 2u64 }\nif (a > b) { r += 4u64 }\nreturn (r) as bytes";
    assert3_pin(BODY, &[3, 3], &be(1), "logic_u8_eq");
    assert3_pin(BODY, &[3, 4], &be(2), "logic_u8_lt");
    assert3_pin(BODY, &[4, 3], &be(4), "logic_u8_gt");
}

#[test]
fn g6_types_logic_u128() {
    let _g = lock();
    const BODY: &str = "var a = 0u128\nvar i = 0u64\nwhile i < 16 { a = a * 256u128 + (byte(data, i) as u128)\ni += 1 }\nvar b = a * 2u128\nvar e = ((a == b) as u64)\nvar o = ((a < b) as u64)\nvar n = ((a != b) as u64)\nreturn (e + o * 2u64 + n * 4u64) as bytes";
    assert3_pin(BODY, &[0u8; 16], &be(1), "logic_u128_zero");
    assert3_pin(
        BODY,
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3],
        &be(6),
        "logic_u128_small",
    );
}

#[test]
fn g6_types_nil_cmp_eq_ord_90() {
    let _g = lock();
    const EQ: &str = "var q = (byte(data, 0) as u64)\nvar n $2\nif (q == 1u64) { n = 5u64 }\nvar r = (n == 5u64)\nreturn (r as u64) as bytes";
    assert3_trap(EQ, &[0], 90, "nil_cmp_eq");
    assert3_pin(EQ, &[1], &be(1), "nil_cmp_eq_taken");
    const ORD: &str = "var q = (byte(data, 0) as u64)\nvar n $2\nif (q == 1u64) { n = 5u64 }\nvar r = (n > 1u64)\nreturn (r as u64) as bytes";
    assert3_trap(ORD, &[0], 90, "nil_cmp_ord");
    assert3_pin(ORD, &[1], &be(1), "nil_cmp_ord_taken");
    hit(
        &[
            "g:nil-cmp-eq-90",
            "g:nil-cmp-ord-90",
            "s:nil-arm-eqneq",
            "s:nil-arm-ord",
        ],
        "g6.nil_cmp",
    );
}

#[test]
fn g6_types_as_bool_faces() {
    let _g = lock();

    const U: &str = "var a = (byte(data, 0) as u64)\nreturn ((a as bool) as u64) as bytes";
    for input in [&[0u8][..], &[1], &[255]] {
        assert3_all_modes(U, input);
    }
    assert_eq!(harness::fitsh_rv64_obs(U, &[0]), Obs::Ok(be(0)));
    assert_eq!(harness::fitsh_rv64_obs(U, &[1]), Obs::Ok(be(1)));
    assert_eq!(harness::fitsh_rv64_obs(U, &[255]), Obs::Ok(be(1)));
    hit(
        &["op:CU64:Im", "op:CU64:Imc", "op:CU64:ImcRemap"],
        "g6.as_bool",
    );

    const U128: &str = "var a = (byte(data, 0) as u128)\nreturn ((a as bool) as u64) as bytes";
    assert3_pin(U128, &[0], &be(0), "as_bool_u128_zero");
    assert3_pin(U128, &[9], &be(1), "as_bool_u128_nonzero");

    const B: &str = "return ((data as bool) as u64) as bytes";
    assert3_pin(B, &[], &be(0), "as_bool_bytes_empty");
    assert3_pin(B, &[0, 0, 0], &be(0), "as_bool_bytes_zeros");
    assert3_pin(B, &[0, 0, 1], &be(1), "as_bool_bytes_nonzero");
    assert3_pin(B, &[255], &be(1), "as_bool_bytes_ff");

    const A: &str = "var a = (data as address)\nreturn ((a as bool) as u64) as bytes";
    assert3_pin(A, &[0u8; 21], &be(0), "as_bool_addr_zero");
    assert3_pin(A, &addr_v1(), &be(1), "as_bool_addr_v1");

    const N: &str =
        "var u $1\nif byte(data, 0) == 1u64 { u = 5u64 }\nreturn ((u as bool) as u64) as bytes";
    assert3_pin(N, &[1], &be(1), "as_bool_nil_taken");
    assert3_pin(N, &[0], &be(0), "as_bool_nil_skipped");
}

#[test]
fn g6_types_as_uint_from_bytes() {
    let _g = lock();
    const U8: &str = "return (data as u8) as bytes";
    for (input, want) in [
        (&[][..], Some(vec![0u8])),
        (&[5][..], Some(vec![5])),
        (&[0, 5][..], Some(vec![5])),
        (&[255][..], Some(vec![255])),
        (&[0, 0, 0, 0][..], Some(vec![0])),
        (&[1, 5][..], None),
    ] {
        assert3_all_modes(U8, input);
        match want {
            Some(w) => assert_eq!(
                harness::fitsh_rv64_obs(U8, input),
                Obs::Ok(w),
                "u8 cast pin drifted on {}",
                hexs(input)
            ),
            None => assert!(
                matches!(harness::fitsh_rv64_obs(U8, input), Obs::Trap(_)),
                "u8 overflow must trap on {}",
                hexs(input)
            ),
        }
    }
    const U16: &str = "return (data as u16) as bytes";
    for (input, want) in [
        (&[][..], Some(vec![0, 0])),
        (&[1, 2][..], Some(vec![1, 2])),
        (&[0, 0, 1, 2][..], Some(vec![1, 2])),
        (&[1, 2, 3][..], None),
    ] {
        assert3_all_modes(U16, input);
        match want {
            Some(w) => assert_eq!(harness::fitsh_rv64_obs(U16, input), Obs::Ok(w)),
            None => assert!(matches!(harness::fitsh_rv64_obs(U16, input), Obs::Trap(_))),
        }
    }
    const U32: &str = "return (data as u32) as bytes";
    for (input, want) in [
        (&[][..], Some(vec![0, 0, 0, 0])),
        (&[1, 2, 3, 4][..], Some(vec![1, 2, 3, 4])),
        (&[1, 2, 3, 4, 5][..], None),
    ] {
        assert3_all_modes(U32, input);
        match want {
            Some(w) => assert_eq!(harness::fitsh_rv64_obs(U32, input), Obs::Ok(w)),
            None => assert!(matches!(harness::fitsh_rv64_obs(U32, input), Obs::Trap(_))),
        }
    }
    const U64: &str = "return (data as u64) as bytes";
    for (input, want) in [
        (&[][..], Some(vec![0u8; 8])),
        (
            &[0, 0, 0, 0, 0, 0, 0, 9][..],
            Some(vec![0, 0, 0, 0, 0, 0, 0, 9]),
        ),
        (&[1u8; 8][..], Some(vec![1; 8])),
        (&[1u8; 9][..], None),
    ] {
        assert3_all_modes(U64, input);
        match want {
            Some(w) => assert_eq!(harness::fitsh_rv64_obs(U64, input), Obs::Ok(w)),
            None => assert!(matches!(harness::fitsh_rv64_obs(U64, input), Obs::Trap(_))),
        }
    }
    const U128: &str = "return (data as u128) as bytes";
    for (input, want) in [
        (&[][..], vec![0u8; 16]),
        (&[0u8; 17][..], vec![0u8; 16]),
        (&[7u8; 16][..], vec![7u8; 16]),
    ] {
        assert3_pin(U128, input, &want, "as_uint_u128");
    }

    assert3_trap(U128, &[7u8; 17], 71, "as_uint_u128_ovf");
    hit(
        &[
            "op:CU8:Im",
            "op:CU8:Imc",
            "op:CU8:ImcRemap",
            "op:CU16:Im",
            "op:CU16:Imc",
            "op:CU16:ImcRemap",
            "op:CU32:Im",
            "op:CU32:Imc",
            "op:CU32:ImcRemap",
            "op:CU64:Im",
            "op:CU64:Imc",
            "op:CU64:ImcRemap",
        ],
        "g6.as_uint_bytes",
    );
}

#[test]
fn g6_types_as_uint_from_address() {
    let _g = lock();
    const U128: &str = "var a = (data as address)\nreturn ((a as u128)) as bytes";

    let mut z15_out = vec![0u8];
    z15_out.extend([0x77; 15]);
    assert3_pin(U128, &addr_z15(), &z15_out, "addr_u128_ok");
    assert3_trap(U128, &addr_v1(), 71, "addr_u128_21b_prefix");
    const U64: &str = "var a = (data as address)\nreturn ((a as u64)) as bytes";
    assert3_pin(U64, &addr_u64sz(), &vec![0x77u8; 8], "addr_u64_ok");
    assert3_trap(U64, &addr_z15(), 71, "addr_u64_15b_prefix");
}

#[test]
fn g6_types_as_bytes_multiwidth() {
    let _g = lock();
    const BODY: &str = "var x = byte(data, 0)\nvar r = ((x as u8) as bytes) ++ ((x as u16) as bytes) ++ ((x as u32) as bytes) ++ ((x as u64) as bytes) ++ ((x as u128) as bytes) ++ ((x < x) as bytes)\nreturn data ++ r";
    for input in [&[0x12u8][..], &[0u8], &[255u8]] {
        assert3_all_modes(BODY, input);
        let mut want = input.to_vec();
        let x = input[0];
        want.push(x);
        want.extend((x as u16).to_be_bytes());
        want.extend((x as u32).to_be_bytes());
        want.extend((x as u64).to_be_bytes());
        want.extend((x as u128).to_be_bytes());
        want.push(0);
        assert_eq!(
            harness::fitsh_rv64_obs(BODY, input),
            Obs::Ok(want),
            "multiwidth pin drifted on {}",
            hexs(input)
        );
    }
    hit(
        &[
            "op:CBYTES:Im",
            "op:CBYTES:Imc",
            "op:CBYTES:ImcRemap",
            "op:CAT:ImcRemap",
        ],
        "g6.as_bytes_multiwidth",
    );

    assert3_pin(
        "return data as bytes",
        &[1, 2, 3],
        &[1, 2, 3],
        "as_bytes_id",
    );
    assert3_pin("return data as bytes", &[], &[], "as_bytes_id_empty");
}

#[test]
fn g6_types_as_address_faces() {
    let _g = lock();
    const BODY: &str = "var a = (data as address)\nreturn (a as bytes)";

    assert3_pin(BODY, &addr_v1(), &addr_v1(), "as_addr_v1");
    assert3_pin(BODY, &addr_v5(), &addr_v5(), "as_addr_v5");

    let mut bad_ver = vec![2u8];
    bad_ver.extend([0x33; 20]);
    assert3_trap(BODY, &bad_ver, 71, "as_addr_ver2");
    assert3_trap(BODY, &[1, 0x11], 71, "as_addr_short");
    assert3_trap(BODY, &[1u8; 22], 71, "as_addr_long");
    assert3_trap(BODY, &[], 71, "as_addr_empty");

    const SZ: &str = "return (size(data as address)) as bytes";
    assert3_pin(SZ, &[1u8; 21], &[0, 21], "as_addr_size");
    assert3_trap(SZ, &[1u8; 20], 71, "as_addr_size_short");
}

#[test]
fn g6_types_address_value_model() {
    let _g = lock();

    let lit = format!("var a = {A_V1}\nreturn (a as bytes)");
    assert3_pin(&lit, &[], &addr_v1(), "addr_literal_bytes");

    let eq = format!("var r = ({A_V1} == {A_V1})\nreturn ((r as u64)) as bytes");
    assert3_pin(&eq, &[], &be(1), "addr_eq_same");
    let neq = format!("var r = ({A_V1} != {A_V1B})\nreturn ((r as u64)) as bytes");
    assert3_pin(&neq, &[], &be(1), "addr_neq_diff");

    let eqd = format!("var r = (data == {A_V1})\nreturn ((r as u64)) as bytes");
    assert3_pin(&eqd, &addr_v1(), &be(1), "addr_eq_bytes_hit");
    let mut other21 = vec![5u8];
    other21.extend([0x22; 20]);
    assert3_pin(&eqd, &other21, &be(0), "addr_eq_bytes_miss");
    assert3_trap(&eqd, &[1u8; 20], 90, "addr_eq_len20");
    assert3_trap(&eqd, &[1u8; 22], 90, "addr_eq_len22");
    assert3_trap(&eqd, &[], 90, "addr_eq_empty");

    let br = format!("if data == {A_V1} {{ return (1u64) as bytes }}\nreturn (0u64) as bytes");
    assert3_pin(&br, &addr_v1(), &be(1), "addr_eq_branch_hit");
    assert3_pin(&br, &[1u8; 21], &be(0), "addr_eq_branch_miss");

    let b0 = format!("return (byte({A_V1}, 0)) as bytes");
    assert3_pin(&b0, &[], &[1], "addr_byte0");
    let b20 = format!("return (byte({A_V1}, 20)) as bytes");
    assert3_pin(&b20, &[], &[0x11], "addr_byte20");
    let cat = format!("var b = ({A_V1} ++ data)\nreturn (size(b)) as bytes");
    assert3_pin(&cat, &[], &[0, 21], "addr_cat_empty");
    assert3_pin(&cat, &[1, 2, 3], &[0, 24], "addr_cat_3");
}

#[test]
fn g6_types_cast_narrow_overflow_71() {
    let _g = lock();
    const U8: &str =
        "var a = (byte(data, 0) as u64)\nvar r = ((a * 100u64) as u8)\nreturn (r as u64) as bytes";
    assert3_trap(U8, &[9], 71, "cast_u8_ovf");
    assert3_pin(U8, &[2], &be(200), "cast_u8_fit");
    const U16: &str = "var a = (byte(data, 0) as u64)\nvar r = ((a * 100000u64) as u16)\nreturn (r as u64) as bytes";
    assert3_trap(U16, &[9], 71, "cast_u16_ovf");
    assert3_pin(U16, &[0], &be(0), "cast_u16_fit");
    const U32: &str = "var a = (byte(data, 0) as u64)\nvar r = ((a * 10000000000u64) as u32)\nreturn (r as u64) as bytes";
    assert3_trap(U32, &[9], 71, "cast_u32_ovf");
    assert3_pin(U32, &[0], &be(0), "cast_u32_fit");
    hit(
        &["g:cast-u8-71", "g:cast-u16-71", "g:cast-u32-71"],
        "g6.cast_narrow_ovf",
    );
}

#[test]
fn g6_types_nil_cbytes_71() {
    let _g = lock();
    const BODY: &str = "var q = (byte(data, 0) as u64)\nvar n $2\nif (q == 1u64) { n = 5u64 }\nreturn (n) as bytes";
    assert3_trap(BODY, &[0], 71, "nil_cbytes");
    assert3_pin(BODY, &[1], &be(5), "nil_cbytes_taken");
    hit(&["g:nil-cbytes-71"], "g6.nil_cbytes");
}

#[test]
fn g6_types_div_pin_bool_uint_d5() {
    let _g = lock();
    // C2/G4 retired the historical bool/uint divergence this pin recorded
    // (A trapped 71, B computed 3+1): mixing a bool into u64 arithmetic is a
    // compile-time cross-cluster error on every backend now, so no runtime
    // face survives to compare.
    const BODY: &str = "var a = (byte(data, 0) as u64)\nvar r = (a + (!(a == 0u64)))\nreturn ((r as u64)) as bytes";
    let err = must_reject(BODY);
    assert!(
        err.contains("bool") && err.contains("u64"),
        "D5 bool-uint must be a cross-cluster compile error naming both clusters, got: {err}"
    );
    hit(&["g:bool-uint-d5"], "g6.div_bool_uint_d5");
}

#[test]
fn g6_types_narrow_width_d5() {
    let _g = lock();
    const BODY: &str =
        "var r = (((byte(data, 0) * byte(data, 1)) + 1u8) as u64)\nreturn (r) as bytes";

    harness::assert3(BODY, &[200, 200], None);
    assert_eq!(
        harness::fitsh_hvm_obs(BODY, "run", &[200, 200]),
        Obs::Trap(90),
        "narrow-width overflow face drifted"
    );

    assert3_pin(BODY, &[2, 3], &be(7), "narrow_width_fit");
    hit(&["g:narrow-width-d5"], "g6.narrow_width_d5");
}

#[test]
fn g6_types_rx_cast_int_as_address() {
    let _g = lock();
    const BODY: &str =
        "var a = (byte(data, 0) as u64)\nvar b = (a as address)\nreturn (b as bytes)";
    let err = must_reject(BODY);
    assert!(err.contains("as address"), "reject text: {err}");
    let a = harness::fitsh_hvm_obs(BODY, "run", &[9]);
    assert_eq!(a, Obs::Trap(71), "A int-as-address face: {}", a.repr());
    hit(&["rx:cast-int-as-address"], "g6.rx_int_as_addr");
}

#[test]
fn g6_types_rx_address_ordered_cmp() {
    let _g = lock();
    const BYTES: &str = "var r = (data > data)\nreturn ((r as u64)) as bytes";
    let err = must_reject(BYTES);
    assert!(!err.is_empty(), "rv64 must reject bytes ordered cmp");
    let a = harness::fitsh_hvm_obs(BYTES, "run", &[9, 9]);
    assert_eq!(a, Obs::Trap(90), "A bytes ordered face: {}", a.repr());
    const ADDR: &str =
        "var ad = (data as address)\nvar r = (ad > ad)\nreturn ((r as u64)) as bytes";
    let err = must_reject(ADDR);
    assert!(!err.is_empty(), "rv64 must reject address ordered cmp");
    let a = harness::fitsh_hvm_obs(ADDR, "run", &addr_v1());
    assert_eq!(a, Obs::Trap(90), "A address ordered face: {}", a.repr());
    hit(&["rx:address-ordered-cmp"], "g6.rx_addr_ord");
}
