use std::path::{Path, PathBuf};

use vm::calc::{CalcFnObj, CalcHostConfig, CalcRunLimits, SpaceCap};
use vm::fitshc::{Rv64imBodyMeta, compile_rv64im_body_kernel};
use vm::lang::Tokenizer;

fn fullnode_root() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut p = here.as_path();
    while p.file_name().is_some() {
        let cand = p.join("hacash/rust/fullnode");
        if cand.is_dir() {
            return cand;
        }
        p = p.parent().unwrap();
    }
    panic!("fullnode checkout not found above {}", here.display());
}

/// Rust workload ELFs moved into this suite (`vm-tests/tests/fixtures`) when
/// the FN vm integration tests were housed here. Older checkouts kept them
/// under the fullnode's own `vm/tests/fixtures`.
fn workload_elf(name: &str) -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("vm-tests/tests/fixtures/workloads/elf")
        .join(name);
    if here.is_file() {
        return here;
    }
    fullnode_root()
        .join("vm/tests/fixtures/workloads/elf")
        .join(name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Obs {
    Ok(Vec<u8>),
    Trap(u32),
}

fn run_bytes(bytes: &[u8], input: &[u8], cycles: u64) -> Obs {
    let cap = SpaceCap::new(0);
    let (c, _) = vm::calc::container::CalcContainer::decode(bytes).expect("container decodes");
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
        Ok(o) => Obs::Ok(o),
        Err(_) => Obs::Trap(ex.exit_code as u32),
    }
}

fn fitsh_obs(body: &str, input: &[u8], cycles: u64) -> Obs {
    let tokens = Tokenizer::new(body.as_bytes()).parse().expect("tokenize");
    let cap = SpaceCap::new(0);
    let bytes = compile_rv64im_body_kernel(
        "kern",
        tokens,
        Some("data"),
        &[],
        &[],
        &[],
        &Rv64imBodyMeta::default(),
        &cap,
    )
    .expect("fitsh body compiles");
    run_bytes(&bytes, input, cycles)
}

fn rust_elf_obs(
    elf: &Path,
    input: &[u8],
    mem_kib: u32,
    in_max: u16,
    out_max: u16,
    cycles: u64,
) -> Obs {
    rust_elf_obs_profile(elf, input, mem_kib, in_max, out_max, 0, cycles)
}

fn rust_elf_obs_profile(
    elf: &Path,
    input: &[u8],
    mem_kib: u32,
    in_max: u16,
    out_max: u16,
    profile: u8,
    cycles: u64,
) -> Obs {
    let cap = SpaceCap::new(0);
    let elf_bytes = std::fs::read(elf).expect("elf fixture present");
    let container =
        vm::calc::pack_elf_min_mem(&cap, &elf_bytes, profile, in_max, out_max).expect("pack elf");
    let fno =
        vm::calc::CalcFnObj::build(container, &cap, CalcHostConfig::new()).expect("verify+build");
    let ex = fno.run(
        input,
        CalcRunLimits {
            cycles,
            resource: -1,
            deadline: None,
        },
    );
    match ex.result {
        Ok(o) => Obs::Ok(o),
        Err(_) => Obs::Trap(ex.exit_code as u32),
    }
}

// The production score_sum kernel: single source of truth is this suite's
// tracked copy (`vm-tests/tests/fitsh_kernels_score_sum.inc`, also used by
// rv64_width_semantics / rv64_c3_coverage here). The old inline copy in this
// file predated the WP-R7 slot-boundary hoisting and no longer compiles.
const SCORE_SUM_FITSH: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/vm-tests/tests/fitsh_kernels_score_sum.inc"
));

fn score_wire(n: usize, seed: u64) -> Vec<u8> {
    let mut s = seed | 1;
    let mut next = || {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        s.wrapping_mul(0x2545F4914F6CDD1D)
    };
    let mut wire = Vec::with_capacity(n * 24);
    for _ in 0..n {
        wire.push(b'A' + (next() % 26) as u8);
        wire.push(b'A' + (next() % 26) as u8);
        wire.push(b'A' + (next() % 26) as u8);
        wire.push(b'A' + (next() % 26) as u8);
        wire.push(b'A' + (next() % 26) as u8);
        wire.push(b'A' + (next() % 26) as u8);
    }
    for _ in 0..n {
        wire.extend_from_slice(&next().to_be_bytes());
    }
    for _ in 0..n {
        for _ in 0..10 {
            wire.push((next() % 256) as u8);
        }
    }
    wire
}

#[test]
fn score_sum_fitsh_matches_rust_both_profiles() {
    let root = fullnode_root();
    let p0 = std::fs::read(root.join("doc/hacdsdefi4000.loc/out/score_sum.hcf1"))
        .expect("profile-0 rust container");
    let p2 = std::fs::read(root.join("doc/hacdsdefi4000.loc/out_rvc/score_sum.hcf1"))
        .expect("profile-2 rust container");

    let mut cases: Vec<Vec<u8>> = Vec::new();
    for n in 0..=8usize {
        cases.push(score_wire(n, 0x9E37_79B9 + n as u64));
    }

    let mk = |names: &[u8], vg: &[u8], num: u64| {
        let mut w = names.to_vec();
        w.extend(num.to_be_bytes());
        w.extend(vg);
        w
    };

    cases.push(mk(b"ABCDEF", &[0x00, 1, 2, 3, 4, 5, 6, 7, 0x11, 0x11], 0));

    cases.push(mk(
        b"AAAAAA",
        &[0xAA, 0x11, 0x11, 0x00, 0x11, 0x00, 0x11, 0x00, 0x11, 0x00],
        0,
    ));

    cases.push(mk(b"ABCABC", &[0x50; 10], 1234567890));

    cases.push(mk(b"ABCCBA", &[0x50; 10], 121));

    cases.push(mk(b"WWWWWW", &[0x51; 10], 1000000));

    cases.push(mk(b"ABCDEF", &[0x52; 10], 111111111111));
    cases.push(mk(b"ABCDEF", &[0x52; 10], 7777777));

    cases.push(mk(b"ABCDEF", &[0x53; 10], 5));

    cases.push(mk(b"ABCDEF", &[0x54; 10], 123456));

    cases.push(mk(&[0; 6], &[0; 10], 0));

    cases.push(mk(b"ZZZZZZ", &[0xFF; 10], u64::MAX));

    let mut multi = score_wire(3, 7);
    multi.extend(mk(
        b"ABCABC",
        &[0x00, 9, 9, 9, 9, 9, 9, 9, 0x22, 0x22],
        999999,
    ));
    cases.push(multi);

    for (i, input) in cases.iter().enumerate() {
        let rust0 = run_bytes(&p0, input, 50_000_000);
        let rust2 = run_bytes(&p2, input, 50_000_000);
        let fitsh = fitsh_obs(SCORE_SUM_FITSH, input, 50_000_000);
        assert_eq!(
            rust0, rust2,
            "rust profiles disagree on case {i} (fixture corruption?)"
        );
        assert_eq!(
            fitsh,
            rust0,
            "fitsh score_sum diverged from rust on case {i} (len {}): fitsh={fitsh:?} rust={rust0:?} input={input:?}",
            input.len()
        );
    }
}

#[test]
fn score_sum_fitsh_container_is_chain_admissible() {
    let cap = SpaceCap::new(0);
    let tokens = Tokenizer::new(SCORE_SUM_FITSH.as_bytes()).parse().unwrap();
    let bytes = compile_rv64im_body_kernel(
        "score_sum",
        tokens,
        Some("data"),
        &[],
        &[],
        &[],
        &Rv64imBodyMeta {
            input_max: 4800,
            output_max: 8,
            ..Rv64imBodyMeta::default()
        },
        &cap,
    )
    .unwrap();
    let (c, used) = vm::calc::container::CalcContainer::decode(&bytes).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(c.input_max, 4800);

    let input = score_wire(200, 42);
    let obs = run_bytes(&bytes, &input, 100_000_000);
    match obs {
        Obs::Ok(o) => assert_eq!(o.len(), 8),
        o => panic!("200-record run failed: {o:?}"),
    }
}

fn median_fitsh() -> String {
    let mut src = String::new();
    for i in 0..16u64 {
        let v = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let r = v.rotate_left(7);
        src.push_str(&format!("var m{i} = {r}u64\n"));
    }

    let net: [(usize, usize); 60] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (8, 9),
        (10, 11),
        (12, 13),
        (14, 15),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (8, 10),
        (9, 11),
        (12, 14),
        (13, 15),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
        (8, 12),
        (9, 13),
        (10, 14),
        (11, 15),
        (0, 8),
        (1, 9),
        (2, 10),
        (3, 11),
        (4, 12),
        (5, 13),
        (6, 14),
        (7, 15),
        (5, 10),
        (6, 9),
        (3, 12),
        (13, 14),
        (1, 2),
        (4, 8),
        (7, 11),
        (11, 14),
        (2, 4),
        (5, 8),
        (9, 12),
        (13, 15),
        (3, 8),
        (7, 12),
        (1, 4),
        (9, 13),
        (3, 5),
        (7, 9),
        (11, 13),
        (2, 3),
        (6, 7),
        (10, 11),
        (12, 13),
        (5, 6),
        (9, 10),
        (3, 4),
        (7, 8),
        (11, 12),
    ];
    for (n, (a, b)) in net.iter().enumerate() {
        src.push_str(&format!(
            "if m{a} > m{b} {{ var t{n} = m{a}\nm{a} = m{b}\nm{b} = t{n} }}\n"
        ));
    }
    src.push_str("return m8 as bytes");
    src
}

#[test]
fn median_fitsh_matches_rust_elf_pin() {
    let elf = workload_elf("median.elf");

    let input = [0u8];
    let rust = rust_elf_obs(&elf, &input, 0, 8, 8, 5_000_000);
    let want = Obs::Ok(hex_num("6ef372fe94f82a3c"));
    assert_eq!(rust, want, "rust median pin regressed");
    let fitsh = fitsh_obs(&median_fitsh(), &input, 5_000_000);
    assert_eq!(fitsh, want, "fitsh median diverged from the rust pin");
}

fn hex_num(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn infeasible_kernel_documentation() {
    let reasons = [
        ("uni_v2", "u256"),
        ("uni_v3", "u256"),
        ("curve", "u256"),
        ("aave", "u256"),
        ("bpow", "u256"),
        ("rpow", "u256"),
        ("black_scholes", "u256 fixed-point"),
        ("poseidon", "BN254 field"),
        ("rsa2048", "bignum"),
        ("secp256k1", "bignum EC"),
        ("settle", "u128 arithmetic"),
        (
            "sha256",
            "image cap: 64-round unroll > 16383 B (no arrays in subset)",
        ),
        (
            "keccak",
            "image cap: round unroll > 16383 B (no arrays in subset)",
        ),
    ];
    assert_eq!(reasons.len(), 13);
}

// Same rule as SCORE_SUM_FITSH: the suite's tracked production kernel (the
// old inline copy predated the colour score block).
const HACD200_FITSH: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/vm-tests/tests/fitsh_kernels_hacd200.inc"
));

fn hacd200_single(name: &[u8; 6], vg: &[u8; 10], num: u64) -> Vec<u8> {
    let mut w = name.to_vec();
    w.extend(vg);
    w.extend([0u8; 8]);
    w.extend(num.to_be_bytes());
    w
}

fn hacd200_batch(records: &[([u8; 6], [u8; 10], u32)]) -> Vec<u8> {
    let mut w = (records.len() as u16).to_be_bytes().to_vec();
    for (n, vg, num) in records {
        w.extend(n);
        w.extend(vg);
        w.extend(num.to_be_bytes());
    }
    w
}

#[test]
fn hacd200_fitsh_matches_rust_binary() {
    let root = fullnode_root();
    let kern = root.join("hacd-bench.loc/hacd200kernel");
    let code = std::fs::read(kern.join("image_code.bin")).unwrap_or_default();
    if code.is_empty() {
        eprintln!("skip: hacd200kernel image not built");
        return;
    }

    let rodata = std::fs::read(kern.join("image_rodata.bin")).unwrap_or_default();
    let init = std::fs::read(kern.join("image_init.bin")).unwrap_or_default();
    let cap = SpaceCap::new(0);
    use vm::calc::container::CalcSegment;
    let base = vm::calc::container::CODE_BASE as u32;
    let mut off = (base + code.len() as u32 + 15) & !15;
    let mut segs = vec![CalcSegment::rx(base, code)];
    if !rodata.is_empty() {
        let rl = rodata.len() as u32;
        segs.push(CalcSegment::ro(off, rodata));
        off = (off + rl + 15) & !15;
    }
    if !init.is_empty() {
        let n = init.len() as u32;
        segs.push(CalcSegment::rw(off, init, n));
    }
    let rust_container = vm::calc::pack_container(
        &cap,
        vm::calc::container::CALC_PROFILE_RV64IMC,
        16,
        base,
        4096,
        200 * 2,
        segs,
    )
    .expect("hacd200 packs and verifies");
    let rust_bytes = rust_container.encode().expect("encode");

    let body = HACD200_FITSH.to_string();

    let mut cases: Vec<Vec<u8>> = Vec::new();

    cases.push(hacd200_single(
        b"ABCDEF",
        &[0x01, 0, 0, 0, 0, 0, 0, 0, 0x11, 0x11],
        0,
    ));
    cases.push(hacd200_single(b"WWWWWW", &[0x50; 10], 7777777));
    cases.push(hacd200_single(
        b"ABCABC",
        &[0x00, 0, 9, 9, 9, 9, 9, 9, 9, 9],
        123456,
    ));

    let recs = |n: usize| -> Vec<([u8; 6], [u8; 10], u32)> {
        (0..n)
            .map(|i| {
                let name = [b'A' + (i % 26) as u8, b'W', b'T', b'Y', b'Z', b'N'];
                let vg = [
                    0x30 + i as u8,
                    0x11,
                    0x22,
                    0x33,
                    0x44,
                    0x55,
                    0x66,
                    0x77,
                    0x88,
                    0x99,
                ];
                (name, vg, 1000 * i as u32 + 7)
            })
            .collect()
    };
    for n in [1usize, 2, 5] {
        cases.push(hacd200_batch(&recs(n)));
    }

    for (i, input) in cases.iter().enumerate() {
        let rust = run_bytes(&rust_bytes, input, 50_000_000);
        let fitsh = fitsh_obs(&body, input, 50_000_000);
        assert_eq!(
            fitsh,
            rust,
            "hacd200 fitsh diverged from rust on case {i} (len {})",
            input.len()
        );
    }
}
