//! F-FMT — fmt spacing-rule tests (IA-GOLD-22-BUG fix).
//!
//! The golden fixtures observed three suspect renderings (G2): `inherit [`
//! collapsed to `inherit[`, `100:248` split to `100: 248`, and
//! `test.signers([` split to `signers( [`. The first and third pin the
//! corrected rules (README §fmt, refined wording) at the `format_source`
//! level; the second rule is gone since C4 — the digit-colon right-glue
//! retired together with the tight `value:unit` amount spelling (the
//! amount literal is now a single word face, `100hac`), so a colon always
//! keeps its one space on the right. The tests re-verify the two hard
//! invariants — semantic preservation (same vm token stream, same compiled
//! bytecode) and idempotence — plus the `--check` CLI contract.

use fitshc::inspect::format_source;

fn fmt(src: &str) -> String {
    format_source(src, false).unwrap_or_else(|e| panic!("format_source: {e}"))
}

/// Re-tokenize with the vm tokenizer and keep only token texts (whitespace
/// and comments carry no tokens, so this is exactly what fmt must preserve).
fn token_texts(src: &str) -> Vec<String> {
    let (toks, _) = vm::lang::Tokenizer::new(src.as_bytes())
        .parse_with_spans()
        .unwrap_or_else(|e| panic!("tokenize: {e}"));
    toks.iter().map(vm::lang::token_text).collect()
}

// =====================================================================
// Rule 1 — `[` hugs word-ish tokens, except after the declaration-list
// keywords `inherit` / `library` (golden corpus: `inherit [` / `library [`
// spaced 7/7 across 6 files, expression indexing `arr[0]` hugged 30+).
// =====================================================================

#[test]
fn rule1_decl_list_keeps_space() {
    // The exact golden line (App.fitsh:6) must round-trip unchanged.
    assert_eq!(
        fmt("inherit [LibMath, BaseVault]"),
        "inherit [LibMath, BaseVault]\n"
    );
    assert_eq!(fmt("library [LibMath]"), "library [LibMath]\n");
    // ...and the collapsed form normalizes to the spaced canonical style.
    assert_eq!(
        fmt("inherit[LibMath, BaseVault]"),
        "inherit [LibMath, BaseVault]\n"
    );
    assert_eq!(fmt("library[Helper]"), "library [Helper]\n");
}

#[test]
fn rule1_indexing_still_hugs() {
    // Expression indexing keeps the hug (harness.test / p2sh.test style).
    assert_eq!(fmt("assert r[2] == 5"), "assert r[2] == 5\n");
    assert_eq!(
        fmt("return arr[0] + LibA::calc(n)"),
        "return arr[0] + LibA::calc(n)\n"
    );
    // Keywords followed by `(` still hug (log( x14, deploy( x3 in corpus).
    assert_eq!(fmt("log(\"probe\", n)"), "log(\"probe\", n)\n");
    assert_eq!(
        fmt("deploy SigLib = { by: alice }"),
        "deploy SigLib = { by: alice }\n"
    );
}

// =====================================================================
// Rule 2 — `:` attaches left; its right side keeps one space (annotation
// style, the signature-renderer norm). The former digit-colon right-glue
// (`100:248` amount:asset) is retired with the tight amount spelling
// since C4 — the amount literal is a single word face (`100hac`), so no
// colon rule special-cases digits any more (`name: Type` and every other
// colon is the same: attach left, space right).
// =====================================================================

#[test]
fn rule2_colon_right_side_keeps_space() {
    // Amount faces are single words — fmt never touches them.
    assert_eq!(
        fmt("test.set_hac(bob, 100hac)"),
        "test.set_hac(bob, 100hac)\n"
    );
    assert_eq!(
        fmt("test.set_asset(bob, 36, 1hac)"),
        "test.set_asset(bob, 36, 1hac)\n"
    );
    // Annotation colons keep the right space (every golden signature).
    assert_eq!(fmt("n: u64"), "n: u64\n");
    // The legacy tight `value:unit` spelling now renders as the annotation
    // style (attach left, space right) — and it no longer compiles anyway;
    // this pins the print, not the syntax.
    assert_eq!(fmt("100:248"), "100: 248\n");
    // Loose spacing normalizes to the same annotation style.
    assert_eq!(
        fmt("test.set_hac(bob, 100 : 248)"),
        "test.set_hac(bob, 100: 248)\n"
    );
}

#[test]
fn rule2_annotation_colon_keeps_space() {
    // Type annotations keep one space after `:` (every golden signature).
    assert_eq!(
        fmt("abstract Construct(data: bytes) {"),
        "abstract Construct(data: bytes) {\n"
    );
    assert_eq!(
        fmt("function external ping(n: u64) -> u64 {"),
        "function external ping(n: u64) -> u64 {\n"
    );
    // Account fields are ident:ident and stay spaced (p2sh.test style).
    assert_eq!(fmt("OWNER_A: alice"), "OWNER_A: alice\n");
    // `:` attach-left normalization (MultiAddrCtrl fixture form).
    assert_eq!(fmt("const K : u16 = 12"), "const K: u16 = 12\n");
    // The single-colon path form (BaseVault.fitsh:13) is ident:ident —
    // token-indistinguishable from an account field, so fmt keeps the
    // annotation style. Pinned here so any future change is deliberate.
    assert_eq!(fmt("return LibMath:add1(3)"), "return LibMath: add1(3)\n");
}

// =====================================================================
// Rule 3 — a token directly after an opening `(` / `[` hugs it
// (`signers([a])`; the renderer's own contract, previously broken for
// Open-after-Open).
// =====================================================================

#[test]
fn rule3_open_after_open_hugs() {
    // The exact golden lines (p2sh.test:35, harness.test:22).
    assert_eq!(
        fmt("test.signers([alice, carol])"),
        "test.signers([alice, carol])\n"
    );
    assert_eq!(fmt("test.signers([bob])"), "test.signers([bob])\n");
    // The observed dirty rendering normalizes to the hug.
    assert_eq!(fmt("test.signers( [bob])"), "test.signers([bob])\n");
    // Nesting and the `(`/`[` mirror forms.
    assert_eq!(fmt("f((1))"), "f((1))\n");
    assert_eq!(fmt("f([[1]] + [(2)])"), "f([[1]] + [(2)])\n");
    assert_eq!(fmt("f( [x])"), "f([x])\n");
}

// =====================================================================
// Rule 4 (in-family, found by the post-fix golden sweep) — prefix `!`
// glues right (`!r[0]`, corpus 5/5 tight, 0 spaced; `!` is always unary
// in this grammar). `!=` is a separate operator run and keeps its spaces.
// =====================================================================

#[test]
fn rule4_prefix_not_glues_right() {
    // The exact golden lines (p2sh.test:47,63,73,105,114).
    assert_eq!(fmt("assert !r[0]"), "assert !r[0]\n");
    // The spaced form normalizes to the tight prefix style.
    assert_eq!(fmt("assert ! r[0]"), "assert !r[0]\n");
    // `!=` is one operator run: spaces on both sides stay.
    assert_eq!(fmt("assert a != b"), "assert a != b\n");
    // Other operators keep one space on each side.
    assert_eq!(fmt("return n + 1 - 2"), "return n + 1 - 2\n");
}

// =====================================================================
// Combined source — structure, comments, idempotence.
// =====================================================================

#[test]
fn combined_source_canonical_form() {
    let src = "\
pragma fitsh 1.0.0

contract FmtProbe {
    inherit[LibA, LibB]
    library [LibA]


    abstract Construct(data: bytes) {
        assert size(data) == 8
    }

    // head comment stays verbatim
    function external probe(n: u64) -> u64 {
        let arr = [n, n + 1]
        log(\"probe\", [n, n + 1])
        return arr[0] + LibA::calc(n)
    }
}
";
    let expect = "\
pragma fitsh 1.0.0

contract FmtProbe {
    inherit [LibA, LibB]
    library [LibA]

    abstract Construct(data: bytes) {
        assert size(data) == 8
    }

    // head comment stays verbatim
    function external probe(n: u64) -> u64 {
        let arr = [n, n + 1]
        log(\"probe\", [n, n + 1])
        return arr[0] + LibA::calc(n)
    }
}
";
    let once = fmt(src);
    assert_eq!(once, expect, "canonical form mismatch");
    // Idempotent by construction: fmt(fmt(x)) == fmt(x).
    assert_eq!(fmt(&once), once, "fmt is not idempotent");
}

#[test]
fn test_grammar_source_canonical_form() {
    // The debug/test grammar: amount faces, aligned assignments, signers
    // lists — all the normalization rules in one file.
    let src = "\
debug P2sh {
    lib main = 255
    lib test = 254
    account alice = \"p2sh-alice\"
    account bob   = \"p2sh-bob\"
    deploy SigLib = { by: alice }
    const K : u16 = 12
    function t2() {
        test.set_hac(bob, 100hac)
        test.set_asset(bob, 36, 1hac)
    }
    function t() {
        test.signers( [alice, carol])
        assert r[2] == 5
        assert ! r[0]
    }
}
";
    let expect = "\
debug P2sh {
    lib main = 255
    lib test = 254
    account alice = \"p2sh-alice\"
    account bob = \"p2sh-bob\"
    deploy SigLib = { by: alice }
    const K: u16 = 12
    function t2() {
        test.set_hac(bob, 100hac)
        test.set_asset(bob, 36, 1hac)
    }
    function t() {
        test.signers([alice, carol])
        assert r[2] == 5
        assert !r[0]
    }
}
";
    let once = fmt(src);
    assert_eq!(once, expect, "canonical form mismatch");
    assert_eq!(fmt(&once), once, "fmt is not idempotent");
}

// =====================================================================
// Semantics — fmt(x) must compile to the same bytes as x. The vm
// tokenizer drops whitespace and comments, so identical token streams
// mean every downstream consumer (parser, compiler, test driver) sees
// identical input.
// =====================================================================

#[test]
fn semantics_token_stream_preserved() {
    let contract = "\
pragma fitsh 1.0.0

contract FmtProbe {
    inherit[LibA, LibB]
    library [LibA]
    abstract Construct(data: bytes) {
        if size(data) != 0 {
            assert size(data) == 8
        }
    }
    function external probe(n: u64) -> u64 {
        let arr = [n, n + 1]
        log(\"probe\", [n, n + 1])
        return arr[0] + LibA::calc(n)
    }
}
";
    let test_grammar = "\
debug P2sh {
    lib main = 255
    lib test = 254
    account bob   = \"p2sh-bob\"
    deploy SigLib = { by: alice }
    const K : u16 = 12
    function t() {
        test.set_hac(bob, 100hac)
        test.set_asset(bob, 36, 1hac)
        test.signers( [alice, carol])
        assert r[2] == 5
        // comment
        /* block
           comment */
    }
}
";
    for src in [contract, test_grammar] {
        let out = fmt(src);
        assert_eq!(
            token_texts(&out),
            token_texts(src),
            "fmt changed the token stream"
        );
    }
}

// =====================================================================
// CLI black-box: compiled-byte equality via `show --as asm`, plus the
// `fmt` / `fmt --check` file-and-exit-code contract.
// =====================================================================

fn scratch(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("fitshc-fmt-rules-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_cli(dir: &std::path::Path, args: &[&str]) -> (std::process::Output, String) {
    let res = std::process::Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run fitshc binary");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&res.stdout),
        String::from_utf8_lossy(&res.stderr)
    );
    (res, text)
}

/// Contract-legal probe exercising rules 1 and 3 (`inherit [` / `library [`
/// / `([`) — `show --as asm` renders the compiled bytecode, so byte-equal
/// asm before and after fmt means the compiled bytes did not move.
#[test]
fn cli_compiled_asm_unchanged_by_fmt() {
    let dir = scratch("asm");
    let probe = "\
pragma fitsh 1.0.0

contract FmtProbe {
    inherit[LibA]
    library [LibA]
    abstract Construct(data: bytes) {
        assert size(data) == 8
    }
    function external probe(n: u64) -> u64 {
        let arr = [n, n + 1]
        log(\"probe\", [n, n + 1])
        return arr[0] + LibA::calc(n)
    }
}
";
    std::fs::write(dir.join("probe.fitsh"), probe).unwrap();

    let (before_out, before) = run_cli(&dir, &["show", "probe.fitsh", "--as", "asm"]);
    assert!(before_out.status.success(), "show before: {before}");

    let (_, fmt_out) = run_cli(&dir, &["fmt", "probe.fitsh"]);
    assert!(fmt_out.contains("formatted probe.fitsh"), "{fmt_out}");

    let (after_out, after) = run_cli(&dir, &["show", "probe.fitsh", "--as", "asm"]);
    assert!(after_out.status.success(), "show after: {after}");
    assert_eq!(before, after, "compiled bytecode changed under fmt");

    // The file is now in canonical form (rule 1 normalized the lists).
    let now = std::fs::read_to_string(dir.join("probe.fitsh")).unwrap();
    assert!(now.contains("    inherit [LibA]\n"), "{now}");
    assert!(now.contains("    library [LibA]\n"), "{now}");
    assert!(!now.contains("inherit["), "{now}");
    drop(now);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_check_and_write_contract() {
    let dir = scratch("check");
    let dirty = "contract Demo {\n    inherit[X]\n    function f(n: u64) -> u64 {\n        return n  +  1\n    }\n}\n";
    std::fs::write(dir.join("demo.fitsh"), dirty).unwrap();

    // --check on a dirty file: exit 1, "needs formatting", never writes.
    let (out, text) = run_cli(&dir, &["fmt", "demo.fitsh", "--check"]);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("demo.fitsh: needs formatting"), "{text}");
    assert_eq!(
        std::fs::read_to_string(dir.join("demo.fitsh")).unwrap(),
        dirty
    );

    // Plain fmt writes the canonical form and says so.
    let (out, text) = run_cli(&dir, &["fmt", "demo.fitsh"]);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("formatted demo.fitsh"), "{text}");
    let written = std::fs::read_to_string(dir.join("demo.fitsh")).unwrap();
    assert!(written.contains("    inherit [X]\n"), "{written}");
    assert!(written.contains("return n + 1"), "{written}");

    // Second run: already formatted, no rewrite.
    let (out, text) = run_cli(&dir, &["fmt", "demo.fitsh"]);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("demo.fitsh already formatted"), "{text}");

    // --check on a clean file: exit 0, silent stdout.
    let (out, text) = run_cli(&dir, &["fmt", "demo.fitsh", "--check"]);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.is_empty(), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
