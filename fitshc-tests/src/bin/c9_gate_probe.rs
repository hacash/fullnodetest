//! `c9-gate-probe` — the per-unit worker of the C9 corpus gates (plan C9
//! task 7.3 shape-invariant test / 7.4 differential-equivalence test).
//!
//! The test driver (`tests/c9_gates.rs`) spawns ONE probe process per corpus
//! unit under a timeout: a unit that hangs at compile time (the known hang
//! family on main) only costs its own process — the test itself can never
//! hang. The probe prints exactly one JSON record on stdout and exits 0; a
//! non-zero exit (panic, kill) is the driver's signal.
//!
//! What one probe run does for a unit (file):
//! 1. compile the unit the way `fitshc build` does, per (flavor, guard level)
//!    configuration, and take the relocation table from the same pass;
//! 2. shape sweep (7.3): every typed value slot, every encoding-band sample,
//!    a single-slot burn — the masked instruction stream must be unchanged;
//!    every refused slot (untyped / reference in a non-burnable function /
//!    never referenced / family gate closed) must be refused by the burn for
//!    ANY value;
//! 3. differential (7.4): burn vs full recompile with the same bindings,
//!    byte for byte, per configuration — combined bindings per encoding band
//!    plus one single-slot pass per slot on band-edge refusal. The burn
//!    artifact's `.code` is compared against the recompile's, and the
//!    recompile's relocation table must carry the template's structure
//!    (targets / region names / jump counts / coefficients — the
//!    binding-independent emission-side face of build.json);
//! 4. dependency sources (plan task 6): constants whose folded node changes
//!    when a slot is bound are excluded from the differential (burning A
//!    leaves `const B = A + 1` unchanged) — identified empirically per slot,
//!    counted and listed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use field::{Address, Encode};
use fitshc::BuildConfig;
use fitshc::burn_gates::{BurnUnit, compile_burn_unit};
use fitshc::fitshcfg::{self, TomlFlavor};
use fitshc::resolve::ElfDefaults;
use serde_json::{Value, json};
use vm::ValueTy;
use vm::fitshc::burn::{
    BurnRejection, BurnRejectionKind, BurnReport, FuncBurnEntry, SlotRefusal, burn_contract,
    burn_contract_with_family_gate, check_value_binding, const_slot_burnability,
    encode_const_region, resolve_func_codes,
};
use vm::fitshc::compiler::BurnRelocation;
use vm::fitshc::state::ConstOverride;
use vm::lang::syntax::GuardLevel;
use vm::{decode_bytecode, is_burnable_jump};

const ALL_GUARDS: [GuardLevel; 4] = [
    GuardLevel::L0,
    GuardLevel::L1,
    GuardLevel::L2,
    GuardLevel::L3,
];

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct Opts {
    file: PathBuf,
    /// Exercise the address / bool / bytes families as if the family gate
    /// were open (the certification sweep behind the switch decision).
    eval_family_gate: bool,
    /// Which (flavor, guard) configurations to run.
    configs: Configs,
    /// `auto` (strict build, simulation fallback) | `strict` | `sim`.
    mode: &'static str,
    /// Compile + statistics only (no burn).
    scan_only: bool,
    /// Phase marker file for the driver's timeout attribution.
    progress: Option<PathBuf>,
}

enum Configs {
    /// Both flavors x all guard levels.
    Full,
    /// Release + L2 only.
    Base,
    /// Exactly one configuration (`--flavor` / `--guard`).
    One { debug: bool, guard: GuardLevel },
}

fn parse_guard(s: &str) -> Result<GuardLevel, String> {
    match s {
        "0" | "L0" => Ok(GuardLevel::L0),
        "1" | "L1" => Ok(GuardLevel::L1),
        "2" | "L2" => Ok(GuardLevel::L2),
        "3" | "L3" => Ok(GuardLevel::L3),
        other => Err(format!("unknown guard level '{other}' (0-3 | L0-L3)")),
    }
}

fn parse_opts() -> Result<Opts, String> {
    let mut file = None;
    let mut eval_family_gate = false;
    let mut configs = Configs::Full;
    let mut mode = "auto";
    let mut scan_only = false;
    let mut progress = None;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--eval-family-gate" => eval_family_gate = true,
            "--configs" => {
                i += 1;
                configs = match args.get(i).map(String::as_str) {
                    Some("full") => Configs::Full,
                    Some("base") => Configs::Base,
                    Some("one") => Configs::One {
                        debug: false,
                        guard: GuardLevel::L2,
                    },
                    _ => return Err("--configs full|base|one".into()),
                };
            }
            "--flavor" => {
                i += 1;
                let debug = match args.get(i).map(String::as_str) {
                    Some("debug") => true,
                    Some("release") => false,
                    _ => return Err("--flavor debug|release".into()),
                };
                match configs {
                    Configs::One { guard, .. } => configs = Configs::One { debug, guard },
                    _ => return Err("--flavor needs --configs one".into()),
                }
            }
            "--guard" => {
                i += 1;
                let guard = parse_guard(args.get(i).map(String::as_str).unwrap_or(""))?;
                match configs {
                    Configs::One { debug, .. } => configs = Configs::One { debug, guard },
                    _ => return Err("--guard needs --configs one".into()),
                }
            }
            "--mode" => {
                i += 1;
                mode = match args.get(i).map(String::as_str) {
                    Some("auto") => "auto",
                    Some("strict") => "strict",
                    Some("sim") => "sim",
                    _ => return Err("--mode auto|strict|sim".into()),
                };
            }
            "--scan-only" => scan_only = true,
            "--progress" => {
                i += 1;
                progress = args.get(i).map(PathBuf::from);
            }
            other if other.starts_with("--") => return Err(format!("unknown flag {other}")),
            other => file = Some(PathBuf::from(other)),
        }
        i += 1;
    }
    Ok(Opts {
        file: file.ok_or("usage: c9-gate-probe <file.fitsh> [--configs full|base|one] [--flavor debug|release] [--guard L0-L3] [--mode auto|strict|sim] [--scan-only] [--eval-family-gate] [--progress <path>]")?,
        eval_family_gate,
        configs,
        mode,
        scan_only,
        progress,
    })
}

fn main() {
    let opts: &'static Opts = Box::leak(Box::new(match parse_opts() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("c9-gate-probe: {e}");
            std::process::exit(2);
        }
    }));
    let record = run(opts);
    println!(
        "{}",
        serde_json::to_string_pretty(&record).unwrap_or_default()
    );
}

fn phase(opts: &Opts, name: &str) {
    if let Some(p) = &opts.progress {
        let _ = std::fs::write(p, name);
    }
}

fn trunc(s: String) -> String {
    if s.len() > 600 {
        format!("{}…(truncated)", &s[..600])
    } else {
        s
    }
}

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

struct Ctx<'a> {
    opts: &'a Opts,
    source: String,
    /// `kernel name -> pinned .hcf1`, set after the first compile resolved
    /// kernels (see `BurnUnit::pin_kernels`).
    pinned: BTreeMap<String, PathBuf>,
    scratch: PathBuf,
    /// `strict` | `sim` — the lane the unit compiled on.
    sim: bool,
    /// Serialized file-level const nodes of the template compile (the
    /// dependency-source detection baseline; D-G6).
    template_consts: BTreeMap<String, Vec<u8>>,
}

impl Drop for Ctx<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

/// A gate failure with enough context to reproduce it.
fn fail(out: &mut Vec<Value>, kind: &str, detail: Value) {
    out.push(json!({ "kind": kind, "detail": detail }));
}

/// BuildConfig assembled the way `fitshc build` assembles it.
fn cfg_for(ctx: &Ctx, debug_flavor: bool, guard: GuardLevel) -> Result<BuildConfig, String> {
    let flavor = if debug_flavor {
        TomlFlavor::Debug
    } else {
        TomlFlavor::Release
    };
    let fcfg = fitshcfg::load_for_entry_flavor(&ctx.opts.file, flavor)?;
    let require_as_assert = fcfg.build_require_as_assert.unwrap_or(false);
    let assert_lines = fcfg.build_assert_as_require_line.unwrap_or(debug_flavor);
    if assert_lines && require_as_assert {
        return Err("require_as_assert and assert_as_require_line are mutually exclusive".into());
    }
    Ok(BuildConfig {
        overrides: ctx.pinned.clone(),
        body_overrides: fitshcfg::merge_bodies(BTreeMap::new(), &fcfg.body),
        // fullnode@84ae5017 API alignment (aud-ftfix): the retired
        // use_cache/emit_artifacts/artifact_dir fields are gone; the probe
        // keeps its hermetic, no-prebuild semantics via no_cache + the
        // neutral defaults below (no prebuilt preference, no pre-probed
        // toolchain, fresh in-command reuse map).
        prefer_artifacts: false,
        toolchain_versions: None,
        kernel_reuse: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        strict: fcfg.toolchain_strict.unwrap_or(false),
        elf_defaults: ElfDefaults::default(),
        cache_root: None,
        no_cache: true,
        sim_addrlist: false,
        rustc_pin: fcfg.rustc.clone(),
        header_check: false,
        assert_lines,
        guard_level: guard,
        require_as_assert,
        debug_flavor,
        addr_overrides: fitshcfg::merge_addrs(BTreeMap::new(), &fcfg.addr),
        const_overrides: fitshcfg::const_scalar_overrides(&fcfg)?,
        // C9 wire-B: template-compile switch for value-less typed consts —
        // the corpus gates keep it OFF (every user-facing entry does): the
        // corpus templates carry the same "unbound value-less const is an
        // error" law `fitshc build` enforces.
        placeholder_missing_consts: false,
        src_map: fcfg.src.clone(),
        header_paths: fcfg.header_paths.clone(),
    })
}

/// Compile the unit on the configured lane (`auto` = strict first, then the
/// T6 simulation path with deterministic placeholder addresses).
fn compile(ctx: &Ctx, cfg: &BuildConfig) -> Result<(BurnUnit, bool), String> {
    let strict = || -> Result<(BurnUnit, bool), String> {
        phase(ctx.opts, "compile:strict");
        compile_burn_unit(&ctx.source, &ctx.opts.file, cfg, false).map(|u| (u, false))
    };
    let sim = || -> Result<(BurnUnit, bool), String> {
        phase(ctx.opts, "compile:sim");
        compile_burn_unit(&ctx.source, &ctx.opts.file, cfg, true).map(|u| (u, true))
    };
    match ctx.opts.mode {
        "strict" => strict(),
        "sim" => sim(),
        _ => match strict() {
            Ok(ok) => Ok(ok),
            Err(strict_err) => sim().map_err(|sim_err| {
                format!("strict: {}\nsim: {}", trunc(strict_err), trunc(sim_err))
            }),
        },
    }
}

/// Recompile the unit with `bindings` layered over the fitsh.toml `[const]`
/// layer (a binding wins by name) — the compiler's own override chain.
fn recompile(
    ctx: &Ctx,
    cfg: &BuildConfig,
    bindings: &[(String, ConstOverride)],
) -> Result<BurnUnit, String> {
    let mut cfg = cfg.clone();
    let mut overs: BTreeMap<String, ConstOverride> = cfg.const_overrides.iter().cloned().collect();
    for (name, value) in bindings {
        overs.insert(name.clone(), value.clone());
    }
    cfg.const_overrides = overs.into_iter().collect();
    phase(ctx.opts, "recompile");
    compile_burn_unit(&ctx.source, &ctx.opts.file, &cfg, ctx.sim)
}

// ---------------------------------------------------------------------------
// Encoding-band sample tables (plan C9 task 7.3: 0–3, 4–255, 256–65535,
// larger, type maximum)
// ---------------------------------------------------------------------------

/// One sample: `(band, value)`.
type Sample = (u8, ConstOverride);

fn uint_max(ty: ValueTy) -> Option<u128> {
    match ty {
        ValueTy::U8 => Some(u8::MAX as u128),
        ValueTy::U16 => Some(u16::MAX as u128),
        ValueTy::U32 => Some(u32::MAX as u128),
        ValueTy::U64 => Some(u64::MAX as u128),
        ValueTy::U128 => Some(u128::MAX),
        _ => None,
    }
}

/// The band samples of one declared type, BEFORE the compat gate: every
/// representative that lies inside the type's own range (so a sample that is
/// later refused is refused by an `as T` face, never by the declared width).
fn raw_samples(ty: ValueTy) -> Vec<Sample> {
    match ty {
        t @ (ValueTy::U8 | ValueTy::U16 | ValueTy::U32 | ValueTy::U64 | ValueTy::U128) => {
            let max = uint_max(t).expect("uint");
            let mut out: Vec<Sample> = Vec::new();
            for (band, lo, hi) in [
                (0u8, 0u128, 3u128),
                (1, 4, 255),
                (2, 256, 65535),
                (3, 65536, u32::MAX as u128),
                (4, 1 << 32, u64::MAX as u128),
                (5, 1 << 64, 1 << 96),
            ] {
                if lo <= max {
                    out.push((band, ConstOverride::Int(lo)));
                }
                if hi <= max {
                    out.push((band, ConstOverride::Int(hi)));
                }
            }
            out.push((5, ConstOverride::Int(max)));
            out
        }
        ValueTy::Bool => vec![
            (0, ConstOverride::Bool(false)),
            (1, ConstOverride::Bool(true)),
        ],
        ValueTy::Bytes => vec![
            (0, ConstOverride::Bytes(Vec::new())),
            (1, ConstOverride::Bytes(vec![0xa5])),
            (1, ConstOverride::Bytes(vec![0x5a; 255])),
            (2, ConstOverride::Bytes(vec![0x0d; 256])),
            (2, ConstOverride::Bytes(vec![0x0d; 300])),
        ],
        ValueTy::Address => {
            let corpus = Address::from_readable("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9")
                .expect("corpus address");
            let mut ph = [0u8; Address::SIZE];
            ph[0] = Address::VERSION_CONTRACT;
            vec![
                (0, ConstOverride::Address(Address::from(ph))),
                (0, ConstOverride::Address(corpus)),
                (
                    0,
                    ConstOverride::Address(Address::from([0xff; Address::SIZE])),
                ),
            ]
        }
        _ => Vec::new(),
    }
}

/// Cross-cluster faces the binding grammar admits (`[const] X = <address>`
/// on a `bytes` slot, `0x..` bytes on an `address` slot): the burn must
/// either refuse them or land on the recompile — whichever the compat law
/// says, the two sides must agree.
fn cross_samples(ty: ValueTy) -> Vec<Sample> {
    let mut ph = [0u8; Address::SIZE];
    ph[0] = Address::VERSION_CONTRACT;
    ph[20] = 7;
    match ty {
        ValueTy::Bytes => vec![(0, ConstOverride::Address(Address::from(ph)))],
        ValueTy::Address => vec![
            (0, ConstOverride::Bytes(ph.to_vec())),
            (0, ConstOverride::Bytes(vec![0x01; Address::SIZE])),
        ],
        _ => Vec::new(),
    }
}

/// Any value at all — the refusal sweep of a non-burnable slot.
fn probe_values() -> Vec<ConstOverride> {
    let mut ph = [0u8; Address::SIZE];
    ph[0] = Address::VERSION_CONTRACT;
    vec![
        ConstOverride::Int(0),
        ConstOverride::Int(7),
        ConstOverride::Int(300),
        ConstOverride::Int(1 << 100),
        ConstOverride::Bool(true),
        ConstOverride::Bool(false),
        ConstOverride::Bytes(Vec::new()),
        ConstOverride::Bytes(vec![0xaa; 5]),
        ConstOverride::Address(Address::from(ph)),
    ]
}

/// The minimal compat-legal probe value of a declared type (dependency-source
/// detection needs one binding the compiler certainly accepts).
fn minimal_value(ty: Option<ValueTy>) -> ConstOverride {
    match ty {
        Some(ValueTy::Bool) => ConstOverride::Bool(false),
        Some(ValueTy::Bytes) => ConstOverride::Bytes(Vec::new()),
        Some(ValueTy::Address) => {
            let mut ph = [0u8; Address::SIZE];
            ph[0] = Address::VERSION_CONTRACT;
            ConstOverride::Address(Address::from(ph))
        }
        _ => ConstOverride::Int(0),
    }
}

// ---------------------------------------------------------------------------
// Shape invariant (plan C9 task 7.3)
// ---------------------------------------------------------------------------

/// `mask(code, regions)`: the decoded instruction stream with every region
/// collapsed to one `REGION(name)` token and every whitelisted jump reduced
/// to its opcode (displacement dropped). Region boundaries must land on
/// decoded instruction boundaries in BOTH directions.
fn mask(code: &[u8], regions: &[(u16, u16, &str)]) -> Result<Vec<String>, String> {
    let insts = decode_bytecode(code).map_err(|e| format!("decode: {}", e.msg))?;
    let mut out = Vec::new();
    let mut ri = 0usize;
    let mut i = 0usize;
    while i < insts.len() {
        let inst = &insts[i];
        if ri < regions.len() && inst.offset == regions[ri].0 as usize {
            let end = regions[ri].1 as usize;
            let mut j = i;
            while j < insts.len() && insts[j].offset < end {
                j += 1;
            }
            match insts.get(j) {
                Some(next) if next.offset == end => {}
                None if end == code.len() => {}
                _ => {
                    return Err(format!(
                        "region {} [{}..{}) end is not on an instruction boundary (code len {})",
                        regions[ri].2,
                        regions[ri].0,
                        end,
                        code.len()
                    ));
                }
            }
            out.push(format!("REGION({})", regions[ri].2));
            ri += 1;
            i = j;
            continue;
        }
        if is_burnable_jump(inst.op) {
            out.push(format!("{:?}", inst.op));
        } else {
            out.push(format!("{:?} {}", inst.op, hex::encode(&inst.imm)));
        }
        i += 1;
    }
    if ri != regions.len() {
        return Err(format!(
            "region {} [{}..{}) start is not on an instruction boundary",
            regions[ri].2, regions[ri].0, regions[ri].1
        ));
    }
    Ok(out)
}

/// The payloads of one function entry under a binding set: the new encoding
/// for a bound region, the template bytes for the rest.
fn payloads<'a>(
    codes: &[u8],
    entry: &FuncBurnEntry,
    encodings: &'a BTreeMap<String, Vec<u8>>,
) -> Vec<Vec<u8>> {
    entry
        .regions
        .iter()
        .map(|r| match encodings.get(&r.name) {
            Some(b) => b.clone(),
            None => codes[r.start as usize..r.end as usize].to_vec(),
        })
        .collect()
}

/// Region positions after the splice (`shift` accumulates the length deltas).
fn new_regions(entry: &FuncBurnEntry, payloads: &[Vec<u8>]) -> Vec<(u16, u16, String)> {
    let mut shift: i64 = 0;
    let mut out = Vec::with_capacity(entry.regions.len());
    for (r, p) in entry.regions.iter().zip(payloads.iter()) {
        let start = r.start as i64 + shift;
        let end = start + p.len() as i64;
        shift += p.len() as i64 - (r.end as i64 - r.start as i64);
        out.push((start as u16, end as u16, r.name.clone()));
    }
    out
}

/// Shape invariant + payload placement for every table entry of one burn.
/// Returns the number of functions checked.
fn shape_check(
    rel: &BurnRelocation,
    report: &BurnReport,
    encodings: &BTreeMap<String, Vec<u8>>,
    failures: &mut Vec<Value>,
    where_: &str,
) -> usize {
    let template = &rel.template.sto;
    let mut checked = 0usize;
    for entry in &rel.template.funcs {
        let Some((t_codes, _)) = resolve_func_codes(template, &entry.target) else {
            fail(
                failures,
                "shape",
                json!({ "where": where_, "target": format!("{:?}", entry.target), "msg": "template target unresolved" }),
            );
            continue;
        };
        let Some((b_codes, _)) = resolve_func_codes(&report.sto, &entry.target) else {
            fail(
                failures,
                "shape",
                json!({ "where": where_, "target": format!("{:?}", entry.target), "msg": "burned target unresolved" }),
            );
            continue;
        };
        let pays = payloads(t_codes, entry, encodings);
        // The byte-identity assertion is only sound for a function with NO
        // bound region at all (the burn must not touch it). A bound region
        // whose re-encoding happens to equal the template length still
        // changes bytes legitimately (bool flip, address swap, same-band
        // int) — it goes through the splice path below.
        let bound_here = entry
            .regions
            .iter()
            .any(|r| encodings.contains_key(&r.name));
        if !bound_here {
            if t_codes != b_codes {
                fail(
                    failures,
                    "shape",
                    json!({ "where": where_, "target": format!("{:?}", entry.target), "msg": "unbound function changed" }),
                );
            }
            continue;
        }
        checked += 1;
        let nr = new_regions(entry, &pays);
        for ((s, e, name), p) in nr.iter().zip(pays.iter()) {
            if b_codes.get(*s as usize..*e as usize) != Some(p.as_slice()) {
                fail(
                    failures,
                    "shape",
                    json!({ "where": where_, "target": format!("{:?}", entry.target), "region": name, "msg": "burned bytes at the computed region position differ from the expected encoding", "at": [s, e] }),
                );
            }
        }
        let old: Vec<(u16, u16, &str)> = entry
            .regions
            .iter()
            .map(|r| (r.start, r.end, r.name.as_str()))
            .collect();
        let nr_ref: Vec<(u16, u16, &str)> =
            nr.iter().map(|(s, e, n)| (*s, *e, n.as_str())).collect();
        let m_t = mask(t_codes, &old);
        let m_b = mask(b_codes, &nr_ref);
        match (m_t, m_b) {
            (Ok(a), Ok(b)) => {
                if a != b {
                    let at = a
                        .iter()
                        .zip(&b)
                        .position(|(x, y)| x != y)
                        .unwrap_or(a.len().min(b.len()));
                    fail(
                        failures,
                        "shape",
                        json!({
                            "where": where_, "target": format!("{:?}", entry.target),
                            "msg": "masked instruction stream changed",
                            "first_divergence": at,
                            "template": a.iter().skip(at.saturating_sub(3)).take(8).collect::<Vec<_>>(),
                            "burned": b.iter().skip(at.saturating_sub(3)).take(8).collect::<Vec<_>>(),
                        }),
                    );
                }
            }
            (a, b) => fail(
                failures,
                "shape",
                json!({ "where": where_, "target": format!("{:?}", entry.target), "msg": "mask failed", "template": format!("{a:?}"), "burned": format!("{b:?}") }),
            ),
        }
    }
    checked
}

/// One burn through the official entry (`eval_only` slots through the
/// family-gate seam).
fn burn(
    rel: &BurnRelocation,
    bindings: &[(String, ConstOverride)],
    eval_only: bool,
) -> Result<BurnReport, BurnRejection> {
    if eval_only {
        burn_contract_with_family_gate(&rel.template, bindings, &[], true)
    } else {
        burn_contract(&rel.template, bindings, &[])
    }
}

fn encodings_of(
    rel: &BurnRelocation,
    bindings: &[(String, ConstOverride)],
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut out = BTreeMap::new();
    for (name, value) in bindings {
        let info = rel
            .template
            .consts
            .iter()
            .find(|c| &c.name == name)
            .ok_or_else(|| format!("binding names no slot {name}"))?;
        let ty = info
            .declared_ty
            .ok_or_else(|| format!("slot {name} untyped"))?;
        out.insert(
            name.clone(),
            encode_const_region(name, value, ty)
                .map_err(|e| format!("encode {name}: {}", e.message))?,
        );
    }
    Ok(out)
}

/// Burn + shape for one binding set. `Ok(None)` = the burn refused (kind
/// returned to the caller for bookkeeping); never a gate failure by itself.
fn burn_and_shape(
    rel: &BurnRelocation,
    bindings: &[(String, ConstOverride)],
    eval_only: bool,
    failures: &mut Vec<Value>,
    where_: &str,
) -> Option<BurnReport> {
    match burn(rel, bindings, eval_only) {
        Ok(report) => {
            if let Ok(enc) = encodings_of(rel, bindings) {
                shape_check(rel, &report, &enc, failures, where_);
            }
            Some(report)
        }
        Err(_) => None,
    }
}

/// The binding-independent face of the recompile's relocation table must
/// equal the template's: per-function targets, region name sequences, jump
/// counts, per-jump sign coefficients, the slot list with its declared
/// types, the address-slot list and the size cap. Displacements and region
/// lengths legitimately track the bound values — everything the
/// coefficients are made of does not (the coefficient law is pure geometry).
/// This is the `build.json` `burn_relocation` byproduct face of the plan's
/// task-7.4 differential, up to the fields that are functions of the already
/// compared `.code` bytes.
fn table_structure_check(
    template_rel: &BurnRelocation,
    recompiled_rel: &BurnRelocation,
    failures: &mut Vec<Value>,
    where_: &str,
) {
    let (t, r) = (&template_rel.template, &recompiled_rel.template);
    if t.funcs.len() != r.funcs.len() {
        fail(
            failures,
            "table",
            json!({ "where": where_, "msg": "function entry count changed after recompile", "template": t.funcs.len(), "recompiled": r.funcs.len() }),
        );
        return;
    }
    for (tf, rf) in t.funcs.iter().zip(&r.funcs) {
        if format!("{:?}", tf.target) != format!("{:?}", rf.target) {
            fail(
                failures,
                "table",
                json!({ "where": where_, "msg": "function target changed after recompile", "template": format!("{:?}", tf.target), "recompiled": format!("{:?}", rf.target) }),
            );
            continue;
        }
        let tn: Vec<&str> = tf.regions.iter().map(|x| x.name.as_str()).collect();
        let rn: Vec<&str> = rf.regions.iter().map(|x| x.name.as_str()).collect();
        if tn != rn {
            fail(
                failures,
                "table",
                json!({ "where": where_, "target": format!("{:?}", tf.target), "msg": "region name sequence changed after recompile", "template": tn, "recompiled": rn }),
            );
        }
        if tf.jumps.len() != rf.jumps.len() {
            fail(
                failures,
                "table",
                json!({ "where": where_, "target": format!("{:?}", tf.target), "msg": "jump count changed after recompile", "template": tf.jumps.len(), "recompiled": rf.jumps.len() }),
            );
        } else {
            for (tj, rj) in tf.jumps.iter().zip(&rf.jumps) {
                if tj.coefs != rj.coefs {
                    fail(
                        failures,
                        "table",
                        json!({ "where": where_, "target": format!("{:?}", tf.target), "msg": "jump coefficients changed after recompile (geometry is value-independent)", "template": tj.coefs, "recompiled": rj.coefs }),
                    );
                }
            }
        }
    }
    let tn: Vec<(String, Option<String>)> = t
        .consts
        .iter()
        .map(|c| {
            (
                c.name.clone(),
                c.declared_ty.map(|ty| ty.name().to_string()),
            )
        })
        .collect();
    let rn: Vec<(String, Option<String>)> = r
        .consts
        .iter()
        .map(|c| {
            (
                c.name.clone(),
                c.declared_ty.map(|ty| ty.name().to_string()),
            )
        })
        .collect();
    if tn != rn {
        fail(
            failures,
            "table",
            json!({ "where": where_, "msg": "const slot list or declared types changed after recompile", "template": tn, "recompiled": rn }),
        );
    }
    let ta: Vec<String> = t
        .addrs
        .iter()
        .map(|a| format!("{:?}/{}:{}", a.table, a.name, a.index))
        .collect();
    let ra: Vec<String> = r
        .addrs
        .iter()
        .map(|a| format!("{:?}/{}:{}", a.table, a.name, a.index))
        .collect();
    if ta != ra {
        fail(
            failures,
            "table",
            json!({ "where": where_, "msg": "address slot list changed after recompile", "template": ta, "recompiled": ra }),
        );
    }
    if t.function_size != r.function_size {
        fail(
            failures,
            "table",
            json!({ "where": where_, "msg": "function size cap changed after recompile" }),
        );
    }
}

// ---------------------------------------------------------------------------
// The gate
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SlotPlan {
    name: String,
    ty: Option<ValueTy>,
    /// Burnable through the official verdict.
    official: bool,
    /// Refused by the official verdict, exercised under `--eval-family-gate`.
    eval_only: bool,
    refusal: String,
    /// `(band, value)` samples that pass the compat gate.
    samples: Vec<Sample>,
    /// Samples the compat gate refused.
    refused_samples: Vec<Sample>,
    regions: usize,
    as_cast: Vec<String>,
    immediate_face: bool,
    /// Sample directions observed on this slot: shrink / grow / equal.
    directions: BTreeSet<String>,
}

/// Byte length of the slot's template regions (all regions of one constant
/// carry the same encoding).
fn template_len(rel: &BurnRelocation, name: &str) -> Option<usize> {
    rel.template
        .funcs
        .iter()
        .flat_map(|f| f.regions.iter())
        .find(|r| r.name == name)
        .map(|r| (r.end - r.start) as usize)
}

fn plan_slots(
    rel: &BurnRelocation,
    eval_family_gate: bool,
    immediate_faces: &[String],
) -> Vec<SlotPlan> {
    let mut out = Vec::new();
    for s in &rel.slots {
        let info = rel
            .template
            .consts
            .iter()
            .find(|c| c.name == s.name)
            .expect("slot report names a const");
        let official = const_slot_burnability(info);
        let (is_official, eval_only, refusal) = match &official {
            Ok(()) => (true, false, String::new()),
            Err(SlotRefusal::FamilyGateClosed { .. }) if eval_family_gate => {
                (false, true, format!("{:?}", official.unwrap_err()))
            }
            Err(r) => (false, false, format!("{r:?}")),
        };
        let mut samples = Vec::new();
        let mut refused_samples = Vec::new();
        if (is_official || eval_only)
            && let Some(ty) = info.declared_ty
        {
            let mut raw = raw_samples(ty);
            raw.extend(cross_samples(ty));
            for smp in raw {
                if check_value_binding(info, &smp.1).is_ok() {
                    samples.push(smp);
                } else {
                    refused_samples.push(smp);
                }
            }
        }
        out.push(SlotPlan {
            name: s.name.clone(),
            ty: s.declared_ty,
            official: is_official,
            eval_only,
            refusal,
            samples,
            refused_samples,
            regions: s.regions,
            // upstream SlotBurnReport dropped `as_cast_tys` (b763451e
            // burn-report slimming); the probe JSON key stays for schema
            // stability and is always empty until a successor face returns.
            as_cast: Vec::new(),
            immediate_face: immediate_faces.iter().any(|n| n == &s.name),
            directions: BTreeSet::new(),
        });
    }
    out
}

fn override_label(v: &ConstOverride) -> String {
    match v {
        ConstOverride::Bool(b) => format!("bool:{b}"),
        ConstOverride::Int(n) => format!("int:{n}"),
        ConstOverride::Address(a) => format!("address:{}", a.to_readable()),
        ConstOverride::Bytes(b) => format!("bytes:{}", hex::encode(b)),
    }
}

fn rejection_label(e: &BurnRejection) -> String {
    format!("{:?}", e.kind)
}

/// One configuration pass. Returns the per-slot outcomes.
fn gate_config(
    ctx: &Ctx,
    cfg: &BuildConfig,
    rel: &BurnRelocation,
    plans: &mut [SlotPlan],
    dep_sources: &BTreeSet<String>,
    is_base: bool,
    counts: &mut Counts,
    failures: &mut Vec<Value>,
) {
    let flavor = if cfg.debug_flavor { "debug" } else { "release" };
    let where_ = format!("{flavor}/{}", cfg.guard_level.name());
    let probes = probe_values();

    // 1. Refusal sweep: every non-burnable slot refuses ANY value.
    for p in plans.iter() {
        if p.official || p.eval_only {
            continue;
        }
        for v in &probes {
            let res = burn_contract(&rel.template, &[(p.name.clone(), v.clone())], &[]);
            counts.refusal_assertions += 1;
            match res {
                Err(e) if e.kind == BurnRejectionKind::NotBurnableSlot => {}
                Err(e) => fail(
                    failures,
                    "law",
                    json!({ "where": where_, "slot": p.name, "msg": format!("non-burnable slot refused with the wrong kind: {}", rejection_label(&e)), "value": override_label(v) }),
                ),
                Ok(_) => fail(
                    failures,
                    "law",
                    json!({ "where": where_, "slot": p.name, "msg": "non-burnable slot accepted a binding", "value": override_label(v) }),
                ),
            }
        }
    }

    if ctx.opts.scan_only {
        return;
    }

    // 2. Shape sweep: every eligible slot x every compat-passing sample.
    for pi in 0..plans.len() {
        let (eligible, name, ty, eval_only) = {
            let p = &plans[pi];
            (p.official || p.eval_only, p.name.clone(), p.ty, p.eval_only)
        };
        if !eligible {
            continue;
        }
        let tlen = template_len(rel, &name);
        let samples = plans[pi].samples.clone();
        for (_band, v) in samples {
            let bindings = vec![(name.clone(), v.clone())];
            let before = failures.len();
            if let Some(_report) = burn_and_shape(rel, &bindings, eval_only, failures, &where_) {
                counts.shape_checks += 1;
                if failures.len() == before
                    && let Some(t) = tlen
                {
                    let elen = encode_const_region(&name, &v, ty.unwrap_or(ValueTy::U64))
                        .map(|b| b.len())
                        .unwrap_or(t);
                    let dir = if elen < t {
                        "shrink"
                    } else if elen > t {
                        "grow"
                    } else {
                        "equal"
                    };
                    plans[pi].directions.insert(dir.to_string());
                }
            } else {
                counts.shape_refusals += 1;
            }
        }
    }

    // 3. Differential: combined bindings per encoding band. Dependency
    //    sources stay out (plan task 6: burning A leaves `const B = A + 1`
    //    folded, so no recompile can match that burn).
    let eligible = |p: &SlotPlan| (p.official || p.eval_only) && !dep_sources.contains(&p.name);
    let max_bands = plans
        .iter()
        .filter(|p| eligible(p))
        .map(|p| {
            p.samples
                .iter()
                .map(|s| s.0)
                .max()
                .map(|b| b as usize + 1)
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0);
    for band in 0..max_bands {
        // even bands take the band's LOW edge, odd bands its HIGH edge; the
        // base configuration runs both edges of every band.
        let picks: &[bool] = if is_base {
            &[false, true]
        } else {
            &[band % 2 == 1]
        };
        for high in picks {
            let bindings: Vec<(String, ConstOverride)> = plans
                .iter()
                .filter(|p| eligible(p))
                .filter_map(|p| {
                    let in_band: Vec<&ConstOverride> = p
                        .samples
                        .iter()
                        .filter(|s| s.0 as usize == band)
                        .map(|s| &s.1)
                        .collect();
                    if in_band.is_empty() {
                        return None;
                    }
                    Some((
                        p.name.clone(),
                        in_band[if *high { in_band.len() - 1 } else { 0 }].clone(),
                    ))
                })
                .collect();
            if bindings.is_empty() {
                continue;
            }
            let eval_only = plans
                .iter()
                .any(|p| p.eval_only && bindings.iter().any(|(n, _)| n == &p.name));
            let names: Vec<&str> = bindings.iter().map(|(n, _)| n.as_str()).collect();
            let label = format!("{where_} band {band} ({})", names.join(","));
            match burn_and_shape(rel, &bindings, eval_only, failures, &label) {
                Some(report) => {
                    differential(
                        ctx, cfg, &report, &bindings, &names, &label, counts, failures, false, rel,
                    );
                }
                None => {
                    // Combined growth may legitimately leave the i16 range or
                    // the function-size cap: retry the band one slot at a time.
                    counts.combined_refusals += 1;
                    for (name, value) in &bindings {
                        let single = vec![(name.clone(), value.clone())];
                        let ev = plans.iter().any(|p| p.eval_only && &p.name == name);
                        if let Some(report) = burn_and_shape(
                            rel,
                            &single,
                            ev,
                            failures,
                            &format!("{where_} single {name}"),
                        ) {
                            differential(
                                ctx,
                                cfg,
                                &report,
                                &single,
                                &[name.as_str()],
                                &format!("{where_} single {name}"),
                                counts,
                                failures,
                                true,
                                rel,
                            );
                        } else {
                            counts.single_refusals += 1;
                        }
                    }
                }
            }
        }
    }

    // 4. Cross-law check (base configuration only): a sample the compat gate
    //    refused for the declared width must be refused by the compiler too.
    if is_base {
        for p in plans.iter() {
            if !(p.official || p.eval_only) {
                continue;
            }
            let info = rel
                .template
                .consts
                .iter()
                .find(|c| c.name == p.name)
                .expect("slot");
            let mut checked = 0;
            for (_, v) in &p.refused_samples {
                let value = match v {
                    ConstOverride::Bool(b) => vm::Value::Bool(*b),
                    ConstOverride::Int(n) => vm::Value::U128(*n),
                    ConstOverride::Address(a) => vm::Value::Address(*a),
                    ConstOverride::Bytes(b) => vm::Value::Bytes(b.clone()),
                };
                let Some(ty) = info.declared_ty else { continue };
                if vm::lang::check_const_value_same_cluster(&value, ty).is_ok() {
                    continue; // refused by an `as T` face — the compiler accepts it
                }
                if checked >= 2 {
                    break;
                }
                checked += 1;
                match recompile(ctx, cfg, &[(p.name.clone(), v.clone())]) {
                    Err(_) => counts.cross_law_checks += 1,
                    Ok(_) => fail(
                        failures,
                        "law",
                        json!({ "where": where_, "slot": p.name, "msg": "compat refused a value the compiler accepts", "value": override_label(v) }),
                    ),
                }
            }
        }
    }
}

/// Burn vs full recompile, byte for byte (`.code` face), plus the
/// binding-independent relocation-table face.
fn differential(
    ctx: &Ctx,
    cfg: &BuildConfig,
    report: &BurnReport,
    bindings: &[(String, ConstOverride)],
    names: &[&str],
    label: &str,
    counts: &mut Counts,
    fail_out: &mut Vec<Value>,
    single: bool,
    template_rel: &BurnRelocation,
) {
    let re = match recompile(ctx, cfg, bindings) {
        Ok(u) => u,
        Err(e) => {
            fail(
                fail_out,
                "diff",
                json!({ "where": label, "msg": "recompile failed on a binding the burn accepted", "error": trunc(e) }),
            );
            counts.diff_failures += 1;
            return;
        }
    };
    if report.sto.encode() == re.bytes {
        counts.diff_passes += 1;
        counts.diff_slots += names.len();
        if single {
            counts.single_passes += 1;
        }
    } else {
        fail(
            fail_out,
            "diff",
            json!({ "where": label, "bindings": bindings.iter().map(|(n, v)| format!("{n}={}", override_label(v))).collect::<Vec<_>>() }),
        );
        counts.diff_failures += 1;
    }
    if let Some(rrel) = &re.relocation {
        table_structure_check(template_rel, rrel, fail_out, label);
    } else {
        fail(
            fail_out,
            "table",
            json!({ "where": label, "msg": "recompile produced no relocation table" }),
        );
    }
}

// ---------------------------------------------------------------------------
// Dependency sources (plan C9 task 6, D-G6)
// ---------------------------------------------------------------------------

/// A slot is a dependency source when binding it changes the folded node of
/// ANOTHER file-level const (`const B = A + 1`): compile-time folding makes
/// the burn-vs-recompile comparison impossible for such slots, and the plan
/// exempts them from the differential. Identified empirically: one recompile
/// per distinct probe value per eligible slot, consts compared by serialized
/// node bytes (two values per slot so a binding that happens to equal the
/// template's current value cannot hide a dependency).
fn dep_sources_of(
    ctx: &Ctx,
    cfg: &BuildConfig,
    plans: &[SlotPlan],
) -> (BTreeSet<String>, Vec<(String, String)>) {
    let mut dep = BTreeSet::new();
    let mut unknown = Vec::new();
    for p in plans {
        if !(p.official || p.eval_only) {
            continue;
        }
        let mut values: Vec<ConstOverride> = Vec::new();
        if let Some((_, v)) = p.samples.first() {
            values.push(v.clone());
        }
        if let Some((_, v)) = p.samples.last() {
            if p.samples.len() > 1 && Some(v) != p.samples.first().map(|(_, v0)| v0) {
                values.push(v.clone());
            }
        }
        if values.is_empty() {
            values.push(minimal_value(p.ty));
        }
        for value in values {
            let re = match recompile(ctx, cfg, &[(p.name.clone(), value)]) {
                Ok(u) => u,
                Err(e) => {
                    unknown.push((p.name.clone(), trunc(e)));
                    break;
                }
            };
            let re_consts: BTreeMap<String, Vec<u8>> = re.consts.iter().cloned().collect();
            for (n, tbytes) in &ctx.template_consts {
                if *n == p.name {
                    continue;
                }
                if re_consts.get(n) != Some(tbytes) {
                    dep.insert(p.name.clone());
                }
            }
            for n in re_consts.keys() {
                if !ctx.template_consts.contains_key(n) {
                    dep.insert(p.name.clone());
                }
            }
        }
    }
    (dep, unknown)
}

// ---------------------------------------------------------------------------
// Counts + record
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Counts {
    refusal_assertions: usize,
    shape_checks: usize,
    shape_refusals: usize,
    combined_refusals: usize,
    single_refusals: usize,
    single_passes: usize,
    diff_passes: usize,
    diff_failures: usize,
    diff_slots: usize,
    cross_law_checks: usize,
}

impl Counts {
    fn to_json(&self) -> Value {
        json!({
            "refusal_assertions": self.refusal_assertions,
            "shape_checks": self.shape_checks,
            "shape_refusals": self.shape_refusals,
            "combined_refusals": self.combined_refusals,
            "single_refusals": self.single_refusals,
            "single_passes": self.single_passes,
            "diff_passes": self.diff_passes,
            "diff_failures": self.diff_failures,
            "diff_slots": self.diff_slots,
            "cross_law_checks": self.cross_law_checks,
        })
    }
    fn add(&mut self, o: &Counts) {
        self.refusal_assertions += o.refusal_assertions;
        self.shape_checks += o.shape_checks;
        self.shape_refusals += o.shape_refusals;
        self.combined_refusals += o.combined_refusals;
        self.single_refusals += o.single_refusals;
        self.single_passes += o.single_passes;
        self.diff_passes += o.diff_passes;
        self.diff_failures += o.diff_failures;
        self.diff_slots += o.diff_slots;
        self.cross_law_checks += o.cross_law_checks;
    }
}

struct CfgSpec {
    debug: bool,
    guard: GuardLevel,
}

fn cfg_specs(opts: &Opts) -> Vec<CfgSpec> {
    match &opts.configs {
        Configs::Full => ALL_GUARDS
            .iter()
            .flat_map(|g| [(true, *g), (false, *g)])
            .map(|(debug, guard)| CfgSpec { debug, guard })
            .collect(),
        Configs::Base => vec![CfgSpec {
            debug: false,
            guard: GuardLevel::L2,
        }],
        Configs::One { debug, guard } => vec![CfgSpec {
            debug: *debug,
            guard: *guard,
        }],
    }
}

// ---------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------

fn run(opts: &Opts) -> Value {
    let source = match std::fs::read_to_string(&opts.file) {
        Ok(s) => s,
        Err(e) => {
            return json!({ "file": opts.file.display().to_string(), "outcome": "read_error", "error": e.to_string() });
        }
    };
    let scratch = std::env::temp_dir().join(format!(
        "c9g-probe-{}-{}",
        std::process::id(),
        opts.file
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    ));
    let mut ctx = Ctx {
        opts,
        source,
        pinned: BTreeMap::new(),
        scratch,
        sim: false,
        template_consts: BTreeMap::new(),
    };

    let specs = cfg_specs(opts);

    // Phase 1: the base configuration's template compile. Slot verdicts and
    // the dependency-source baseline come from it; every later configuration
    // compiles its own template (flavor / guard change the bytecode, so the
    // table must come from the same pass it gates).
    let spec0 = &specs[0];
    let cfg0 = match cfg_for(&ctx, spec0.debug, spec0.guard) {
        Ok(c) => c,
        Err(e) => {
            return json!({ "file": opts.file.display().to_string(), "outcome": "config_error", "error": trunc(e) });
        }
    };
    phase(opts, "compile:template");
    let (unit0, sim) = match compile(&ctx, &cfg0) {
        Ok(ok) => ok,
        Err(e) => {
            // A deploy/test harness with no inline contract or lockscript is
            // not a unit (the defi `.test.fitsh` shells), and neither is an
            // include fragment (golden's `inc/*.fitsh`: pure function bodies
            // with no unit-level declaration at all). Count it, skip it.
            if e.contains("no contract or lockscript to emit")
                || e.contains("expected a contract or lockscript declaration")
            {
                return json!({
                    "file": opts.file.display().to_string(),
                    "outcome": "no_units",
                    "reason": "not a unit: deploy/test harness or include fragment (no contract/lockscript declared in-file)",
                });
            }
            return json!({ "file": opts.file.display().to_string(), "outcome": "compile_error", "error": trunc(e) });
        }
    };
    ctx.sim = sim;
    // Pin the kernels the first compile resolved so every later compile
    // injects byte-identical images instead of rebuilding rust sources.
    if !unit0.kernels.is_empty() {
        if let Err(e) = unit0.pin_kernels(&ctx.scratch) {
            return json!({ "file": opts.file.display().to_string(), "outcome": "kernel_pin_error", "error": trunc(e) });
        }
        for (name, _) in &unit0.kernels {
            ctx.pinned
                .insert(name.clone(), ctx.scratch.join(format!("{name}.hcf1")));
        }
    }
    let Some(rel0) = &unit0.relocation else {
        // Lockscript principal: its relocation table is a wire-B deliverable
        // (plan task 8-c). The gate interface (BurnUnit.address / bytes) is
        // in place; this unit is counted, not gated.
        return json!({
            "file": opts.file.display().to_string(),
            "outcome": "skipped_lockscript",
            "principal": unit0.principal.name(),
            "units_order": unit0.units_order.iter().map(|u| u.name()).collect::<Vec<_>>(),
            "address": unit0.address,
            "reason": "lockscript relocation table lands with wire-B (plan task 8-c); burn_lockscript interface ready (C9-prep)",
        });
    };
    for (n, node) in &unit0.consts {
        ctx.template_consts.insert(n.clone(), node.clone());
    }
    let immediate0 = unit0.immediate_faces.clone();
    let principal = unit0.principal.name().to_string();
    let units_order: Vec<&str> = unit0.units_order.iter().map(|u| u.name()).collect();

    if opts.scan_only {
        let mut plans = plan_slots(rel0, opts.eval_family_gate, &immediate0);
        let mut c = Counts::default();
        let mut failures: Vec<Value> = Vec::new();
        gate_config(
            &ctx,
            &cfg0,
            rel0,
            &mut plans,
            &BTreeSet::new(),
            true,
            &mut c,
            &mut failures,
        );
        let outcome = if failures.is_empty() {
            "scanned"
        } else {
            "failures"
        };
        return stats_record(
            &opts.file.display().to_string(),
            outcome,
            ctx.sim,
            principal,
            units_order,
            vec![
                json!({ "flavor": if spec0.debug { "debug" } else { "release" }, "guard": spec0.guard.name(), "outcome": "ok", "counts": c.to_json() }),
            ],
            c,
            &plans,
            &BTreeSet::new(),
            Vec::new(),
            &immediate0,
            failures,
        );
    }

    // Phase 2: dependency sources (base config; node folding is
    // flavor-independent — the same file-level consts list feeds every pass).
    let mut plans_stats = plan_slots(rel0, opts.eval_family_gate, &immediate0);
    let (dep, dep_unknown) = dep_sources_of(&ctx, &cfg0, &plans_stats);
    let dep_unknown_json: Vec<Value> = dep_unknown
        .into_iter()
        .map(|(n, e)| json!({ "slot": n, "error": e }))
        .collect();

    // Phase 3: the gate per configuration (config 0 reuses the template; its
    // SlotPlan working copy doubles as the per-slot stats face, so the shape
    // directions survive).
    let mut cfg_records: Vec<Value> = Vec::new();
    let mut failures: Vec<Value> = Vec::new();
    let mut total = Counts::default();
    for (ci, spec) in specs.iter().enumerate() {
        let (cfg, rel, immediate) = if ci == 0 {
            (cfg0.clone(), rel0.clone(), immediate0.clone())
        } else {
            let Ok(cfg) = cfg_for(&ctx, spec.debug, spec.guard) else {
                cfg_records.push(json!({ "flavor": if spec.debug { "debug" } else { "release" }, "guard": spec.guard.name(), "outcome": "config_error" }));
                continue;
            };
            phase(opts, "compile:template");
            let Ok((unit, _)) = compile(&ctx, &cfg) else {
                cfg_records.push(json!({ "flavor": if spec.debug { "debug" } else { "release" }, "guard": spec.guard.name(), "outcome": "compile_error" }));
                continue;
            };
            let Some(rel) = unit.relocation else {
                cfg_records.push(json!({ "flavor": if spec.debug { "debug" } else { "release" }, "guard": spec.guard.name(), "outcome": "skipped_lockscript" }));
                continue;
            };
            (cfg, rel, unit.immediate_faces.clone())
        };
        let mut c = Counts::default();
        if ci == 0 {
            gate_config(
                &ctx,
                &cfg,
                &rel,
                &mut plans_stats,
                &dep,
                true,
                &mut c,
                &mut failures,
            );
        } else {
            let mut plans = plan_slots(&rel, opts.eval_family_gate, &immediate);
            gate_config(
                &ctx,
                &cfg,
                &rel,
                &mut plans,
                &dep,
                false,
                &mut c,
                &mut failures,
            );
        }
        total.add(&c);
        cfg_records.push(json!({
            "flavor": if spec.debug { "debug" } else { "release" },
            "guard": spec.guard.name(),
            "outcome": "ok",
            "counts": c.to_json(),
        }));
    }

    let outcome = if !failures.is_empty() {
        "failures"
    } else {
        "ok"
    };
    stats_record(
        &opts.file.display().to_string(),
        outcome,
        ctx.sim,
        principal,
        units_order,
        cfg_records,
        total,
        &plans_stats,
        &dep,
        dep_unknown_json,
        &immediate0,
        failures,
    )
}

#[allow(clippy::too_many_arguments)]
fn stats_record(
    file: &str,
    outcome: &str,
    sim: bool,
    principal: String,
    units_order: Vec<&str>,
    configs: Vec<Value>,
    total: Counts,
    plans: &[SlotPlan],
    dep: &BTreeSet<String>,
    dep_unknown: Vec<Value>,
    immediate: &[String],
    failures: Vec<Value>,
) -> Value {
    let mut refused_hist: BTreeMap<String, usize> = BTreeMap::new();
    for p in plans {
        if !p.official && !p.eval_only {
            *refused_hist.entry(p.refusal.clone()).or_insert(0) += 1;
        }
    }
    let slots_json = json!({
        "total": plans.len(),
        "with_ty": plans.iter().filter(|p| p.ty.is_some()).count(),
        "regions": plans.iter().map(|p| p.regions).sum::<usize>(),
        "official_burnable": plans.iter().filter(|p| p.official).count(),
        "eval_gate_slots": plans.iter().filter(|p| p.eval_only).count(),
        "refused_hist": refused_hist,
    });
    let per_slot: Vec<Value> = plans
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "ty": p.ty.map(|t| t.name()),
                "official": p.official,
                "eval_only": p.eval_only,
                "refusal": p.refusal,
                "regions": p.regions,
                "as_cast": p.as_cast,
                "immediate_face": p.immediate_face,
                "samples": p.samples.len(),
                "refused_samples": p.refused_samples.len(),
                "directions": p.directions.iter().collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "file": file,
        "outcome": outcome,
        "mode": if sim { "sim" } else { "strict" },
        "principal": principal,
        "units_order": units_order,
        "configs": configs,
        "totals": total.to_json(),
        "slots": slots_json,
        "per_slot": per_slot,
        "dep_sources": dep.iter().collect::<Vec<_>>(),
        "dep_unknown": dep_unknown,
        "immediate_faces": immediate,
        "failures": failures,
    })
}
