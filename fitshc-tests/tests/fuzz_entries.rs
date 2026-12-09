//! hard-h10 fuzz lane 2: parser/loader entry specials (plan §H10.2, task B)
//! and the regression-pin table (plan §H10.4, task D).
//!
//! Entries (each ≥ 200 malformed samples per round; brief hard-h10 B):
//! tokenizer number / amount / bytes / address literals, asm text
//! (`bytecode { }` operand side + the standalone assembler), the
//! `debug_flavor` stripper (`as`/`is` type tails with `<`/`<=` … — the
//! historical hang family of docs.loc/fsr/hang.md, enumerated
//! exhaustively), and the `.code` / `.hcf1` / `.elf` loaders (truncation,
//! magic flips, out-of-bounds table inflation).
//!
//! Zero-crash law as in `fuzz_syntax.rs`: Ok or directed error, never a
//! panic, never a hang. Pins run out of process with the 2s kill budget.

mod fuzz_harness;

use fuzz_harness::{
    Finding, ProbeVerdict, Rng, Sample, Verdict, assert_no_findings, corpus_binaries, mutate_bytes,
    probe, run_batch, shrink, tier_iters,
};
use std::path::PathBuf;
use std::time::Duration;

const EXPECTED: &str = "expected: compile/decode Ok OR directed error (non-empty Err); \
                        panic/hang = compiler defect";

// ---------------------------------------------------------------------------
// Entry B1 — tokenizer: number literals (malformed forms)
// ---------------------------------------------------------------------------

#[test]
fn fuzz_entry_tokenizer_numbers_never_crashes() {
    let iters = tier_iters(240);
    let findings = run_batch(
        "entries/tokenizer-numbers",
        iters,
        0xB01_2026_1207,
        |rng, i| {
            let lit = number_monster(rng);
            Sample {
                bytes: wrap_for_tokenizer(rng, &lit).into_bytes(),
                ext: "fitsh",
                note: format!("iter {i} literal={lit:?}"),
            }
        },
        tokenize_exec,
    );
    report_entry("tokenizer-numbers", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

const NUM_PREFIX: &[&str] = &["", "0x", "0X", "0b", "0o", "-", "+", "00"];
const NUM_DIGITS: &[&str] = &[
    "0",
    "1",
    "255",
    "256",
    "99999999999999999999999999999999999999999",
    "18446744073709551616",
    "00001",
];
const NUM_SUFFIX: &[&str] = &[
    "", "u8", "u16", "u32", "u64", "u128", "h0", "h1", "h255", "h256", "h999999", "hac", "mei",
    "_1", "x", "HAC", "e10", "E-2",
];
const NUM_JUNK: &[&str] = &["", ":", ".", "_", "e", "E", "/", ":", ":"];

fn number_monster(rng: &mut Rng) -> String {
    let mut s = format!(
        "{}{}{}",
        rng.pick(NUM_PREFIX),
        rng.pick(NUM_DIGITS),
        rng.pick(NUM_SUFFIX)
    );
    let junk = rng.pick(NUM_JUNK);
    if !junk.is_empty() {
        let at = rng.below(s.len() + 1);
        s.insert_str(at, junk);
    }
    s
}

/// Wrap a literal either bare (tokenizer-only entry) or inside a minimal
/// contract (full context), deterministically.
fn wrap_for_tokenizer(rng: &mut Rng, lit: &str) -> String {
    if rng.below(3) == 0 {
        format!("var x = {lit}\n")
    } else {
        lit.to_string()
    }
}

fn tokenize_exec(sample: &Sample) -> Verdict {
    match vm::lang::Tokenizer::new(&sample.bytes).parse_with_spans() {
        Ok(_) => Verdict::Ok,
        Err(e) => {
            let msg = format!("{e}");
            if msg.trim().is_empty() {
                panic!("directed error carries an empty message");
            }
            Verdict::Directed(msg)
        }
    }
}

// ---------------------------------------------------------------------------
// Entry B2 — tokenizer: amount literals (six units × scale forms × retired
// colon form)
// ---------------------------------------------------------------------------

#[test]
fn fuzz_entry_tokenizer_amounts_never_crashes() {
    let iters = tier_iters(240);
    let findings = run_batch(
        "entries/tokenizer-amounts",
        iters,
        0xB02_2026_1207,
        |rng, i| {
            let lit = amount_monster(rng);
            Sample {
                bytes: wrap_for_tokenizer(rng, &lit).into_bytes(),
                ext: "fitsh",
                note: format!("iter {i} literal={lit:?}"),
            }
        },
        tokenize_exec,
    );
    report_entry("tokenizer-amounts", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

const UNITS: &[&str] = &["hac", "mei", "zhu", "shuo", "ai", "miao"];
const SCALES: &[&str] = &["h0", "h1", "h255", "h256", "h65535", "h65536", "h999999999"];
const AMOUNT_JUNK: &[&str] = &["", ":", ".", "u64", "hac", " ", "1", "-"];

fn amount_monster(rng: &mut Rng) -> String {
    match rng.below(8) {
        // good shape, maybe junk-tailed
        0 | 1 => format!(
            "{}{}{}",
            rng.pick(&["1", "2", "100", "340282366920938463463374607431768211455"]) as &str,
            rng.pick(UNITS),
            rng.pick(AMOUNT_JUNK)
        ),
        // scale-suffix forms
        2 | 3 => format!(
            "{}{}{}",
            rng.pick(&["1", "248", "100"]),
            rng.pick(SCALES),
            rng.pick(AMOUNT_JUNK)
        ),
        // retired colon form and its neighbors
        4 => format!(
            "{}:{}{}",
            rng.pick(&["100", "1", "0"]),
            rng.pick(&["248", "240", "232", "0", ""]),
            rng.pick(AMOUNT_JUNK)
        ),
        // uppercase must be rejected by the tokenizer law
        5 => format!(
            "{}{}",
            rng.pick(&["1", "100"]),
            rng.pick(&["HAC", "MEI", "ZHU", "Hac"])
        ),
        // unit with no digits / digits with no unit
        6 => rng.pick(UNITS).to_string(),
        _ => format!(
            "{}{}{}",
            rng.pick(&["1", "2"]),
            rng.pick(UNITS),
            rng.pick(UNITS)
        ),
    }
}

// ---------------------------------------------------------------------------
// Entry B3 — tokenizer: bytes / address literals
// ---------------------------------------------------------------------------

#[test]
fn fuzz_entry_tokenizer_bytes_addr_never_crashes() {
    let iters = tier_iters(240);
    let findings = run_batch(
        "entries/tokenizer-bytes-addr",
        iters,
        0xB03_2026_1207,
        |rng, i| {
            let (note, bytes) = bytes_addr_monster(rng);
            Sample {
                bytes,
                ext: "fitsh",
                note: format!("iter {i} {note}"),
            }
        },
        tokenize_exec,
    );
    report_entry("tokenizer-bytes-addr", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

fn bytes_addr_monster(rng: &mut Rng) -> (String, Vec<u8>) {
    let verb = if rng.below(2) == 0 { "s" } else { "a" };
    let payload: &[u8] = match rng.below(10) {
        0 => b"aabbcc",                            // valid hex pairs
        1 => b"aab",                               // odd length
        2 => b"zzzz",                              // non-hex
        3 => b"0xaabb",                            // prefix inside
        4 => b"",                                  // empty
        5 => b"\\x41\\x42",                        // escapes
        6 => b"Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9", // address-shaped
        7 => b"\xc3\xa9\xc3\xa9",                  // UTF-8 inside
        8 => &[b'x'; 2048],                        // oversize
        _ => b"a\x00b",                            // NUL inside
    };
    let terminated = rng.below(6) != 0;
    let mut bytes = Vec::new();
    if rng.below(3) == 0 {
        bytes.extend_from_slice(b"var s = ");
    }
    bytes.extend_from_slice(verb.as_bytes());
    bytes.push(b'"');
    bytes.extend_from_slice(payload);
    if terminated {
        bytes.push(b'"');
    }
    (
        format!(
            "{verb}-literal len={} terminated={terminated}",
            payload.len()
        ),
        bytes,
    )
}

// ---------------------------------------------------------------------------
// Entry B4 — asm text: `bytecode { }` operand face + standalone assembler
// ---------------------------------------------------------------------------

#[test]
fn fuzz_entry_asm_text_never_crashes() {
    let seeds = asm_seeds();
    let iters = tier_iters(240);
    let findings = run_batch(
        "entries/asm-text",
        iters,
        0xB04_2026_1207,
        |rng, i| {
            let seed = seeds[rng.below(seeds.len())].clone();
            let text = mutate_asm(rng, &seed);
            Sample::text(text, format!("iter {i} asm seed len={}", seed.len()))
        },
        |sample| {
            let text = sample.as_text_lossy();
            match vm::lang::asm::assemble_ircode(&text) {
                Err(e) => {
                    let msg = format!("{e}");
                    assert!(!msg.trim().is_empty(), "empty assemble error");
                    Verdict::Directed(msg)
                }
                Ok(bytes) => {
                    // Assembled garbage must still disassemble without a
                    // crash (the decode side of the same entry).
                    let _ = vm::lang::asm::disassemble_ircode_asm(&bytes);
                    let _ = vm::lang::asm::format_ircode(&text, vm::lang::asm::AsmFormat::Asm);
                    Verdict::Ok
                }
            }
        },
    );
    report_entry("asm-text", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

/// Real asm text derived from the tracked golden artifacts (one-time, in
/// memory) plus hand asm shapes. Empty when no ircode function exists in
/// the seeds — the hand shapes then carry the entry alone.
fn asm_seeds() -> Vec<String> {
    let mut out = vec![
        "NIL RET".to_string(),
        "NIL\nRET".to_string(),
        "PUSH1 0x01 RET".to_string(),
    ];
    for (name, path) in corpus_binaries() {
        if !name.ends_with(".code") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok((sto, _)) = <vm::contract::ContractSto as field::Decode>::decode(&bytes) else {
            continue;
        };
        for f in sto.userfuncs.as_list() {
            let ir = f.code_stuff.data.to_vec();
            if !matches!(
                f.code_stuff
                    .parse_conf()
                    .map(|c: vm::CodeConf| c.code_type()),
                Ok(vm::CodeType::IRNode)
            ) {
                continue;
            }
            if let Ok(text) = vm::lang::asm::disassemble_ircode_asm(&ir) {
                out.push(text);
            }
            break;
        }
    }
    out
}

const ASM_OPS: &[&str] = &["NIL", "RET", "PUSH1", "ADD", "JMPL", "BRL", "ZZZ", "nop"];

fn mutate_asm(rng: &mut Rng, seed: &str) -> String {
    let toks = fuzz_harness::lexish(seed);
    let mut out: Vec<String> = toks;
    match rng.below(6) {
        0 => {
            let at = rng.below(out.len() + 1);
            out.insert(at, rng.pick(ASM_OPS).to_string());
        }
        1 => {
            if !out.is_empty() {
                let at = rng.below(out.len());
                out[at] = rng.pick(ASM_OPS).to_string();
            }
        }
        2 => {
            if !out.is_empty() {
                let at = rng.below(out.len());
                out.remove(at);
            }
        }
        3 => {
            let at = rng.below(out.len() + 1);
            out.insert(at, rng.pick(fuzz_harness::TOKEN_ALPHABET).to_string());
        }
        4 => {
            // raw garbage line
            out.push(
                rng.pick(&["{", "}", "0x", "99999", "\"\"", "-1"])
                    .to_string(),
            );
        }
        _ => {
            if out.len() >= 2 {
                let a = rng.below(out.len());
                let b = rng.below(out.len());
                out.swap(a, b);
            }
        }
    }
    let mut s = out.join(" ");
    if s.len() > 4096 {
        s.truncate(4096);
    }
    s
}

// ---------------------------------------------------------------------------
// Entry B5 — debug_flavor stripper: the hang.md family, enumerated
// exhaustively (types × verbs × ops × follow-ups = 640 ≥ 200)
// ---------------------------------------------------------------------------

#[test]
fn fuzz_entry_debug_flavor_stripper_hangforms_never_hang() {
    // 10 types × 2 verbs × 8 ops × 4 follow-ups = 640 exhaustive combos.
    const TYPES: &[&str] = &[
        "u8",
        "u16",
        "u32",
        "u64",
        "u128",
        "bool",
        "bytes",
        "address",
        "list<u64>",
        "map<u64, u64>",
    ];
    const VERBS: &[&str] = &["as", "is"];
    const OPS: &[&str] = &["<", "<=", ">", ">=", "==", "!=", "<<", ">>"];
    const FOLLOW: &[&str] = &[
        // the hang-critical successor: a statement whose scan hits `)`
        "\nvar y = g()\nassert y > 0",
        "\nreturn 0",
        "", // EOF right after the comparison
        "\nvar z = g() as u64",
    ];

    let mut samples: Vec<(String, String)> = Vec::new(); // (note, text)
    for ty in TYPES {
        for verb in VERBS {
            for op in OPS {
                for follow in FOLLOW {
                    let text = format!(
                        "pragma fitsh 1.0.0\ncontract H {{\n    function f() {{\n\
                         \x20        assert 1 {verb} {ty} {op} 2{follow}\n    }}\n\
                         \x20   function g() -> u64 {{ return 7 }}\n}}\n"
                    );
                    samples.push((format!("{verb} {ty} {op} follow={:?}", follow.trim()), text));
                }
            }
        }
    }
    assert!(
        samples.len() >= 200,
        "stripper enumeration shrank below the brief floor: {}",
        samples.len()
    );

    let iters = tier_iters(samples.len());
    let findings = run_batch(
        "entries/stripper-hangforms",
        iters,
        0xB05_2026_1207,
        |rng, i| {
            // Deterministic enumeration: --full covers the whole 640 set by
            // index (modulo for the 6400 full-tier round); the reduced tier
            // samples a deterministic rng spread of the space.
            let idx = if iters >= samples.len() {
                i % samples.len()
            } else {
                rng.below(samples.len())
            };
            let (note, text) = &samples[idx];
            Sample::text(text.clone(), format!("iter {i} combo {idx}: {note}"))
        },
        |sample| {
            let src = sample.as_text_lossy();
            match vm::fitshc::compile_with_rv64im_flavor_at(None, &src, &[], &[], &[], true, &[]) {
                Ok(_) => Verdict::Ok,
                Err(e) => {
                    let msg = format!("{e}");
                    if msg.trim().is_empty() {
                        panic!("directed error carries an empty message");
                    }
                    Verdict::Directed(msg)
                }
            }
        },
    );
    report_entry("stripper-hangforms", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

// ---------------------------------------------------------------------------
// Entry B6/B7/B8 — `.code` / `.hcf1` / `.elf` loaders (truncation, magic
// flips, out-of-bounds table inflation)
// ---------------------------------------------------------------------------

#[test]
fn fuzz_entry_code_loader_never_crashes() {
    let (iters, findings) = loader_entry(
        "entries/decode-code",
        0xB06_2026_1207,
        ".code",
        "decode-code",
    );
    report_entry("decode-code", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

#[test]
fn fuzz_entry_hcf1_loader_never_crashes() {
    let (iters, findings) = loader_entry(
        "entries/decode-hcf1",
        0xB07_2026_1207,
        ".hcf1",
        "decode-hcf1",
    );
    report_entry("decode-hcf1", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

#[test]
fn fuzz_entry_elf_loader_never_crashes() {
    let (iters, findings) = loader_entry("entries/pack-elf", 0xB08_2026_1207, ".elf", "pack-elf");
    report_entry("pack-elf", iters, &findings);
    assert_no_findings(&findings, EXPECTED);
}

fn loader_entry(label: &str, seed: u64, ext: &str, mode: &str) -> (usize, Vec<Finding>) {
    let seeds: Vec<(String, Vec<u8>)> = corpus_binaries()
        .into_iter()
        .filter(|(name, _)| name.ends_with(ext))
        .map(|(name, path)| {
            let bytes = std::fs::read(&path).unwrap_or_default();
            (name, bytes)
        })
        .collect();
    assert!(
        !seeds.is_empty(),
        "no tracked binary seeds for ext {ext} — loader entry cannot run"
    );
    let iters = tier_iters(240);
    let dir = fuzz_harness::scratch_root();
    let _ = std::fs::create_dir_all(&dir);
    let findings = run_batch(
        label,
        iters,
        seed,
        |rng, i| {
            let (name, bytes) = &seeds[rng.below(seeds.len())];
            let mutated = mutate_bytes(rng, bytes);
            Sample::binary(
                mutated,
                ext_trim(ext),
                format!("iter {i} mutate seed={name}"),
            )
        },
        |sample| match mode {
            "decode-code" => {
                let r = <vm::contract::ContractSto as field::Decode>::decode(&sample.bytes);
                finish_decode(r)
            }
            "decode-hcf1" => {
                let r = vm::calc::container::CalcContainer::decode(&sample.bytes);
                finish_decode(r)
            }
            // pack-elf: file-based entry, write the mutated bytes first.
            _ => {
                let path = dir.join(format!("elf-sample-{}.bin", std::process::id()));
                std::fs::write(&path, &sample.bytes).expect("write elf scratch sample");
                let r = fitshc::resolve::pack_elf_file(
                    &path,
                    &fitshc::resolve::ElfDefaults::default(),
                    &vm::calc::SpaceCap::default(),
                );
                let _ = std::fs::remove_file(&path);
                match r {
                    Ok(_) => Verdict::Ok,
                    Err(e) => {
                        let msg = e;
                        assert!(!msg.trim().is_empty(), "empty pack-elf error");
                        Verdict::Directed(msg)
                    }
                }
            }
        },
    );
    (iters, findings)
}

fn ext_trim(ext: &str) -> &'static str {
    match ext {
        ".code" => "code",
        ".hcf1" => "hcf1",
        _ => "bin",
    }
}

fn finish_decode<T, E: std::fmt::Display>(r: Result<(T, usize), E>) -> Verdict {
    match r {
        Ok(_) => Verdict::Ok,
        Err(e) => {
            let msg = format!("{e}");
            if msg.trim().is_empty() {
                panic!("directed error carries an empty message");
            }
            Verdict::Directed(msg)
        }
    }
}

// ---------------------------------------------------------------------------
// Task D — the regression-pin table (every fixture under
// tests/fixtures/fuzz-regressions/), driven OUT OF PROCESS with the 2s
// hard budget. Each pin is a permanent regression nail.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Expect {
    /// Ok or Directed — the anti-hang law (hang family pins).
    Terminate,
    /// The documented directed-error law (retired/overflow forms).
    Directed,
}

struct Pin {
    file: &'static str,
    mode: &'static str,
    expect: Expect,
    why: &'static str,
}

const PINS: &[Pin] = &[
    Pin {
        file: "001-as-scalar-lt-hangform.fitsh",
        mode: "compile",
        expect: Expect::Terminate,
        why: "fsr/hang.md minimal repro: `as u64 <` + `)` successor used to \
              zero-advance the stripper scan loop",
    },
    Pin {
        file: "002-is-scalar-lt-hangform.fitsh",
        mode: "compile",
        expect: Expect::Terminate,
        why: "fsr/hang.md is-branch family: `is u64` followed by comparison \
              shapes (old code hung here too)",
    },
    Pin {
        file: "003-stmt-paren-extent-guard.fitsh",
        mode: "compile",
        expect: Expect::Directed,
        why: "`)` at statement position must hit the zero-advance guard rail \
              (directed error), never a hang",
    },
    Pin {
        file: "004-as-le-hangform.fitsh",
        mode: "compile",
        expect: Expect::Terminate,
        why: "`as u64 <=` comparison tail (brief: `<=` forms enumerated)",
    },
    Pin {
        file: "005-amount-retired-colon.fitsh",
        mode: "compile",
        expect: Expect::Directed,
        why: "retired amount form `100:248` — tokenizer law: directed error \
              naming the unit-suffix form",
    },
    Pin {
        file: "006-bytecode-garbage.fitsh",
        mode: "compile",
        expect: Expect::Directed,
        why: "garbage `bytecode { }` operands — directed error, not a panic",
    },
    Pin {
        file: "007-amount-unit-overflow.fitsh",
        mode: "compile",
        expect: Expect::Directed,
        why: "`1h256` scale out of range — directed error",
    },
    Pin {
        file: "008-tokenizer-number-monster.fitsh",
        mode: "compile",
        expect: Expect::Terminate,
        why: "number monsters (`0x` bare, 34-digit zero-padded) — tokenizer \
              terminates with Ok or directed error",
    },
    Pin {
        file: "009-code-magicflip.code",
        mode: "decode-code",
        expect: Expect::Directed,
        why: "`.code` loader: flipped magic byte — directed decode error",
    },
    Pin {
        file: "010-hcf1-truncated.hcf1",
        mode: "decode-hcf1",
        expect: Expect::Directed,
        why: "`.hcf1` loader: truncation mid-table — directed decode error",
    },
    Pin {
        file: "011-contract-body-eof-collect-panic.fitsh",
        mode: "compile",
        expect: Expect::Directed,
        why: "DEF-h10-1 (FIXED, hard/b5): unterminated contract body with \
              no inner statement used to panic the struct pre-scan \
              (vm/src/fitshc/collect.rs scan_unit_structs inverted the \
              `[open + 1..end - 1]` body slice — 'slice index starts at N \
              but ends at N-1', a bare panic, SIGABRT-class); the pre-scan \
              now only scans a body that actually closed and the parser \
              answers the located 'unexpected EOF ... never closed' error",
    },
];

#[test]
fn regression_pins_terminate_with_directed_results() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fuzz-regressions");
    let mut failures = String::new();
    for pin in PINS {
        let path = dir.join(pin.file);
        assert!(
            path.is_file(),
            "pin fixture missing: {} (the table and the directory must stay \
             in lockstep — see fixtures/fuzz-regressions/README.md)",
            path.display()
        );
        let verdict = probe(pin.mode, &path, Duration::from_secs(2));
        let ok = match (pin.expect, &verdict) {
            (Expect::Terminate, ProbeVerdict::Ok) | (Expect::Terminate, ProbeVerdict::Directed) => {
                true
            }
            (Expect::Directed, ProbeVerdict::Directed) => true,
            _ => false,
        };
        if !ok {
            failures.push_str(&format!(
                "- pin {} ({}): expected {:?}, got {:?}\n    why: {}\n    source: {}\n",
                pin.file,
                pin.mode,
                pin.expect,
                verdict,
                pin.why,
                std::fs::read_to_string(&path).unwrap_or_default()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "regression pins regressed (CONVENTIONS §2.9: timeout/hang = defect, \
         never skip):\n{failures}"
    );
    println!(
        "fuzz-h10 [regression-pins] pins={} all-2s-clean",
        PINS.len()
    );
}

// The expected-red pin block (plan §H15.5: every fix must have a
// was-red-now-green nail) is retired with its defect: the single entry
// (`011-contract-body-eof-collect-panic.fitsh`, DEF-h10-1) moved into the
// green PINS table above when hard/b5 fixed the struct pre-scan panic
// (fullnode side, hard/b5 branch — the collect.rs unclosed-body guard).

// ---------------------------------------------------------------------------
// Task D tooling self-test — the shrinker used to produce new pins runs on
// every green round so it cannot rot before the first real crash.
// ---------------------------------------------------------------------------

#[test]
fn shrinker_minimizes_a_reproduction() {
    let src = "pragma fitsh 1.0.0\ncontract Q {\n    function a() { }\n\
               \x20   function zz() { }\n\
               \x20   function b() { var zzmarker = 1 }\n}\n";
    let prop = |s: &str| s.contains("zzmarker");
    let out = shrink(prop, src);
    assert!(
        out.contains("zzmarker"),
        "shrink lost the reproducing property: {out:?}"
    );
    assert!(
        out.len() <= 16,
        "shrinker failed to minimize (kept {} bytes): {out:?}",
        out.len()
    );
}

// ---------------------------------------------------------------------------

fn report_entry(name: &str, iters: usize, findings: &[Finding]) {
    let tier = if fuzz_harness::full_tier() {
        "full"
    } else {
        "reduced"
    };
    println!(
        "fuzz-h10 [{name}] tier={tier} iters={iters} crashes={}",
        findings.len()
    );
    if !findings.is_empty() {
        for f in findings.iter().take(10) {
            println!(
                "fuzz-h10 finding {} sample {} note={} panic={}",
                f.label,
                f.sample_path.display(),
                f.note,
                f.detail
            );
        }
    }
}
