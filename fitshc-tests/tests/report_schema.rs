//! hard-h14 (FITSHC-HARDENING plan §H14) — the REPORT CONTRACT: `--json`,
//! `--junit` and `gas-report --json` are machine-facing surfaces, so their
//! shape is law. Every test here drives the REAL binary
//! (`env!("CARGO_BIN_EXE_fitshc")`) against fixtures copied into
//! self-deleting scratch dirs; no repo file is ever written.
//!
//! Groups (plan §H14 items 1–4 + snapshot law):
//!   A `--json` top-level + nested schema pinned by strict typed parsing
//!     (closed field sets — the whitelist-comparison form of
//!     `deny_unknown_fields`, no new dev-dependency)
//!   B `--junit` counts / time fields / escaping round trip (quotes, angle
//!     brackets, control characters) in test names and failure texts
//!   C `gas-report --json --segments` bucket aggregation vs the lock file
//!     source (crafted locks + the committed `defi-tests` corpus)
//!   D path-leak scan: no absolute path in any report carrier
//!   E committed schema snapshots (`tests/fixtures/report-schema/`) —
//!     actual outputs must conform; a report change without a snapshot
//!     change is a red test (a change is a diff)
//!   F cross-surface: `--json` + `--junit` together stay consistent;
//!     directory-form per-file shards are independently parseable

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

// ===========================================================================
// Harness (same pattern as test_flag_matrix.rs)
// ===========================================================================

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Self-deleting scratch dir (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-report-schema-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }

    /// Copy fixture files (relative to `tests/fixtures/`) into the scratch.
    fn stage(&self, names: &[&str]) {
        for n in names {
            let src = fixtures_src().join(n);
            let dst = self.0.join(n);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).expect("create parent");
            }
            fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
        }
    }

    /// Stage `test-flags/pack` (the directory-form fixture).
    fn stage_pack(&self) {
        let src = fixtures_src().join("test-flags/pack");
        for entry in fs::read_dir(&src).unwrap() {
            let f = entry.unwrap().path();
            let dst = self.0.join("pack").join(f.file_name().unwrap());
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).expect("create pack dir");
            }
            fs::copy(&f, &dst).unwrap();
        }
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, name: &str, text: &str) {
        let dst = self.0.join(name);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).expect("create parent dir");
        }
        fs::write(dst, text).expect("write scratch file");
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug)]
struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_in(dir: &Path, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn the fitshc binary");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// `fitshc test <file> --state state.json [extra]` from the scratch dir.
fn run_test(dir: &Path, file: &str, extra: &[&str]) -> Out {
    let mut args = vec!["test", file, "--state", "state.json"];
    args.extend_from_slice(extra);
    run_in(dir, &args)
}

fn json_stdout(out: &Out, ctx: &str) -> Value {
    serde_json::from_str(out.stdout.trim())
        .unwrap_or_else(|e| panic!("{ctx}: stdout is one JSON document: {e}\n{}", out.stdout))
}

// ===========================================================================
// Shared fixture: the h2 pick pack (2 green roots + 1 red root).
// ===========================================================================

fn pick_scratch(tag: &str) -> Scratch {
    let scratch = Scratch::new(tag);
    scratch.stage(&["test-flags/pick.test.fitsh", "test-flags/state.json"]);
    // `stage` copies under test-flags/; the tests run on the flat names.
    fs::rename(
        scratch.path().join("test-flags/pick.test.fitsh"),
        scratch.path().join("pick.test.fitsh"),
    )
    .expect("flatten pick fixture");
    fs::rename(
        scratch.path().join("test-flags/state.json"),
        scratch.path().join("state.json"),
    )
    .expect("flatten state fixture");
    scratch
}

// ===========================================================================
// A — strict typed parsing of the `--json` document (closed field sets).
// The hand-rolled whitelist comparison below is the same contract serde's
// `deny_unknown_fields` gives (plus exact key sets, so a MISSING required
// key is a failure too) without adding a derive dependency to this crate.
// ===========================================================================

fn as_object<'a>(v: &'a Value, ctx: &str) -> &'a Map<String, Value> {
    v.as_object()
        .unwrap_or_else(|| panic!("{ctx}: expected a JSON object, got {v}"))
}

/// Exact key-set check: missing required keys and unknown keys both fail
/// (plan §H14.1 "the field set is closed").
fn expect_exact_keys(m: &Map<String, Value>, want: &[&str], ctx: &str) {
    let mut have: Vec<&str> = m.keys().map(|s| s.as_str()).collect();
    have.sort_unstable();
    let mut expect: Vec<&str> = want.to_vec();
    expect.sort_unstable();
    assert_eq!(
        have, expect,
        "{ctx}: field set must be exactly {expect:?} (closed schema), got {have:?} in {m:?}"
    );
}

fn get_u64(m: &Map<String, Value>, key: &str, ctx: &str) -> u64 {
    m.get(key)
        .unwrap_or_else(|| panic!("{ctx}: missing `{key}`: {m:?}"))
        .as_u64()
        .unwrap_or_else(|| panic!("{ctx}: `{key}` must be a uint: {m:?}"))
}

fn get_bool(m: &Map<String, Value>, key: &str, ctx: &str) -> bool {
    m.get(key)
        .unwrap_or_else(|| panic!("{ctx}: missing `{key}`: {m:?}"))
        .as_bool()
        .unwrap_or_else(|| panic!("{ctx}: `{key}` must be a boolean: {m:?}"))
}

fn get_string(m: &Map<String, Value>, key: &str, ctx: &str) -> String {
    m.get(key)
        .unwrap_or_else(|| panic!("{ctx}: missing `{key}`: {m:?}"))
        .as_str()
        .unwrap_or_else(|| panic!("{ctx}: `{key}` must be a string: {m:?}"))
        .to_string()
}

/// `null | string` (the file-level `error`).
fn get_opt_string(m: &Map<String, Value>, key: &str, ctx: &str) -> Option<String> {
    match m.get(key) {
        None => panic!("{ctx}: required `{key}` (null or string) missing: {m:?}"),
        Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(other) => panic!("{ctx}: `{key}` must be null or string: {other}"),
    }
}

/// Optional key: absent means absent; present must be a uint (`not_blessed`).
fn get_opt_u64(m: &Map<String, Value>, key: &str, ctx: &str) -> Option<u64> {
    match m.get(key) {
        None => None,
        Some(v) => Some(v.as_u64().unwrap_or_else(|| {
            panic!("{ctx}: conditional `{key}`, when present, must be a uint: {v}")
        })),
    }
}

/// One test root's report node — plan §H14.1: the per-root status/receipt
/// shape pinned field by field (`id` / `ok` / `failure`, exactly these).
#[derive(Debug, Clone, PartialEq)]
struct JRoot {
    id: String,
    ok: bool,
    /// The failure message; an EMPTY string on a passing root (the report
    /// carries the key unconditionally — pinned, not inferred).
    failure: String,
}

fn parse_root(v: &Value, ctx: &str) -> JRoot {
    let m = as_object(v, ctx);
    expect_exact_keys(m, &["id", "ok", "failure"], ctx);
    JRoot {
        id: get_string(m, "id", ctx),
        ok: get_bool(m, "ok", ctx),
        failure: get_string(m, "failure", ctx),
    }
}

/// One file's report shard (plan §H14.1 nested level). `lock` exists only
/// when a bless wrote the lock file; `not_blessed` only when non-zero.
#[derive(Debug)]
struct JFile {
    file: String,
    passed: u64,
    failed: u64,
    lock_mismatch: u64,
    error: Option<String>,
    roots: Vec<JRoot>,
    lock: Option<String>,
    not_blessed: Option<u64>,
}

fn parse_file(v: &Value, ctx: &str) -> JFile {
    let m = as_object(v, ctx);
    // The conditional keys may be absent (a fresh run has no `lock`; a
    // non-bless run has no `not_blessed`) but never replaced by anything
    // else — the closed set is base + whichever conditionals fired.
    let mut want: Vec<&str> = vec![
        "file",
        "passed",
        "failed",
        "lock_mismatch",
        "error",
        "roots",
    ];
    if m.contains_key("lock") {
        want.push("lock");
    }
    if m.contains_key("not_blessed") {
        want.push("not_blessed");
    }
    expect_exact_keys(m, &want, ctx);
    let roots = m["roots"]
        .as_array()
        .unwrap_or_else(|| panic!("{ctx}: `roots` must be an array: {m:?}"))
        .iter()
        .enumerate()
        .map(|(i, r)| parse_root(r, &format!("{ctx}.roots[{i}]")))
        .collect();
    JFile {
        file: get_string(m, "file", ctx),
        passed: get_u64(m, "passed", ctx),
        failed: get_u64(m, "failed", ctx),
        lock_mismatch: get_u64(m, "lock_mismatch", ctx),
        error: get_opt_string(m, "error", ctx),
        roots,
        lock: match m.get("lock") {
            None => None,
            Some(v) => Some(
                v.as_str()
                    .unwrap_or_else(|| panic!("{ctx}: conditional `lock` must be a string: {v}"))
                    .to_string(),
            ),
        },
        not_blessed: get_opt_u64(m, "not_blessed", ctx),
    }
}

/// The whole run's document (plan §H14.1 top level).
#[derive(Debug)]
struct JDoc {
    files: Vec<JFile>,
    passed: u64,
    failed: u64,
    lock_mismatch: u64,
    errors: u64,
    not_blessed: Option<u64>,
}

fn parse_doc(v: &Value, ctx: &str) -> JDoc {
    let m = as_object(v, ctx);
    let mut want: Vec<&str> = vec!["files", "passed", "failed", "lock_mismatch", "errors"];
    if m.contains_key("not_blessed") {
        want.push("not_blessed");
    }
    expect_exact_keys(m, &want, ctx);
    let files = m["files"]
        .as_array()
        .unwrap_or_else(|| panic!("{ctx}: `files` must be an array: {m:?}"))
        .iter()
        .enumerate()
        .map(|(i, f)| parse_file(f, &format!("{ctx}.files[{i}]")))
        .collect();
    JDoc {
        files,
        passed: get_u64(m, "passed", ctx),
        failed: get_u64(m, "failed", ctx),
        lock_mismatch: get_u64(m, "lock_mismatch", ctx),
        errors: get_u64(m, "errors", ctx),
        not_blessed: get_opt_u64(m, "not_blessed", ctx),
    }
}

// ===========================================================================
// E — the committed shape snapshots (tests/fixtures/report-schema/) and the
// validator that walks actual outputs against them.
// ===========================================================================

fn schema_snapshot(name: &str) -> Value {
    let p = fixtures_src().join("report-schema").join(name);
    let text = fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("schema snapshot {} is strict JSON: {e}", p.display()))
}

/// Walk one JSON value against a snapshot node. Node vocabulary:
/// `object` (closed `fields`, per-field `optional`), `array` (`items`),
/// `uint` / `string` / `boolean` / `null`, `any_of` (`of`).
fn validate_shape(v: &Value, node: &Value, path: &str) -> Result<(), String> {
    let ty = node["type"]
        .as_str()
        .ok_or_else(|| format!("{path}: snapshot node has no `type`: {node}"))?;
    match ty {
        "object" => {
            let m = v
                .as_object()
                .ok_or_else(|| format!("{path}: expected object, got {v}"))?;
            let fields = node["fields"]
                .as_object()
                .ok_or_else(|| format!("{path}: object node has no `fields` map"))?;
            for (key, sub) in fields {
                match m.get(key) {
                    Some(child) => validate_shape(child, sub, &format!("{path}.{key}"))?,
                    None => {
                        if sub.get("optional") != Some(&json!(true)) {
                            return Err(format!("{path}: missing required key `{key}`"));
                        }
                    }
                }
            }
            for key in m.keys() {
                if !fields.contains_key(key) {
                    return Err(format!(
                        "{path}: unknown field `{key}` — closed snapshot violated (change \
                         report-schema/*.schema.json in the same commit)"
                    ));
                }
            }
            Ok(())
        }
        "array" => {
            let items = v
                .as_array()
                .ok_or_else(|| format!("{path}: expected array, got {v}"))?;
            let sub = &node["items"];
            for (i, item) in items.iter().enumerate() {
                validate_shape(item, sub, &format!("{path}[{i}]"))?;
            }
            Ok(())
        }
        "any_of" => {
            let branches = node["of"]
                .as_array()
                .ok_or_else(|| format!("{path}: any_of node has no `of` list"))?;
            for sub in branches {
                if validate_shape(v, sub, path).is_ok() {
                    return Ok(());
                }
            }
            Err(format!("{path}: matches no allowed shape in any_of: {v}"))
        }
        "uint" => v
            .is_u64()
            .then_some(())
            .ok_or_else(|| format!("{path}: expected uint, got {v}")),
        "string" => v
            .is_string()
            .then_some(())
            .ok_or_else(|| format!("{path}: expected string, got {v}")),
        "boolean" => v
            .is_boolean()
            .then_some(())
            .ok_or_else(|| format!("{path}: expected boolean, got {v}")),
        "null" => v
            .is_null()
            .then_some(())
            .ok_or_else(|| format!("{path}: expected null, got {v}")),
        other => Err(format!("{path}: snapshot uses unknown type `{other}`")),
    }
}

fn expect_conforms(v: &Value, snapshot: &Value, ctx: &str) {
    validate_shape(v, snapshot, "$").unwrap_or_else(|e| {
        panic!("{ctx}: output violates the committed schema snapshot: {e}\n{v}")
    });
}

// ===========================================================================
// B/E — a minimal XML reader for the `--junit` document. It is INTENTIONALLY
// strict: a raw `<` in text, a raw `"` in an attribute, or an unknown entity
// (`&foo;`) is a parse error — so "the parser accepted it" IS the
// well-formedness/escaping proof, and the round trip is:
// writer esc() → XML → this parser's unescape → original text.
// (Attribute values keep raw newlines verbatim: that is what the writer
// emits; XML attribute normalization is deliberately not applied.)
// ===========================================================================

#[derive(Debug, Clone)]
struct XmlEl {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlEl>,
    /// Trimmed character data directly inside this element.
    text: String,
}

/// The five named entities the writer emits — nothing else may appear.
fn unescape(text: &str, ctx: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let entity = ["&amp;", "&lt;", "&gt;", "&quot;", "&apos;"]
            .iter()
            .find(|e| after.starts_with(**e))
            .unwrap_or_else(|| {
                panic!(
                    "{ctx}: raw or unknown entity at '{}…' — the junit writer must escape \
                     every & as a named entity",
                    after.chars().take(12).collect::<String>()
                )
            });
        out.push(match *entity {
            "&amp;" => '&',
            "&lt;" => '<',
            "&gt;" => '>',
            "&quot;" => '"',
            _ => '\'',
        });
        rest = &rest[i + entity.len()..];
    }
    out.push_str(rest);
    out
}

struct XmlReader<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> XmlReader<'a> {
    fn eat(&mut self, tok: &str, ctx: &str) {
        assert!(
            self.s[self.i..].starts_with(tok),
            "{ctx}: expected `{tok}` at byte {}: {}",
            self.i,
            &self.s[self.i..(self.i + 40).min(self.s.len())]
        );
        self.i += tok.len();
    }

    fn skip_ws(&mut self) {
        while self.s[self.i..].starts_with(|c: char| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }

    fn name(&mut self, ctx: &str) -> String {
        let start = self.i;
        while self.s[self.i..]
            .starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == '.')
        {
            self.i += 1;
        }
        assert!(self.i > start, "{ctx}: expected a name at byte {}", self.i);
        self.s[start..self.i].to_string()
    }

    /// One element (children + character data) starting at `<`.
    fn element(&mut self, ctx: &str) -> XmlEl {
        self.eat("<", ctx);
        let name = self.name(ctx);
        let mut attrs = Vec::new();
        loop {
            self.skip_ws();
            if self.s[self.i..].starts_with("/>") {
                self.i += 2;
                return XmlEl {
                    name,
                    attrs,
                    children: Vec::new(),
                    text: String::new(),
                };
            }
            if self.s[self.i..].starts_with('>') {
                self.i += 1;
                break;
            }
            let key = self.name(ctx);
            self.eat("=", ctx);
            self.eat("\"", ctx);
            let vstart = self.i;
            let vend = self.s[vstart..]
                .find('"')
                .unwrap_or_else(|| panic!("{ctx}: unterminated attribute `{key}`"))
                + vstart;
            let raw = &self.s[vstart..vend];
            assert!(
                !raw.contains('<'),
                "{ctx}: attribute `{key}` carries a raw `<` — not escaped"
            );
            let val = unescape(raw, &format!("{ctx}: attr {key}"));
            attrs.push((key, val));
            self.i = vend + 1;
        }
        // Content: text + child elements until `</name>`.
        let mut children = Vec::new();
        let mut text = String::new();
        loop {
            let tstart = self.i;
            let tstop = self.s[self.i..]
                .find('<')
                .unwrap_or_else(|| panic!("{ctx}: element `{name}` never closes"))
                + self.i;
            // `unescape` panics on a raw or unknown entity — that IS the
            // validation (a raw `&` or `<` in text is a report bug).
            let chunk = unescape(&self.s[tstart..tstop], &format!("{ctx}: text"));
            text.push_str(&chunk);
            self.i = tstop;
            if self.s[self.i..].starts_with("</") {
                self.i += 2;
                let close = self.name(ctx);
                assert_eq!(
                    close, name,
                    "{ctx}: mismatched close tag `</{close}>` for `<{name}>`"
                );
                self.eat(">", ctx);
                return XmlEl {
                    name,
                    attrs,
                    children,
                    text: text.trim().to_string(),
                };
            }
            children.push(self.element(&format!("{ctx}: child of {name}")));
        }
    }
}

fn parse_xml(doc: &str, ctx: &str) -> XmlEl {
    let mut r = XmlReader { s: doc, i: 0 };
    if doc.starts_with("<?xml") {
        let end = doc.find("?>").expect("{ctx}: unterminated XML declaration") + 2;
        r.i = end;
    }
    r.skip_ws();
    let root = r.element(ctx);
    r.skip_ws();
    assert!(
        r.i == doc.len(),
        "{ctx}: trailing content after the root element at byte {}: {}",
        r.i,
        &doc[r.i..(r.i + 40).min(doc.len())]
    );
    root
}

fn xml_attr<'a>(el: &'a XmlEl, key: &str, ctx: &str) -> &'a str {
    el.attrs
        .iter()
        .find(|(k, _)| k == key)
        .unwrap_or_else(|| panic!("{ctx}: missing attribute `{key}` in <{}>", el.name))
        .1
        .as_str()
}

/// Snapshot attribute grammar (see junit-report.schema.json `attr_types`).
fn check_attr_type(value: &str, spec: &str, ctx: &str) -> Result<(), String> {
    if let Some(want) = spec.strip_prefix("const:") {
        if value != want {
            return Err(format!(
                "{ctx}: attribute must be the constant `{want}`, got `{value}`"
            ));
        }
        return Ok(());
    }
    match spec {
        "uint" => {
            if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("{ctx}: attribute must be uint, got `{value}`"));
            }
        }
        "secs" => {
            let parts: Vec<&str> = value.split('.').collect();
            let ok = parts.len() == 2
                && !parts[0].is_empty()
                && parts[0].bytes().all(|b| b.is_ascii_digit())
                && parts[1].len() == 3
                && parts[1].bytes().all(|b| b.is_ascii_digit());
            if !ok {
                return Err(format!(
                    "{ctx}: attribute must be secs (d+.ddd, millisecond resolution), got `{value}`"
                ));
            }
        }
        "string" => {}
        other => return Err(format!("{ctx}: snapshot attr type `{other}` unsupported")),
    }
    Ok(())
}

/// Walk the parsed document against the junit snapshot (element/attr
/// signature law). `children` bounds: `min` (default 0), `max` (absent =
/// unbounded); element and attribute sets are closed.
fn validate_junit(el: &XmlEl, node: &Value, path: &str) -> Result<(), String> {
    let want = node["element"]
        .as_str()
        .ok_or_else(|| format!("{path}: junit snapshot node has no `element`"))?;
    if el.name != want {
        return Err(format!("{path}: expected <{want}>, got <{}>", el.name));
    }
    let attrs = node["attrs"]
        .as_object()
        .ok_or_else(|| format!("{path}: junit snapshot node <{want}> has no `attrs` map"))?;
    for (key, actual) in &el.attrs {
        let spec = attrs
            .get(key)
            .and_then(|s| s.as_str())
            .ok_or_else(|| format!("{path}: <{want}> carries unknown attribute `{key}`"))?;
        check_attr_type(actual, spec, &format!("{path}.@{key}"))?;
    }
    for key in attrs.keys() {
        if !el.attrs.iter().any(|(k, _)| k == key) {
            return Err(format!("{path}: <{want}> missing attribute `{key}`"));
        }
    }
    let text_may = node["text"].as_bool().unwrap_or(false);
    if text_may {
        if el.text.is_empty() {
            return Err(format!("{path}: <{want}> must carry the failure text"));
        }
    } else if !el.text.is_empty() {
        return Err(format!(
            "{path}: <{want}> must not carry text: `{}`",
            el.text
        ));
    }
    // A node without a `children` list allows no child elements.
    let no_children: Vec<Value> = Vec::new();
    let schema_children = node["children"].as_array().unwrap_or(&no_children);
    for child in &el.children {
        let def = schema_children
            .iter()
            .find(|d| d["element"].as_str() == Some(child.name.as_str()))
            .ok_or_else(|| {
                format!(
                    "{path}: <{want}> carries unknown child element <{}>",
                    child.name
                )
            })?;
        validate_junit(child, def, &format!("{path}.{}", child.name))?;
    }
    for def in schema_children {
        let cname = def["element"].as_str().unwrap_or_default();
        let n = el.children.iter().filter(|c| c.name == cname).count();
        let min = def["min"].as_u64().unwrap_or(0);
        if (n as u64) < min {
            return Err(format!(
                "{path}: <{want}> needs >= {min} <{cname}>, got {n}"
            ));
        }
        if let Some(max) = def["max"].as_u64() {
            if (n as u64) > max {
                return Err(format!(
                    "{path}: <{want}> allows <= {max} <{cname}>, got {n}"
                ));
            }
        }
    }
    Ok(())
}

fn expect_junit_conforms(doc: &str, ctx: &str) -> XmlEl {
    let root = parse_xml(doc, ctx);
    let snap = schema_snapshot("junit-report.schema.json");
    validate_junit(&root, &snap, "$")
        .unwrap_or_else(|e| panic!("{ctx}: junit output violates the snapshot: {e}\n{doc}"));
    root
}

// ===========================================================================
// C — an independent lock parser: the gas-report numbers must be derived
// from the lock file's own `gas = compute A resource B storage C` lines and
// nothing else, so the test re-parses the SAME bytes and compares.
// ===========================================================================

struct LockSeg {
    id: String,
    gas: (u64, u64, u64),
    has_gas_line: bool,
}

fn parse_lock_gas(text: &str, ctx: &str) -> Vec<LockSeg> {
    let mut lines = text.lines();
    let magic = lines.next().unwrap_or_default().trim_end();
    assert!(
        magic.starts_with("# fitshc test lock v"),
        "{ctx}: not a fitshc lock (input snippet: `{magic}`) — expected the lock magic first line"
    );
    let mut segs = Vec::new();
    for line in lines {
        let line = line.trim_end();
        if let Some(id) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            segs.push(LockSeg {
                id: id.to_string(),
                gas: (0, 0, 0),
                has_gas_line: false,
            });
        } else if let Some(rest) = line.strip_prefix("gas ") {
            let seg = segs
                .last_mut()
                .unwrap_or_else(|| panic!("{ctx}: gas line before any [entry]: `{line}`"));
            // `gas = compute A resource B storage C` — an optional `=`
            // (same tolerant law as the tool's parse_gas_line).
            let rest = rest.strip_prefix('=').unwrap_or(rest).trim();
            let mut it = rest.split_whitespace();
            let mut gas = (0u64, 0u64, 0u64);
            while let Some(key) = it.next() {
                let value: u64 = it
                    .next()
                    .unwrap_or_else(|| panic!("{ctx}: gas key `{key}` without a value"))
                    .parse()
                    .unwrap_or_else(|e| panic!("{ctx}: gas key `{key}`: {e} (line `{line}`)"));
                match key {
                    "compute" => gas.0 = value,
                    "resource" => gas.1 = value,
                    "storage" => gas.2 = value,
                    _ => {} // v2 may append more pairs; ignored like the tool does
                }
            }
            seg.gas = gas;
            seg.has_gas_line = true;
        }
        // Every other line (result/log/change/setting/revert) is not a gas
        // carrier — ignored, same law as the tool's tolerant parsing.
    }
    segs
}

// ===========================================================================
// D — the path-leak scan. The reports echo caller-supplied path strings
// verbatim (the as-given contract for `file`/`path`/`lock` and error
// messages), so every invocation here is relative; then no carrier may
// contain any absolute path prefix at all.
// ===========================================================================

fn assert_no_machine_path_leak(text: &str, ctx: &str) {
    let needles = [
        std::env::temp_dir().to_string_lossy().into_owned(),
        "/media/jji".to_string(),
        "/home/".to_string(),
    ];
    for needle in &needles {
        assert!(
            !text.contains(needle.as_str()),
            "{ctx}: report carrier leaks an absolute path fragment `{needle}`:\n{}",
            text.lines()
                .find(|l| l.contains(needle.as_str()))
                .unwrap_or("")
        );
    }
}

/// Scratch runs add their own unique scratch dir name as a needle (nothing
/// under the scratch may leak either).
fn assert_no_path_leak(text: &str, scratch: &Path, ctx: &str) {
    assert_no_machine_path_leak(text, ctx);
    let needle = scratch.file_name().unwrap().to_string_lossy().into_owned();
    assert!(
        !text.contains(needle.as_str()),
        "{ctx}: report carrier leaks the scratch path fragment `{needle}`:\n{}",
        text.lines()
            .find(|l| l.contains(needle.as_str()))
            .unwrap_or("")
    );
}

// ===========================================================================
// A — `--json` schema
// ===========================================================================

/// The red run: every node pinned field by field (plan §H14.1).
#[test]
fn a_json_schema_red_run_is_fully_pinned() {
    let scratch = pick_scratch("a-red");
    let dir = scratch.path();
    let out = run_test(dir, "pick.test.fitsh", &["--json"]);
    assert_eq!(out.code, 1, "the red root fails the run: {out:?}");
    let doc = json_stdout(&out, "red json");
    let d = parse_doc(&doc, "red run");

    // Top level: totals over the single file.
    assert_eq!(d.files.len(), 1, "{doc}");
    assert_eq!(
        (d.passed, d.failed, d.lock_mismatch, d.errors),
        (2, 1, 1, 0),
        "top totals: passed=2 failed=1 lock_mismatch=1 errors=0 (the fresh scratch has no lock): {doc}"
    );
    assert!(
        d.not_blessed.is_none(),
        "not_blessed only on a bless: {doc}"
    );

    // File level.
    let f = &d.files[0];
    assert_eq!(f.file, "pick.test.fitsh", "the entry path as given: {doc}");
    assert_eq!((f.passed, f.failed), (2, 1), "{doc}");
    assert_eq!(
        f.lock_mismatch, 1,
        "no lock file yet → one mismatch detail: {doc}"
    );
    assert_eq!(f.error, None, "the run produced comparable results: {doc}");
    assert!(
        f.lock.is_none(),
        "lock key only when a bless wrote it: {doc}"
    );
    assert!(f.not_blessed.is_none(), "{doc}");

    // Root level: the status/receipt shape pinned per field.
    let want: [(&str, bool); 3] = [
        ("pick::green_a", true),
        ("pick::green_b", true),
        ("pick::red", false),
    ];
    assert_eq!(d.files[0].roots.len(), 3, "{doc}");
    for (root, (id, ok)) in d.files[0].roots.iter().zip(&want) {
        assert_eq!(&root.id, id, "execution order is lock order: {doc}");
        assert_eq!(root.ok, *ok, "{id}: {doc}");
        if *ok {
            assert_eq!(
                root.failure, "",
                "a passing root carries `failure` as the EMPTY string (pinned shape): {doc}"
            );
        } else {
            assert!(
                root.failure.contains("require failed"),
                "the red root's failure carries the receipt message: {}",
                root.failure
            );
        }
    }
}

/// The conditional keys: a bless adds `lock` + `not_blessed`; the green run
/// shape is byte-stable (neither key anywhere).
#[test]
fn a_json_schema_conditional_keys_and_green_shape() {
    let scratch = pick_scratch("a-bless");
    let dir = scratch.path();

    let out = run_test(dir, "pick.test.fitsh", &["--json", "--bless"]);
    assert_eq!(out.code, 1, "the withheld red still fails the run: {out:?}");
    let d = parse_doc(&json_stdout(&out, "bless json"), "bless run");
    assert_eq!(
        d.not_blessed,
        Some(1),
        "the failed red is withheld: {out:?}"
    );
    let f = &d.files[0];
    assert_eq!(f.not_blessed, Some(1), "{out:?}");
    assert_eq!(
        f.lock.as_deref(),
        Some("pick.test.fitsh.lock"),
        "the `lock` key is the flavor-scoped lock path as given (relative): {out:?}"
    );

    // Green run: exit 0 and NEITHER conditional key anywhere.
    let out = run_test(dir, "pick.test.fitsh", &["--json", "pick::green_a"]);
    assert_eq!(out.code, 0, "{out:?}");
    let doc = json_stdout(&out, "green json");
    let d = parse_doc(&doc, "green run");
    assert!(d.not_blessed.is_none(), "{doc}");
    assert!(
        d.files
            .iter()
            .all(|f| f.lock.is_none() && f.not_blessed.is_none()),
        "{doc}"
    );
    let text = serde_json::to_string(&doc).unwrap();
    assert!(
        !text.contains("not_blessed") && !text.contains("\"lock\""),
        "the green-run document shape is byte-stable (conditional keys absent): {text}"
    );

    // A file-level error face: `error` flips to the message, roots empty.
    let out = run_test(dir, "pick.test.fitsh", &["--json", "--state", "nope.json"]);
    assert_eq!(out.code, 1, "{out:?}");
    let d = parse_doc(&json_stdout(&out, "error json"), "error run");
    let f = &d.files[0];
    assert_eq!(f.roots.len(), 0, "no roots without state: {out:?}");
    assert!(
        f.error
            .as_deref()
            .is_some_and(|e| e.contains("reading nope.json")),
        "the file-level error is the report's `error` field: {out:?}"
    );
    assert_eq!(d.errors, 1, "{out:?}");
}

// ===========================================================================
// B — `--junit` counts, times, escaping
// ===========================================================================

/// Counts and time fields: totals derive from per-suite cases + the lock /
/// error cases; every time attribute is seconds with millisecond resolution
/// and the root total is the sum of the suite times.
#[test]
fn b_junit_counts_and_time_fields() {
    let scratch = pick_scratch("b-counts");
    let dir = scratch.path();

    // Fresh scratch: the red selector run renders TWO cases (the red's
    // failure node + the `lock` failure case).
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--junit", "report.xml", "pick::red"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let root = expect_junit_conforms(&scratch.read("report.xml"), "red selector junit");
    assert_eq!(root.name, "testsuites");
    assert_eq!(
        root.children.len(),
        1,
        "one document, one suite for the single file: {root:?}"
    );
    let suite = &root.children[0];
    assert_eq!(xml_attr(&root, "tests", "testsuites"), "2");
    assert_eq!(xml_attr(&root, "failures", "testsuites"), "2");
    assert_eq!(xml_attr(&root, "errors", "testsuites"), "0");
    let cases: Vec<&XmlEl> = suite
        .children
        .iter()
        .filter(|c| c.name == "testcase")
        .collect();
    assert_eq!(cases.len(), 2, "root case + lock case: {suite:?}");
    let lock_case = cases
        .iter()
        .find(|c| xml_attr(c, "name", "case") == "lock")
        .unwrap();
    assert_eq!(xml_attr(lock_case, "classname", "lock case"), "");
    assert_eq!(
        lock_case.children.len(),
        1,
        "the lock case carries its failure"
    );
    assert_eq!(lock_case.children[0].name, "failure");

    // A blessed green selector: one self-closing case, no failure nodes.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--bless", "pick::green_a", "--junit", "report.xml"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    let root = expect_junit_conforms(&scratch.read("report.xml"), "green junit");
    assert_eq!(xml_attr(&root, "tests", "testsuites"), "1");
    assert_eq!(xml_attr(&root, "failures", "testsuites"), "0");
    let suite = &root.children[0];
    let case = &suite.children[0];
    assert_eq!(xml_attr(case, "name", "case"), "green_a");
    assert_eq!(xml_attr(case, "classname", "case"), "pick");
    assert!(
        case.children.is_empty(),
        "a passing case self-closes (no failure/error children): {case:?}"
    );

    // Time fields: d+.ddd everywhere; testsuites.time == Σ suite times.
    let check_secs = |t: &str, ctx: &str| {
        let parts: Vec<&str> = t.split('.').collect();
        assert_eq!(parts.len(), 2, "{ctx} time shape: {t}");
        assert_eq!(
            parts[1].len(),
            3,
            "{ctx} time has millisecond resolution: {t}"
        );
        assert!(
            t.bytes().all(|b| b.is_ascii_digit() || b == b'.'),
            "{ctx} time is numeric: {t}"
        );
    };
    check_secs(xml_attr(&root, "time", "testsuites"), "testsuites");
    check_secs(xml_attr(suite, "time", "suite"), "suite");
    let suite_sum: f64 = root
        .children
        .iter()
        .map(|s| xml_attr(s, "time", "suite").parse::<f64>().unwrap())
        .sum();
    let total: f64 = xml_attr(&root, "time", "testsuites").parse().unwrap();
    assert!(
        (suite_sum - total).abs() < 0.002,
        "testsuites.time ({total}) must equal the sum of suite times ({suite_sum})"
    );
    let case_t = xml_attr(&suite.children[0], "time", "case");
    check_secs(case_t, "case");

    // A file-level error becomes an `<error>` case (counts as error, not
    // failure).
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--state", "nope.json", "--junit", "report.xml"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let root = expect_junit_conforms(&scratch.read("report.xml"), "error junit");
    assert_eq!(xml_attr(&root, "errors", "testsuites"), "1");
    assert_eq!(xml_attr(&root, "failures", "testsuites"), "0");
    let suite = &root.children[0];
    let err_case = suite
        .children
        .iter()
        .find(|c| xml_attr(c, "name", "case") == "error")
        .expect("the file-level error is its own case");
    assert_eq!(err_case.children[0].name, "error");
    assert!(
        xml_attr(&err_case.children[0], "message", "error node").contains("reading nope.json"),
        "the error node carries the io message: {err_case:?}"
    );
}

/// Escaping round trip (plan §H14.2): quotes / angle brackets / ampersands
/// / apostrophes injected through an assert's source line, a suite-name
/// file and an error message must survive the XML document byte-exactly
/// (recovered by the strict parser); control characters are dropped by the
/// junit carrier (XML 1.0 cannot represent them — pinned behavior) while
/// the JSON carrier keeps them (lossless).
#[test]
fn b_junit_escaping_round_trip() {
    let scratch = Scratch::new("b-esc");
    // Failure text route: the assert text is the raw trimmed source line.
    scratch.write(
        "esc.test.fitsh",
        "debug esc {\n    function red_meta() {\n        var q = 1\n        var q2 = 2\n        assert q == q2 // meta <&>\"x'y\n    }\n}\n",
    );
    // Suite-name route: every XML meta character in a file name (legal on
    // this filesystem).
    let suite_name = "me\"&<>'t.test.fitsh";
    scratch.write(
        suite_name,
        "debug m {\n    function okr() {\n        var x = 2\n        assert x == 2\n    }\n}\n",
    );
    let dir = scratch.path();

    // The red_meta run with BOTH carriers: json carries the failure text
    // verbatim; junit must round-trip the very same string. (No --state:
    // these synthetic fixtures default to the empty state.)
    let out = run_in(
        dir,
        &["test", "esc.test.fitsh", "--json", "--junit", "report.xml"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let d = parse_doc(&json_stdout(&out, "esc json"), "esc run");
    let failure = &d.files[0].roots[0].failure;
    assert!(
        failure.contains("<&>\"x'y"),
        "the json carrier keeps the meta characters verbatim: {failure}"
    );
    let root = expect_junit_conforms(&scratch.read("report.xml"), "esc junit");
    let case = &root.children[0]
        .children
        .iter()
        .find(|c| xml_attr(c, "name", "case") == "red_meta")
        .expect("the red_meta case");
    let node = &case.children[0];
    assert_eq!(node.name, "failure", "the failing case carries <failure>");
    let msg = xml_attr(node, "message", "failure node");
    assert_eq!(
        msg, node.text,
        "the failure node's attribute and body carry the SAME (independently escaped) string"
    );
    assert_eq!(
        msg, failure,
        "the junit failure round-trips to the json failure text byte-exactly:\n  xml:  {msg}\n  json: {failure}"
    );

    // Control characters: injected as \u{01}\u{1f} in the assert line.
    scratch.write(
        "ctl.test.fitsh",
        "debug esc {\n    function red_ctl() {\n        var q = 1\n        var q2 = 2\n        assert q == q2 // ctl \u{1}\u{1f}<&>\n    }\n}\n",
    );
    let out = run_in(
        dir,
        &["test", "ctl.test.fitsh", "--json", "--junit", "ctl.xml"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let d = parse_doc(&json_stdout(&out, "ctl json"), "ctl run");
    let failure = &d.files[0].roots[0].failure;
    assert!(
        failure.contains('\u{1}') && failure.contains('\u{1f}'),
        "the JSON carrier is lossless even for control characters: {failure:?}"
    );
    let root = expect_junit_conforms(&scratch.read("ctl.xml"), "ctl junit");
    let msg = xml_attr(
        &root.children[0].children[0].children[0],
        "message",
        "ctl failure node",
    );
    let dropped: String = failure
        .chars()
        .filter(|c| *c >= '\u{20}' || *c == '\n' || *c == '\t' || *c == '\r')
        .collect();
    assert_eq!(
        msg, dropped,
        "the junit carrier drops XML 1.0-unrepresentable control characters and keeps the rest byte-exactly:\n  xml:     {msg:?}\n  dropped: {dropped:?}"
    );

    // Suite name round trip: the meta-character file name survives in the
    // <testsuite name> attribute.
    let out = run_in(
        dir,
        &["test", suite_name, "--bless", "--junit", "suite.xml"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    let root = expect_junit_conforms(&scratch.read("suite.xml"), "suite-name junit");
    assert_eq!(
        xml_attr(&root.children[0], "name", "suite"),
        suite_name,
        "the suite name attribute round-trips every XML meta character"
    );

    // Error message route: a missing state file named with meta characters.
    let out = run_in(
        dir,
        &[
            "test",
            "esc.test.fitsh",
            "--state",
            "no<&>\"pe.json",
            "--junit",
            "err.xml",
        ],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let root = expect_junit_conforms(&scratch.read("err.xml"), "error-escape junit");
    let suite = &root.children[0];
    let err_case = suite
        .children
        .iter()
        .find(|c| xml_attr(c, "name", "case") == "error")
        .expect("the error case");
    let msg = xml_attr(&err_case.children[0], "message", "escaped error node");
    assert!(
        msg.contains("no<&>\"pe.json"),
        "the error message round-trips meta characters: {msg}"
    );
}

// ===========================================================================
// C — gas-report aggregation vs the lock source
// ===========================================================================

fn write_gas_locks(scratch: &Scratch) {
    // v2 with unknown header chunks and an unknown extra gas pair (ignored
    // by law); one settings-only segment without a gas line.
    scratch.write(
        "locks/gas-a.test.one.lock",
        "\
# fitshc test lock v2
# fitshc 1.0.0  params mainnet deadbeef  height 100000  kernels aabb  flavor debug  future chunk

[s::alpha]
gas = compute 10 resource 20 storage 30 priority 9
result = ok

[s::alpha#2]
gas = compute 1 resource 2 storage 3
result = ok

[s::beta]
hac alice = 1:248
result = ok
",
    );
    // v1, plain.
    scratch.write(
        "locks/gas-b.test.two.lock",
        "\
# fitshc test lock v1
# fitshc 1.0.0  params mainnet deadbeef  height 100000  kernels

[t::gamma]
gas = compute 5 resource 6 storage 7
result = ok

[t::delta]
gas = compute 0 resource 0 storage 0
result = ok
",
    );
}

/// The crafted corpus: typed parse of `--json --segments`, every number
/// cross-checked against an independent parse of the SAME lock bytes, the
/// `#N` segments summed per root, settings-only segments contributing zero
/// with `has_gas_line=false`, unknown keys ignored.
#[test]
fn c_gas_report_aggregation_matches_lock_source() {
    let scratch = Scratch::new("c-gas");
    write_gas_locks(&scratch);
    let dir = scratch.path();

    let out = run_in(dir, &["gas-report", "locks", "--json", "--segments"]);
    assert_eq!(out.code, 0, "{out:?}");
    let doc = json_stdout(&out, "gas json");
    expect_conforms(
        &doc,
        &schema_snapshot("gas-report.schema.json"),
        "gas report",
    );

    let files = doc["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "one shard per lock file, sorted: {doc}");
    assert_eq!(doc["segments"], json!(5), "3 + 2 lock segments: {doc}");
    assert_eq!(
        doc["roots"],
        json!(4),
        "s::alpha s::beta t::gamma t::delta: {doc}"
    );

    // File one: paths as given (relative), roots aggregated over #N blocks.
    let f0 = &files[0];
    assert_eq!(f0["path"], json!("locks/gas-a.test.one.lock"), "{doc}");
    let roots = f0["roots"].as_array().unwrap();
    assert_eq!(roots.len(), 2, "{doc}");
    assert_eq!(roots[0]["id"], json!("s::alpha"));
    assert_eq!(
        roots[0]["segments"],
        json!(2),
        "the #2 block sums into its base root"
    );
    assert_eq!(
        (
            roots[0]["compute"].clone(),
            roots[0]["resource"].clone(),
            roots[0]["storage"].clone(),
            roots[0]["total"].clone()
        ),
        (json!(11), json!(22), json!(33), json!(66)),
        "s::alpha = (10,20,30) + (1,2,3)"
    );
    assert_eq!(roots[1]["id"], json!("s::beta"));
    assert_eq!(roots[1]["segments"], json!(1));
    assert_eq!(
        roots[1]["total"],
        json!(0),
        "a settings-only segment contributes zero"
    );

    let segs = f0["segments"].as_array().unwrap();
    assert_eq!(segs.len(), 3, "{doc}");
    let beta = segs.iter().find(|s| s["id"] == json!("s::beta")).unwrap();
    assert_eq!(
        beta["has_gas_line"],
        json!(false),
        "pinned: no gas line is reported, not guessed"
    );
    assert_eq!(beta["total"], json!(0));
    let alpha2 = segs
        .iter()
        .find(|s| s["id"] == json!("s::alpha#2"))
        .unwrap();
    assert_eq!(alpha2["has_gas_line"], json!(true));
    assert_eq!(
        alpha2["total"],
        json!(6),
        "the unknown `priority 9` pair is ignored"
    );

    // Cross-check EVERY number against the independent lock parse.
    for (shard, name) in files
        .iter()
        .zip(["gas-a.test.one.lock", "gas-b.test.two.lock"])
    {
        let text = scratch.read(&format!("locks/{name}"));
        let segs = parse_lock_gas(&text, &format!("corpus lock {name}"));
        assert_eq!(shard["path"], json!(format!("locks/{name}")), "{doc}");
        let json_segs = shard["segments"].as_array().unwrap();
        assert_eq!(
            json_segs.len(),
            segs.len(),
            "{name}: segment count vs lock source"
        );
        for (j, s) in json_segs.iter().zip(&segs) {
            assert_eq!(j["id"], json!(s.id), "{name}: segment id vs lock source");
            assert_eq!(
                j["has_gas_line"],
                json!(s.has_gas_line),
                "{name}: has_gas_line with id {}",
                s.id
            );
            assert_eq!(
                (
                    j["compute"].clone(),
                    j["resource"].clone(),
                    j["storage"].clone()
                ),
                (json!(s.gas.0), json!(s.gas.1), json!(s.gas.2)),
                "{name}: {} buckets must equal the lock's own gas line",
                s.id
            );
            assert_eq!(
                j["total"].clone(),
                json!(s.gas.0 + s.gas.1 + s.gas.2),
                "{name}: {} total = the three buckets",
                s.id
            );
        }
        // Per-file totals = the sum over the file's own segments.
        let want: (u64, u64, u64) = segs.iter().fold((0, 0, 0), |a, s| {
            (a.0 + s.gas.0, a.1 + s.gas.1, a.2 + s.gas.2)
        });
        assert_eq!(
            (
                shard["totals"]["compute"].clone(),
                shard["totals"]["resource"].clone(),
                shard["totals"]["storage"].clone()
            ),
            (json!(want.0), json!(want.1), json!(want.2)),
            "{name}: file totals vs lock source"
        );
    }
    // Grand totals = Σ file totals = Σ all segment buckets.
    let grand: (u64, u64, u64) = files.iter().fold((0, 0, 0), |a, f| {
        (
            a.0 + f["totals"]["compute"].as_u64().unwrap(),
            a.1 + f["totals"]["resource"].as_u64().unwrap(),
            a.2 + f["totals"]["storage"].as_u64().unwrap(),
        )
    });
    assert_eq!(
        (
            doc["totals"]["compute"].clone(),
            doc["totals"]["resource"].clone(),
            doc["totals"]["storage"].clone(),
            doc["totals"]["total"].clone()
        ),
        (
            json!(grand.0),
            json!(grand.1),
            json!(grand.2),
            json!(grand.0 + grand.1 + grand.2)
        ),
        "grand totals vs the lock sources"
    );

    // Without --segments the shard carries NO `segments` key (optional
    // face of the snapshot).
    let out = run_in(dir, &["gas-report", "locks", "--json"]);
    assert_eq!(out.code, 0, "{out:?}");
    let doc = json_stdout(&out, "gas json (no --segments)");
    expect_conforms(
        &doc,
        &schema_snapshot("gas-report.schema.json"),
        "gas report (no segments)",
    );
    assert!(
        doc["files"][0].get("segments").is_none(),
        "the segments array exists only under --segments: {doc}"
    );
}

/// The committed `defi-tests` corpus: the tool's numbers must equal an
/// independent parse of the corpus lock's own gas lines (plan §H14.3
/// "lock-file source consistency" against the real corpus, not just crafted input).
#[test]
fn c_gas_report_matches_committed_corpus() {
    let smoke_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../defi-tests/smoke");
    let lock_rel = "smoke.test.fitsh.lock";
    let lock_path = smoke_dir.join(lock_rel);
    let text = fs::read_to_string(&lock_path)
        .unwrap_or_else(|e| panic!("read corpus lock {}: {e}", lock_path.display()));
    let segs = parse_lock_gas(&text, "committed smoke corpus");
    assert!(
        segs.len() >= 2,
        "the smoke corpus lock carries at least two gas segments (input snippet: {})",
        text.lines().take(4).collect::<Vec<_>>().join(" | ")
    );

    // Run from the corpus dir with a RELATIVE argument (also a D face: the
    // report must not leak the absolute corpus path).
    let out = run_in(
        &smoke_dir,
        &["gas-report", lock_rel, "--json", "--segments"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    let doc = json_stdout(&out, "corpus gas json");
    expect_conforms(
        &doc,
        &schema_snapshot("gas-report.schema.json"),
        "corpus gas report",
    );
    assert_no_machine_path_leak(&out.stdout, "corpus gas-report stdout");

    let f0 = &doc["files"][0];
    assert_eq!(
        f0["path"],
        json!(lock_rel),
        "the corpus path as given (relative): {doc}"
    );
    let json_segs = f0["segments"].as_array().unwrap();
    assert_eq!(json_segs.len(), segs.len(), "segment count vs lock source");
    for (j, s) in json_segs.iter().zip(&segs) {
        assert_eq!(j["id"], json!(s.id), "segment id vs lock source");
        assert_eq!(
            (
                j["compute"].clone(),
                j["resource"].clone(),
                j["storage"].clone(),
                j["total"].clone()
            ),
            (
                json!(s.gas.0),
                json!(s.gas.1),
                json!(s.gas.2),
                json!(s.gas.0 + s.gas.1 + s.gas.2)
            ),
            "{}: buckets vs the lock's own gas lines",
            s.id
        );
    }
    // Root aggregation: `#N` blocks merge into the base id.
    let mut want_roots: Vec<(String, usize, u64, u64, u64)> = Vec::new();
    for s in &segs {
        let base =
            s.id.rsplit_once('#')
                .map(|(b, _)| b)
                .unwrap_or(&s.id)
                .to_string();
        if let Some(r) = want_roots.iter_mut().find(|r| r.0 == base) {
            r.1 += 1;
            r.2 += s.gas.0;
            r.3 += s.gas.1;
            r.4 += s.gas.2;
        } else {
            want_roots.push((base, 1, s.gas.0, s.gas.1, s.gas.2));
        }
    }
    let json_roots = f0["roots"].as_array().unwrap();
    assert_eq!(
        json_roots.len(),
        want_roots.len(),
        "root count vs lock source: {doc}"
    );
    for (j, w) in json_roots.iter().zip(&want_roots) {
        assert_eq!(j["id"], json!(w.0));
        assert_eq!(j["segments"], json!(w.1), "{}: merged #N count", w.0);
        assert_eq!(
            (
                j["compute"].clone(),
                j["resource"].clone(),
                j["storage"].clone()
            ),
            (json!(w.2), json!(w.3), json!(w.4)),
            "{}: root buckets vs lock source",
            w.0
        );
    }
    let want_total: (u64, u64, u64) = segs.iter().fold((0, 0, 0), |a, s| {
        (a.0 + s.gas.0, a.1 + s.gas.1, a.2 + s.gas.2)
    });
    assert_eq!(
        (
            doc["totals"]["compute"].clone(),
            doc["totals"]["resource"].clone(),
            doc["totals"]["storage"].clone()
        ),
        (
            json!(want_total.0),
            json!(want_total.1),
            json!(want_total.2)
        ),
        "corpus grand totals vs lock source"
    );
}

// ===========================================================================
// D — the path-leak scan over every carrier
// ===========================================================================

/// Plan §H14.4: no report carrier (json stdout, junit file, stderr header
/// stream) may contain an absolute path. Every invocation here is relative
/// — the as-given contract (documented exemption: the reports echo the
/// caller's path strings verbatim, so an absolute LEAK can only come from
/// an absolute invocation, never from the tool).
#[test]
fn d_reports_never_leak_absolute_paths() {
    let scratch = pick_scratch("d-leak");
    let dir = scratch.path();
    write_gas_locks(&scratch);

    // test --json: stdout (document) and stderr (headers/summary).
    let out = run_test(dir, "pick.test.fitsh", &["--json", "--bless"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert_no_path_leak(&out.stdout, dir, "test --json stdout");
    assert_no_path_leak(&out.stderr, dir, "test --json stderr");
    // The `lock` key the bless wrote is the RELATIVE path.
    let d = parse_doc(&json_stdout(&out, "leak json"), "leak run");
    assert_eq!(
        d.files[0].lock.as_deref(),
        Some("pick.test.fitsh.lock"),
        "the lock path in the report is as-given (relative): {out:?}"
    );

    // Green run + junit: stdout, stderr and the XML file itself.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--json", "--junit", "report.xml", "pick::green_a"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    assert_no_path_leak(&out.stdout, dir, "green --json stdout");
    assert_no_path_leak(&out.stderr, dir, "green --json stderr");
    let xml = scratch.read("report.xml");
    assert_no_path_leak(&xml, dir, "junit file");

    // Directory form (streaming headers + one document).
    scratch.stage(&["test-flags/state.json"]);
    scratch.stage_pack();
    fs::rename(
        scratch.path().join("test-flags/state.json"),
        scratch.path().join("state.json"),
    )
    .expect("flatten state");
    let out = run_in(dir, &["test", "pack", "--state", "state.json", "--json"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert_no_path_leak(&out.stdout, dir, "dir --json stdout");
    assert_no_path_leak(&out.stderr, dir, "dir --json stderr");

    // gas-report over the crafted locks: stdout only.
    let out = run_in(dir, &["gas-report", "locks", "--json", "--segments"]);
    assert_eq!(out.code, 0, "{out:?}");
    assert_no_path_leak(&out.stdout, dir, "gas-report stdout");
}

// ===========================================================================
// E — snapshot conformance + the validator's own closedness
// ===========================================================================

/// Every surface's actual output conforms to its committed snapshot (plan
/// §H14 acceptance: schema snapshots committed, a change is a diff).
#[test]
fn e_outputs_conform_to_committed_snapshots() {
    let scratch = pick_scratch("e-conf");
    let dir = scratch.path();

    // --json: the red shape, the bless shape (conditional keys) and the
    // green shape against test-json.schema.json.
    let red = schema_snapshot("test-json.schema.json");
    let out = run_test(dir, "pick.test.fitsh", &["--json"]);
    assert_eq!(out.code, 1, "{out:?}");
    expect_conforms(&json_stdout(&out, "red"), &red, "test --json (red run)");
    let out = run_test(dir, "pick.test.fitsh", &["--json", "--bless"]);
    assert_eq!(out.code, 1, "{out:?}");
    expect_conforms(&json_stdout(&out, "bless"), &red, "test --json (bless run)");
    let out = run_test(dir, "pick.test.fitsh", &["--json", "pick::green_a"]);
    assert_eq!(out.code, 0, "{out:?}");
    expect_conforms(&json_stdout(&out, "green"), &red, "test --json (green run)");

    // gas-report: with and without --segments.
    write_gas_locks(&scratch);
    for extra in [&["--segments"][..], &[][..]] {
        let args: Vec<&str> = ["gas-report", "locks", "--json"]
            .iter()
            .copied()
            .chain(extra.iter().copied())
            .collect();
        let out = run_in(dir, &args);
        assert_eq!(out.code, 0, "{out:?}");
        expect_conforms(
            &json_stdout(&out, "gas"),
            &schema_snapshot("gas-report.schema.json"),
            "gas-report --json",
        );
    }

    // --junit: the rich shape (failure + lock case) and the error shape.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--junit", "report.xml", "pick::red"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    expect_junit_conforms(&scratch.read("report.xml"), "junit (red+lock)");
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--state", "nope.json", "--junit", "err.xml"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    expect_junit_conforms(&scratch.read("err.xml"), "junit (error case)");

    // Provenance: every snapshot names its surface and the diff law.
    for name in [
        "test-json.schema.json",
        "junit-report.schema.json",
        "gas-report.schema.json",
    ] {
        let snap = schema_snapshot(name);
        assert!(
            snap["surface"].is_string() && snap["law"].is_string(),
            "{name}: a snapshot names its surface and carries the change law"
        );
    }
}

/// Meta-test: the validators actually CLOSE the schema — a mutated output
/// (unknown key, missing key, wrong type, unknown attribute/element) must
/// be rejected, or "conforms" would prove nothing.
#[test]
fn e_validators_reject_schema_breaks() {
    let scratch = pick_scratch("e-meta");
    let dir = scratch.path();
    let out = run_test(dir, "pick.test.fitsh", &["--json"]);
    assert_eq!(out.code, 1, "{out:?}");
    let doc = json_stdout(&out, "meta doc");
    let snap = schema_snapshot("test-json.schema.json");

    let mut extra = doc.clone();
    extra["bogus_key"] = json!(1);
    assert!(
        validate_shape(&extra, &snap, "$").is_err(),
        "an unknown top-level key must be rejected"
    );
    let mut missing = doc.clone();
    missing.as_object_mut().unwrap().remove("passed");
    let err = validate_shape(&missing, &snap, "$").unwrap_err();
    assert!(err.contains("passed"), "a missing key is named: {err}");
    let mut wrong = doc.clone();
    wrong["passed"] = json!("many");
    assert!(
        validate_shape(&wrong, &snap, "$").is_err(),
        "a type break (string where uint is pinned) must be rejected"
    );
    let mut deep = doc.clone();
    deep["files"][0]["roots"][0]["extra_root_field"] = json!(true);
    assert!(
        validate_shape(&deep, &snap, "$").is_err(),
        "an unknown NESTED key must be rejected"
    );

    // junit: unknown attribute and unknown child element.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--junit", "report.xml", "pick::red"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let root = parse_xml(&scratch.read("report.xml"), "meta junit");
    let jsnap = schema_snapshot("junit-report.schema.json");
    assert!(
        validate_junit(&root, &jsnap, "$").is_ok(),
        "the real document conforms"
    );
    let mut bad_attr = root.clone();
    bad_attr.attrs.push(("extra_attr".into(), "1".into()));
    assert!(
        validate_junit(&bad_attr, &jsnap, "$").is_err(),
        "an unknown junit attribute must be rejected"
    );
    let stray = XmlEl {
        name: "stray".into(),
        attrs: Vec::new(),
        children: Vec::new(),
        text: String::new(),
    };
    let mut bad_child = root.clone();
    bad_child.children.push(stray);
    assert!(
        validate_junit(&bad_child, &jsnap, "$").is_err(),
        "an unknown junit child element must be rejected"
    );
}

// ===========================================================================
// F — cross-surface
// ===========================================================================

/// `--json` + `--junit` on one run: both carriers parse, and the junit
/// counts/times are derivable from the json document (one report truth).
#[test]
fn f_json_and_junit_together_stay_consistent() {
    let scratch = pick_scratch("f-combo");
    let dir = scratch.path();
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--json", "--junit", "report.xml", "pick::red"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let d = parse_doc(&json_stdout(&out, "combo json"), "combo run");
    let root = expect_junit_conforms(&scratch.read("report.xml"), "combo junit");

    // Derive the expected junit totals from the json document.
    let f = &d.files[0];
    let want_tests =
        f.roots.len() as u64 + u64::from(f.lock_mismatch > 0) + u64::from(f.error.is_some());
    let want_failures = f.failed + u64::from(f.lock_mismatch > 0);
    let want_errors = u64::from(f.error.is_some());
    assert_eq!(
        (
            xml_attr(&root, "tests", "testsuites")
                .parse::<u64>()
                .unwrap(),
            xml_attr(&root, "failures", "testsuites")
                .parse::<u64>()
                .unwrap(),
            xml_attr(&root, "errors", "testsuites")
                .parse::<u64>()
                .unwrap(),
        ),
        (want_tests, want_failures, want_errors),
        "junit totals derive from the same run truth as the json document"
    );
    // Case names line up with the json roots (order + ids).
    let suite = &root.children[0];
    let names: Vec<&str> = suite
        .children
        .iter()
        .map(|c| xml_attr(c, "name", "case"))
        .collect();
    let mut want_names: Vec<&str> = f
        .roots
        .iter()
        .map(|r| r.id.rsplit_once("::").unwrap().1)
        .collect();
    if f.lock_mismatch > 0 {
        want_names.push("lock");
    }
    if f.error.is_some() {
        want_names.push("error");
    }
    assert_eq!(
        names, want_names,
        "junit case list vs json root list: {names:?} vs {want_names:?}"
    );
}

/// Directory form: one document, one shard per file; every shard
/// re-serializes, re-parses and conforms to the FILE subschema standalone
/// (plan §H14 item 4 / F: piece boundaries — each piece independently parseable).
#[test]
fn f_dir_form_shards_are_independently_parseable() {
    let scratch = Scratch::new("f-dir");
    scratch.stage(&["test-flags/state.json"]);
    scratch.stage_pack();
    fs::rename(
        scratch.path().join("test-flags/state.json"),
        scratch.path().join("state.json"),
    )
    .expect("flatten state");
    let dir = scratch.path();

    let out = run_in(dir, &["test", "pack", "--state", "state.json", "--json"]);
    assert_eq!(out.code, 1, "{out:?}");
    let doc = json_stdout(&out, "dir json");
    let d = parse_doc(&doc, "dir run");
    assert_eq!(
        d.files.len(),
        doc["files"].as_array().unwrap().len(),
        "typed shard count matches the document"
    );
    let file_schema = schema_snapshot("test-json.schema.json")["fields"]["files"]["items"].clone();

    let shard_names: Vec<&str> = d.files.iter().map(|f| f.file.as_str()).collect();
    assert!(
        shard_names.iter().all(|n| n.starts_with("pack/")),
        "the shards are the pack's files as given: {shard_names:?}"
    );
    for (i, shard) in doc["files"].as_array().unwrap().iter().enumerate() {
        // Round trip: serialize the shard alone and parse it back.
        let text = serde_json::to_string_pretty(shard).unwrap();
        let reborn: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
            panic!("shard {i} ({}) must parse standalone: {e}", shard_names[i])
        });
        assert_eq!(reborn, *shard, "shard {i} round trip");
        // Standalone conformance to the FILE subschema.
        expect_conforms(
            &reborn,
            &file_schema,
            &format!("shard {i} ({})", shard_names[i]),
        );
        // Per-shard totals are internally consistent.
        let f = &d.files[i];
        assert_eq!(
            f.passed + f.failed,
            f.roots.len() as u64,
            "shard {i}: passed+failed = roots"
        );
        assert_eq!(
            f.roots.iter().filter(|r| !r.ok).count() as u64,
            f.failed,
            "shard {i}: failed = the red roots"
        );
    }
    // Top totals = Σ shard totals.
    assert_eq!(
        d.passed,
        d.files.iter().map(|f| f.passed).sum::<u64>(),
        "top passed = Σ shards"
    );
    assert_eq!(
        d.failed,
        d.files.iter().map(|f| f.failed).sum::<u64>(),
        "top failed = Σ shards"
    );

    // The junit document for the same directory run: one suite per shard.
    let out = run_in(
        dir,
        &[
            "test",
            "pack",
            "--state",
            "state.json",
            "--junit",
            "report.xml",
        ],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let root = expect_junit_conforms(&scratch.read("report.xml"), "dir junit");
    let suite_names: Vec<&str> = root
        .children
        .iter()
        .map(|s| xml_attr(s, "name", "suite"))
        .collect();
    assert_eq!(
        suite_names, shard_names,
        "one <testsuite> per shard, same order: {suite_names:?}"
    );
}
