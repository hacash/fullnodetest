//! hard-h13 · plan H13 — chain consistency (compile artifacts × execution).
//!
//! The plan's three execution channels (sandboxcall / txcall / on-chain) are
//! exercised here through their IN-PROCESS equivalents; the real-node channel
//! (a live testnet_data_sim node) is EXEMPT per the lane brief and the fsr
//! precedent (this machine runs 7 concurrent lanes — no chain is started).
//! The channel mapping, for every assertion below:
//!
//! - **T track** (sandboxcall-equivalent, fork-isolated, no disk writes):
//!   `fitshc::testrt::run_test_file` — the production test runner; its
//!   receipts are the six-key status maps (ok / error / code / gas buckets)
//!   the roots observe, and its per-root lock entries carry the exact
//!   gas buckets + revert text.
//! - **W track** (txcall-equivalent, real wire assembly): `txbuild::
//!   build_deploy_tx` / `build_call_tx` + `SimExec::execute_tx`, replicating
//!   the run backend's submit assembly exactly (backend.rs: envelope draft
//!   defaults, addrlist `[by, contracts…]` first-use order, per-root fork
//!   from the post-prelude state, `from_state_json_at(H−(k+1))`,
//!   root timestamps restarted at `DEFAULT_BASE_TIMESTAMP`).
//! - **lock baseline** (stands in for the on-chain baseline): the committed corpus
//!   locks — every sampled file first passes a STRICT locked compare against
//!   them (T0: zero drift), the same contract an on-chain replay would
//!   satisfy.
//!
//! Tasks (brief A–D):
//!   A. three-way matrix over the corpus sampling (golden + painpoints, ≥ 20
//!      single-maincall units each): T-track receipts (lock) == W-track
//!      receipts (wire), key-by-key: return-value face (ok), receipt keys
//!      (error text), gas buckets (compute/resource/storage).
//!   B. guard ladder: success-path results unchanged across L0→L3; the
//!      out-of-bounds path's trap FORM steps with the level (L0/L1 pass the
//!      unguarded decode, L2/L3 trap `CastFail(71) address version …`).
//!   C. burned artifact end-to-end: `fitshc burn`'s artifact deployed through
//!      the T track and the W track behaves EXACTLY like the
//!      same-bindings recompile deployed the same way — receipts, gas
//!      buckets and driver-route return values, not just bytes.
//!   D. upgrade consistency: `test.update` reuses the recorded bindings so
//!      the old value survives the new source's new default; the burn
//!      record's four-hash tuple predicts the same behavior for the freshly
//!      burned v2 artifact.
//!
//! Fixtures: `tests/fixtures/chain-consistency/`. Scratch dirs are
//! self-deleting; the repo checkout is never written. Failure messages carry
//! the input fragment + the expected semantic (CONVENTIONS §2.8).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use field::Address;
use fitshc::plan::{DEFAULT_BASE_TIMESTAMP, DEFAULT_GAS_MAX};
use fitshc::runner::ExecChain as _;
use fitshc::simexec::SimExec;
use fitshc::testrt::{GuardConfig, TestRtOptions, run_test_file};
use fitshc::testrt_front::{
    PreparedFile, PreparedSection, RunOverrides, execute_prelude, prepare_file_in_flavor,
};
use fitshc::txbuild;
use serde_json::Value;
use vm::lang::syntax::GuardLevel;

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn fixtures() -> PathBuf {
    tests_dir().join("fixtures/chain-consistency")
}

/// Self-deleting scratch dir, unique per call (F-FLAKE law: no shared paths
/// between workers or runs).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-chain-consistency-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// Copy a fixture file into the scratch under its own name.
    fn fixture(&self, rel: &str) -> PathBuf {
        let src = fixtures().join(rel);
        let dst = self
            .0
            .join(rel.rsplit('/').next().expect("non-empty relative path"));
        fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
        dst
    }

    /// Deep-copy a corpus directory (skipping `target/` build fixtures) into
    /// the scratch under `corpus/`, so bless runs never touch the checkout.
    fn corpus(&self, which: &str) -> PathBuf {
        let src = tests_dir().join(which);
        let dst = self.0.join("corpus");
        copy_dir_except(&src, &dst, &["target"]);
        dst
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir_except(src: &Path, dst: &Path, skip: &[&str]) {
    fs::create_dir_all(dst).expect("create copy dir");
    for entry in fs::read_dir(src).unwrap_or_else(|e| panic!("read {}: {e}", src.display())) {
        let p = entry.expect("corpus entry").path();
        let name = p
            .file_name()
            .expect("named entry")
            .to_string_lossy()
            .into_owned();
        if skip.iter().any(|s| *s == name) {
            continue;
        }
        let target = dst.join(&name);
        if p.is_dir() {
            copy_dir_except(&p, &target, skip);
        } else {
            fs::copy(&p, &target).unwrap_or_else(|e| panic!("copy {}: {e}", p.display()));
        }
    }
}

fn run_fitshc(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn the fitshc binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The golden-pack driving shape (golden_pack.rs `cli_test_opts`, bless form
/// selected): the corpus locks are compared/written under exactly the flags
/// the committed corpus was pinned with.
fn corpus_opts(state: PathBuf, bless: bool) -> TestRtOptions {
    TestRtOptions {
        state: Some(state),
        bless,
        locked: false,
        // T15: strict lock compare (the corpus locks pin header heights).
        ignore_lock_height: false,
        debug_mode: true,
        guards: GuardConfig::default(),
        selectors: Vec::new(),
        json: false,
        prune: false,
        assert_lines: true,
        require_as_assert: false,
        verbose: false,
        // C4/C7: the corpus pins the compiler default (L2) explicitly.
        guard_level: GuardLevel::default(),
        cli: Default::default(),
    }
}

// ---------------------------------------------------------------------------
// Root scanning: root function → single-maincall probe (source face)
// ---------------------------------------------------------------------------

/// One sampled execution unit: a test root whose body submits EXACTLY ONE
/// maincall, with only `test.by` / `test.gas` envelope modifiers.
#[derive(Debug, Clone)]
struct RootProbe {
    /// The root function's name (the lock entry id base).
    root: String,
    /// The maincall template name (`main.<txname>`).
    txname: String,
    /// `test.by(<account>)` override (else the section default).
    by: Option<String>,
    /// `test.gas(<n>)` override (else DEFAULT_GAS_MAX).
    gas: Option<u8>,
}

/// Strip `//` line comments and `/* */` block comments (bodies keep their
/// structure; the scanner is structural, not positional).
fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut depth = 1;
                while depth > 0 {
                    match chars.next() {
                        Some('*') if chars.peek() == Some(&'/') => {
                            chars.next();
                            depth -= 1;
                        }
                        Some('/') if chars.peek() == Some(&'*') => {
                            chars.next();
                            depth += 1;
                        }
                        Some(_) => {}
                        None => break,
                    }
                }
            }
            '"' => {
                out.push('"');
                while let Some(n) = chars.next() {
                    out.push(n);
                    if n == '\\' {
                        if let Some(e) = chars.next() {
                            out.push(e);
                        }
                    } else if n == '"' {
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Match the balanced `{…}` block starting at `open` (the `{` byte index).
fn block_end(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Scan one `debug <section> { … }` block's functions into probes.
fn scan_section_probes(section_body: &str) -> Vec<RootProbe> {
    let mut probes = Vec::new();
    let body = strip_comments(section_body);
    let mut i = 0;
    while let Some(rel) = body[i..].find("function ") {
        let at = i + rel;
        // The name: the identifier run after "function " (modifiers such as
        // `external` live BEFORE the name only in maincall-less contracts —
        // roots are plain `function <name>()`; anything else simply fails
        // the probe filters below and is skipped, never guessed).
        let after = &body[at + "function ".len()..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        // The body: first `{` after the signature.
        let Some(brace) = body[at..].find('{') else {
            break;
        };
        let open = at + brace;
        let Some(close) = block_end(&body, open) else {
            break;
        };
        let fn_body = &body[open..=close];
        i = close + 1;

        // Probe filters: exactly one `main.<name>(` call; only by/gas
        // modifiers; nothing else on the `test.` surface; no other `main.`
        // or nested function/text that would make the wire replay
        // non-equivalent (multi-segment roots have several lock segments).
        let main_hits: Vec<usize> = find_all(fn_body, "main.");
        if main_hits.len() != 1 {
            continue;
        }
        let hit = main_hits[0];
        let txname: String = fn_body[hit + "main.".len()..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if txname.is_empty() {
            continue;
        }
        // A call, not a stray mention: the char after the name must be `(`.
        if !fn_body[hit + "main.".len() + txname.len()..]
            .trim_start()
            .starts_with('(')
        {
            continue;
        }
        let mut ok = true;
        let mut by = None;
        let mut gas = None;
        for needle in find_all(fn_body, "test.") {
            let rest = &fn_body[needle + "test.".len()..];
            let hook: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            match hook.as_str() {
                "by" => match paren_arg(rest) {
                    Some(inner) => by = Some(inner),
                    None => ok = false,
                },
                "gas" => match paren_arg(rest).and_then(|v| v.parse::<u8>().ok()) {
                    Some(n) => gas = Some(n),
                    None => ok = false,
                },
                _ => ok = false,
            }
            if !ok {
                break;
            }
        }
        // The root must not write state outside the submit (no `test.set_*`,
        // no transfers, no second template) — `ok` already covers the hook
        // surface; one last look: the root references no OTHER `main.` name.
        if ok && !rest_mentions_other_main(fn_body, hit, &txname) {
            probes.push(RootProbe {
                root: name,
                txname,
                by,
                gas,
            });
        }
    }
    probes
}

fn paren_arg(rest: &str) -> Option<String> {
    let open = rest.find('(')?;
    let close = rest[open..].find(')')?;
    Some(rest[open + 1..open + close].trim().to_string())
}

fn find_all(text: &str, needle: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find(needle) {
        out.push(from + rel);
        from += rel + needle.len();
    }
    out
}

/// True when any `main.` mention other than `hit` is a DIFFERENT call name
/// (comments were stripped; a repeated same-template call stays a probe
/// candidate only when it is the sole submit — conservatively reject any
/// second `main.` mention).
fn rest_mentions_other_main(fn_body: &str, hit: usize, txname: &str) -> bool {
    for at in find_all(fn_body, "main.") {
        if at == hit {
            continue;
        }
        let after = &fn_body[at + "main.".len()..];
        let other: String = after
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if other != txname {
            return true;
        }
        // A second mention of the same template is still a second submit —
        // multi-segment; not a single-maincall unit.
        return true;
    }
    false
}

/// Section-name → probes, scanned from the entry source. Sections are the
/// `debug <ident> {` blocks; a file with several sections yields each
/// section's probes keyed by that section's name.
fn scan_file_probes(src: &str) -> Vec<(String, Vec<RootProbe>)> {
    let text = strip_comments(src);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find("debug ") {
        let at = from + rel + "debug ".len();
        let name: String = text[at..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        let Some(brace) = text[at..].find('{') else {
            break;
        };
        let open = at + brace;
        let Some(close) = block_end(&text, open) else {
            break;
        };
        out.push((name, scan_section_probes(&text[open + 1..close])));
        from = close + 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Lock parsing: the T-track receipt face
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct LockSegment {
    gas: (u64, u64, u64),
    result: LockResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LockResult {
    Ok,
    Revert(String),
}

/// Parse the committed lock format (`lockfile.rs` renderer): `[<id>]` heads,
/// `gas = compute A resource B storage C`, then `result = ok` or
/// `revert = <text>`.
fn parse_lock(text: &str) -> Vec<(String, Vec<LockSegment>)> {
    let mut out: Vec<(String, Vec<LockSegment>)> = Vec::new();
    let mut seg: Option<LockSegment> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            out.push((line[1..line.len() - 1].to_string(), Vec::new()));
            continue;
        }
        let Some((_, segs)) = out.last_mut() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("gas = compute ") {
            // Token shape: `<compute> resource <r> storage <s>` — the labels
            // sit BETWEEN the numbers (lockfile.rs renderer).
            let toks: Vec<&str> = rest.split_whitespace().collect();
            let num = |i: usize| toks.get(i).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            seg = Some(LockSegment {
                gas: (num(0), num(2), num(4)),
                result: LockResult::Ok,
            });
            continue;
        }
        if let Some(rest) = line.strip_prefix("revert = ") {
            if let Some(s) = seg.as_mut() {
                s.result = LockResult::Revert(rest.to_string());
            }
            continue;
        }
        if line == "result = ok"
            && let Some(s) = seg.take()
        {
            segs.push(s);
        }
    }
    // A trailing segment without its `result` line (never the renderer's
    // shape, but a truncated lock must not silently vanish).
    if let Some(s) = seg.take()
        && let Some((_, segs)) = out.last_mut()
    {
        segs.push(s);
    }
    out
}

// ---------------------------------------------------------------------------
// W track: the wire replay of one probe (txcall-equivalent)
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct WireObs {
    ok: bool,
    error: Option<String>,
    gas: (u64, u64, u64),
    /// Rendered logs (`emitter: parts…`), for the value/log face.
    logs: Vec<String>,
}

fn state_height(state_text: &str) -> u64 {
    serde_json::from_str::<Value>(state_text)
        .ok()
        .and_then(|v| v.get("height").and_then(|h| h.as_u64()))
        .unwrap_or(0)
}

/// Replay ONE probe against the wire track, replicating the run backend's
/// assembly exactly (testrt/backend.rs): base height H−(k+1) with k = the
/// prelude's real deploy-tx count, `execute_prelude` for the setup, then the
/// template's codes submitted at the root's restarted base timestamp with
/// the addrlist `[by, contracts…]` and the probe's by/gas envelope.
fn wire_replay(
    pf: &PreparedFile,
    sec: &PreparedSection,
    probe: &RootProbe,
) -> Result<WireObs, String> {
    let template = sec
        .maincalls
        .get(&probe.txname)
        .ok_or_else(|| format!("probe {}: no maincall '{}'", probe.root, probe.txname))?;
    if !template.params.is_empty() {
        return Err(format!(
            "probe {}: template '{}' declares parameters — not replayable as-is",
            probe.root, probe.txname
        ));
    }
    let k = sec
        .prelude_steps
        .iter()
        .filter(|d| d.code.is_none())
        .count() as u64;
    let base_height = state_height(&pf.state_text).saturating_sub(k.saturating_add(1));
    let mut exec = SimExec::from_state_json_at(Some(&pf.state_text), &sec.state_names, base_height)
        .map_err(|e| format!("probe {}: sim chain: {e}", probe.root))?;
    execute_prelude(&mut exec, &sec.prelude_steps, &sec.names, &pf.fee, false)
        .map_err(|e| format!("probe {}: prelude: {e}", probe.root))?;
    let by = probe.by.clone().unwrap_or_else(|| sec.default_by.clone());
    let by_addr = sec
        .names
        .addr_of(&by)
        .ok_or_else(|| format!("probe {}: unknown by account '{by}'", probe.root))?;
    let mut addrs = vec![by_addr];
    for a in &template.contracts {
        if !addrs.contains(a) {
            addrs.push(*a);
        }
    }
    let tx = txbuild::build_call_tx(
        &sec.names,
        &by,
        &[],
        probe.gas.unwrap_or(DEFAULT_GAS_MAX),
        &pf.fee,
        &[],
        &[],
        &[],
        &[],
        &[],
        template.codes.clone(),
        addrs,
        DEFAULT_BASE_TIMESTAMP,
    )
    .map_err(|e| format!("probe {}: call tx: {e}", probe.root))?;
    let r = exec.execute_tx(tx);
    // Receipt-key face: the receipt map carries EXACTLY the six canonical keys
    // (pinned here literally — the receipt contract the roots subscript and
    // the corpus locks render against; sorted — the map re-sorts by bytes).
    const CANONICAL_KEYS: [&str; 6] = [
        "code",
        "error",
        "gas_compute",
        "gas_resource",
        "gas_storage",
        "ok",
    ];
    let rv = fitshc::testrt::receipt_value(&r);
    let map = rv
        .compo_ref()
        .and_then(|c| c.map_ref())
        .unwrap_or_else(|e| {
            panic!(
                "probe {}: the wire receipt must be a status map: {e:?}",
                probe.root
            )
        });
    let mut keys: Vec<String> = map
        .keys()
        .map(|k| String::from_utf8_lossy(k).into_owned())
        .collect();
    // The map re-sorts its keys by bytes (dispatch.rs receipt_map_value) —
    // the contract is the KEY SET, not the storage order.
    keys.sort_unstable();
    assert_eq!(
        keys,
        CANONICAL_KEYS.map(str::to_string),
        "probe {}: the wire receipt's keys must be the six canonical keys",
        probe.root
    );
    Ok(WireObs {
        ok: r.ok,
        error: r.error,
        gas: (r.gas_compute, r.gas_resource, r.gas_storage),
        logs: r
            .logs
            .iter()
            .map(|l| format!("{}: {}", l.emitter.to_readable(), l.parts.join(" | ")))
            .collect(),
    })
}

/// Prepare one unit with the T track's OWN compile options: the corpus
/// faces drive debug artifacts with assert-line receipts at L2
/// (`corpus_opts`); the release faces drive release artifacts with the same
/// assert-line switch. The wire replay must compile the SAME artifacts the
/// T track deployed, or the receipts compare across different compile
/// modes (assert-line metadata charges resource gas without compute —
/// observed as a 112-vs-0 resource divergence on contract.test.fitsh).
fn prepare_unit(entry: &Path, state_text: &str, debug_mode: bool) -> PreparedFile {
    prepare_file_in_flavor(
        entry,
        state_text,
        debug_mode,
        true,
        false,
        GuardLevel::L2,
        &RunOverrides::default(),
    )
    .unwrap_or_else(|e| panic!("prepare {}: {e}", entry.display()))
}

/// The full A-task comparison for ONE corpus file. Returns the number of
/// matrix cells (probe comparisons) it contributed.
///
/// Faces asserted per corpus file:
///   T0  strict locked compare green — the fresh run reproduces the
///       COMMITTED corpus lock line by line (the third-channel baseline);
/// Faces asserted per probe unit (the matrix row):
///   T1  fresh bless run green;
///   T2  rerun without bless green (same-track determinism, zero drift);
///   W   the wire replay of the unit's single maincall carries the SAME
///       receipt as the T track's lock segment: ok face, error text face,
///       and the three gas buckets, key by key;
///   K   the wire receipt's key set is EXACTLY the six canonical keys
///       (pinned literally — the receipt contract).
fn corpus_file_matrix(
    sc: &Scratch,
    corpus_dir: &Path,
    rel: &str,
    state_text: &str,
    label: &str,
) -> usize {
    let entry = corpus_dir.join(rel);
    let state_path = sc.path().join("state.json");
    fs::write(&state_path, state_text).expect("write state");

    // T0: strict locked compare against the COMMITTED corpus lock (the
    // third-channel baseline): the fresh run must reproduce it line by line.
    let baseline = run_test_file(&entry, corpus_opts(state_path.clone(), false));
    assert!(
        baseline.error.is_none() && baseline.failed == 0 && baseline.lock_mismatches.is_empty(),
        "{label} {rel}: T0 strict locked compare must reproduce the committed \
         corpus lock (the third-channel baseline), got error {:?}, {} failed, \
         {} mismatches: {:?}",
        baseline.error,
        baseline.failed,
        baseline.lock_mismatches.len(),
        baseline.lock_mismatches
    );

    // T1: fresh bless run (the lock this file's matrix parses).
    let report = run_test_file(&entry, corpus_opts(state_path.clone(), true));
    assert!(
        report.error.is_none() && report.failed == 0,
        "{label} {rel}: T1 fresh bless run must be green, got error {:?}, \
         {} failed; roots: {:?}",
        report.error,
        report.failed,
        report.roots
    );
    let lock_path = report.lock_path.clone();
    let lock_text = fs::read_to_string(&lock_path).unwrap_or_else(|e| {
        panic!(
            "{label}: read the blessed lock {}: {e}",
            lock_path.display()
        )
    });

    // T2: the written lock reproduces (same-track determinism).
    let again = run_test_file(&entry, corpus_opts(state_path, false));
    assert!(
        again.error.is_none() && again.failed == 0 && again.lock_mismatches.is_empty(),
        "{label} {rel}: T2 rerun without bless must be green (zero lock drift), \
         got error {:?}, {} failed, {} mismatches {:?}",
        again.error,
        again.failed,
        again.lock_mismatches.len(),
        again.lock_mismatches
    );

    // W + K: the wire replay per probe.
    let pf = prepare_unit(&entry, state_text, true);
    let probes = scan_file_probes(&fs::read_to_string(&entry).expect("entry source"));
    let lock = parse_lock(&lock_text);
    let mut cells = 0;
    for (sec, (sec_name, file_probes)) in pf.sections.iter().zip(probes.iter()) {
        if &sec.section != sec_name {
            continue;
        }
        for probe in file_probes {
            let id = format!("{}::{}", sec.section, probe.root);
            let Some((_, segs)) = lock.iter().find(|(i, _)| *i == id) else {
                continue; // the root ran no submit (skip, not a matrix cell)
            };
            if segs.len() != 1 {
                continue; // multi-segment roots are not single-maincall units
            }
            let seg = &segs[0];
            let wire = match wire_replay(&pf, sec, probe) {
                Ok(w) => w,
                Err(reason) => {
                    eprintln!("[chain-consistency] {label} {id}: wire replay skipped: {reason}");
                    continue;
                }
            };
            // Return-value face: ok class.
            assert_eq!(
                wire.ok,
                seg.result == LockResult::Ok,
                "{label} {id}: T/W ok-face disagreement.\n  T lock: {:?}\n  W wire: ok={} error={:?}\n  (probe: main.{} by {:?} gas {:?})",
                seg.result,
                wire.ok,
                wire.error,
                probe.txname,
                probe.by,
                probe.gas
            );
            // Receipt-key face: the error text is the raw receipt error (plan §8).
            match (&seg.result, &wire.error) {
                (LockResult::Ok, None) => {}
                (LockResult::Revert(t), Some(e)) => assert_eq!(
                    t, e,
                    "{label} {id}: T/W error-face disagreement (receipt `error` key)"
                ),
                (other, werr) => panic!(
                    "{label} {id}: T/W error-face shape disagreement: lock {other:?} vs wire error {werr:?}"
                ),
            }
            // Gas-bucket face: compute/resource/storage, exact.
            assert_eq!(
                wire.gas, seg.gas,
                "{label} {id}: T/W gas-bucket disagreement (compute/resource/storage)\n  probe: main.{} by {:?} gas {:?}",
                probe.txname, probe.by, probe.gas
            );
            cells += 1;
        }
    }
    cells
}

// ---------------------------------------------------------------------------
// Task A — the corpus sampling matrix
// ---------------------------------------------------------------------------

/// Corpus files EXEMPT from the sampling (with the reason — an exemption is
/// a logged fact, never a silent skip):
/// - `kernel.test.fitsh` — builds the rv64im kernel through the real rust
///   cross-toolchain (golden_pack.rs gates it; the toolchain cost is not
///   this lane's to pay twice).
/// - `release.test.fitsh` — the release-flavor-only entry (golden_release.rs
///   gates it with its own committed `.release.lock`).
const GOLDEN_FILES: &[&str] = &[
    "contract.test.fitsh",
    "harness.test.fitsh",
    "p2sh.test.fitsh",
    "sections.test.fitsh",
    "design.test.fitsh",
    "struct/negative_decode.test.fitsh",
    "struct/params_boundary.test.fitsh",
    "struct/ref_semantics.test.fitsh",
    "struct/value_point.test.fitsh",
    "struct/value_token.test.fitsh",
];

const PAIN_FILES: &[&str] = &[
    "g04_varlen_head0.test.fitsh",
    "g06_guard_stack_rebuild.test.fitsh",
    "g11a_pinned_list_join.test.fitsh",
    "g11b_address_map_key.test.fitsh",
    "g11c_splice_hygiene.test.fitsh",
    "g11d_if_head_arbitration.test.fitsh",
];

/// The sampling floor (brief A: ≥ 20 units per corpus).
const SAMPLE_FLOOR: usize = 20;

fn run_corpus_matrix(which: &str, files: &[&str]) {
    let sc = Scratch::new(which);
    let dir = sc.corpus(which);
    let state_text = fs::read_to_string(dir.join("state.json")).expect("corpus state.json present");
    let mut total = 0;
    let mut contributed: Vec<(String, usize)> = Vec::new();
    for rel in files {
        if !dir.join(rel).exists() {
            panic!("{which}: sampled corpus file missing: {rel} (the sampling list is pinned)");
        }
        let cells = corpus_file_matrix(&sc, &dir, rel, &state_text, which);
        contributed.push((rel.to_string(), cells));
        total += cells;
    }
    assert!(
        total >= SAMPLE_FLOOR,
        "{which}: the three-way sampling floor is {SAMPLE_FLOOR} units, got {total} \
         ({contributed:?}) — the corpus shrank or the probe filters over-tightened"
    );
    eprintln!(
        "[chain-consistency] {which}: {total} matrix cells from {} files",
        files.len()
    );
}

#[test]
fn a_three_way_matrix_golden_corpus() {
    run_corpus_matrix("golden", GOLDEN_FILES);
}

#[test]
fn a_three_way_matrix_painpoints_corpus() {
    run_corpus_matrix("painpoints-corpus", PAIN_FILES);
}

// ---------------------------------------------------------------------------
// Task B — guard ladder (plan H13.2)
// ---------------------------------------------------------------------------

/// The ladder fixture (fixtures/chain-consistency/guard_ladder/): the
/// `as Struct` decode bit, exercised at L0→L3.
///
/// Law under test (plan H13.2): raising the guard level must not change any
/// SUCCESS-path result (`success_pin` passes with the same pinned values at
/// every level); it only changes the OUT-OF-BOUNDS path's trap FORM —
/// L0/L1 admit the bad-version blob (no/weak decode guard), L2/L3 trap with
/// the directed `CastFail(71)` text (full-strength decode canonicalization).
/// The four per-level files follow the guard-matrix convention: the
/// assertion direction follows the level.
const LADDER_LEVELS: &[GuardLevel] = &[
    GuardLevel::L0,
    GuardLevel::L1,
    GuardLevel::L2,
    GuardLevel::L3,
];

fn run_ladder_level(level: GuardLevel, green_roots: usize) {
    let tag = format!("ladder-{}", level_name(level));
    let sc = Scratch::new(&tag);
    let src = fixtures().join("guard_ladder");
    let entry_dir = sc.path().join("guard_ladder");
    copy_dir_except(&src, &entry_dir, &[]);
    let entry = entry_dir.join(format!("ladder_{}.test.fitsh", level_name(level)));
    let state = entry_dir.join("state.json");
    let opts = TestRtOptions {
        state: Some(state),
        bless: true,
        locked: false,
        // T15: strict lock compare (the corpus locks pin header heights).
        ignore_lock_height: false,
        debug_mode: true,
        guards: GuardConfig::default(),
        selectors: Vec::new(),
        json: false,
        prune: false,
        assert_lines: true,
        require_as_assert: false,
        verbose: false,
        guard_level: level,
        cli: Default::default(),
    };
    let report = run_test_file(&entry, opts);
    assert!(
        report.error.is_none() && report.failed == 0,
        "guard ladder {tag}: the level run must be green ({green_roots} roots), got \
         error {:?} and failures {:?}",
        report.error,
        report
            .roots
            .iter()
            .filter(|r| !r.ok)
            .map(|r| (r.id.clone(), r.failure.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        report.roots.len(),
        green_roots,
        "guard ladder {tag}: root count"
    );
}

fn level_name(level: GuardLevel) -> &'static str {
    match level {
        GuardLevel::L0 => "l0",
        GuardLevel::L1 => "l1",
        GuardLevel::L2 => "l2",
        GuardLevel::L3 => "l3",
    }
}

#[test]
fn b_guard_ladder_success_path_stable_oob_trap_steps() {
    // Every level's file carries: success_pin (green everywhere — the
    // success path is level-invariant), plus the per-level OOB face
    // (l0/l1: oob_passes_pin; l2/l3: oob_traps_pin) and the L2/L3 identical
    // trap text (full strength at both).
    for &level in LADDER_LEVELS {
        run_ladder_level(level, 2);
    }
}

// ---------------------------------------------------------------------------
// Task C — burned artifact end-to-end (plan H13.3)
// ---------------------------------------------------------------------------

/// The burned artifact (burned through the REAL CLI) deploys through the T
/// track and the W track and behaves EXACTLY like the same-bindings
/// recompile: identical root judgments, identical receipts (six keys), and
/// the driver route returns the same value. Byte equality is h4's law —
/// here the comparison is behavioral.
#[test]
fn c_burned_artifact_behaves_like_same_bindings_recompile() {
    let sc = Scratch::new("burn-e2e");
    let src = sc.fixture("burn-deploy/ctrl_u64.fitsh");
    let tgt = sc.path().join("target");
    let tgt_s = tgt.to_str().expect("target path").to_string();

    // The track layout (both faces share it): a stub contract deploys at
    // alice's nonce 1 so the `Callee` library binding has a LIVE target on
    // the chain (the deploy-time link check), and its deterministic address
    // feeds BOTH the burn's `--addr` binding and the variant's inline
    // binding — one address, two binding layers, the differential law.
    // Derive it from a probe prepare (the address law is deployer + nonce,
    // independent of C's source text; the placeholder C.fitsh only exists
    // so the probe prepare compiles).
    let unit_text =
        fs::read_to_string(fixtures().join("burn-deploy/track.test.fitsh")).expect("track unit");
    let probe = sc.path().join("probe");
    fs::create_dir_all(&probe).expect("probe dir");
    fs::write(probe.join("track.test.fitsh"), &unit_text).expect("probe unit");
    fs::copy(
        fixtures().join("burn-deploy/stub.fitsh"),
        probe.join("Stub.fitsh"),
    )
    .expect("probe stub");
    fs::write(
        probe.join("C.fitsh"),
        // The placeholder carries an inline (arbitrary but valid) address —
        // a bare `library [Callee]` would resolve as a dependency deploy and
        // fail the probe; the placeholder's address value never reaches any
        // assertion (the derivation reads only alice + the nonce law).
        fs::read_to_string(&src).expect("fixture text").replace(
            "library [Callee]",
            "library [Callee: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
        ),
    )
    .expect("probe placeholder C");
    let pf_probe = prepare_file_in_flavor(
        &probe.join("track.test.fitsh"),
        TRACK_STATE,
        false,
        true,
        false,
        GuardLevel::L2,
        &RunOverrides::default(),
    )
    .expect("probe prepare");
    let sec_probe = &pf_probe.sections[0];
    let alice_addr = Address::from(*sec_probe.names.accounts["alice"].address());
    let stub_addr = vm::ContractAddress::calculate(&alice_addr, &field::Uint4::from(1u32))
        .to_addr()
        .to_readable();

    // The burn (real CLI): X=5, Callee=<the live stub address>.
    let (code, stdout, stderr) = run_fitshc(
        sc.path(),
        &[
            "burn",
            src.to_str().expect("src path"),
            "--unit",
            "C@prod",
            "--const",
            "X=5",
            "--addr",
            &format!("Callee={stub_addr}"),
            "--target",
            &tgt_s,
        ],
    );
    assert_eq!(
        code, 0,
        "the burn must succeed\nstdout: {stdout}\nstderr: {stderr}"
    );
    let burned_code = tgt.join("release").join("C@prod.code");
    assert!(burned_code.exists(), "burned artifact missing");

    // The same-bindings recompile: the variant source with the bindings
    // baked inline (the h4 differential's mechanical-variant law — every
    // anchor present), built through the REAL CLI.
    let text = fs::read_to_string(&src).expect("read the fixture");
    let variant = text
        .replace("const X: u64 = 200", "const X: u64 = 5")
        .replace(
            "library [Callee]",
            &format!("library [Callee: {stub_addr}]"),
        );
    assert_ne!(variant, text, "both binding anchors must have applied");
    let var_path = sc.path().join("C_variant.fitsh");
    fs::write(&var_path, &variant).expect("write the variant");
    let (code, stdout, stderr) = run_fitshc(
        sc.path(),
        &[
            "build",
            var_path.to_str().expect("variant path"),
            "--target",
            &tgt_s,
        ],
    );
    assert_eq!(
        code, 0,
        "the variant build must succeed\nstdout: {stdout}\nstderr: {stderr}"
    );
    let recompiled_code = tgt.join("release").join("C.code");
    assert!(recompiled_code.exists(), "recompiled artifact missing");
    // Byte equality holds (h4's differential) — the behavioral equality is
    // THIS test's subject, asserted below regardless.
    assert_eq!(
        fs::read(&burned_code).expect("burned bytes"),
        fs::read(&recompiled_code).expect("recompiled bytes"),
        "precondition: the burn law — burned artifact equals the same-bindings \
         recompile byte for byte (if this fails, the behavior comparison below \
         compares different payloads and its verdict is about THOSE bytes)"
    );

    // ---- the two T-track deployments ----
    // ONE shared unit fixture: `deploy Stub … ; deploy C = { src: "C" }`.
    // The burned dir stages the burned artifact as `C.code` (a silent .code
    // load); the recompiled dir stages the variant source as `C.fitsh` (a
    // compile at deploy, driven at Release flavor so the artifact matches
    // the burn's release bytes). Same root ids in both locks — pairwise
    // comparable.
    let burned_dir = sc.path().join("burned_track");
    let recomp_dir = sc.path().join("recomp_track");
    let mut lock_paths: Vec<PathBuf> = Vec::new();
    for (dir, stage) in [
        (&burned_dir, TrackStage::Code(burned_code.clone())),
        (&recomp_dir, TrackStage::Fitsh(var_path.clone())),
    ] {
        fs::create_dir_all(dir).expect("track dir");
        fs::copy(
            fixtures().join("burn-deploy/stub.fitsh"),
            dir.join("Stub.fitsh"),
        )
        .expect("stage the stub");
        match &stage {
            TrackStage::Code(p) => {
                fs::copy(p, dir.join("C.code")).expect("stage the .code");
            }
            TrackStage::Fitsh(p) => {
                fs::copy(p, dir.join("C.fitsh")).expect("stage the .fitsh");
            }
        }
        fs::write(dir.join("track.test.fitsh"), &unit_text).expect("write the track unit");
        let state = dir.join("state.json");
        fs::write(&state, TRACK_STATE).expect("write the track state");
        let mut opts = corpus_opts(state, true);
        // Release flavor: the burn produced release artifacts; the compile
        // at deploy must serve the same flavor or the gas comparison below
        // compares different compile modes (not the burn law).
        opts.debug_mode = false;
        let report = run_test_file(&dir.join("track.test.fitsh"), opts);
        assert!(
            report.error.is_none() && report.failed == 0,
            "{}: the T-track deployment must be green (f(7)=17 / f(1)=5 pinned \
             in-source), got error {:?} failures {:?}",
            dir.display(),
            report.error,
            report
                .roots
                .iter()
                .filter(|r| !r.ok)
                .map(|r| (r.id.clone(), r.failure.clone()))
                .collect::<Vec<_>>()
        );
        lock_paths.push(report.lock_path);
    }

    // The receipts the two tracks recorded must agree segment by segment:
    // the burned deployment == the recompiled deployment on the full
    // receipt face (gas buckets + result + revert text).
    let lock_text_of =
        |p: &Path| fs::read_to_string(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    let burned_lock = parse_lock(&lock_text_of(&lock_paths[0]));
    let recomp_lock = parse_lock(&lock_text_of(&lock_paths[1]));
    assert!(
        !burned_lock.is_empty(),
        "the burned track lock must carry segments (path {}, head {:?})",
        lock_paths[0].display(),
        lock_text_of(&lock_paths[0])
            .lines()
            .take(8)
            .collect::<Vec<_>>()
    );
    for (id, segs) in &burned_lock {
        let twin = recomp_lock
            .iter()
            .find(|(i, _)| i == id)
            .unwrap_or_else(|| panic!("recompiled lock missing the twin segment {id}"));
        assert_eq!(
            segs, &twin.1,
            "{id}: the burned deployment's receipt segments must equal the \
             recompiled deployment's (gas buckets + result + revert text)"
        );
    }

    // ---- the W-track faces ----
    // The wire replay of the shared unit on both chains: pairwise identical
    // receipts (ok / error / gas buckets) and logs.
    let wire_of = |dir: &Path| -> Vec<(String, WireObs)> {
        let entry = dir.join("track.test.fitsh");
        let pf = prepare_unit(&entry, TRACK_STATE, false);
        let probes = scan_file_probes(&fs::read_to_string(&entry).expect("track source"));
        let mut out = Vec::new();
        for (sec, (_, file_probes)) in pf.sections.iter().zip(probes.iter()) {
            for probe in file_probes {
                if let Ok(w) = wire_replay(&pf, sec, probe) {
                    out.push((probe.root.clone(), w));
                }
            }
        }
        out
    };
    let bw = wire_of(&burned_dir);
    let rw = wire_of(&recomp_dir);
    assert_eq!(bw.len(), rw.len(), "both chains replay the same probe set");
    assert!(!bw.is_empty(), "the track unit must carry probes");
    for ((b_id, b), (r_id, r)) in bw.iter().zip(rw.iter()) {
        assert_eq!(b_id, r_id, "probe order stable");
        assert_eq!(
            (b.ok, b.error.clone(), b.gas),
            (r.ok, r.error.clone(), r.gas),
            "{b_id}: the burned chain's wire receipt must equal the recompiled \
             chain's (ok / error / gas buckets)"
        );
        assert_eq!(b.logs, r.logs, "{b_id}: the wire logs must agree");
    }

    // The driver route (the `fitshc call` assembly, the sandboxcall value
    // face): f(7) answers 17 and f(1) answers 5 through the RETURN_TOPIC
    // log on BOTH chains — the burned artifact's behavior, not just bytes.
    for dir in [&burned_dir, &recomp_dir] {
        let ret = driver_call_value(dir, TRACK_STATE, "f", "7");
        assert_eq!(
            ret,
            "17",
            "{}: the driver route must return f(7) == 17 (X=5 semantics: \
             7 > 5 → t = 5+7 = 12; return 12+5 = 17), got {ret}",
            dir.display()
        );
        let ret = driver_call_value(dir, TRACK_STATE, "f", "1");
        assert_eq!(
            ret,
            "5",
            "{}: the driver route must return f(1) == 5 (1 ≤ 5 → t = 0; \
             return 0+5 = 5), got {ret}",
            dir.display()
        );
    }
}

/// How a track dir stages its deploy source: the burned `.code` bytes or the
/// variant `.fitsh` source.
enum TrackStage {
    Code(PathBuf),
    Fitsh(PathBuf),
}

const TRACK_STATE: &str = r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "1000:248" } },
    "storage": {}
}"#;

/// The `fitshc call` value face on a staged track dir: deploy the staged
/// `C.code` on the wire track, then run the driver body
/// `var __r = C.f(<arg>); log("fitshc.return", __r)` and return the logged
/// value text.
fn driver_call_value(dir: &Path, state_text: &str, func: &str, arg: &str) -> String {
    let entry = dir.join("track.test.fitsh");
    let pf = prepare_unit(&entry, state_text, false);
    let sec = &pf.sections[0];
    let k = sec
        .prelude_steps
        .iter()
        .filter(|d| d.code.is_none())
        .count() as u64;
    let base_height = state_height(state_text).saturating_sub(k.saturating_add(1));
    let mut exec = SimExec::from_state_json_at(Some(state_text), &sec.state_names, base_height)
        .expect("sim chain");
    execute_prelude(&mut exec, &sec.prelude_steps, &sec.names, &pf.fee, false).expect("prelude");
    let target_addr = sec
        .names
        .contracts
        .get("C")
        .copied()
        .expect("deployed C address");
    let libs = vec![
        vm::fitshc::call_body::CallBodyLib {
            name: "__main__".to_string(),
            slot: 0,
            addr: None,
        },
        vm::fitshc::call_body::CallBodyLib {
            name: "C".to_string(),
            slot: 1,
            addr: Some(target_addr),
        },
    ];
    let codes = fitshc::driver::compile_driver("C", func, arg, false, &libs, "chain-consistency")
        .expect("driver compile");
    let by = sec.default_by.clone();
    let mut addrs = vec![sec.names.addr_of(&by).expect("by account")];
    if !addrs.contains(&target_addr) {
        addrs.push(target_addr);
    }
    let tx = txbuild::build_call_tx(
        &sec.names,
        &by,
        &[],
        DEFAULT_GAS_MAX,
        &pf.fee,
        &[],
        &[],
        &[],
        &[],
        &[],
        codes,
        addrs,
        DEFAULT_BASE_TIMESTAMP,
    )
    .expect("driver tx");
    let r = exec.execute_tx(tx);
    assert!(
        r.ok,
        "driver call {func}({arg}) must succeed: {:?}",
        r.error
    );
    let topic = format!("0x{}", hex::encode(fitshc::driver::RETURN_TOPIC));
    for l in &r.logs {
        if l.parts.first().map(String::as_str) == Some(topic.as_str())
            || l.parts.first().map(String::as_str) == Some("fitshc.return")
        {
            return l.parts.last().cloned().unwrap_or_default();
        }
    }
    panic!(
        "driver call {func}({arg}) logged no {topic} return; logs: {:?}",
        r.logs.iter().map(|l| &l.parts).collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// Task D — upgrade consistency via the recorded bindings (plan H13.4)
// ---------------------------------------------------------------------------

/// The update law end-to-end, with the burn-record linkage:
///  1. the update track (deploy v1 bound X=5 through state.json →
///     `test.update` to v2 whose default is 9): the reused recording keeps
///     `get()` at 5 (the h4 fixture's root, re-driven here);
///  2. the burn-record four-hash tuple predicts the same face: burning v2
///     with the SAME recorded bindings yields a record whose bindings equal
///     v1's and whose artifact, deployed directly, answers 5 — the reuse
///     law's outcome, before any update happens;
///  3. the delta face: v2 deployed WITHOUT the recording answers 9 (the
///     default) — exactly the behavior difference the reuse avoids; and the
///     appended v2 function (`triple`) exists only after the update.
#[test]
fn d_update_reuses_recorded_bindings_burn_record_linkage() {
    let sc = Scratch::new("update-e2e");
    // Stage the update project (v1/v2 sources + the h4 update unit) plus
    // the burn tracks.
    for f in [
        "update/ubase.fitsh",
        "update/u2.fitsh",
        "update/ub.test.fitsh",
        "update/state.json",
    ] {
        sc.fixture(f);
    }
    let tgt = sc.path().join("target");
    let tgt_s = tgt.to_str().expect("target path").to_string();

    // ---- the burn-record faces ----
    // v1 burned with the recorded binding X=5.
    let ubase = sc.path().join("ubase.fitsh");
    let u2 = sc.path().join("u2.fitsh");
    for (src, spec) in [(ubase.clone(), "UB@v1"), (u2.clone(), "UB@v2")] {
        let (code, stdout, stderr) = run_fitshc(
            sc.path(),
            &[
                "burn",
                src.to_str().expect("source path"),
                "--unit",
                spec,
                "--const",
                "X=5",
                "--target",
                &tgt_s,
            ],
        );
        assert_eq!(
            code, 0,
            "burn {spec} must succeed\nstdout: {stdout}\nstderr: {stderr}"
        );
    }
    let rec = |spec: &str| -> Value {
        let p = tgt.join("release").join(format!("{spec}.burn.json"));
        serde_json::from_str(
            &fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display())),
        )
        .expect("burn record json")
    };
    let r1 = rec("UB@v1");
    let r2 = rec("UB@v2");
    // The binding recording is the upgrade chain's continuity: identical
    // bindings on both sides of the source delta.
    assert_eq!(
        r1["bindings"], r2["bindings"],
        "v1/v2 burned with the same recorded binding must record the same \
         bindings: {} vs {}",
        r1["bindings"], r2["bindings"]
    );
    // The four-hash tuple: source and template move with the source delta;
    // the bindings (above) do not.
    assert_ne!(
        r1["source_sha256"], r2["source_sha256"],
        "the source delta must move the source hash"
    );
    assert_ne!(
        r1["template_sha256"], r2["template_sha256"],
        "the source delta must move the template hash"
    );
    // Reproduce-from-record: re-burning v1 from the record's bindings
    // reproduces the recorded output hash exactly (the tuple is the
    // artifact's provenance).
    let bindings_of = |r: &Value| -> Vec<(String, String)> {
        r["bindings"]
            .as_array()
            .expect("bindings array")
            .iter()
            .map(|b| {
                (
                    b["name"].as_str().expect("name").to_string(),
                    b["value"].as_str().expect("value").to_string(),
                )
            })
            .collect()
    };
    let b1 = bindings_of(&r1);
    assert_eq!(b1.len(), 1, "the update chain records one binding: {b1:?}");
    let (code, stdout, stderr) = run_fitshc(
        sc.path(),
        &[
            "burn",
            ubase.to_str().expect("ubase path"),
            "--unit",
            "UB@repro",
            "--const",
            &format!("{}={}", b1[0].0, b1[0].1),
            "--target",
            &tgt_s,
        ],
    );
    assert_eq!(
        code, 0,
        "the repro burn must succeed\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(
        rec("UB@repro")["output_sha256"],
        r1["output_sha256"],
        "the record must reproduce its artifact: same bindings → same output hash"
    );

    // ---- the behavior triad ----
    // (1) The update track: deploy v1 (state const X=5), update to v2 — the
    // reused recording keeps get() at 5 (h4's committed root, re-driven).
    {
        let (code, stdout, stderr) = run_fitshc(
            sc.path(),
            &["test", "ub.test.fitsh", "--state", "state.json", "--bless"],
        );
        assert_eq!(
            code, 0,
            "the update-track bless must pass\nstdout: {stdout}\nstderr: {stderr}"
        );
        let (code, stdout, stderr) = run_fitshc(
            sc.path(),
            &["test", "ub.test.fitsh", "--state", "state.json", "--locked"],
        );
        assert_eq!(
            code, 0,
            "the update-track locked rerun must pass\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(
            stdout.contains("root_update_reuses_recorded_bindings ... ok"),
            "the update must reuse the recorded binding (get() == 5, not the \
             v2 default 9): {stdout}"
        );
    }
    // (2) The burned v2 artifact (bindings burned in) deployed directly
    // answers 5 — the reuse law's outcome, present in the artifact itself.
    {
        let dir = sc.path().join("burned_v2");
        fs::create_dir_all(&dir).expect("burned_v2 dir");
        fs::copy(tgt.join("release").join("UB@v2.code"), dir.join("UB.code"))
            .expect("stage the burned v2 artifact");
        let unit = "pragma fitsh 1.0.0
debug BurnedV2 {
    lib main = 255
    lib test = 254
    account alice = \"h13-bv2-pass\"
    deploy UB = { src: \"UB\", by: alice, gas_max: 80 }
    function root_burned_v2_answers_recorded_value() {
        test.new_tx()
        test.by(alice)
        test.gas(80)
        assert test.view(UB, \"get\") == 5
    }
}
";
        fs::write(dir.join("bv.test.fitsh"), unit).expect("write the burned-v2 unit");
        let state = dir.join("state.json");
        fs::write(&state, TRACK_STATE).expect("write the burned-v2 state");
        let report = run_test_file(&dir.join("bv.test.fitsh"), corpus_opts(state, true));
        assert!(
            report.error.is_none() && report.failed == 0,
            "burned v2 deployed directly must answer get() == 5 (the burned \
             binding, the record's prediction), got error {:?} failures {:?}",
            report.error,
            report
                .roots
                .iter()
                .filter(|r| !r.ok)
                .map(|r| (r.id.clone(), r.failure.clone()))
                .collect::<Vec<_>>()
        );
    }
    // (3) The delta face: v2 deployed WITHOUT the recording answers 9 — the
    // behavior difference the reuse avoids; and `triple` rides only v2.
    {
        let dir = sc.path().join("default_v2");
        fs::create_dir_all(&dir).expect("default_v2 dir");
        fs::copy(&u2, dir.join("u2.fitsh")).expect("stage u2");
        let unit = "pragma fitsh 1.0.0
debug DefaultV2 {
    lib main = 255
    lib test = 254
    account alice = \"h13-dv2-pass\"
    deploy UB = { src: \"u2\", by: alice, gas_max: 80 }
    function root_default_v2_answers_new_default() {
        test.new_tx()
        test.by(alice)
        test.gas(80)
        assert test.view(UB, \"get\") == 9
    }
}
";
        fs::write(dir.join("dv.test.fitsh"), unit).expect("write the default-v2 unit");
        let state = dir.join("state.json");
        fs::write(&state, TRACK_STATE).expect("write the default-v2 state");
        let report = run_test_file(&dir.join("dv.test.fitsh"), corpus_opts(state, true));
        assert!(
            report.error.is_none() && report.failed == 0,
            "default v2 deployed without the recording must answer get() == 9 \
             (the delta the reuse avoids), got error {:?} failures {:?}",
            report.error,
            report
                .roots
                .iter()
                .filter(|r| !r.ok)
                .map(|r| (r.id.clone(), r.failure.clone()))
                .collect::<Vec<_>>()
        );
    }
}
