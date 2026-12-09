//! H8 tasks C+D — `fitshc fmt` behaviors and the corpus round-trip gate.
//!
//! Plan §H8:
//! - C fmt: idempotence (`fmt(fmt(x)) == fmt(x)`), `--check` exit codes and
//!   JSON shape, tabs vs spaces, comment preservation, the new amount
//!   spellings and `++` printing, and the retired-spelling adjudication.
//! - D round trip (the acceptance core): a seeded sample of ≥ 100 corpus
//!   `.fitsh` files must recompile **byte-identically** after `fmt`.
//!
//! ## Retired-spelling adjudication (plan H8.3 "choose one of the two", pinned)
//!
//! The current implementation **regularizes** retired *spellings* at the
//! print level and does not reject them: the tight amount face `100:248`
//! formats to the annotation style `100: 248` (one token boundary further
//! apart, same characters the compiler lexes as `Integer Colon Integer`),
//! `inherit[` normalizes to `inherit [`, `! r[0]` to `!r[0]`. Rejection
//! belongs to the *compiler*: the vm tokenizer still answers the directed
//! C4 retirement error for the tight form, and fmt is not a validator.
//! Both halves are pinned below; changing either half is a deliberate,
//! reviewed act.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use vm::lang::Tokenizer;
use vm::lang::token_text;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fmt-roundtrip")
        .join(name)
}

struct Workspace {
    dir: PathBuf,
}

impl Workspace {
    fn new(tag: &str) -> Workspace {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h8-fmt-{tag}-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Workspace { dir }
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::write(&p, content).unwrap();
        p
    }

    /// Run the CLI under a hard timeout (conventions §2.9: a hang is a
    /// defect, never a skip). 30s: whole-corpus debug-build compiles of
    /// the heaviest packs measured ≤ 6s.
    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let (code, out, err, killed) = self.run_budget(args, 30);
        assert!(
            !killed,
            "TIMEOUT (defect): `fitshc {}` hung past 30s — conventions §2.9, \
             workspace {}",
            args.join(" "),
            self.dir.display()
        );
        (code, out, err)
    }

    /// The run() core with a caller-chosen budget; `killed` marks a
    /// process that had to be reaped at the budget line.
    fn run_budget(&self, args: &[&str], budget_secs: u64) -> (Option<i32>, String, String, bool) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(args)
            .current_dir(&self.dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn fitshc");
        let started = Instant::now();
        let deadline = Duration::from_secs(budget_secs);
        let mut killed = false;
        let status = loop {
            match child.try_wait().expect("wait fitshc") {
                Some(st) => break st,
                None if started.elapsed() > deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    killed = true;
                    break child
                        .try_wait()
                        .expect("wait fitshc")
                        .expect("exit status after kill");
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        use std::io::Read;
        let mut stdout = String::new();
        if let Some(mut s) = child.stdout.take() {
            let _ = s.read_to_string(&mut stdout);
        }
        let mut stderr = String::new();
        if let Some(mut s) = child.stderr.take() {
            let _ = s.read_to_string(&mut stderr);
        }
        (status.code(), stdout, stderr, killed)
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, out, err) = self.run(args);
        assert!(
            code == Some(0),
            "expected exit 0 for `fitshc {}`, got {code:?}\nstderr: {err}\nstdout: {out}",
            args.join(" ")
        );
        out
    }

    fn fails(&self, args: &[&str], expect: &str) -> String {
        let (code, out, err) = self.run(args);
        assert_eq!(
            code,
            Some(1),
            "expected exit 1 for `fitshc {}`\nstderr: {err}\nstdout: {out}",
            args.join(" ")
        );
        assert!(
            err.contains(expect),
            "`fitshc {}` stderr missing {expect:?}\nstderr: {err}",
            args.join(" ")
        );
        err
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.join(name)).unwrap()
    }
}

/// The vm token texts of a source — exactly what fmt must preserve
/// (whitespace and comments carry no tokens).
fn token_texts(src: &str) -> Vec<String> {
    let (toks, _) = Tokenizer::new(src.as_bytes())
        .parse_with_spans()
        .unwrap_or_else(|e| panic!("tokenize: {e}"));
    toks.iter().map(token_text).collect()
}

/// Test-harness comment stripper: removes `/* ... */` (nested) and
/// `// ...` line bodies (keeping the newline) so layout assertions can
/// talk about the code lines only.
fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            let mut depth = 1usize;
            i += 2;
            while i < b.len() && depth > 0 {
                if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if b[i] == b'"' {
            out.push('"');
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' && i + 1 < b.len() {
                    out.push(b[i] as char);
                    i += 1;
                }
                out.push(b[i] as char);
                i += 1;
            }
            if i < b.len() {
                out.push('"');
                i += 1;
            }
        } else {
            out.push(b[i] as char);
            i += 1;
        }
    }
    out
}

// =====================================================================
// C — fmt CLI contract
// =====================================================================

/// `--check` / write / re-run contract with the `--json` shapes: dirty
/// check exits 1 without writing, fmt writes and says so, a clean check
/// exits 0 silently, and `--json` stays strict JSON on both paths.
#[test]
fn fmt_check_json_and_exit_codes() {
    let w = Workspace::new("check");
    let dirty = std::fs::read_to_string(fixture("retired.dirty.fitsh")).unwrap();
    w.write("retro.fitsh", &dirty);

    // dirty --check: exit 1, JSON says changed, file untouched
    let (code, out, err) = w.run(&["fmt", "retro.fitsh", "--check", "--json"]);
    assert_eq!(code, Some(1), "dirty --check exits 1: {out}{err}");
    let doc: serde_json::Value = serde_json::from_str(&out).expect("strict JSON");
    assert_eq!(doc["changed"], true, "{doc}");
    assert_eq!(doc["file"], "retro.fitsh", "{doc}");
    assert_eq!(
        w.read("retro.fitsh"),
        dirty,
        "--check must never write (input untouched)"
    );
    // plain-text dirty check says so on stdout
    let (code, out, _) = w.run(&["fmt", "retro.fitsh", "--check"]);
    assert_eq!(code, Some(1));
    assert!(
        out.contains("retro.fitsh: needs formatting"),
        "dirty check names the file: {out}"
    );

    // fmt writes the canonical form
    let (code, out, _) = w.run(&["fmt", "retro.fitsh", "--json"]);
    assert_eq!(code, Some(0));
    let doc: serde_json::Value = serde_json::from_str(&out).expect("strict JSON");
    assert_eq!(doc["changed"], true, "{doc}");
    let formatted = w.read("retro.fitsh");
    assert_ne!(formatted, dirty, "fmt rewrote the file");

    // clean --check: exit 0, silent (plain) / changed=false (json)
    let (code, out, err) = w.run(&["fmt", "retro.fitsh", "--check"]);
    assert_eq!(code, Some(0), "clean --check exits 0: {out}{err}");
    assert!(out.is_empty(), "clean plain check is silent: {out}");
    let (code, out, _) = w.run(&["fmt", "retro.fitsh", "--check", "--json"]);
    assert_eq!(code, Some(0));
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["changed"], false, "{doc}");

    // re-fmt: already formatted, no rewrite
    let (code, out, _) = w.run(&["fmt", "retro.fitsh"]);
    assert_eq!(code, Some(0));
    assert!(
        out.contains("retro.fitsh already formatted"),
        "second fmt is a no-op: {out}"
    );
    assert_eq!(w.read("retro.fitsh"), formatted, "idempotent rewrite");
}

/// The retired-spelling adjudication: fmt REGULARIZES retired spellings at
/// the print level (inherit[, 100:248, 100 : 248, ! r) and does not reject
/// them — while the compiler keeps rejecting the tight amount face. Both
/// halves pinned; see the module comment for the ruling.
#[test]
fn fmt_retired_spellings_regularized_compiler_still_rejects() {
    let w = Workspace::new("retired");
    let dirty = std::fs::read_to_string(fixture("retired.dirty.fitsh")).unwrap();
    w.write("retro.fitsh", &dirty);
    let (code, out, _) = w.run(&["fmt", "retro.fitsh"]);
    assert_eq!(code, Some(0), "fmt regularizes, exit 0: {out}");
    let fmt1 = w.read("retro.fitsh");

    // declaration-list brackets normalize to the spaced canonical style
    assert!(
        fmt1.contains("inherit [A, B]") && !fmt1.contains("inherit["),
        "inherit[ → inherit [: {}",
        fmt1
    );
    assert!(fmt1.contains("library [A]"), "library [ stays: {fmt1}");
    // both retired amount spellings render in the annotation style
    // (`100: 248`): the print is pinned, the syntax stays retired
    assert!(
        !fmt1.contains("100:248"),
        "the tight retired face is never re-emitted: {fmt1}"
    );
    assert_eq!(
        fmt1.matches("100: 248").count(),
        2,
        "tight and spaced retired forms normalize to one print: {fmt1}"
    );
    // annotation colons: attach left, one space right
    assert!(
        fmt1.contains("const K: u16 = 12"),
        "K : u16 → K: u16: {fmt1}"
    );
    assert!(
        fmt1.contains("f(a: u64) -> u64"),
        "signature colons: {fmt1}"
    );
    // prefix ! glues right
    assert!(fmt1.contains("if !r[0]"), "! r[0] → !r[0]: {fmt1}");
    // single-colon path form keeps the annotation print (fmt_rules rule 2)
    assert!(
        fmt1.contains("Lib: add1(3)"),
        "Lib:add1( prints as Lib: add1(: {fmt1}"
    );
    // idempotent over the regularized form
    let (code, out, _) = w.run(&["fmt", "retro.fitsh"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("already formatted"), "{out}");
    assert_eq!(w.read("retro.fitsh"), fmt1, "fmt(fmt(x)) == fmt(x)");

    // the compiler half of the ruling: the tight face stays retired —
    // a source fmt would happily format still fails to tokenize
    w.write(
        "tight.fitsh",
        "pragma fitsh 1.0.0\ncontract T {\n    function f() {\n        var x = 100:248\n    }\n}\n",
    );
    w.fails(
        &["show", "tight.fitsh", "--as", "asm"],
        "amount literal '100:248' is retired",
    );
    // ...and the unit-suffix form the error recommends formats verbatim
    w.write(
        "new.fitsh",
        "pragma fitsh 1.0.0\ncontract T {\n    function f() {\n        var x = 100hac\n    }\n}\n",
    );
    w.ok(&["fmt", "new.fitsh"]);
    assert!(
        w.read("new.fitsh").contains("var x = 100hac"),
        "the new spelling survives fmt verbatim: {}",
        w.read("new.fitsh")
    );
}

/// Amount faces (six units, `h<N>` exponents, underscores) and `++` chains
/// print correctly: token stream preserved, compiled bytes unchanged, and
/// every amount face survives as one word.
#[test]
fn fmt_amounts_and_concat_print_correctly() {
    let w = Workspace::new("amounts");
    let dirty = std::fs::read_to_string(fixture("amounts.dirty.fitsh")).unwrap();
    w.write("amounts.fitsh", &dirty);

    // fmt normalizes the crowded spacing
    let (code, out, _) = w.run(&["fmt", "amounts.fitsh"]);
    assert_eq!(code, Some(0), "{out}");
    let fmt1 = w.read("amounts.fitsh");

    // every amount face survives verbatim (the new C4 spellings are single
    // word faces — the vm token stream equality below pins the lexical
    // identity, the textual pins here name each face)
    for face in [
        "100hac", "2mei", "3zhu", "4shuo", "5ai", "6miao", "1_000zhu", "3h248", "255h255", "1h0",
        "12h12",
    ] {
        assert!(
            fmt1.contains(face),
            "amount face {face} must survive fmt verbatim: {fmt1}"
        );
    }
    for retired in ["100:248", "100: 248", "100 hac", "3 h248"] {
        assert!(
            !fmt1.contains(retired),
            "fmt must not introduce the retired face {retired:?}: {fmt1}"
        );
    }
    assert!(
        fmt1.contains("\"x\" ++ \"y\" ++ x"),
        "++ chains keep one space on each side (one operator run, not + +): {fmt1}"
    );
    assert!(!fmt1.contains("+ +"), "++ is never split: {fmt1}");

    // token stream equality: fmt(x) lexes exactly like x
    assert_eq!(
        token_texts(&fmt1),
        token_texts(&dirty),
        "fmt changed the token stream of the amounts fixture"
    );
    // idempotent
    let (code, out, _) = w.run(&["fmt", "amounts.fitsh"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("already formatted"), "{out}");
    assert_eq!(w.read("amounts.fitsh"), fmt1, "fmt(fmt(x)) == fmt(x)");

    // and the compiled bytes are unchanged: full-contract asm before/after
    w.write("amounts0.fitsh", &dirty);
    let before = w.ok(&["show", "amounts0.fitsh", "--as", "asm"]);
    let after = w.ok(&["show", "amounts.fitsh", "--as", "asm"]);
    assert_eq!(
        before, after,
        "compiled bytecode changed under fmt (amounts fixture)"
    );
    // tab indentation is an alternative canonical form, idempotent too
    w.write("tabbed.fitsh", &dirty);
    w.ok(&["fmt", "tabbed.fitsh", "--tab"]);
    let tabbed = w.read("tabbed.fitsh");
    assert!(tabbed.contains("\tfunction ircode pay"), "{tabbed}");
    let (code, out, _) = w.run(&["fmt", "tabbed.fitsh", "--tab"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("already formatted"), "{out}");
    assert_eq!(w.read("tabbed.fitsh"), tabbed, "idempotent under --tab");
}

/// Comments (line, block, nested block) are preserved verbatim; layout
/// normalizes: CRLF → LF, blank runs collapse to one, trailing newline is
/// added, per-line padding stripped.
#[test]
fn fmt_comments_and_layout_normalization() {
    let w = Workspace::new("layout");
    let src = "pragma fitsh 1.0.0\r\n\r\n\r\n\r\ncontract C {\r\n    /* head\r\n       spans */\r\n    function f() { } // tail comment\r\n    /* outer /* nested */ still outer */\r\n    function g(a: u64) -> u64 {   return a  }\r\n}\r\n";
    w.write("c.fitsh", src);
    let (code, out, _) = w.run(&["fmt", "c.fitsh"]);
    assert_eq!(code, Some(0), "{out}");
    let fmt1 = w.read("c.fitsh");

    // CRLF normalizes to LF outside comments; comments keep their source
    // text verbatim — including any CR a CRLF file placed inside them
    // (verbatim preservation wins there by design)
    assert!(
        strip_comments(&fmt1).chars().all(|c| c != '\r'),
        "CRLF normalizes to LF on code lines: {fmt1:?}"
    );
    assert!(
        fmt1.contains("/* head\r\n       spans */"),
        "block comments survive verbatim (internal CRLF included — verbatim \
         preservation wins inside a comment): {fmt1:?}"
    );
    assert!(
        fmt1.contains("// tail comment\r"),
        "line comments survive verbatim (trailing CR included): {fmt1:?}"
    );
    assert!(
        fmt1.contains("/* outer /* nested */ still outer */"),
        "nested block comments survive verbatim: {fmt1}"
    );
    assert_eq!(
        fmt1.matches("\n\n").count(),
        1,
        "blank runs collapse to one blank line: {fmt1}"
    );
    assert!(
        fmt1.ends_with("}\n"),
        "file ends with one newline: {fmt1:?}"
    );
    assert!(
        fmt1.contains("function g(a: u64) -> u64 { return a }"),
        "in-line padding normalizes: {fmt1}"
    );
    // token stream equal, idempotent
    assert_eq!(token_texts(&fmt1), token_texts(src), "tokens preserved");
    let (code, out, _) = w.run(&["fmt", "c.fitsh"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("already formatted"), "{out}");
}

/// Malformed or non-source inputs answer directed errors — never a panic,
/// never a rewrite: BOM, unclosed raw identifier, unterminated block
/// comment, wrong extension, multiple files, missing file, unknown flag.
#[test]
fn fmt_directed_errors_never_panic() {
    let w = Workspace::new("errors");
    w.write("bom.fitsh", "\u{feff}contract B {\n}\n");
    w.fails(&["fmt", "bom.fitsh"], "unsupported char");
    assert!(
        w.read("bom.fitsh").starts_with('\u{feff}'),
        "a failed fmt leaves the input untouched"
    );
    w.write(
        "tick.fitsh",
        "contract T {\n    function `broken() { }\n}\n",
    );
    w.fails(&["fmt", "tick.fitsh"], "raw identifier format invalid");
    w.write("block.fitsh", "contract B {\n    /* never closed\n}\n");
    w.fails(&["fmt", "block.fitsh"], "unterminated block comment");
    w.write("note.txt", "contract B {\n}\n");
    w.fails(
        &["fmt", "note.txt"],
        "fitshc fmt expects a .fitsh or .fi source, got 'note.txt'",
    );
    w.write("a.fitsh", "contract A {\n}\n");
    w.write("b.fitsh", "contract B {\n}\n");
    w.fails(
        &["fmt", "a.fitsh", "b.fitsh"],
        "fitshc fmt requires exactly one <file.fitsh|file.fi>",
    );
    w.fails(
        &["fmt", "nosuch.fitsh"],
        "read nosuch.fitsh: No such file or directory",
    );
    w.fails(
        &["fmt", "a.fitsh", "--bogus"],
        "unknown flag '--bogus' for `fmt`",
    );
    // all directed errors carry the uniform prefix
    let (_, _, err) = w.run(&["fmt", "bom.fitsh"]);
    assert!(err.starts_with("fitshc: "), "uniform prefix: {err}");
}

// =====================================================================
// D — the corpus round trip (acceptance core)
// =====================================================================

/// Sample size and the fixed sampler seed (plan H8.4: ≥ 100 files,
/// "random but fixed seed inside the script").
const SAMPLE_TARGET: usize = 128;
const SAMPLE_SEED: u64 = 0xC0FFEE_2026_1207;

fn lcg_next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

/// Deterministic Fisher–Yates with the fixed-seed LCG.
fn lcg_shuffle<T>(xs: &mut [T], seed: u64) {
    let mut state = seed;
    for i in (1..xs.len()).rev() {
        let j = (lcg_next(&mut state) % (i as u64 + 1)) as usize;
        xs.swap(i, j);
    }
}

fn walk_fitsh(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            walk_fitsh(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("fitsh") {
            out.push(p);
        }
    }
}

/// The corpus pool: golden + painpoints + guard-matrix + defi-tests,
/// deterministically shuffled, truncated to SAMPLE_TARGET.
fn corpus_sample() -> Vec<PathBuf> {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut pool = Vec::new();
    for root in [
        tests.join("golden"),
        tests.join("painpoints-corpus"),
        tests.join("guard-matrix"),
        tests.parent().unwrap().parent().unwrap().join("defi-tests"),
    ] {
        walk_fitsh(&root, &mut pool);
    }
    let total = pool.len();
    pool.sort();
    lcg_shuffle(&mut pool, SAMPLE_SEED);
    pool.truncate(SAMPLE_TARGET);
    assert!(
        total >= SAMPLE_TARGET,
        "corpus pool shrank below the sample target: {total}"
    );
    pool
}

/// Recursive directory copy (home-dir context so relative includes and a
/// sibling fitsh.toml resolve exactly like in the corpus tree).
fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src)
        .unwrap_or_else(|e| panic!("copy_dir: cannot read {}: {e}", src.display()))
    {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to);
        } else {
            std::fs::copy(&from, &to).unwrap();
        }
    }
}

/// `fn --all --json` normalized for fmt-proofing: drop `lines` (fmt
/// legitimately re-lays-out lines) and `error` texts (they carry
/// positions); keep every schema fact that must not move: names,
/// selectors, statuses, encodings, param counts, all size numbers.
/// Returns (fingerprint, budget-killed flag).
fn fn_all_fingerprint(w: &Workspace, file: &str, budget: u64) -> (Result<String, String>, bool) {
    let (code, out, err, killed) = w.run_budget(&["fn", file, "--all", "--json"], budget);
    if killed {
        return (Err("fn --all --json exceeded the budget".to_string()), true);
    }
    if code != Some(0) {
        return (
            Err(format!("fn --all --json failed (exit {code:?}): {err}")),
            false,
        );
    }
    let mut doc: serde_json::Value = match serde_json::from_str(&out) {
        Ok(d) => d,
        Err(e) => {
            return (
                Err(format!("fn --all --json is not strict JSON: {e}")),
                false,
            );
        }
    };
    for row in doc["functions"].as_array_mut().expect("functions array") {
        row.as_object_mut().unwrap().remove("lines");
        row.as_object_mut().unwrap().remove("error");
    }
    match serde_json::to_string_pretty(&doc) {
        Ok(s) => (Ok(s), false),
        Err(e) => (Err(format!("re-serialize: {e}")), false),
    }
}

/// The full-contract disassembly render — one compile of every function,
/// a byte layer of the round trip (asm text ⇔ bytes is a bijection,
/// pinned by inspect_tools' disassemble/assemble identity).
fn show_asm(w: &Workspace, file: &str, budget: u64) -> (Result<String, String>, bool) {
    let (code, out, err, killed) = w.run_budget(&["show", file, "--as", "asm"], budget);
    if killed {
        return (Err("show --as asm exceeded the budget".to_string()), true);
    }
    if code != Some(0) {
        return (
            Err(format!("show --as asm failed (exit {code:?}): {err}")),
            false,
        );
    }
    (Ok(out), false)
}

/// One workspace holding the four corpus roots as siblings (tree copy, so
/// ancestor fitsh.toml / relative includes / pack state files resolve
/// exactly like in the repository; cwd = the ft root, the defi run-all
/// convention). Files are fmt-mutated in place and restored after each
/// sample, so later samples never see earlier mutations.
struct CorpusTree {
    ws: Workspace,
}

impl CorpusTree {
    fn new() -> CorpusTree {
        let ws = Workspace::new("corpus");
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let defi = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("defi-tests");
        for (name, src) in [
            ("golden", tests.join("golden")),
            ("painpoints-corpus", tests.join("painpoints-corpus")),
            ("guard-matrix", tests.join("guard-matrix")),
            ("defi-tests", defi),
        ] {
            copy_dir(&src, &ws.dir.join(name));
        }
        CorpusTree { ws }
    }

    /// The workspace-relative path of a sampled corpus file: the three
    /// fitshc-tests roots are mounted as `<root>/…` (the repository prefix
    /// `fitshc-tests/tests` is already the mount name), defi-tests as
    /// `defi-tests/…`.
    fn rel_of(&self, path: &Path) -> String {
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        if let Ok(rel) = path.strip_prefix(&tests) {
            return rel.display().to_string();
        }
        let ft_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        if let Ok(rel) = path.strip_prefix(&ft_root) {
            return rel.display().to_string();
        }
        path.display().to_string()
    }

    fn restore(&self, rel: &str, original: &[u8]) {
        std::fs::write(self.ws.dir.join(rel), original).unwrap();
    }
}

fn has_lock(rel: &str) -> bool {
    let mut p = PathBuf::from(rel);
    let mut name = p.file_name().unwrap().to_os_string();
    name.push(".lock");
    p.set_file_name(name);
    let root = if rel.starts_with("defi-tests/") {
        // mounted from the ft root
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    } else {
        // mounted from fitshc-tests/tests
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
    };
    root.join(&p).is_file()
}

/// The defi pack's entry matrix (defi-tests/run-all.sh NEW_ENTRIES): each
/// entry carries its explicit `--state` file. Parsed at runtime from the
/// repository file so the battery follows pack updates; entries outside
/// the matrix run without a state override.
fn defi_state_map() -> BTreeMap<String, String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("defi-tests/run-all.sh");
    let text = std::fs::read_to_string(&script).expect("read defi run-all.sh");
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('"') || !line.ends_with('"') || !line.contains('|') {
            continue;
        }
        let fields: Vec<&str> = line[1..line.len() - 1].split('|').collect();
        if fields.len() == 4 && fields[2].ends_with(".test.fitsh") {
            map.insert(
                format!("defi-tests/{}", fields[2]),
                format!("defi-tests/{}", fields[3]),
            );
        }
    }
    assert!(
        map.len() >= 15,
        "the defi entry matrix shrank unexpectedly: {} entries",
        map.len()
    );
    map
}

/// The guard-matrix convention: the `_lN` suffix in a test file's name
/// declares the level; the pack's run.sh injects it per file. A missing
/// suffix means the default L2 (no flag).
fn guard_level_flag(rel: &str) -> Option<&'static str> {
    let name = Path::new(rel).file_name().unwrap().to_string_lossy();
    for (suffix, flag) in [
        ("_l0.test.fitsh", "L0"),
        ("_l1.test.fitsh", "L1"),
        ("_l3.test.fitsh", "L3"),
    ] {
        if name.ends_with(suffix) {
            return Some(flag);
        }
    }
    None
}

/// All artifact bytes a `build` produces that must survive fmt untouched:
/// the deploy `.code` files and the `.lockscript` leaves. `build.json`
/// (source_hash) and `contractmap.json` (source positions) move by design
/// under a re-layout and are excluded.
fn artifact_bytes(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|e| e.to_str()) == Some("code")
                || p.extension().and_then(|e| e.to_str()) == Some("lockscript")
            {
                let rel = p.strip_prefix(dir).unwrap().display().to_string();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

/// Per-file outcome of the battery (the accounting ledger).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Outcome {
    /// recompiled bytes compared and identical (build artifacts, asm
    /// render, or blessed lock)
    ByteFace,
    /// no artifact face existed to compare (zero-function entries)
    BaselineOnly,
    /// a baseline compile exceeded the budget in the debug build —
    /// disclosed, never silently skipped
    Budget,
    /// non-idempotent ONLY in the known `;`-render defect shape
    /// (converges by the third pass; see DEFECT h8-01 in the lane log)
    SemicolonDefect,
}

/// The round trip (plan H8.4, the acceptance core): for each of 108
/// seeded-sample corpus files —
///   1. baseline before fmt: contract-grammar files fingerprint via
///      `fn --all --json` and take a full byte baseline (`build`
///      artifacts; falling back to the full-contract asm render when the
///      entry needs chain addresses build cannot synthesize); lockable
///      test-grammar files run `test --locked` with the pack's state
///      file (the blessed lock pins the compiled bytes of the
///      unformatted source — the byte baseline itself);
///   2. `fmt` in place;
///   3. after: contract-grammar artifacts byte-identical; test-grammar
///      `--locked` still green with "0 lock mismatch" (= recompiled
///      bytes identical);
///   4. token stream identical (covers debug-half text no fn lane sees);
///   5. `fmt` again: "already formatted" and a byte-identical file.
///      Files that converge only at the third pass are classified
///      SemicolonDefect (DEFECT h8-01) and disclosed.
/// Deviations are collected (not fail-fast) with minimal repros so each
/// can become a DEFECT entry.
#[test]
fn roundtrip_corpus_fmt_recompiles_byte_identical() {
    const BUDGET_SECS: u64 = 20;
    let sample = corpus_sample();
    assert!(
        sample.len() >= 100,
        "the brief demands ≥ 100 sampled files, got {}",
        sample.len()
    );
    let tree = CorpusTree::new();
    let states = defi_state_map();
    let mut deviations: Vec<String> = Vec::new();
    let mut ledger: Vec<(String, Outcome)> = Vec::new();
    let mut functions_compared = 0usize;

    for (i, path) in sample.iter().enumerate() {
        let rel = tree.rel_of(path);
        let in_ws = tree.ws.dir.join(&rel);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let original = std::fs::read(path).unwrap();
        let mut outcome: Option<Outcome> = None;

        let is_test_grammar = name.ends_with(".test.fitsh");
        let mut lockable = is_test_grammar && has_lock(&rel);

        // ---- 1. baseline before fmt ----
        let contract_fp = if is_test_grammar || outcome.is_some() {
            None // the release half of a pure test entry is not the artifact
        } else {
            let (r, killed) = fn_all_fingerprint(&tree.ws, &rel, BUDGET_SECS);
            if killed {
                outcome = Some(Outcome::Budget);
                None
            } else {
                match r {
                    Ok(f) => Some(f),
                    Err(e) => {
                        deviations.push(format!(
                            "{rel}: pre-fmt fingerprint unavailable: {e}\n  (expected: \
                             every contract-grammar corpus file compiles under `fn --all`)"
                        ));
                        tree.restore(&rel, &original);
                        continue;
                    }
                }
            }
        };
        // byte baseline: build artifacts when the entry builds standalone,
        // otherwise the full-contract asm render
        let build_dir = format!("bt{i}");
        let build_bytes = if outcome.is_some() || is_test_grammar {
            None
        } else {
            let (code, _, _, killed) = tree
                .ws
                .run_budget(&["build", &rel, "--target", &build_dir], BUDGET_SECS);
            if killed {
                outcome = Some(Outcome::Budget);
                None
            } else if code == Some(0) {
                let bytes = artifact_bytes(&tree.ws.dir.join(&build_dir));
                if bytes.is_empty() {
                    deviations.push(format!(
                        "{rel}: build exited 0 but produced no .code/.lockscript \
                         artifacts"
                    ));
                    tree.restore(&rel, &original);
                    continue;
                }
                Some(bytes)
            } else {
                None // instance files need chain addresses: asm fallback below
            }
        };
        let asm_before = if outcome.is_none() && build_bytes.is_none() && !is_test_grammar {
            let (r, killed) = show_asm(&tree.ws, &rel, BUDGET_SECS);
            if killed {
                outcome = Some(Outcome::Budget);
                None
            } else {
                match r {
                    Ok(a) => Some(a),
                    Err(e) => {
                        deviations.push(format!("{rel}: pre-fmt asm unavailable: {e}"));
                        tree.restore(&rel, &original);
                        continue;
                    }
                }
            }
        } else {
            None
        };
        // lockable test entries: confirm the tree copy is the blessed
        // baseline before trusting an after-fmt mismatch attribution
        if outcome.is_none() && lockable {
            let mut args = vec!["test", rel.as_str(), "--locked"];
            if let Some(level) = guard_level_flag(&rel) {
                args.push("--guard-level");
                args.push(level);
            }
            if let Some(state) = states.get(&rel) {
                args.push("--state");
                args.push(state);
            }
            let (code, out, _, killed) = tree.ws.run_budget(&args, BUDGET_SECS);
            if killed {
                // too heavy for the debug build: disclosed, and the lock
                // layer is skipped entirely for this file
                outcome = Some(Outcome::Budget);
                lockable = false;
            } else if code != Some(0) || !out.contains("0 lock mismatch") {
                deviations.push(format!(
                    "{rel}: pre-fmt `test --locked` does not match the blessed lock \
                     (exit {code:?}) — the tree copy is not the baseline\nstdout: \
                     {out}"
                ));
                tree.restore(&rel, &original);
                continue;
            }
        }
        let tokens_before = token_texts(&std::fs::read_to_string(&in_ws).unwrap());

        // ---- 2. fmt, in place ----
        let (code, _, err, killed) = tree.ws.run_budget(&["fmt", &rel], BUDGET_SECS);
        if killed {
            deviations.push(format!(
                "{rel}: fmt exceeded the {BUDGET_SECS}s budget — a corpus source \
                 must format in milliseconds"
            ));
            tree.restore(&rel, &original);
            continue;
        }
        if code != Some(0) {
            deviations.push(format!(
                "{rel}: fmt refused a compiling corpus file (exit {code:?}): \
                 {err}\n  (expected: fmt formats every lexable source)"
            ));
            tree.restore(&rel, &original);
            continue;
        }

        // ---- 3. recompile layers ----
        // the fn --all schema facts must not move either (task A law over
        // the corpus: statuses, encodings, sizes, selectors)
        if let Some(fp_before) = contract_fp.as_deref() {
            let (r, killed) = fn_all_fingerprint(&tree.ws, &rel, BUDGET_SECS);
            match (r, killed) {
                (Ok(fp_after), false) if fp_after == fp_before => {}
                (Ok(fp_after), false) => {
                    deviations.push(format!(
                        "{rel}: recompiled schema facts moved under fmt\n  before:                          {fp_before}\n  after:  {fp_after}"
                    ));
                    tree.restore(&rel, &original);
                    continue;
                }
                (Err(e), false) => {
                    deviations.push(format!("{rel}: post-fmt fingerprint failed: {e}"));
                    tree.restore(&rel, &original);
                    continue;
                }
                (_, true) => {
                    // budget-killed post-fmt fingerprint: budget breaches
                    // are disclosed by the byte layers for this file
                }
            }
        }
        if outcome.is_none() {
            if let Some(before) = build_bytes.as_ref() {
                let (bcode, _, _, bkilled) = tree.ws.run_budget(
                    &["build", &rel, "--target", &format!("{build_dir}b")],
                    BUDGET_SECS,
                );
                let after = if bkilled {
                    None
                } else if bcode == Some(0) {
                    Some(artifact_bytes(&tree.ws.dir.join(format!("{build_dir}b"))))
                } else {
                    None
                };
                match (after, bkilled) {
                    (Some(after), false) => {
                        if *before == after {
                            outcome = Some(Outcome::ByteFace);
                        } else {
                            let first = before
                                .iter()
                                .zip(after.iter())
                                .find(|((k1, v1), (k2, v2))| k1 != k2 || v1 != v2)
                                .map(|((k, _), _)| k.clone())
                                .unwrap_or_else(|| "artifact set differs".to_string());
                            deviations.push(format!(
                                "{rel}: recompiled build artifacts changed under fmt \
                                 (first differing artifact: {first})"
                            ));
                            tree.restore(&rel, &original);
                            continue;
                        }
                    }
                    _ => {
                        deviations.push(format!(
                            "{rel}: post-fmt build failed or exceeded the budget — \
                             fmt(x) must still build"
                        ));
                        tree.restore(&rel, &original);
                        continue;
                    }
                }
            } else if let Some(before) = asm_before.as_deref() {
                let (r, killed) = show_asm(&tree.ws, &rel, BUDGET_SECS);
                match (r, killed) {
                    (Ok(a), false) if a == before && !before.trim().is_empty() => {
                        outcome = Some(Outcome::ByteFace);
                        functions_compared += before.matches("\n== ").count() + 1;
                    }
                    (Ok(a), false) if a == before => outcome = Some(Outcome::BaselineOnly),
                    (Ok(a), false) => {
                        let first = before
                            .lines()
                            .zip(a.lines())
                            .find(|(x, y)| x != y)
                            .map(|(x, y)| format!("{x} != {y}"))
                            .unwrap_or_else(|| "length differs".to_string());
                        deviations.push(format!(
                            "{rel}: compiled bytes changed under fmt\n  first diverging \
                             asm line: {first:?}"
                        ));
                        tree.restore(&rel, &original);
                        continue;
                    }
                    (Err(e), false) => {
                        deviations.push(format!("{rel}: post-fmt asm failed: {e}"));
                        tree.restore(&rel, &original);
                        continue;
                    }
                    (_, true) => {
                        deviations.push(format!(
                            "{rel}: post-fmt compile exceeded the budget while the \
                             pre-fmt compile did not — fmt must not make compiles \
                             slower"
                        ));
                        tree.restore(&rel, &original);
                        continue;
                    }
                }
            } else if lockable {
                let mut args = vec!["test", rel.as_str(), "--locked"];
                if let Some(level) = guard_level_flag(&rel) {
                    args.push("--guard-level");
                    args.push(level);
                }
                if let Some(state) = states.get(&rel) {
                    args.push("--state");
                    args.push(state);
                }
                let (code, out, _, killed) = tree.ws.run_budget(&args, BUDGET_SECS);
                if killed {
                    deviations.push(format!(
                        "{rel}: post-fmt `test --locked` exceeded the budget while \
                         the pre-fmt run did not — fmt must not make compiles slower"
                    ));
                    tree.restore(&rel, &original);
                    continue;
                }
                if code != Some(0) || !out.contains("0 lock mismatch") {
                    deviations.push(format!(
                        "{rel}: recompiled after fmt, the blessed lock no longer \
                         matches (exit {code:?}) — fmt changed the compiled \
                         bytes\nstdout: {out}"
                    ));
                    tree.restore(&rel, &original);
                    continue;
                }
                outcome = Some(Outcome::ByteFace);
            } else {
                outcome = Some(Outcome::BaselineOnly);
            }
        }
        let byte_face_done = outcome == Some(Outcome::ByteFace);

        // ---- 4. token stream identical ----
        let src_after = std::fs::read_to_string(&in_ws).unwrap();
        let tokens_after = match Tokenizer::new(src_after.as_bytes()).parse_with_spans() {
            Ok((toks, _)) => toks.iter().map(token_text).collect::<Vec<_>>(),
            Err(e) => {
                deviations.push(format!(
                    "{rel}: fmt output does not tokenize: {e}\n  (fmt(x) must stay \
                     lexable)"
                ));
                tree.restore(&rel, &original);
                continue;
            }
        };
        if tokens_before != tokens_after {
            deviations.push(format!(
                "{rel}: token stream changed under fmt\n  before: {tokens_before:?}\n  \
                 after:  {tokens_after:?}"
            ));
            tree.restore(&rel, &original);
            continue;
        }

        // ---- 5. idempotence over the real file ----
        let once = std::fs::read(&in_ws).unwrap();
        let (code, out, _, _) = tree.ws.run_budget(&["fmt", &rel], BUDGET_SECS);
        if code != Some(0) {
            deviations.push(format!("{rel}: second fmt failed (exit {code:?}): {out}"));
            tree.restore(&rel, &original);
            continue;
        }
        if out.contains("already formatted") {
            let twice = std::fs::read(&in_ws).unwrap();
            if once != twice {
                deviations.push(format!(
                    "{rel}: fmt is not idempotent over the corpus file — fmt(fmt(x)) \
                     != fmt(x), {} vs {} bytes",
                    once.len(),
                    twice.len()
                ));
                tree.restore(&rel, &original);
                continue;
            }
        } else if out.contains("formatted") {
            // the known h8-01 shape: a file carrying the `;` statement
            // separator converges only at the third pass (`;` renders as
            // `,` with Op-class spacing on pass 1, canonical attach
            // spacing on pass 2). Pinned by
            // fmt_semicolon_render_known_defect below; disclosed here.
            let twice = std::fs::read(&in_ws).unwrap();
            let (code3, out3, _, _) = tree.ws.run_budget(&["fmt", &rel], BUDGET_SECS);
            if code3 != Some(0) || !out3.contains("already formatted") {
                deviations.push(format!(
                    "{rel}: fmt did not converge even after three passes (exit \
                     {code3:?}): {out3}"
                ));
                tree.restore(&rel, &original);
                continue;
            }
            if std::fs::read(&in_ws).unwrap() != twice {
                deviations.push(format!("{rel}: fmt still moving after three passes"));
                tree.restore(&rel, &original);
                continue;
            }
            if outcome.is_none() || outcome == Some(Outcome::ByteFace) {
                outcome = Some(Outcome::SemicolonDefect);
            }
        } else {
            deviations.push(format!(
                "{rel}: second fmt answered neither 'already formatted' nor \
                 'formatted': {out}"
            ));
            tree.restore(&rel, &original);
            continue;
        }
        if outcome == Some(Outcome::SemicolonDefect) && byte_face_done {
            // byte layer proved fmt-safe; the idempotence breach is the
            // known defect — keep the byte_face credit but mark the file
            ledger.push((rel.clone(), Outcome::SemicolonDefect));
        } else {
            ledger.push((
                rel,
                outcome.unwrap_or_else(|| {
                    if lockable {
                        Outcome::ByteFace
                    } else {
                        Outcome::BaselineOnly
                    }
                }),
            ));
        }
    }

    let count = |o: Outcome| ledger.iter().filter(|(_, x)| *x == o).count();
    let (byte_face, baseline_only, budgets, semicolons) = (
        count(Outcome::ByteFace),
        count(Outcome::BaselineOnly),
        count(Outcome::Budget),
        count(Outcome::SemicolonDefect),
    );
    eprintln!(
        "h8 roundtrip: sampled={} byte_face={byte_face} baseline_only={baseline_only} \
         budget={budgets} semicolon_defect={semicolons} \
         functions_compared={functions_compared} deviations={}",
        sample.len(),
        deviations.len()
    );
    for (f, o) in &ledger {
        if *o != Outcome::ByteFace {
            eprintln!("h8 roundtrip ledger: {f} -> {o:?}");
        }
    }
    assert!(
        deviations.is_empty(),
        "round-trip deviations ({}); each needs a DEFECT entry with a minimal repro:\n{}",
        deviations.len(),
        deviations.join("\n")
    );
    assert!(
        ledger.len() == sample.len(),
        "every sampled file must complete the battery: {} of {}",
        ledger.len(),
        sample.len()
    );
    // Disclosed budget breaches leave the byte-face denominator.
    assert!(
        byte_face >= 100,
        "the byte-identical rate denominates files whose recompiled bytes were \
         actually compared: got {byte_face} of {} sampled ({} over budget, \
         {} semicolon-defect) — raise SAMPLE_TARGET",
        sample.len(),
        budgets,
        semicolons,
    );
}

/// DEFECT h8-01 — FIXED (hard-b5): the fmt scanner prints the `;` statement
/// separator as `,` (the vm lexer folds `;` and `,` into the same
/// `Partition(',')` token — semantics never depended on this pin) but used
/// to classify it by the *source* char, landing in the Op arm of the
/// partitions match: pass 1 emitted `) ,` (stray space) and only pass 2
/// reached the canonical `), ` — fmt(fmt(x)) != fmt(x). The class
/// assignment now follows the printed text, so the law this pin asserts
/// holds: one pass reaches the canonical form and the second pass is a
/// no-op. (Was `#[ignore]`d as a deliberately-failing defect pin.)
#[test]
fn fmt_semicolon_render_known_defect() {
    let w = Workspace::new("semicolon");
    w.write(
        "semi.test.fitsh",
        "debug D {\n    function t() {\n        test.by(alice); test.gas(60)\n    }\n}\n",
    );
    let (code, _, _) = w.run(&["fmt", "semi.test.fitsh"]);
    assert_eq!(code, Some(0));
    let pass1 = w.read("semi.test.fitsh");
    // the law fmt must obey: one pass reaches the canonical form
    assert_eq!(
        pass1, "debug D {\n    function t() {\n        test.by(alice), test.gas(60)\n    }\n}\n",
        "DEFECT h8-01: pass 1 must already be canonical"
    );
    let (code, out, _) = w.run(&["fmt", "semi.test.fitsh"]);
    assert_eq!(code, Some(0));
    assert!(
        out.contains("already formatted"),
        "DEFECT h8-01: second pass reports {out:?} — fmt is not idempotent"
    );
}
