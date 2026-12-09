//! hard-h10 fuzz lane 1: syntax mutation fuzz (plan §H10.1, task A) and
//! structured roundtrip fuzz (plan §H10.3, task C).
//!
//! Zero-crash law: every sample either compiles or returns a directed
//! error — panic or hang is a defect (DEFECTS section of the lane log,
//! never fixed here). The in-process batch carries the throughput; the
//! hang watchdog (`fuzz_harness`) enforces the 2s hard budget per sample
//! in-process and every pinned regression sample is re-driven out of
//! process with a 2s kill timeout (`fuzz_entries.rs`).
//!
//! Tiers: reduced default (1400 mutation + 600 structured iterations) is
//! what this suite runs under a 7-lane-concurrent machine; `--full` or
//! `FITSHC_FUZZ_FULL=1` selects the plan-default 20k round for the
//! orchestrator's nightly gate.

mod fuzz_harness;

use fuzz_harness::{
    Finding, Rng, Sample, Verdict, assert_no_findings, corpus_sources, mutate_text, probe,
    run_batch, tier_iters,
};
use std::time::Duration;

/// The zero-crash law, stated for failure messages (CONVENTIONS §2.8).
const EXPECTED: &str = "expected: compile Ok OR directed error (non-empty Err); \
                        panic/hang = compiler defect";

// ---------------------------------------------------------------------------
// Task A — syntax mutation fuzz over the committed corpus
// ---------------------------------------------------------------------------

#[test]
fn fuzz_syntax_mutation_is_never_a_crash() {
    let corpus = corpus_sources();
    assert!(
        corpus.len() >= 40,
        "corpus seed pool unexpectedly small: {} files",
        corpus.len()
    );
    let iters = tier_iters(1400);
    let mode = "compile";
    let findings: Vec<Finding> = run_batch(
        "fuzz_syntax/mutation",
        iters,
        0xA10_2026_1207,
        |rng, i| {
            let (seed_name, seed) = &corpus[rng.below(corpus.len())];
            let extra = corpus[rng.below(corpus.len())].1.as_str();
            let text = mutate_text(rng, seed, Some(extra));
            Sample::text(text, format!("iter {i} mutate seed={seed_name}"))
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
    report("fuzz_syntax_mutation", mode, iters, corpus.len(), &findings);
    assert_no_findings(&findings, EXPECTED);
}

// ---------------------------------------------------------------------------
// Task C — structured fuzz: generated-legal sources, compile + decompile/
// recompile roundtrip (the plan's degraded three-step face; the test-track
// run face stays with the L3 suites).
// ---------------------------------------------------------------------------

#[test]
fn fuzz_syntax_structured_compiles_and_roundtrips() {
    let iters = tier_iters(600);
    let mode = "compile";
    let findings: Vec<Finding> = run_batch(
        "fuzz_syntax/structured",
        iters,
        0xC31_2026_1207,
        |rng, i| {
            let text = generate_legal_unit(rng);
            Sample::text(text, format!("iter {i} structured"))
        },
        |sample| {
            let src = sample.as_text_lossy();
            let out =
                vm::fitshc::compile_with_rv64im_flavor_at(None, &src, &[], &[], &[], true, &[])
                    .unwrap_or_else(|e| {
                        panic!(
                            "generated-legal source failed to compile (generator bug, \
                     NOT a compiler defect): {e}\n--- source ---\n{src}"
                        )
                    });
            for (flavor, output) in [
                ("debug", out.debug.clone()),
                ("release", out.release.clone()),
            ] {
                let sto = output.0.into_sto();
                for f in sto.userfuncs.as_list() {
                    let ir = f.code_stuff.data.to_vec();
                    let is_ir = matches!(
                        f.code_stuff
                            .parse_conf()
                            .map(|c: vm::CodeConf| c.code_type()),
                        Ok(vm::CodeType::IRNode)
                    );
                    if !is_ir {
                        continue;
                    }
                    let text = vm::lang::asm::disassemble_ircode_asm(&ir).unwrap_or_else(|e| {
                        panic!(
                            "{flavor} ircode failed to disassemble: {e}\n\
                             bytes.len={} first={:?}",
                            ir.len(),
                            ir.first()
                        )
                    });
                    let back =
                        vm::lang::asm::assemble_ircode_as(&text, vm::lang::asm::AsmFormat::Asm)
                            .unwrap_or_else(|e| {
                                panic!("{flavor} disassembly failed to re-assemble: {e}\n{text}")
                            });
                    assert_eq!(
                        back, ir,
                        "{flavor} decompile/recompile roundtrip drifted\n{text}"
                    );
                    let again = vm::lang::asm::disassemble_ircode_asm(&back)
                        .unwrap_or_else(|e| panic!("{flavor} re-disassemble failed: {e}"));
                    assert_eq!(again, text, "{flavor} disassembly is not idempotent");
                }
            }
            Verdict::Ok
        },
    );
    report("fuzz_syntax_structured", mode, iters, 0, &findings);
    assert_no_findings(
        &findings,
        "expected: generated-legal units compile, \
         disassemble, reassemble byte-identical, and re-disassemble identical",
    );
}

// ---------------------------------------------------------------------------
// Structured generator (fixed-seed legal subset; H10.3)
// ---------------------------------------------------------------------------

const UINTS: &[&str] = &["u8", "u16", "u32", "u64", "u128"];
const CMP: &[&str] = &["==", "!=", "<", ">", "<=", ">="];

/// Generates a small legal compilation unit: pragma + contract with a
/// `function inline` splice helper, one per-width scalar function, scalar
/// math, control flow and container passthroughs. Deterministic under
/// `rng`; every construct mirrors corpus-verified law.
fn generate_legal_unit(rng: &mut Rng) -> String {
    let mut s = String::from("pragma fitsh 1.0.0\ncontract Gen {\n");

    // 1. typed splice helper: one width per generated unit, called from the
    //    width function below (splice = `function inline`, plan H6 face).
    let ty = rng.pick(UINTS);
    s.push_str(&format!(
        "function inline dbl(x: {ty}) -> {ty} {{ return x + x }}\n"
    ));

    // 2. width function: typed arithmetic, widening cast, comparison.
    let cmp = rng.pick(CMP);
    s.push_str(&format!(
        "function sub(x: {ty}) -> {ty} {{\n\
         var t = dbl(x)\n\
         var w = x as u128\n\
         var c = t {cmp} 1\n\
         if c {{ t = t + 1 }} else {{ t = t - 1 }}\n\
         return t\n\
         }}\n"
    ));

    // 3. container passthroughs (internal; exact-container law typed).
    // Containers stay FLAT: `list<T>`/`map<K,V>` element types must be
    // scalars or value-form structs (plan §3.6 D9 — nested containers are
    // a directed error, the mutation lane covers that face).
    s.push_str("function take(l: list<u64>) -> u64 { return 0 }\n");
    if rng.below(2) == 0 {
        s.push_str("function takem(m: map<u64, u64>) -> u64 { return 0 }\n");
    }

    // 4. main: control flow over u64 with bool and list params.
    s.push_str(
        "function external main(a: u64, b: bool, l: list<u64>) -> u64 {\n\
         var v = a + 1\n",
    );
    if rng.below(2) == 0 {
        s.push_str("if b { v = v + 1 } else { v = v - 1 }\n");
    } else {
        s.push_str("if b { v = v + 1 }\n");
    }
    if rng.below(3) == 0 {
        // bounded at the source level; we never run it (compile face only)
        s.push_str("while v > 2 { v = v - 1 }\n");
    }
    if rng.below(2) == 0 {
        s.push_str("assert v == v\n");
    }
    if rng.below(2) == 0 {
        s.push_str("require 1, b || v > 0\n");
    }
    if rng.below(4) == 0 {
        s.push_str("var amt = 1hac\n");
    }
    s.push_str("var n = take(l)\nreturn v + n\n}\n}\n");
    s
}

// ---------------------------------------------------------------------------
// Shared reporting — every lane run records its actual execution volume
// (brief: the reduced-tier numbers land in the progress log).
// ---------------------------------------------------------------------------

fn report(name: &str, mode: &str, iters: usize, seeds: usize, findings: &[Finding]) {
    let tier = if fuzz_harness::full_tier() {
        "full(20k)"
    } else {
        "reduced"
    };
    println!(
        "fuzz-h10 [{name}] tier={tier} iters={iters} seeds={seeds} mode={mode} \
         crashes={}",
        findings.len()
    );
    if !findings.is_empty() {
        // Phase 2: re-verify every dynamic finding out of process with the
        // hard 2s budget so the defect ticket carries a deterministic
        // reproduction (panic vs hang evidence).
        for f in findings.iter().take(10) {
            let v = probe(mode, &f.sample_path, Duration::from_secs(2));
            println!(
                "fuzz-h10 re-verify {} sample {} -> {:?}",
                f.label,
                f.sample_path.display(),
                v
            );
        }
    }
}
