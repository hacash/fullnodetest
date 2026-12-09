//! H1 diagnostic manifest scanner (hardening plan §H1.1 / D2 denominator).
//!
//! Text-level scan (no syn) of every `errf!(` / `err_here(` call site under
//! the lane's `fullnode/vm/src` and `fullnode/fitshc/src`, producing the
//! diagnostics inventory:
//!
//! `fitshc-tests/tests/fixtures/diagnostics/diagnostics.tsv`
//!
//! TSV columns (tab-separated, no quoting — templates are sanitized):
//!   1. `file:line`      call site, repo-relative to the fullnode root
//!   2. `category`       macro form + enclosing fn, e.g. `errf!::parse_pragma`
//!   3. `template`       message literal skeleton (format args stripped to
//!                        `{}`; non-literal first args become `?nonliteral`)
//!   4. `status`         `case:<diag-key>` when pinned by the matrix,
//!                        `exempt:<reason-id>` when waived, else `TODO`
//!
//! Modes:
//!   (default)       re-scan and REWRITE the TSV (status column is carried
//!                    over from the previous TSV by `file:line` key; sites
//!                    that vanished drop their status, new sites enter as
//!                    `TODO`)
//!   `--check`       compare scan vs on-disk TSV + the matrix + exemptions
//!                    and report:
//!                      total sites / pinned / exempt / TODO + coverage %
//!                      MISSING   - new call sites not in the TSV (gate red)
//!                      STALE PIN - matrix/exemption file:line that the scan
//!                                  no longer finds (gate red: the copy or
//!                                  its site moved, cases must be re-pinned)
//!                      TODO GAP  - sites with neither case nor exemption
//!                                  (backlog, listed but NOT a gate failure)
//!                    gate failures (MISSING / STALE PIN / TSV drift) exit 1;
//!                    `--strict` additionally requires TODO GAP == 0.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Scan roots, relative to the fullnode root (see [`fullnode_root`]).
const ROOTS: [&str; 2] = ["vm/src", "fitshc/src"];

const TSV_REL: &str = "tests/fixtures/diagnostics/diagnostics.tsv";
const MATRIX_REL: &str = "tests/diagnostics_matrix.rs";
const EXEMPT_REL: &str = "tests/fixtures/diagnostics/exemptions.tsv";

/// One scanned call site.
struct Site {
    /// repo-relative path, e.g. `vm/src/fitshc/parse_top.rs`
    file: String,
    line: u32,
    /// macro form: `errf!` or `err_here`
    form: &'static str,
    /// enclosing fn name at scan time (best effort, text level)
    func: String,
    /// literal skeleton (format placeholders collapsed), `?nonliteral` when
    /// the first argument is not a string literal
    template: String,
}

impl Site {
    fn key(&self) -> String {
        format!("{}:{}", self.file, self.line)
    }
    fn category(&self) -> String {
        format!("{}::{}", self.form, self.func)
    }
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Fullnode root as seen from `fitshc-tests/` (lane worktree: the
/// `fullnode -> .` symlink under the lane dir makes this the lane copy).
fn fullnode_root() -> PathBuf {
    manifest_dir().join("../../fullnode")
}

fn walk_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for ent in entries.flatten() {
        let p = ent.path();
        if p.is_dir() {
            walk_rs(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// Name of the enclosing `fn` for the given line: last line at or before it
/// whose text starts a function item. Text-level best effort.
fn enclosing_fn(lines: &[&str], line_idx: usize) -> String {
    for i in (0..=line_idx.min(lines.len().saturating_sub(1))).rev() {
        let l = lines[i];
        if let Some(pos) = l.find("fn ") {
            let rest = &l[pos + 3..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                return name;
            }
        }
    }
    String::new()
}

/// Collapse Rust format placeholders (`{}`, `{:?}`, `{name}`, `{:.*}`) and
/// inline whitespace into a stable skeleton.
fn skeleton(lit: &str) -> String {
    let mut out = String::with_capacity(lit.len());
    let mut chars = lit.chars().peekable();
    let mut prev_space = true;
    while let Some(c) = chars.next() {
        if c == '{' {
            // consume to matching '}' (Rust format has no nesting here except
            // `{{` escapes)
            if chars.peek() == Some(&'{') {
                chars.next();
                out.push('{');
                prev_space = false;
                continue;
            }
            for c2 in chars.by_ref() {
                if c2 == '}' {
                    break;
                }
            }
            out.push_str("{}");
            prev_space = false;
        } else if c == '}' && chars.peek() == Some(&'}') {
            chars.next();
            out.push('}');
            prev_space = false;
        } else if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Pull the first Rust string literal (with basic escape tolerance) starting
/// at/below `from`, searching at most `max_lines` lines forward. Returns the
/// decoded-ish literal content.
fn first_string_literal(lines: &[&str], from: usize, max_lines: usize) -> Option<String> {
    let end = (from + max_lines).min(lines.len());
    let mut buf = String::new();
    let mut capture = false;
    for l in &lines[from..end] {
        let mut chars = l.chars().peekable();
        while let Some(c) = chars.next() {
            if !capture {
                if c == '"' {
                    capture = true;
                    buf.clear();
                } else if c == '/' && chars.peek() == Some(&'/') {
                    // line comment before the literal — keep scanning this
                    // line only if the comment comes after the literal; the
                    // simple route: stop at comment when not capturing
                    break;
                }
            } else if c == '\\' {
                if let Some(&n) = chars.peek() {
                    chars.next();
                    match n {
                        'n' => buf.push('\n'),
                        't' => buf.push('\t'),
                        other => buf.push(other),
                    }
                }
            } else if c == '"' {
                return Some(buf);
            } else {
                buf.push(c);
            }
        }
        if capture {
            // string continues to the next line only with a trailing `\`;
            // text-level we accept the multi-line raw content join
            continue;
        }
    }
    if capture { Some(buf) } else { None }
}

fn scan_file(path: &Path, repo_root: &Path) -> Vec<Site> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let lines: Vec<&str> = text.lines().collect();
    let rel = path
        .strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .to_string();
    let mut sites = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let mut hits: Vec<&'static str> = Vec::new();
        if line.contains("err_here(") {
            hits.push("err_here");
        }
        if line.contains("errf!(") {
            hits.push("errf!");
        }
        for form in hits {
            let needle = if form == "err_here" {
                "err_here("
            } else {
                "errf!("
            };
            // skip occurrences in comments
            let code_part = line.split("//").next().unwrap_or("");
            if !code_part.contains(needle) {
                continue;
            }
            let func = enclosing_fn(&lines, i);
            let lit = first_string_literal(&lines, i, 6)
                .map(|s| skeleton(&s))
                .unwrap_or_else(|| "?unfound".to_string());
            // `errf!` frequently leads with a position expression; when the
            // first argument is not a literal the template is the literal
            // further along — first_string_literal already finds it, so only
            // genuinely literal-less sites keep a placeholder.
            let template = if lit.is_empty() {
                "?nonliteral".into()
            } else {
                lit
            };
            sites.push(Site {
                file: rel.clone(),
                line: (i + 1) as u32,
                form,
                func,
                template,
            });
        }
    }
    sites
}

fn scan_all() -> io::Result<Vec<Site>> {
    let root = fullnode_root();
    let mut files = Vec::new();
    for r in ROOTS {
        walk_rs(&root.join(r), &mut files);
    }
    files.sort();
    let mut sites = Vec::new();
    for f in &files {
        sites.extend(scan_file(f, &root));
    }
    Ok(sites)
}

/// status column carried across regenerations, keyed by `file:line`.
fn read_status_map(tsv: &str) -> BTreeMap<String, (String, String, String)> {
    // key -> (category, template, status)
    let mut map = BTreeMap::new();
    for l in tsv.lines().skip(1) {
        let cols: Vec<&str> = l.split('\t').collect();
        if cols.len() != 4 {
            continue;
        }
        map.insert(
            cols[0].to_string(),
            (
                cols[1].to_string(),
                cols[2].to_string(),
                cols[3].to_string(),
            ),
        );
    }
    map
}

/// `case:<key>` / `exempt:<id>` tokens present in the on-disk TSV.
fn tsv_status_tokens(tsv: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for l in tsv.lines().skip(1) {
        let cols: Vec<&str> = l.split('\t').collect();
        if cols.len() == 4 && (cols[3].starts_with("case:") || cols[3].starts_with("exempt:")) {
            out.push((cols[0].to_string(), cols[3].to_string()));
        }
    }
    out
}

/// String literals in the matrix that look like call-site pins
/// (`<root-relative>.rs:<line>`).
fn matrix_pins(matrix_src: &str) -> Vec<String> {
    let mut pins = Vec::new();
    for l in matrix_src.lines() {
        let t = l.trim_start();
        if !t.starts_with("point:") {
            continue;
        }
        if let Some(q1) = t.find('"') {
            if let Some(q2) = t[q1 + 1..].find('"') {
                pins.push(t[q1 + 1..q1 + 1 + q2].to_string());
            }
        }
    }
    pins
}

/// A matrix pin that is not in the errf!/err_here inventory is still valid
/// when the referenced file:line exists and carries an error-producing
/// construct (the wider diagnostic surface: `Error::fault`, `directed`,
/// `Err(format!`, config wrappers, warning emitters).
fn line_is_error_site(pin: &str) -> bool {
    let Some((rel, line)) = pin.rsplit_once(':') else {
        return false;
    };
    let Ok(n) = line.parse::<usize>() else {
        return false;
    };
    let path = fullnode_root().join(rel);
    let Ok(text) = fs::read_to_string(&path) else {
        return false;
    };
    let Some(l) = text.lines().nth(n.saturating_sub(1)) else {
        return false;
    };
    let t = l.trim();
    if t.is_empty() {
        return false;
    }
    const MARKERS: [&str; 10] = [
        "errf!(",
        "err_here(",
        "Error::fault(",
        "Error::revert(",
        "directed(",
        "Err(format!(",
        "return Err(",
        "map_err(",
        "deny_unknown_fields",
        "BurnRejection::new(",
    ];
    MARKERS.iter().any(|m| l.contains(m))
        || t.starts_with("let directed")
        || t.contains("fn serde_err")
}

fn exemption_pins(exempt_src: &str) -> Vec<String> {
    exempt_src
        .lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split('\t').next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let check = args.iter().any(|a| a == "--check");
    let strict = args.iter().any(|a| a == "--strict");

    let sites = match scan_all() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("diag_manifest: scan failed: {e}");
            std::process::exit(2);
        }
    };

    let tsv_path = manifest_dir().join(TSV_REL);
    let old_tsv = fs::read_to_string(&tsv_path).unwrap_or_default();
    let old_status = read_status_map(&old_tsv);

    if !check {
        let mut out = String::new();
        let _ = writeln!(out, "file:line\tcategory\ttemplate\tstatus");
        let mut carried = 0usize;
        let mut fresh = 0usize;
        for s in &sites {
            let key = s.key();
            let status = match old_status.get(&key) {
                Some((_c, _t, st)) => {
                    carried += 1;
                    st.clone()
                }
                None => {
                    fresh += 1;
                    "TODO".to_string()
                }
            };
            let _ = writeln!(
                out,
                "{}\t{}\t{}\t{}",
                key,
                s.category(),
                s.template.replace('\t', " "),
                status
            );
        }
        if let Some(parent) = tsv_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&tsv_path, out).expect("write diagnostics.tsv");
        let total = sites.len();
        println!(
            "diag_manifest: wrote {} sites to {} ({} carried status, {} new)",
            total, TSV_REL, carried, fresh
        );
        return;
    }

    // ---- --check mode -------------------------------------------------
    // 1. TSV freshness: on-disk TSV keys+templates must equal a fresh scan.
    let mut missing: Vec<String> = Vec::new(); // scanned but not in TSV
    let mut drifted: Vec<String> = Vec::new(); // in TSV but scan differs
    let scanned: BTreeMap<String, (&Site, String, String)> = sites
        .iter()
        .map(|s| (s.key(), (s, s.category(), s.template.clone())))
        .collect();
    let on_disk: BTreeMap<String, (String, String, String)> = read_status_map(&old_tsv);
    for (key, (_site, cat, tpl)) in &scanned {
        match on_disk.get(key) {
            None => missing.push(key.clone()),
            Some((c, t, _)) => {
                if c != cat || t != tpl {
                    drifted.push(format!("{key}: tsv='{}|{}' now='{}|{}'", c, t, cat, tpl));
                }
            }
        }
    }
    for key in on_disk.keys() {
        if !scanned.contains_key(key) {
            drifted.push(format!("{key}: no longer present in source scan"));
        }
    }

    // 2. pin + exemption cross-validation.
    let matrix_src = fs::read_to_string(manifest_dir().join(MATRIX_REL)).unwrap_or_default();
    let exempt_src = fs::read_to_string(manifest_dir().join(EXEMPT_REL)).unwrap_or_default();
    let mut stale_pins: Vec<String> = Vec::new();
    let mut pin_count = 0usize;
    let mut extra_pins = 0usize;
    for p in matrix_pins(&matrix_src) {
        pin_count += 1;
        if !scanned.contains_key(&p) && !line_is_error_site(&p) {
            stale_pins.push(format!("matrix {p}"));
        } else if !scanned.contains_key(&p) {
            // Pinned outside the errf!/err_here inventory (Error::fault,
            // directed(, Err(format!, config wrappers): validated against
            // the live source line, not the TSV denominator.
            extra_pins += 1;
        }
    }
    let mut exempt_refs = 0usize;
    for p in exemption_pins(&exempt_src) {
        exempt_refs += 1;
        if !scanned.contains_key(&p) && !line_is_error_site(&p) {
            stale_pins.push(format!("exemptions {p}"));
        }
    }

    // 3. coverage bookkeeping: TSV status tokens must point at live sites.
    let mut dangling_status: Vec<String> = Vec::new();
    let mut pinned = 0usize;
    let mut exempt = 0usize;
    for (key, tok) in tsv_status_tokens(&old_tsv) {
        if !scanned.contains_key(&key) {
            dangling_status.push(format!("tsv {key} -> {tok}"));
            continue;
        }
        if tok.starts_with("case:") {
            pinned += 1;
        } else {
            exempt += 1;
        }
    }

    let total = sites.len();
    let todo = total.saturating_sub(pinned + exempt);
    let pct = if total == 0 {
        100.0
    } else {
        (pinned + exempt) as f64 * 100.0 / total as f64
    };

    println!("diag_manifest --check");
    println!("  total sites        : {total}");
    println!("  pinned (case:...)  : {pinned}");
    println!("  exempt (exempt:..) : {exempt}");
    println!("  TODO backlog       : {todo}");
    println!("  coverage (D2)      : {pct:.1}%  (pinned+exempt / total)");
    println!("  matrix `point:` refs: {pin_count}   exemptions.tsv refs: {exempt_refs}");
    println!("  extra pins (outside TSV denominator, line-validated): {extra_pins}");

    let mut gate = Vec::new();
    if !missing.is_empty() {
        gate.push(format!(
            "MISSING {} new call sites not in TSV:",
            missing.len()
        ));
        gate.extend(missing.iter().map(|k| format!("  MISSING {k}")));
    }
    if !drifted.is_empty() {
        gate.push(format!(
            "DRIFT {} TSV lines disagree with source:",
            drifted.len()
        ));
        gate.extend(drifted.iter().map(|k| format!("  DRIFT {k}")));
    }
    if !stale_pins.is_empty() {
        gate.push(format!(
            "STALE PIN {} matrix/exemption refs not found in scan:",
            stale_pins.len()
        ));
        gate.extend(stale_pins.iter().map(|k| format!("  STALE {k}")));
    }
    if !dangling_status.is_empty() {
        gate.push(format!(
            "DANGLING {} status tokens point at vanished sites:",
            dangling_status.len()
        ));
        gate.extend(dangling_status.iter().map(|k| format!("  DANGLING {k}")));
    }
    if todo > 0 {
        // backlog listing: every TSV row still TODO (no case / exemption)
        let gaps: Vec<String> = on_disk
            .iter()
            .filter(|(k, v)| scanned.contains_key(*k) && v.2 == "TODO")
            .map(|(k, _)| k.clone())
            .chain(missing.iter().cloned())
            .collect();
        gate.push(format!(
            "TODO GAP {} sites without case or exemption:",
            gaps.len()
        ));
        for g in gaps.iter().take(20) {
            gate.push(format!("  GAP {g}"));
        }
        if gaps.len() > 20 {
            gate.push(format!("  GAP ... and {} more", gaps.len() - 20));
        }
    }

    let hard_fail = !(missing.is_empty()
        && drifted.is_empty()
        && stale_pins.is_empty()
        && dangling_status.is_empty());
    if hard_fail || (strict && todo > 0) {
        for l in &gate {
            println!("{l}");
        }
        println!("diag_manifest --check: FAIL");
        std::process::exit(1);
    }
    for l in &gate {
        println!("{l}");
    }
    println!("diag_manifest --check: OK (no gate violations; backlog is tracked)");
}
