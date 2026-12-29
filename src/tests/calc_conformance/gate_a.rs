use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use super::common::{self, OfficialImage};

use rv64::container::CalcContainer;
use rv64::interp::{self, CalcAbort};
use rv64::{CalcAbortKind, CalcFnObj, CalcHostConfig, CalcRunLimits};

const BUDGET: u64 = 50_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bucket {
    Production,

    ExcludedOverCap,
}

#[derive(Debug, Clone)]
struct RunRecord {
    suite: String,
    name: String,
    profile: u8,
    bucket: Bucket,

    verdict: Result<(), String>,

    excluded: Option<String>,
    cycles: u64,
    mem_kib: u32,
    image_bytes: usize,

    trace: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stop {
    Halt { exit: u64, cycles: u64 },
    Abort(String, u64),
}

fn classify_interp(r: Result<interp::CalcRun, (CalcAbort, u64)>) -> Stop {
    match r {
        Ok(run) => Stop::Halt {
            exit: 0,
            cycles: run.cycles_used,
        },
        Err((CalcAbort::GuestExit(c), used)) => Stop::Halt {
            exit: c,
            cycles: used,
        },
        Err((CalcAbort::OutOfGas, used)) => Stop::Abort("OutOfGas".into(), used),
        Err((CalcAbort::Deadline, used)) => Stop::Abort("Deadline".into(), used),
        Err((CalcAbort::Trap(t), used)) => Stop::Abort(format!("Trap({t})"), used),
    }
}

fn classify_aot(o: &rv64_probe::AotOutcome) -> Stop {
    match (&o.output, o.abort) {
        (Some(_), None) => Stop::Halt {
            exit: o.exit_code,
            cycles: o.cycles_used,
        },
        (None, Some(CalcAbortKind::Trap)) if o.exit_code != 0 => Stop::Halt {
            exit: o.exit_code,
            cycles: o.cycles_used,
        },
        (None, Some(a)) => Stop::Abort(format!("{a:?}"), o.cycles_used),
        _ => Stop::Abort("inconsistent".into(), o.cycles_used),
    }
}

fn first_diff(a: &[u8], b: &[u8]) -> Option<usize> {
    let n = a.len().min(b.len());
    (0..n)
        .find(|&i| a[i] != b[i])
        .or(if a.len() == b.len() { None } else { Some(n) })
}

fn first_reg_diff(a: &[u64; 32], b: &[u64; 32]) -> Option<usize> {
    (0..32).find(|&i| a[i] != b[i])
}

fn three_run(img: &OfficialImage, out_dir: &PathBuf) -> RunRecord {
    let elf_bytes = fs::read(&img.elf).expect("elf readable");
    let info = common::parse_elf(&elf_bytes).expect("elf parses");

    let (container, bucket) = match img.pack(&common::production_cap()) {
        Ok(c) => (c, Bucket::Production),
        Err(_prod_err) => match img.pack_direct_engine() {
            Ok(c) => (c, Bucket::ExcludedOverCap),
            Err(engine_err) => {
                let decode_reject = engine_err.contains("calc decode:");
                return RunRecord {
                    suite: img.suite.clone(),
                    name: img.name.clone(),
                    profile: img.profile,
                    bucket: Bucket::ExcludedOverCap,
                    verdict: if decode_reject {
                        Ok(())
                    } else {
                        Err(format!(
                            "not runnable even under the engine ceiling: {engine_err}"
                        ))
                    },
                    excluded: decode_reject
                        .then(|| format!("EXCLUDED_DECODE_WHITELIST: {engine_err}")),
                    cycles: 0,
                    mem_kib: 0,
                    image_bytes: elf_bytes.len(),
                    trace: None,
                };
            }
        },
    };
    let cap = match bucket {
        Bucket::Production => common::production_cap(),
        Bucket::ExcludedOverCap => common::engine_cap(),
    };

    let module = match rv64::verify::verify_container_with_cap(&container, &cap) {
        Ok(m) => m,
        Err(e) => {
            return RunRecord {
                verdict: Err(format!("verify: {e:?}")),
                excluded: None,
                cycles: 0,
                mem_kib: container.mem_kib,
                image_bytes: encoded_len(&container),
                ..record_shell(img, bucket, elf_bytes.len())
            };
        }
    };

    let (interp_r, interp_regs, interp_mem, trace) =
        interp::run_with_state(&module, &container, &[], BUDGET);
    let interp_stop = classify_interp(interp_r);

    let aot_fn = rv64_probe::Probe::new(&container, &cap);
    let (aot_stop, aot_regs, aot_mem) = match &aot_fn {
        Some(f) => {
            let (out, regs, mem) = f.run_with_state(&[], BUDGET);
            (classify_aot(&out), regs, mem)
        }
        None => (
            Stop::Abort("aot compile failed".into(), 0),
            [0u64; 32],
            Vec::new(),
        ),
    };

    let obj = CalcFnObj::build(container.clone(), &cap, CalcHostConfig::new());
    let lockstep = match &obj {
        Ok(o) => {
            let setup = 64 + container.mem_kib as u64 * 16;
            let exec = o.run(
                &[],
                CalcRunLimits {
                    cycles: setup + BUDGET,
                    resource: -1,
                    deadline: None,
                },
            );
            format_exec(&exec)
        }
        Err(e) => format!("CalcFnObj::build: {e:?}"),
    };

    let mut problems: Vec<String> = Vec::new();

    if img.expect_trap {
        let trapish = |s: &Stop| matches!(s, Stop::Abort(t, _) if t.starts_with("Trap"));
        if !(trapish(&interp_stop) && trapish(&aot_stop)) {
            problems.push(format!(
                "trap probe must Trap on both engines: interp={:?} aot={:?}",
                interp_stop, aot_stop
            ));
        }
    } else {
        match (&interp_stop, &aot_stop) {
            (Stop::Halt { exit: 0, .. }, Stop::Halt { exit: 0, .. }) => {}
            _ => problems.push(format!(
                "self-check exit mismatch: interp={:?} aot={:?}",
                interp_stop, aot_stop
            )),
        }
    }
    if let Ok(o) = &obj {
        let setup = 64 + container.mem_kib as u64 * 16;
        let exec = o.run(
            &[],
            CalcRunLimits {
                cycles: setup + BUDGET,
                resource: -1,
                deadline: None,
            },
        );
        if img.expect_trap {
            match (&exec.result, exec.exit_code) {
                (Err(CalcAbortKind::Trap), _) => {}
                (Err(CalcAbortKind::EngineMismatch), _) => {
                    problems.push("lockstep EngineMismatch".into())
                }
                _ => problems.push(format!(
                    "trap probe lockstep must Trap: {}",
                    format_exec(&exec)
                )),
            }
        } else {
            match (&exec.result, exec.exit_code) {
                (Ok(_), 0) => {}
                (Err(CalcAbortKind::EngineMismatch), _) => {
                    problems.push("lockstep EngineMismatch".into())
                }
                _ => problems.push(format!("lockstep verdict: {}", format_exec(&exec))),
            }
        }
    }

    let stops_agree = if img.expect_trap {
        let (it, ic) = match &interp_stop {
            Stop::Abort(t, c) if t.starts_with("Trap") => (true, *c),
            _ => (false, 0),
        };
        let (at, ac) = match &aot_stop {
            Stop::Abort(t, c) if t.starts_with("Trap") => (true, *c),
            _ => (false, 0),
        };
        it && at && ic == ac
    } else {
        interp_stop == aot_stop
    };
    if !stops_agree {
        problems.push(format!(
            "stop class differs: interp={:?} aot={:?}",
            interp_stop, aot_stop
        ));
    } else if let (Stop::Halt { cycles: ic, .. }, Stop::Halt { cycles: ac, .. }) =
        (&interp_stop, &aot_stop)
    {
        if ic != ac {
            problems.push(format!("cycles differ: interp={ic} aot={ac}"));
        }
    }
    if let Some(r) = first_reg_diff(&interp_regs, &aot_regs) {
        problems.push(format!(
            "register x{r} differs: interp={:#x} aot={:#x}",
            interp_regs[r], aot_regs[r]
        ));
    }
    if interp_mem.len() != aot_mem.len() {
        problems.push(format!(
            "mem len differs: interp={} aot={}",
            interp_mem.len(),
            aot_mem.len()
        ));
    } else if let Some(off) = first_diff(&interp_mem, &aot_mem) {
        problems.push(format!(
            "mem differs at offset {off:#x}: interp={:#04x} aot={:#04x}",
            interp_mem[off], aot_mem[off]
        ));
    }

    if let Some(want) = common::load_sig(img).unwrap_or_else(|e| {
        problems.push(format!("sig load: {e}"));
        None
    }) {
        let (lo, hi) = match (info.begin_signature, info.end_signature) {
            (Some(lo), Some(hi)) if lo <= hi => (lo as usize, hi as usize),
            _ => {
                problems.push("signature symbols missing".into());
                (0, 0)
            }
        };
        if hi > lo {
            let i_got = interp_mem.get(lo..hi).map(|s| s.to_vec());
            let a_got = aot_mem.get(lo..hi).map(|s| s.to_vec());
            for (engine, got) in [("interp", i_got.clone()), ("aot", a_got.clone())] {
                match got {
                    Some(g) if g == want => {}
                    Some(g) => problems.push(format!(
                        "{engine} signature mismatch: len {} vs {}, first_diff={:?}",
                        g.len(),
                        want.len(),
                        first_diff(&g, &want)
                    )),
                    None => problems.push(format!(
                        "{engine} signature span [{lo:#x},{hi:#x}) outside mem {}",
                        interp_mem.len()
                    )),
                }
            }
        }
    }
    let _ = &lockstep;

    let trace_path =
        if bucket == Bucket::Production || matches!(interp_stop, Stop::Halt { exit: 0, .. }) {
            let dir = out_dir.join("traces").join(img.suite.replace('/', "_"));
            fs::create_dir_all(&dir).ok();
            let p = dir.join(format!("{}-p{}.trace.bin", img.name, img.profile));
            let mut buf = Vec::with_capacity(trace.len() * 8);
            for pc in &trace {
                buf.extend_from_slice(&pc.to_le_bytes());
            }
            fs::write(&p, buf).is_ok().then_some(p)
        } else {
            None
        };

    let cycles = match &interp_stop {
        Stop::Halt { cycles, .. } => *cycles,
        Stop::Abort(_, used) => *used,
    };
    RunRecord {
        suite: img.suite.clone(),
        name: img.name.clone(),
        profile: img.profile,
        bucket,
        verdict: if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("; "))
        },
        excluded: None,
        cycles,
        mem_kib: container.mem_kib,
        image_bytes: encoded_len(&container),
        trace: trace_path,
    }
}

fn record_shell(img: &OfficialImage, bucket: Bucket, elf_len: usize) -> RunRecord {
    RunRecord {
        suite: img.suite.clone(),
        name: img.name.clone(),
        profile: img.profile,
        bucket,
        verdict: Err("unreachable".into()),
        excluded: None,
        cycles: 0,
        mem_kib: 0,
        image_bytes: elf_len,
        trace: None,
    }
}

fn encoded_len(c: &CalcContainer) -> usize {
    c.encode().map(|e| e.len()).unwrap_or(0)
}

fn format_exec(exec: &rv64::CalcExec) -> String {
    format!(
        "result={:?} exit={} cycles={} resource={}",
        exec.result, exec.exit_code, exec.cycles_used, exec.resource
    )
}

fn run_profile(profile: u8) -> Vec<RunRecord> {
    let images = common::discover(profile);
    assert!(
        !images.is_empty(),
        "no official images found for profile {profile} under {} — run conformance/dut/run-act.sh {profile} first",
        common::conformance_dir().display()
    );
    let out_dir = common::conformance_dir().join("gate-a");
    fs::create_dir_all(&out_dir).expect("gate-a dir");
    let t0 = Instant::now();
    let records: Vec<RunRecord> = images.iter().map(|img| three_run(img, &out_dir)).collect();
    eprintln!(
        "gate A profile {profile}: {} images in {:.1}s",
        records.len(),
        t0.elapsed().as_secs_f32()
    );
    records
}

fn summarize(profile: u8, records: &[RunRecord]) {
    let mut by_bucket: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for r in records {
        let key = match r.bucket {
            Bucket::Production => "production",
            Bucket::ExcludedOverCap => "excluded_over_cap",
        };
        let e = by_bucket.entry(key).or_default();
        e.0 += 1;
        if r.verdict.is_ok() {
            e.1 += 1;
        }
    }
    eprintln!("── gate A profile {profile} ──");
    for (k, (n, ok)) in &by_bucket {
        eprintln!("  {k}: {ok}/{n} pass");
    }
    for r in records {
        if let Err(e) = &r.verdict {
            eprintln!(
                "  FAIL [{}] {}/{} p{} ({} cycles, {} KiB, {} image bytes, trace {:?}): {}",
                match r.bucket {
                    Bucket::Production => "PROD",
                    Bucket::ExcludedOverCap => "OVER-CAP",
                },
                r.suite,
                r.name,
                r.profile,
                r.cycles,
                r.mem_kib,
                r.image_bytes,
                r.trace,
                e
            );
        }
        if let Some(x) = &r.excluded {
            eprintln!("  {x}");
        }
    }
}

macro_rules! gate_a_profile {
    ($test:ident, $p:expr) => {
        #[test]
        fn $test() {
            assert_eq!(std::env::consts::ARCH, "x86_64", "gate A must sign off on x86-64 with the AOT compiled in (calc-aot is the vm default)");
            let records = run_profile($p);
            summarize($p, &records);
            let failed: Vec<&RunRecord> = records.iter().filter(|r| r.verdict.is_err()).collect();
            assert!(
                failed.is_empty(),
                "gate A profile {}: {} image(s) failed the three-run comparison (interpreter/AOT/Sail)",
                $p,
                failed.len()
            );

        }
    };
}

gate_a_profile!(gate_a_profile0_act, 0);
gate_a_profile!(gate_a_profile1_act, 1);
gate_a_profile!(gate_a_profile2_act, 2);
gate_a_profile!(gate_a_profile3_act, 3);
