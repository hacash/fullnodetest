//! Inventory the compiler, view and CLI diagnostics, including their test coverage.
//!
//! The TSV records a source location, macro and function, format template
//! and a class plus its test, invariant proof, exemption or TODO. Match rows by file,
//! category and template so formatting changes can only move a location.
//! Repeated calls are tracked individually in source order. The final column
//! is a durable coverage identifier independent of line numbers and VM codes.
//! Keep it when moving a diagnostic. Refresh assigns a new id only to new rows.
//!
//! Run without arguments to refresh diagnostics.tsv. Use --check to report
//! new or removed diagnostics and stale source references. Adding --strict
//! also rejects uncovered diagnostics and verifies unit tests in a temporary workspace.

// Only the runner needs the command arguments and expected output.
#[allow(dead_code)]
#[path = "../diagnostic_cases.rs"]
mod diagnostic_cases;

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ROOTS: [&str; 3] = ["compiler/src", "src", "view/src"];

const TSV_REL: &str = "tests/fixtures/diagnostics/diagnostics.tsv";
const EXEMPT_REL: &str = "tests/fixtures/diagnostics/exemptions.tsv";

/// One scanned call site.
struct Site {
    /// repo-relative path, e.g. `compiler/src/fitshc/parse_top.rs`
    file: String,
    line: u32,
    /// Error-producing function or macro.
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

fn fitshc_root() -> PathBuf {
    manifest_dir().join("../../fitshc")
}

fn walk_rs(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk_rs(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
    Ok(())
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

fn scan_file(path: &Path, repo_root: &Path) -> io::Result<Vec<Site>> {
    let text = fs::read_to_string(path)?;
    let lines: Vec<&str> = text.lines().collect();
    if lines.iter().any(|line| line.trim() == "#![cfg(test)]") {
        return Ok(Vec::new());
    }
    let rel = path
        .strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let mut sites = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let code_part = line.split("//").next().unwrap_or("");
        // Neither the forwarding macro nor a method declaration emits a diagnostic.
        if code_part.contains("errf!($($args)") || code_part.contains("fn err_here(") {
            continue;
        }
        for form in ["err_here", "errf!", "fail!"] {
            if !code_part.contains(&format!("{form}(")) {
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
    Ok(sites)
}

fn scan_all() -> io::Result<Vec<Site>> {
    let root = fitshc_root();
    let mut files = Vec::new();
    for r in ROOTS {
        walk_rs(&root.join(r), &mut files)?;
    }
    files.sort();
    let mut sites = Vec::new();
    for f in &files {
        sites.extend(scan_file(f, &root)?);
    }
    Ok(sites)
}

type SiteKey = (String, String, String);
type Inventory = BTreeMap<SiteKey, VecDeque<(String, String, String, String)>>;

fn site_number(id: &str) -> u32 {
    let n = id
        .strip_prefix('D')
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or_default();
    assert!(
        n > 0 && id == format!("D{n:04}"),
        "invalid diagnostic id {id}"
    );
    n
}

fn read_inventory(tsv: &str) -> Inventory {
    let mut inventory = Inventory::new();
    let mut ids = std::collections::BTreeSet::new();
    for line in tsv.lines().skip(1) {
        let cols: Vec<_> = line.split('\t').collect();
        let [location, category, template, status, class, id] = cols.as_slice() else {
            panic!("invalid inventory row: {line}");
        };
        let number = site_number(id);
        assert!(ids.insert(number), "duplicate diagnostic id {id}");
        let (file, _) = location.rsplit_once(':').expect("expected file:line");
        let key = (file.to_string(), category.to_string(), template.to_string());
        inventory.entry(key).or_default().push_back((
            location.to_string(),
            status.to_string(),
            class.to_string(),
            id.to_string(),
        ));
    }
    inventory
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A matrix pin that is not in the errf!/err_here inventory is still valid
/// when the referenced file:line exists and carries an error-producing
/// construct (the wider diagnostic surface: `Error::fault`, `directed`,
/// `Err(format!`, config wrappers, warning emitters).
fn line_is_error_site(pin: &str) -> bool {
    if let Some((file, marker)) = pin.split_once('@') {
        return !marker.trim().is_empty()
            && fs::read_to_string(fitshc_root().join(file))
                .is_ok_and(|source| normalize(&source).contains(&normalize(marker)));
    }
    let Some((rel, line)) = pin.rsplit_once(':') else {
        return false;
    };
    let Ok(n) = line.parse::<usize>() else {
        return false;
    };
    let path = fitshc_root().join(rel);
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
    const MARKERS: [&str; 11] = [
        "fail!(",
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

fn main() {
    // Only a deliberate invocation without arguments refreshes the file.
    let mut check = false;
    let mut strict = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--check" => check = true,
            "--strict" => {
                strict = true;
                check = true;
            }
            "-h" | "--help" => {
                println!("diag_manifest [--check] [--strict]");
                println!("Run without arguments to refresh diagnostics.tsv.");
                println!("Both checks are read-only. Strict mode also rejects unassigned sites.");
                return;
            }
            _ => {
                eprintln!("diag_manifest: unknown argument {arg} (try --help)");
                std::process::exit(2);
            }
        }
    }

    let sites = match scan_all() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("diag_manifest: scan failed: {e}");
            std::process::exit(2);
        }
    };

    let tsv_path = manifest_dir().join(TSV_REL);
    let old_tsv = fs::read_to_string(&tsv_path).unwrap_or_default();
    let mut inventory = read_inventory(&old_tsv);
    let mut last_id = inventory
        .values()
        .flatten()
        .map(|row| site_number(&row.3))
        .max()
        .unwrap_or_default();
    let cases: BTreeMap<_, _> = diagnostic_cases::diagnostic_points().collect();
    let mut stale_pins = Vec::new();
    if cases.len() != diagnostic_cases::diagnostic_points().count() {
        stale_pins.push("duplicate diagnostic case key".to_owned());
    }
    let mut missing = Vec::new();
    let mut drifted = Vec::new();
    let mut exemption_sites = BTreeMap::new();
    let mut pinned = 0;
    let mut units = 0;
    let mut invariants = 0;
    let mut classes = BTreeMap::new();
    let mut exempt = 0;
    let mut gaps = Vec::new();
    let mut out = String::from("file:line\tcategory\ttemplate\tstatus\tclass\tsite_id\n");
    for site in &sites {
        let category = site.category();
        let id = (site.file.clone(), category.clone(), site.template.clone());
        let (status, class, site_id) = inventory
            .get_mut(&id)
            .and_then(VecDeque::pop_front)
            .map(|(location, status, class, site_id)| {
                if location != site.key() {
                    drifted.push(format!("{site_id} {location} moved to {}", site.key()));
                }
                (status, class, site_id)
            })
            .unwrap_or_else(|| {
                missing.push(site.key());
                last_id += 1;
                ("TODO".into(), "TODO".into(), format!("D{last_id:04}"))
            });
        *classes.entry(class.clone()).or_insert(0usize) += 1;
        let internal = class == "invariant";
        if !matches!(class.as_str(), "input" | "limit" | "invariant" | "TODO")
            || (class == "TODO" && status != "TODO")
            || (!internal && (status.starts_with("proof:") || status.starts_with("exempt:")))
        {
            stale_pins.push(format!(
                "{} inconsistent class {class} for {status}",
                site.key()
            ));
        }
        if let Some(key) = status.strip_prefix("case:") {
            pinned += 1;
            let matches = cases
                .get(key)
                .and_then(|p| p.split_once('@'))
                .is_some_and(|(file, marker)| file == site.file && site.template.contains(marker));
            if !matches {
                stale_pins.push(format!(
                    "{} refers to unknown or mismatched {status}",
                    site.key()
                ));
            }
        } else if let Some(name) = status.strip_prefix("unit:") {
            if !name.contains("::") || name.chars().any(char::is_whitespace) {
                stale_pins.push(format!("{} invalid unit test {name}", site.key()));
            }
            units += 1;
        } else if let Some(proof) = status.strip_prefix("proof:") {
            if !proof.split_once(" | ").is_some_and(|(test, reason)| {
                test.contains("::")
                    && !test.chars().any(char::is_whitespace)
                    && !reason.trim().is_empty()
            }) {
                stale_pins.push(format!("{} needs an invariant test and reason", site.key()));
            }
            invariants += 1;
        } else if let Some(id) = status.strip_prefix("exempt:") {
            if id.trim().is_empty() || exemption_sites.insert(id.to_owned(), site).is_some() {
                stale_pins.push(format!(
                    "{} invalid or duplicate exemption {id}",
                    site.key()
                ));
            }
            exempt += 1;
        } else {
            gaps.push(site.key());
        }
        writeln!(
            out,
            "{}\t{category}\t{}\t{status}\t{class}\t{site_id}",
            site.key(),
            site.template
        )
        .unwrap();
    }

    if !check {
        let fresh = missing.len();
        let carried = sites.len() - fresh;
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
    // Remaining inventory rows refer to removed or changed diagnostics.
    let mut dangling_status = Vec::new();
    for (location, status, _, id) in inventory.into_values().flatten() {
        if status != "TODO" {
            dangling_status.push(format!("{id} {location} -> {status}"));
        }
        drifted.push(location);
    }
    let scanned = sites
        .iter()
        .map(|site| (site.key(), site))
        .collect::<BTreeMap<_, _>>();

    // 2. pin + exemption cross-validation.
    let exempt_src = fs::read_to_string(manifest_dir().join(EXEMPT_REL)).unwrap_or_default();
    let mut pin_count = 0usize;
    let mut source_pins = 0usize;
    for (key, p) in cases {
        pin_count += 1;
        if !scanned.contains_key(p) && !line_is_error_site(p) {
            stale_pins.push(format!("matrix {key} {p}"));
        } else if !scanned.contains_key(p) {
            // Pinned outside the errf!/err_here inventory (Error::fault,
            // directed(, Err(format!, config wrappers): validated against
            // the live source line, not the TSV denominator.
            source_pins += 1;
        }
    }
    let mut exempt_refs = 0usize;
    for row in exempt_src
        .lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
    {
        exempt_refs += 1;
        let mut cols = row.splitn(3, '\t');
        let id = cols.next().unwrap_or_default();
        let marker = cols.next().and_then(|s| s.split_once('@'));
        let reason = cols.next().unwrap_or_default();
        let matches = exemption_sites
            .remove(id)
            .zip(marker)
            .is_some_and(|(site, (file, text))| {
                file == site.file && !text.trim().is_empty() && site.template.contains(text)
            });
        if !matches || reason.trim().is_empty() {
            stale_pins.push(format!("unknown, duplicate or incomplete exemption {id}"));
        }
    }
    for id in exemption_sites.keys() {
        stale_pins.push(format!("missing exemption {id}"));
    }

    let total = sites.len();
    let todo = total.saturating_sub(pinned + units + exempt + invariants);
    let pct = if total == 0 {
        100.0
    } else {
        (pinned + units + exempt + invariants) as f64 * 100.0 / total as f64
    };

    println!("diag_manifest --check");
    println!("  total sites        : {total}");
    for (class, count) in classes {
        println!("  class {class:<13}: {count}");
    }
    println!("  pinned (case:...)  : {pinned}");
    println!("  unit test sites    : {units}");
    println!("  invariant proofs   : {invariants}");
    println!("  exempt (exempt:..) : {exempt}");
    println!("  TODO backlog       : {todo}");
    println!("  assigned           : {pct:.1}%  (tests and exemptions)");
    println!("  matrix cases: {pin_count}   exemptions.tsv refs: {exempt_refs}");
    println!("  source anchors checked directly: {source_pins}");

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
    if strict && (units > 0 || invariants > 0) {
        let verifier = manifest_dir().join("../scripts/verify_sites.py");
        let verified = std::process::Command::new("python3")
            .arg(verifier)
            .arg("--inventory")
            .arg(tsv_path)
            .status()
            .expect("start the diagnostic site verifier");
        if !verified.success() {
            std::process::exit(1);
        }
    }
    println!("diag_manifest --check: OK");
}
