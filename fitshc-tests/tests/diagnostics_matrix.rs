//! H1 diagnostic matrix (FITSHC-HARDENING plan §H1, D2 source of truth).
//!
//! Table-driven process-level pinning of user-visible diagnostics: each row
//! pins (a) the exit code, (b) the copy skeleton (semantic key substrings
//! from the [`consts`] below — never raw literals at the call site), (c) the
//! exact `file:line:col` anchor where the compiler reports one, (d) the
//! repair hint, and (e) a legal near-neighbor that must compile clean (the
//! anti-overblocking half of D2).
//!
//! Every row names the compiler `point:` it pins. Points inside the
//! `errf!`/`err_here(` inventory (`diagnostics.tsv`) get `case:<key>`
//! status there; points on the wider surface (`Error::fault`, `directed`,
//! `Err(format!`, config wrappers) are extra pins validated against the
//! live source line by `diag_manifest --check`. The denominator for
//! coverage is the TSV inventory only (plan §4.2).
//!
//! Fixtures live in `tests/fixtures/diagnostics/<topic>/` (all inputs
//! versioned; nothing inline over the 40-line cap, nothing written outside
//! a per-case scratch dir that is removed on drop). Each subprocess gets a
//! hard 2 s timeout: a timeout is a defect, never a skip (CONVENTIONS §2.9).
//!
//! Positioning-quality specials (plan §H1.6) are the `loc-*` rows: nested
//! expressions (column precision), cross-file `include` (reported file
//! layer), unit-splice bodies (definition-site anchor), and macro
//! invocation sites.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Copy-skeleton constants (plan §H1.5). Each diagnostic family's semantic
// backbone lives here; the matrix asserts substrings of these constants, so
// a wording change forces a touch here (no silently-green drift).
// ---------------------------------------------------------------------------

/// G4/C2 cross-cluster arithmetic/comparison law (the defect label).
const DIAG_G4_CROSS_CLUSTER: &str = "crosses scalar clusters";
/// G4 repair hint, arithmetic shape.
const DIAG_G4_HINT_ARITH: &str = "cast one side to the other's uint width";
/// G4 repair hint, comparison shape.
const DIAG_G4_HINT_CMP: &str = "compare like with like";
/// C3 literal-fold CAP law.
const DIAG_C3_LITERAL_CAP: &str = "does not fit";
/// D3-D4 compound-assignment pinned-width law.
const DIAG_COMPOUND_WIDTH: &str = "must keep its exact pinned width";
/// D3-D4 repair hint.
const DIAG_COMPOUND_WIDTH_HINT: &str = "write the right-hand side in";
/// C4-4 retired tight `value:unit` amount face.
const DIAG_RETIRE_AMOUNT_COLON: &str = "amount literal '100:248' is retired";
/// C4 repair hint for the retired face.
const DIAG_RETIRE_AMOUNT_HINT: &str = "write the unit-suffix form";
/// C4 amount exponent out of the 0-255 domain.
const DIAG_AMOUNT_RANGE: &str = "amount literal '100h256' is invalid";
/// T8 retired `deploy { }` block.
const DIAG_RETIRE_DEPLOY_BLOCK: &str = "'deploy { }' is no longer part of the fitsh language";
/// §7.2 retired `function inner` spelling.
const DIAG_RETIRE_FUNCTION_INNER: &str =
    "'function inner' is retired — write `function inline` instead";
/// §8.9 D-S9 retired `tuple(a, b)` call form.
const DIAG_RETIRE_TUPLE_CALL: &str = "'tuple(a, b)' is retired";
/// fitsh.toml strict schema: the retired/unknown `gas` key.
const DIAG_TOML_UNKNOWN_KEY: &str = "unknown field `gas`";
/// fitsh.toml strict schema: the directed expectation list.
const DIAG_TOML_EXPECTED_KEYS: &str =
    "expected one of `fee`, `nonce`, `construct_argv`, `periods`, `protocol_cost`, `by`, `gas_max`";
/// Raw-bytecode assembler lexical fault.
const DIAG_ASM_UNEXPECTED_CHAR: &str = "assembler: unexpected character";
/// C9 burn binding names no slot of the template (the CLI WARNING face; the
/// internal BurnRejection text is `binding names no value slot '<name>'` —
/// the CLI rewords it, this pins the user-visible wording).
const DIAG_BURN_UNKNOWN_SLOT: &str = "names no slot of this unit";
/// D5 `--require-burn` refuses the recompile fallback for unbound consts.
const DIAG_REQUIRE_BURN_REFUSED: &str = "--require-burn: value-less const(s) carry no binding";
/// deploy with no artifact in the target tree.
const DIAG_DEPLOY_NO_CODE: &str = "no .code in";
/// deploy no-artifact repair hint.
const DIAG_DEPLOY_NO_CODE_HINT: &str = "run fitshc build first, or pass --unit";
/// deploy artifact decode failure prefix.
const DIAG_DEPLOY_DECODE: &str = "decode t/release/BROKEN.code: ";
/// `--debug`/`--release` mutual exclusion.
const DIAG_FLAG_CONFLICT: &str = "--debug and --release are mutually exclusive";
/// unlock duplicate `--witness` flag.
const DIAG_UNLOCK_ONE_WITNESS: &str = "unlock takes one --witness";
/// WP-C unified symbol-miss diagnostic (macro invocation miss face).
const DIAG_NOT_FOUND: &str = "not found: m";
/// tokenizer unsupported-symbol fault (include-file loc face).
const DIAG_UNSUPPORTED_SYMBOL: &str = "unsupported symbol '!!!'";

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

const FIXTURES: &str = "tests/fixtures/diagnostics";
const TIMEOUT: Duration = Duration::from_millis(2000);

/// One file placed into the scratch dir: (scratch-relative destination,
/// fixture-root-relative source).
type FileMap = &'static [(&'static str, &'static str)];

struct Spec {
    /// scratch-relative files to materialize before running
    files: FileMap,
    /// raw files written into the scratch tree (dest <- content), placed
    /// after `files` and before `pre_args` (e.g. a corrupt artifact)
    pre_files: &'static [(&'static str, &'static str)],
    /// optional command run first (e.g. the `build` half of a build+deploy
    /// chain); its failure aborts the case loudly
    pre_args: Option<&'static [&'static str]>,
    /// the command under test (subcommand + flags + file names)
    args: &'static [&'static str],
}

struct Expect {
    exit: i32,
    /// substrings required on stderr (copy skeletons / hints)
    contains: &'static [&'static str],
    /// exact `file:line:col` (or `file: line:col`) anchor required on stderr
    loc: Option<&'static str>,
}

struct Case {
    diag_key: &'static str,
    /// compiler call site this row pins (`vm/src/...` / `fitshc/src/...`
    /// relative to the fullnode root). TSV rows get `case:` status; extra
    /// pins are line-validated by diag_manifest --check.
    point: &'static str,
    /// what the row pins + the loc-layer answer (plan §H1.6)
    doc: &'static str,
    neg: Spec,
    neg_expect: Expect,
    /// the legal near-neighbor: same construction, lawful shape, must exit 0
    ok: Spec,
    /// substring that must NOT appear on the neighbor's stderr (proves the
    /// specific diagnostic, not just any failure mode, stayed silent)
    ok_forbid: Option<&'static str>,
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "diag-matrix-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURES)
}

fn materialize(dir: &Path, files: FileMap) {
    for (dst, src) in files {
        let from = fixtures_root().join(src);
        let to = dir.join(dst);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }
        fs::copy(&from, &to).unwrap_or_else(|e| panic!("copy {} -> {}: {e}", from.display(), dst));
    }
}

/// Run the real binary in the scratch dir under the 2 s hard timeout.
/// A timeout is a defect: the case fails with the offending command.
fn run(dir: &Path, args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn fitshc");
    let started = Instant::now();
    loop {
        match child.try_wait().expect("poll fitshc") {
            Some(status) => {
                let out = child.wait_with_output().expect("collect fitshc output");
                let _ = status;
                return out;
            }
            None if started.elapsed() >= TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "TIMEOUT DEFECT (CONVENTIONS §2.9): `fitshc {}` exceeded the 2 s hard \
                     timeout — suspicious hang entry, file a defect, never skip",
                    args.join(" ")
                );
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn code_of(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

fn run_spec(dir: &Path, spec: &Spec) -> Output {
    for f in fs::read_dir(dir).expect("scratch readable") {
        let p = f.expect("scratch entry").path();
        if p.is_dir() {
            let _ = fs::remove_dir_all(&p);
        }
    }
    materialize(dir, spec.files);
    for (dst, content) in spec.pre_files {
        let to = dir.join(dst);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).expect("create raw-file parent");
        }
        fs::write(&to, content).unwrap_or_else(|e| panic!("write raw {dst}: {e}"));
    }
    if let Some(pre) = spec.pre_args {
        let out = run(dir, pre);
        assert_eq!(
            code_of(&out),
            0,
            "pre-command `fitshc {}` must succeed: {}",
            pre.join(" "),
            stderr_of(&out)
        );
    }
    run(dir, spec.args)
}

fn assert_expect(out: &Output, key: &str, expect: &Expect) {
    let code = code_of(out);
    let stderr = stderr_of(out);
    assert_eq!(
        code, expect.exit,
        "[{key}] exit code: stderr was {stderr:?}"
    );
    for sub in expect.contains {
        assert!(
            stderr.contains(sub),
            "[{key}] stderr must contain {sub:?}, got: {stderr:?}"
        );
    }
    if let Some(loc) = expect.loc {
        assert!(
            stderr.contains(loc),
            "[{key}] stderr must anchor at {loc:?}, got: {stderr:?}"
        );
    }
}

fn exercise(case: &Case) {
    // negative face
    let dir = Scratch::new(case.diag_key);
    let out = run_spec(&dir.0, &case.neg);
    assert_expect(&out, case.diag_key, &case.neg_expect);
    // legal near-neighbor: same construction, lawful shape, must stay clean
    let ok_key = format!("{}-ok", case.diag_key);
    let dir = Scratch::new(&ok_key);
    let out = run_spec(&dir.0, &case.ok);
    assert_eq!(
        code_of(&out),
        0,
        "[{}] legal neighbor must exit 0: {}",
        ok_key,
        stderr_of(&out)
    );
    if let Some(forbid) = case.ok_forbid {
        let stderr = stderr_of(&out);
        assert!(
            !stderr.contains(forbid),
            "[{ok_key}] stderr must NOT contain {forbid:?}, got: {stderr:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// File maps (scratch-relative destination <- fixture-root-relative source)
// ---------------------------------------------------------------------------

const F_PLAIN_BUILD: FileMap = &[("D.fitsh", "cli/D_plain.fitsh")];
/// deploy legal neighbors need an offline fee: [deploy] protocol_cost makes
/// the deploy chain succeed without a node api.
const F_DEPLOY_TREE: FileMap = &[
    ("D.fitsh", "cli/D_plain.fitsh"),
    ("fitsh.toml", "cli/fitsh_deploy_ok.toml"),
];

// ---------------------------------------------------------------------------
// The matrix (one row per pinned diagnostic; families per brief task D)
// ---------------------------------------------------------------------------

const OWNER_A: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

static CASES: &[Case] = &[
    // ---- family 1: type system (G4/C2 cross-cluster, C3 cap, D3-D4 width)
    Case {
        diag_key: "types-g4-u64-bool-add",
        point: "vm/src/lang/syntax/expr.rs:151",
        doc: "G4: u64 + bool is a compile error at every guard level; the anchor is the \
              RHS operand token (column precision).",
        neg: Spec {
            files: &[("u64_bool_add.fitsh", "types/u64_bool_add.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "u64_bool_add.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_G4_CROSS_CLUSTER, DIAG_G4_HINT_ARITH],
            loc: Some("u64_bool_add.fitsh:3:50:"),
        },
        ok: Spec {
            files: &[("u64_bool_add.fitsh", "types/ok_u64_add.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "u64_bool_add.fitsh"],
        },
        ok_forbid: Some(DIAG_G4_CROSS_CLUSTER),
    },
    Case {
        diag_key: "types-g4-cmp-u64-bytes",
        point: "vm/src/lang/syntax/expr.rs:151",
        doc: "G4 comparison face: u64 == bytes; same call site, comparison hint.",
        neg: Spec {
            files: &[("cmp_u64_bytes.fitsh", "types/cmp_u64_bytes.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "cmp_u64_bytes.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_G4_CROSS_CLUSTER, DIAG_G4_HINT_CMP],
            loc: Some("cmp_u64_bytes.fitsh:3:52:"),
        },
        ok: Spec {
            files: &[("cmp_u64_bytes.fitsh", "types/ok_u64_cmp.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "cmp_u64_bytes.fitsh"],
        },
        ok_forbid: Some(DIAG_G4_CROSS_CLUSTER),
    },
    Case {
        diag_key: "types-c3-literal-cap",
        point: "vm/src/lang/syntax/expr.rs:181",
        doc: "C3 CAP law: 255u8 + 1u8 is a directed error. DEF-h1-1 fixed the loc \
             gap: the fold error now answers at the operator cursor.",
        neg: Spec {
            files: &[("cap_u8_overflow.fitsh", "types/cap_u8_overflow.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "cap_u8_overflow.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &["integer literal expression result 256", DIAG_C3_LITERAL_CAP],
            loc: Some("cap_u8_overflow.fitsh:3:51:"),
        },
        ok: Spec {
            files: &[("cap_u8_overflow.fitsh", "types/ok_cap_u16.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "cap_u8_overflow.fitsh"],
        },
        ok_forbid: None,
    },
    Case {
        diag_key: "types-d4-compound-width",
        point: "vm/src/lang/syntax/context.rs:444",
        doc: "D3-D4: u8 += u64 on a pinned var; anchor is the assignment statement.",
        neg: Spec {
            files: &[("compound_width.fitsh", "types/compound_width.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "compound_width.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_COMPOUND_WIDTH, DIAG_COMPOUND_WIDTH_HINT],
            loc: Some("compound_width.fitsh:5:2:"),
        },
        ok: Spec {
            files: &[("compound_width.fitsh", "types/ok_compound_u8.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "compound_width.fitsh"],
        },
        ok_forbid: Some(DIAG_COMPOUND_WIDTH),
    },
    // ---- family 2: retired spellings
    Case {
        diag_key: "retired-amount-colon",
        point: "vm/src/lang/tokenizer.rs:375",
        doc: "C4-4: `100:248` retired; the detector answers the new spellings. NOTE the \
              anchor shape carries a space (`file: line:col:`) — pinned as observed.",
        neg: Spec {
            files: &[("colon_amount.fitsh", "retired/colon_amount.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "colon_amount.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_RETIRE_AMOUNT_COLON, DIAG_RETIRE_AMOUNT_HINT],
            loc: Some("colon_amount.fitsh:3:43:"),
        },
        ok: Spec {
            files: &[("colon_amount.fitsh", "retired/ok_unit_suffix.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "colon_amount.fitsh"],
        },
        ok_forbid: Some("is retired"),
    },
    Case {
        diag_key: "retired-amount-exp-range",
        point: "vm/src/lang/tokenizer.rs:352",
        doc: "C4: exponent outside 0-255 (`100h256`) is a directed tokenize-time error \
              quoting the authority's reason.",
        neg: Spec {
            files: &[("amount_exp_range.fitsh", "retired/amount_exp_range.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "amount_exp_range.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_AMOUNT_RANGE, "amount unit invalid: 256"],
            loc: Some("amount_exp_range.fitsh:3:45:"),
        },
        ok: Spec {
            files: &[("amount_exp_range.fitsh", "retired/ok_exp_form.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "amount_exp_range.fitsh"],
        },
        ok_forbid: Some("is invalid"),
    },
    Case {
        diag_key: "retired-deploy-block",
        point: "vm/src/fitshc/parse_top.rs:631",
        doc: "T8: `deploy { }` left the language; options live in fitsh.toml [deploy].",
        neg: Spec {
            files: &[("deploy_block.fitsh", "retired/deploy_block.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "deploy_block.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_RETIRE_DEPLOY_BLOCK, "[deploy] section of a fitsh.toml"],
            loc: Some("deploy_block.fitsh:3:5:"),
        },
        ok: Spec {
            files: &[("deploy_block.fitsh", "retired/ok_plain.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "deploy_block.fitsh"],
        },
        ok_forbid: Some("no longer part"),
    },
    Case {
        diag_key: "retired-function-inner",
        point: "vm/src/fitshc/parse_func.rs:677",
        doc: "§7.2: `function inner` retired, `inline` is the spelling; anchor is the \
              function name token.",
        neg: Spec {
            files: &[("function_inner.fitsh", "retired/function_inner.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "function_inner.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_RETIRE_FUNCTION_INNER],
            loc: Some("function_inner.fitsh:3:14:"),
        },
        ok: Spec {
            files: &[("function_inner.fitsh", "retired/ok_inline.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "function_inner.fitsh"],
        },
        ok_forbid: Some("is retired"),
    },
    Case {
        diag_key: "retired-tuple-call",
        point: "vm/src/lang/syntax/expr.rs:1174",
        doc: "§8.9 D-S9: `tuple(a, b)` call form retired; composite literal is the face.",
        neg: Spec {
            files: &[("tuple_call.fitsh", "retired/tuple_call.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "tuple_call.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_RETIRE_TUPLE_CALL],
            loc: Some("tuple_call.fitsh:3:48:"),
        },
        ok: Spec {
            files: &[("tuple_call.fitsh", "retired/ok_tuple_literal.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "tuple_call.fitsh"],
        },
        ok_forbid: Some("is retired"),
    },
    Case {
        diag_key: "retired-toml-gas-key",
        // Re-pinned (aud-ftfix): the copy moved with the merged fullnode
        // lanes; 1307 is the live strict-schema/const-literal law line.
        point: "fitshc/src/fitshcfg.rs:1307",
        doc: "fitsh.toml strict schema: the retired/unknown `gas` key names itself, the \
              offending line, and the full expected-key list (`gas_max` is the spelling).",
        neg: Spec {
            files: &[
                ("fitsh.toml", "retired/gas_key/fitsh.toml"),
                ("D.fitsh", "retired/gas_key/D.fitsh"),
            ],
            pre_files: &[],
            pre_args: None,
            args: &["build", "D.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_TOML_UNKNOWN_KEY, DIAG_TOML_EXPECTED_KEYS],
            loc: Some("fitsh.toml:2:"),
        },
        ok: Spec {
            files: &[
                ("fitsh.toml", "retired/gas_key/fitsh_ok.toml"),
                ("D.fitsh", "retired/gas_key/D.fitsh"),
            ],
            pre_files: &[],
            pre_args: None,
            args: &["build", "D.fitsh"],
        },
        ok_forbid: Some("unknown field"),
    },
    Case {
        diag_key: "retired-register-r0",
        point: "vm/src/rt/asm_lex.rs:88",
        doc: "Raw-bytecode bodies reject register-era tokens: `r[0]` dies at the lexer \
              (`[` is not an asm character). No source-file anchor by design — the \
              body is opaque bytecode text.",
        neg: Spec {
            files: &[("register_r0.fitsh", "retired/register_r0.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "register_r0.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_ASM_UNEXPECTED_CHAR],
            loc: None,
        },
        ok: Spec {
            files: &[("register_r0.fitsh", "retired/ok_bytecode_hex.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "register_r0.fitsh"],
        },
        ok_forbid: Some(DIAG_ASM_UNEXPECTED_CHAR),
    },
    // ---- family 3: burn refusals
    Case {
        diag_key: "burn-unknown-slot-warning",
        point: "vm/src/fitshc/burn.rs:1060",
        doc: "C9 task 9: a binding naming no slot of the template degrades to a WARNING \
              and the build still serves the fallback (BurnRejectionKind::UnknownSlot).",
        neg: Spec {
            files: &[(
                "unknown_slot_warning.fitsh",
                "burn/unknown_slot_warning.fitsh",
            )],
            pre_files: &[],
            pre_args: None,
            args: &[
                "build",
                "unknown_slot_warning.fitsh",
                "--const",
                "K=7",
                "--target",
                "out",
            ],
        },
        neg_expect: Expect {
            exit: 0,
            contains: &[
                "warning: burn 'D': --const/state/[const] binding 'K'",
                DIAG_BURN_UNKNOWN_SLOT,
            ],
            loc: None,
        },
        ok: Spec {
            files: &[("unknown_slot_warning.fitsh", "burn/ok_burnable_ref.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &[
                "build",
                "unknown_slot_warning.fitsh",
                "--const",
                "K=7",
                "--target",
                "out",
            ],
        },
        ok_forbid: Some(DIAG_BURN_UNKNOWN_SLOT),
    },
    Case {
        diag_key: "burn-require-burn-unbound",
        point: "fitshc/src/bin/fitshc/build.rs:170",
        doc: "D5: `--require-burn` refuses the recompile fallback when a value-less const \
              carries no binding — no artifact served.",
        neg: Spec {
            files: &[(
                "require_burn_unbound.fitsh",
                "burn/require_burn_unbound.fitsh",
            )],
            pre_files: &[],
            pre_args: None,
            args: &[
                "build",
                "require_burn_unbound.fitsh",
                "--const",
                "K=7",
                "--require-burn",
                "--target",
                "out",
            ],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &["unit 'D': ", DIAG_REQUIRE_BURN_REFUSED],
            loc: None,
        },
        ok: Spec {
            files: &[("require_burn_unbound.fitsh", "burn/ok_both_bound.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &[
                "build",
                "require_burn_unbound.fitsh",
                "--const",
                "K=7",
                "--const",
                "M=8",
                "--target",
                "out",
            ],
        },
        ok_forbid: Some(DIAG_REQUIRE_BURN_REFUSED),
    },
    // ---- family 4: deploy / unlock directed errors
    Case {
        diag_key: "cli-deploy-no-code",
        // Re-pinned (aud-ftfix): `sole_stem` moved with the merged
        // fullnode lanes; 574 is the live law line.
        point: "fitshc/src/bin/fitshc/cli_common.rs:574",
        doc: "deploy into a target tree with no artifact names the missing directory and \
              points at build/--unit.",
        neg: Spec {
            files: F_PLAIN_BUILD,
            pre_files: &[],
            pre_args: None,
            args: &["deploy", "--target", "t"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_DEPLOY_NO_CODE, DIAG_DEPLOY_NO_CODE_HINT],
            loc: None,
        },
        ok: Spec {
            files: F_DEPLOY_TREE,
            pre_files: &[],
            pre_args: Some(&["build", "D.fitsh", "--target", "t"]),
            args: &["deploy", "--by", OWNER_A, "--target", "t"],
        },
        ok_forbid: Some(DIAG_DEPLOY_NO_CODE),
    },
    Case {
        diag_key: "cli-deploy-corrupt-code",
        point: "fitshc/src/bin/fitshc/deploy.rs:89",
        doc: "deploy on a garbage `.code` reports the decode failure naming the file.",
        neg: Spec {
            files: F_PLAIN_BUILD,
            pre_files: &[("t/release/BROKEN.code", "GARBAGE_NOT_A_CONTRACT")],
            pre_args: Some(&["build", "D.fitsh", "--target", "t"]),
            args: &["deploy", "--unit", "BROKEN", "--target", "t"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_DEPLOY_DECODE],
            loc: None,
        },
        ok: Spec {
            files: F_DEPLOY_TREE,
            pre_files: &[],
            pre_args: Some(&["build", "D.fitsh", "--target", "t"]),
            args: &["deploy", "--by", OWNER_A, "--target", "t"],
        },
        ok_forbid: Some("decode "),
    },
    Case {
        diag_key: "cli-deploy-flag-conflict",
        point: "fitshc/src/bin/fitshc/deploy.rs:43",
        doc: "deploy rejects `--debug` + `--release` during flag parse, before any file IO.",
        neg: Spec {
            files: F_PLAIN_BUILD,
            pre_files: &[],
            pre_args: None,
            args: &["deploy", "--debug", "--release", "--target", "t"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_FLAG_CONFLICT],
            loc: None,
        },
        ok: Spec {
            files: F_DEPLOY_TREE,
            pre_files: &[],
            pre_args: Some(&["build", "D.fitsh", "--target", "t"]),
            args: &["deploy", "--release", "--by", OWNER_A, "--target", "t"],
        },
        ok_forbid: Some(DIAG_FLAG_CONFLICT),
    },
    Case {
        diag_key: "cli-unlock-dup-witness",
        point: "fitshc/src/bin/fitshc/unlock.rs:45",
        doc: "unlock takes exactly one `--witness`; the duplicate names the flag plainly.",
        neg: Spec {
            files: &[("MiniCtrl.fitsh", "cli/MiniCtrl.fitsh")],
            pre_files: &[],
            pre_args: Some(&["build", "MiniCtrl.fitsh", "--target", "t"]),
            args: &[
                "unlock",
                "--witness",
                "a",
                "--witness",
                "b",
                "--by",
                OWNER_A,
                "--target",
                "t",
            ],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_UNLOCK_ONE_WITNESS],
            loc: None,
        },
        ok: Spec {
            files: &[("MiniCtrl.fitsh", "cli/MiniCtrl.fitsh")],
            pre_files: &[],
            pre_args: Some(&["build", "MiniCtrl.fitsh", "--target", "t"]),
            args: &[
                "unlock", "--by", OWNER_A, "--target", "t", "--leaf", "single_a",
            ],
        },
        ok_forbid: Some(DIAG_UNLOCK_ONE_WITNESS),
    },
    // ---- positioning-quality specials (plan §H1.6)
    Case {
        diag_key: "loc-nested-expr-col",
        point: "vm/src/lang/syntax/expr.rs:151",
        doc: "H1.6 nested expressions: the anchor lands on the offending inner operand \
              (`*`'s bool RHS), not the statement head.",
        neg: Spec {
            files: &[("nested_xmul_bool.fitsh", "types/nested_xmul_bool.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "nested_xmul_bool.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &["operator '*' ", DIAG_G4_CROSS_CLUSTER],
            loc: Some("nested_xmul_bool.fitsh:3:62:"),
        },
        ok: Spec {
            files: &[("nested_xmul_bool.fitsh", "types/ok_nested_u64.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "nested_xmul_bool.fitsh"],
        },
        ok_forbid: Some(DIAG_G4_CROSS_CLUSTER),
    },
    Case {
        diag_key: "loc-include-other-file",
        point: "vm/src/lang/tokenizer.rs:516",
        doc: "H1.6 include: an error inside an included file reports the INCLUDED file's \
              own path and position, not the includer's.",
        neg: Spec {
            files: &[
                ("include_bad.fitsh", "loc/include_bad.fitsh"),
                ("inc/bad.fitsh", "loc/inc/bad.fitsh"),
            ],
            pre_files: &[],
            pre_args: None,
            args: &["build", "include_bad.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_UNSUPPORTED_SYMBOL],
            loc: Some("inc/bad.fitsh:4:6:"),
        },
        ok: Spec {
            files: &[
                ("include_bad.fitsh", "loc/include_ok.fitsh"),
                ("inc/okpart.fitsh", "loc/inc/okpart.fitsh"),
            ],
            pre_files: &[],
            pre_args: None,
            args: &["build", "include_bad.fitsh"],
        },
        ok_forbid: Some(DIAG_UNSUPPORTED_SYMBOL),
    },
    Case {
        diag_key: "loc-splice-def-site",
        point: "vm/src/lang/syntax/expr.rs:151",
        doc: "H1.6 unit-splice bodies: the G4 error inside an inlined `inline` function \
              anchors at the DEFINITION site (line 3, inside g), not the call site (line 4).",
        neg: Spec {
            files: &[("splice_def_site.fitsh", "types/splice_def_site.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "splice_def_site.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_G4_CROSS_CLUSTER],
            loc: Some("splice_def_site.fitsh:3:51:"),
        },
        ok: Spec {
            files: &[("splice_def_site.fitsh", "types/ok_splice_u64.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "splice_def_site.fitsh"],
        },
        ok_forbid: Some(DIAG_G4_CROSS_CLUSTER),
    },
    Case {
        diag_key: "loc-macro-invocation-site",
        point: "vm/src/lang/syntax/call.rs:222",
        doc: "H1.6 macro invocation: a `define` name invoked as a call misses as a free \
              call anchored at the INVOCATION site (line 4, col 27). Note: the define \
              body itself is opaque — a typo inside it is not diagnosed here (DEFECTS #4).",
        neg: Spec {
            files: &[("macro_call_miss.fitsh", "loc/macro_call_miss.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "--debug", "macro_call_miss.fitsh"],
        },
        neg_expect: Expect {
            exit: 1,
            contains: &[DIAG_NOT_FOUND],
            loc: Some("macro_call_miss.fitsh:4:27:"),
        },
        ok: Spec {
            files: &[("macro_call_miss.fitsh", "loc/ok_macro_unused.fitsh")],
            pre_files: &[],
            pre_args: None,
            args: &["build", "--debug", "macro_call_miss.fitsh"],
        },
        ok_forbid: Some(DIAG_NOT_FOUND),
    },
];

// ---------------------------------------------------------------------------
// D2 batch rows (hard-d2 lane): table-driven per-family rows over the same
// harness. One row pins one diagnostics.tsv point (task A: one family test
// covers many entries). Same four elements as the H1 cases: trigger fixture,
// copy skeleton, measured file:line:col anchor, legal near-neighbor.
// ---------------------------------------------------------------------------

/// call-site faces: local/constant are not callable (WP-C unified miss).
const DIAG_CALL_LOCAL: &str = "it is a local variable, not a function";
const DIAG_CALL_CONST: &str = "it is a constant, not a function";
/// builtin unique-parameter compile-time check (plan G9/C2).
const DIAG_BUILTIN_PARAM: &str = "argument 1 expects 'bytes', got 'bool'";
/// inline (splice) parameter exact-type law (plan §3.4/A5).
const DIAG_SPLICE_PARAM: &str = "parameter 'n' expects 'u8', got 'u16'";
/// D-S9 empty tuple literal.
const DIAG_TUPLE_EMPTY: &str = "tuple { } cannot be empty";
/// local type-annotation faces (plan §8.8 C4 / §3.6 D9).
const DIAG_TYPE_ANNOT_UNKNOWN: &str = "unknown type annotation";
const DIAG_REF_EXCLUSIVE: &str = "`ref` is exclusive to struct types";
const DIAG_REF_UNDECLARED: &str = "'Ghost' is not a declared struct in scope";
/// container type-shape law (plan §3.6 D9).
const DIAG_NESTED_CONTAINER: &str = "container element types are flat";
const DIAG_TUPLE_GENERIC: &str = "`tuple<T...>` generic annotation is not supported";
const DIAG_MAP_TYPE_COMMA: &str = "expected ',' between key and value types";
const DIAG_CONTAINER_COVARIANCE: &str = "container types require exact match with no covariance";
const DIAG_CONTAINER_ELEM_EXACT: &str = "requires exact type `u64`, got `bool`";
const DIAG_CONTAINER_NIL_ELEM: &str = "`nil` is not a valid container element type";
const DIAG_CONTAINER_INDEX_UINT: &str = "expects an unsigned integer index, got `bool`";
const DIAG_CONTAINER_COMPOUND_UINT: &str =
    "requires a uint element type, but element type is `bool`";
const DIAG_APPEND_NEEDS_LIST: &str = "`append()` requires a `list`";
const DIAG_KEYS_NEEDS_MAP: &str = "`keys()` requires a `map`";
const DIAG_MAP_LIST_LITERAL: &str = "got a `list` literal";
/// symbol-table faces.
const DIAG_SYM_REBOUND: &str = "symbol 'x' already bound";
const DIAG_IMMUTABLE_ASSIGN: &str = "cannot assign to immutable symbol 'x'";
const DIAG_BARE_FN_VALUE: &str = "'g' is a function of this unit; call it as g(..)";
const DIAG_UNREACHABLE_AFTER_TERMINAL: &str = "unreachable code after terminal statement";
/// declared-shape call check.
const DIAG_CALL_SELF_SHAPE: &str = "declares 1 parameter(s) but is called with 0";
/// expression faces.
const DIAG_TERNARY_MISSING_COLON: &str = "ternary expression missing ':' after '?'";
const DIAG_OP_CANNOT_START: &str = "operator '*' cannot start expression";
/// C3 constant-fold laws (DEF-h1-1 closed the loc gap: fold errors now
/// answer at the operator / literal cursor).
const DIAG_C3_DIV_ZERO: &str = "divides by zero";
const DIAG_C3_UNDERFLOW: &str = "is negative";
/// ir func argv law (no position face — pinned as observed).
const DIAG_IR_ARGV_LEN: &str = "ir func call argv length must 1 but got 0";

/// A D2 family row: the four elements in compact table form.
struct Row {
    key: &'static str,
    /// diagnostics.tsv point this row pins
    point: &'static str,
    doc: &'static str,
    /// (scratch file name, fixture path) for the failing face
    fx: (&'static str, &'static str),
    args: &'static [&'static str],
    exit: i32,
    contains: &'static [&'static str],
    loc: Option<&'static str>,
    /// legal near-neighbor fixture (same construction, lawful shape)
    ok_fx: (&'static str, &'static str),
    /// substring that must NOT appear on the neighbor's stderr
    forbid: &'static str,
}

fn exercise_row(r: &Row) {
    let dir = Scratch::new(r.key);
    let spec = Spec {
        files: Box::leak(vec![r.fx].into_boxed_slice()),
        pre_files: &[],
        pre_args: None,
        args: r.args,
    };
    let out = run_spec(&dir.0, &spec);
    assert_expect(
        &out,
        r.key,
        &Expect {
            exit: r.exit,
            contains: r.contains,
            loc: r.loc,
        },
    );
    let ok_key = format!("{}-ok", r.key);
    let dir = Scratch::new(&ok_key);
    let ok_spec = Spec {
        files: Box::leak(vec![r.ok_fx].into_boxed_slice()),
        pre_files: &[],
        pre_args: None,
        args: r.args,
    };
    let out = run_spec(&dir.0, &ok_spec);
    assert_eq!(
        code_of(&out),
        0,
        "[{}] legal neighbor must exit 0: {}",
        ok_key,
        stderr_of(&out)
    );
    let stderr = stderr_of(&out);
    assert!(
        !stderr.contains(r.forbid),
        "[{ok_key}] stderr must NOT contain {:?}, got: {stderr:?}",
        r.forbid
    );
}

macro_rules! row {
    ($key:literal, $point:literal, $doc:literal, $fx:literal, $exit:literal,
     [$($contains:expr),* $(,)?], $loc:expr, $ok_fx:literal, $forbid:expr) => {
        Row {
            key: $key,
            point: $point,
            doc: $doc,
            fx: ($fx, concat!("syntax/", $fx)),
            args: &["build", $fx],
            exit: $exit,
            contains: &[$($contains),*],
            loc: $loc,
            ok_fx: ($fx, concat!("syntax/", $ok_fx)),
            forbid: $forbid,
        }
    };
}

/// `fitshc image <f.fitsh>` rows: the rv64im kernel-body compile track
/// (`single_body_kernel` -> `ir::rv64`). The kernel subset faces are the
/// user-facing language limits for native kernel authors.
macro_rules! row_image {
    ($key:literal, $point:literal, $doc:literal, $fx:literal, $exit:literal,
     [$($contains:expr),* $(,)?], $loc:expr, $ok_fx:literal, $forbid:expr) => {
        Row {
            key: $key,
            point: $point,
            doc: $doc,
            fx: ($fx, concat!("kernel/", $fx)),
            args: &["image", $fx, "-o", "out.bin"],
            exit: $exit,
            contains: &[$($contains),*],
            loc: $loc,
            ok_fx: ($fx, concat!("kernel/", $ok_fx)),
            forbid: $forbid,
        }
    };
}

/// Family: call-site + type-annotation + container + context + C3-fold faces
/// reachable through plain `fitshc build` (the lane's priority families:
/// type/op errors, then syntax errors).
static D2_BUILD_ROWS: &[Row] = &[
    row!(
        "syntax-call-local",
        "vm/src/lang/syntax/call.rs:33",
        "WP-C unified miss: calling a local variable names the symbol and the face.",
        "s01_call_local.fitsh",
        1,
        ["cannot call 'x'", DIAG_CALL_LOCAL],
        Some("s01_call_local.fitsh:3:63:"),
        "s01_call_local_ok.fitsh",
        DIAG_CALL_LOCAL
    ),
    row!(
        "syntax-call-const",
        "vm/src/lang/syntax/call.rs:38",
        "Calling a constant names the symbol; value use stays legal.",
        "s02_call_const.fitsh",
        1,
        ["cannot call 'K'", DIAG_CALL_CONST],
        Some("s02_call_const.fitsh:4:44:"),
        "s02_call_const_ok.fitsh",
        DIAG_CALL_CONST
    ),
    row!(
        "syntax-ir-argv-len",
        "vm/src/lang/syntax/call.rs:91",
        "ir func argv law. OBSERVED LOC GAP: no file:line:col prefix — pinned as observed.",
        "s03_native_argc0.fitsh",
        1,
        [DIAG_IR_ARGV_LEN],
        None,
        "s03_native_argc0_ok.fitsh",
        "argv length"
    ),
    row!(
        "syntax-builtin-param",
        "vm/src/lang/syntax/call.rs:355",
        "G9/C2 builtin unique-parameter check at compile time.",
        "s06_builtin_param_type.fitsh",
        1,
        ["'size()'", DIAG_BUILTIN_PARAM],
        Some("s06_builtin_param_type.fitsh:3:63:"),
        "s06_builtin_param_type_ok.fitsh",
        "expects 'bytes', got 'bool'"
    ),
    row!(
        "syntax-splice-param",
        "vm/src/lang/syntax/splice.rs:210",
        "§3.4/A5 inline (splice) parameter exact-type law; untyped literal widens to u16.",
        "s07_framed_lit_overflow.fitsh",
        1,
        ["inline function 'g'", DIAG_SPLICE_PARAM],
        Some("s07_framed_lit_overflow.fitsh:3:32:"),
        "s07_framed_lit_overflow_ok.fitsh",
        "expects 'u8', got 'u16'"
    ),
    row!(
        "syntax-tuple-empty",
        "vm/src/lang/syntax/call.rs:1466",
        "D-S9: tuple literals need at least one element.",
        "s11_tuple_empty.fitsh",
        1,
        [DIAG_TUPLE_EMPTY],
        Some("s11_tuple_empty.fitsh:3:53:"),
        "s11_tuple_empty_ok.fitsh",
        "cannot be empty"
    ),
    row!(
        "syntax-annot-unknown",
        "vm/src/lang/syntax/container.rs:188",
        "Unknown type annotation names itself and the supported set.",
        "s12_annot_missing.fitsh",
        1,
        [DIAG_TYPE_ANNOT_UNKNOWN, "supported: u8, u16"],
        Some("s12_annot_missing.fitsh:3:43:"),
        "s12_annot_missing_ok.fitsh",
        "unknown type"
    ),
    row!(
        "syntax-ref-exclusive",
        "vm/src/lang/syntax/container.rs:131",
        "§8.8 C4: `ref` is exclusive to struct types.",
        "s13_ref_on_container.fitsh",
        1,
        [DIAG_REF_EXCLUSIVE],
        Some("s13_ref_on_container.fitsh:3:53:"),
        "s13_ref_on_container_ok.fitsh",
        "`ref` is exclusive"
    ),
    row!(
        "syntax-map-comma",
        "vm/src/lang/syntax/container.rs:211",
        "map<K, V> annotation needs the comma; names the offending token.",
        "s15_map_missing_comma.fitsh",
        1,
        [DIAG_MAP_TYPE_COMMA],
        Some("s15_map_missing_comma.fitsh:3:51:"),
        "s15_map_missing_comma_ok.fitsh",
        "expected ','"
    ),
    row!(
        "syntax-tuple-generic",
        "vm/src/lang/syntax/container.rs:157",
        "D9: tuple stays dynamic — generic tuple annotation is rejected at the local annotation.",
        "s17_tuple_generic.fitsh",
        1,
        [DIAG_TUPLE_GENERIC],
        Some("s17_tuple_generic.fitsh:3:48:"),
        "s17_tuple_generic_ok.fitsh",
        "generic annotation"
    ),
    row!(
        "syntax-ref-undeclared",
        "vm/src/lang/syntax/container.rs:145",
        "§8.8 C4: `ref <Name>` needs a declared struct in scope.",
        "s18_ref_undeclared.fitsh",
        1,
        ["`ref Ghost`", DIAG_REF_UNDECLARED],
        Some("s18_ref_undeclared.fitsh:3:47:"),
        "s18_ref_undeclared_ok.fitsh",
        "not a declared struct"
    ),
    row!(
        "syntax-nested-container",
        "vm/src/lang/syntax/container.rs:292",
        "D9: container element types are flat; nested list<T> element rejected.",
        "s16_nested_container.fitsh",
        1,
        ["nested container/tuple type 'list'", DIAG_NESTED_CONTAINER],
        Some("s16_nested_container.fitsh:3:48:"),
        "s16_nested_container_ok.fitsh",
        "element types are flat"
    ),
    row!(
        "context-rebind",
        "vm/src/lang/syntax/context.rs:261",
        "Duplicate slot binding names the symbol with a rename hint.",
        "t01_sym_rebind.fitsh",
        1,
        [DIAG_SYM_REBOUND],
        Some("t01_sym_rebind.fitsh:3:72:"),
        "t01_sym_rebind_ok.fitsh",
        "already bound"
    ),
    row!(
        "context-unreachable",
        "vm/src/lang/syntax/context.rs:568",
        "Code after a terminal statement is a compile error anchored at the dead code.",
        "t02_unreachable.fitsh",
        1,
        [DIAG_UNREACHABLE_AFTER_TERMINAL],
        Some("t02_unreachable.fitsh:3:49:"),
        "t02_unreachable_ok.fitsh",
        "unreachable"
    ),
    row!(
        "c3-const-div-zero",
        "vm/src/lang/syntax/expr.rs:260",
        "C3: constant division by zero is a compile error. DEF-h1-1 fixed the loc \
         gap: the fold error now answers at the operator cursor.",
        "t03_div_zero.fitsh",
        1,
        [DIAG_C3_DIV_ZERO, "5 / 0"],
        Some("t03_div_zero.fitsh:3:50:"),
        "t03_div_zero_ok.fitsh",
        "divides by zero"
    ),
    row!(
        "c3-const-underflow",
        "vm/src/lang/syntax/expr.rs:279",
        "C3: constant underflow is a compile error. DEF-h1-1 fixed the loc gap: \
         the fold error now answers at the operator cursor.",
        "t04_underflow.fitsh",
        1,
        ["underflows", "0 - 1", DIAG_C3_UNDERFLOW],
        Some("t04_underflow.fitsh:3:50:"),
        "t04_underflow_ok.fitsh",
        "underflows"
    ),
    row!(
        "syntax-ternary-colon",
        "vm/src/lang/syntax/expr.rs:72",
        "Ternary parse law: the missing ':' is named with its anchor.",
        "t06_ternary_missing_colon.fitsh",
        1,
        [DIAG_TERNARY_MISSING_COLON],
        Some("t06_ternary_missing_colon.fitsh:3:50:"),
        "t06_ternary_missing_colon_ok.fitsh",
        "missing ':'"
    ),
    row!(
        "syntax-op-start",
        "vm/src/lang/syntax/expr.rs:707",
        "An infix operator cannot start an expression; anchor on the operator token.",
        "t07_op_start.fitsh",
        1,
        [DIAG_OP_CANNOT_START],
        Some("t07_op_start.fitsh:3:45:"),
        "t07_op_start_ok.fitsh",
        "cannot start expression"
    ),
    row!(
        "container-append-map",
        "vm/src/lang/syntax/container.rs:589",
        "§3.6: append() is list-only; the map face points at insert().",
        "t08_append_map.fitsh",
        1,
        [DIAG_APPEND_NEEDS_LIST, "insert(m, k, v)"],
        Some("t08_append_map.fitsh:3:77:"),
        "t08_append_map_ok.fitsh",
        "requires a `list`"
    ),
    row!(
        "container-keys-list",
        "vm/src/lang/syntax/container.rs:635",
        "§3.6: keys() is map-only.",
        "t09_keys_list.fitsh",
        1,
        [DIAG_KEYS_NEEDS_MAP],
        Some("t09_keys_list.fitsh:3:66:"),
        "t09_keys_list_ok.fitsh",
        "requires a `map`"
    ),
    row!(
        "container-index-uint",
        "vm/src/lang/syntax/container.rs:484",
        "§3.6: list index must be an unsigned integer.",
        "t10_index_bool.fitsh",
        1,
        [DIAG_CONTAINER_INDEX_UINT],
        Some("t10_index_bool.fitsh:3:80:"),
        "t10_index_bool_ok.fitsh",
        "unsigned integer index"
    ),
    row!(
        "container-covariance",
        "vm/src/lang/syntax/container.rs:377",
        "D9: container assignment is exact-match, no covariance (list<u128> to list<u64>).",
        "t11_container_exact.fitsh",
        1,
        [
            DIAG_CONTAINER_COVARIANCE,
            "expects `list<u64>`, got `list<u128>`"
        ],
        Some("t11_container_exact.fitsh:3:80:"),
        "t11_container_exact_ok.fitsh",
        "no covariance"
    ),
    row!(
        "call-self-shape",
        "vm/src/lang/syntax/call.rs:801",
        "Typed declared-shape check: self-call argc mismatch names both sides.",
        "t12_self_fn_argc.fitsh",
        1,
        ["function 'g'", DIAG_CALL_SELF_SHAPE],
        Some("t12_self_fn_argc.fitsh:4:50:"),
        "t12_self_fn_argc_ok.fitsh",
        "declares 1 parameter"
    ),
    row!(
        "context-bare-fn",
        "vm/src/lang/syntax/context.rs:336",
        "A unit function name is not a value; the face teaches the splice-call form.",
        "t14_bare_fn_name.fitsh",
        1,
        ["not a value", DIAG_BARE_FN_VALUE],
        Some("t14_bare_fn_name.fitsh:4:43:"),
        "t14_bare_fn_name_ok.fitsh",
        "function of this unit"
    ),
    row!(
        "container-compound-uint-elem",
        "vm/src/lang/syntax/container.rs:531",
        "§3.8 D4: compound element assignment needs a uint element type.",
        "t15_list_bool_compound.fitsh",
        1,
        [DIAG_CONTAINER_COMPOUND_UINT],
        Some("t15_list_bool_compound.fitsh:3:69:"),
        "t15_list_bool_compound_ok.fitsh",
        "uint element type"
    ),
    row!(
        "container-nil-elem",
        "vm/src/lang/syntax/container.rs:299",
        "D9: nil is not a valid container element type.",
        "t16_nil_container.fitsh",
        1,
        [DIAG_CONTAINER_NIL_ELEM],
        Some("t16_nil_container.fitsh:3:41:"),
        "t16_nil_container_ok.fitsh",
        "`nil` is not a valid"
    ),
    row!(
        "context-immutable-assign",
        "vm/src/lang/syntax/context.rs:365",
        "Assignment to a non-var binding names the symbol and the `var` repair.",
        "t17_immutable_assign.fitsh",
        1,
        [DIAG_IMMUTABLE_ASSIGN],
        Some("t17_immutable_assign.fitsh:3:63:"),
        "t17_immutable_assign_ok.fitsh",
        "immutable symbol"
    ),
    row!(
        "container-map-list-lit",
        "vm/src/lang/syntax/container.rs:437",
        "D9: a list literal does not satisfy a map annotation.",
        "t18_literal_map_list.fitsh",
        1,
        ["expects `map<u64, u64>`", DIAG_MAP_LIST_LITERAL],
        Some("t18_literal_map_list.fitsh:3:63:"),
        "t18_literal_map_list_ok.fitsh",
        "got a `list` literal"
    ),
    row!(
        "container-elem-exact",
        "vm/src/lang/syntax/container.rs:466",
        "D9: list literal elements need the exact element type, zero implicit cast.",
        "t20_container_elem_scalar_op.fitsh",
        1,
        ["element 0", DIAG_CONTAINER_ELEM_EXACT],
        Some("t20_container_elem_scalar_op.fitsh:3:53:"),
        "t20_container_elem_scalar_op_ok.fitsh",
        "exact type `u64`, got `bool`"
    ),
];

#[test]
fn d2_build_family_matrix() {
    for r in D2_BUILD_ROWS {
        exercise_row(r);
    }
}

/// Kernel-body return law: the rv64 lowering emits a bytes buffer; an int
/// return value is a lower-time error (observed: no file:line:col prefix).
const DIAG_KERNEL_RET_BYTES: &str = "rv64 lower: expected a bytes value, got int";
/// Kernel ITEMGET constant-index bound check.
const DIAG_KERNEL_ITEMGET_OOB: &str =
    "ITEMGET constant index 5 is out of bounds for a list of length 2";
/// Kernel bytes-receiver element write: bytes are not a list variable.
const DIAG_KERNEL_ITEMSET_RECEIVER: &str = "opcode ITEMSET is outside the translatable kernel subset (the receiver must be a list variable)";
/// D3 exact-type match on a dynamically-typed kernel value (choose face).
const DIAG_KERNEL_D3_DYNAMIC: &str = "requires an exact type match (plan §3.2/D3)";

/// Family: rv64im kernel-body compile track (`fitshc image <f.fitsh>`).
/// PROBED: most emit-side kernel-subset sites are pre-empted by the walk/plan
/// passes; the rows below are the sites observed to fire from the CLI. The
/// legal near-neighbor is the data-passthrough kernel (compiles clean).
static D2_KERNEL_ROWS: &[Row] = &[
    row_image!(
        "kernel-ret-int",
        "vm/src/ir/rv64/emit/eval.rs:2533",
        "Kernel return law: an int return value hits the bytes-value face at lowering \
         (exit 1, no file:line:col prefix — pinned as observed).",
        "m01_ret_int_bytes_sig.fitsh",
        1,
        [DIAG_KERNEL_RET_BYTES],
        None,
        "ok_kernel_passthrough.fitsh",
        DIAG_KERNEL_RET_BYTES
    ),
    row_image!(
        "kernel-itemget-oob",
        "vm/src/ir/rv64/emit/eval.rs:2015",
        "Kernel ITEMGET law: a constant index beyond a literal list's length is a \
         compile-time bound error naming both sides.",
        "m06_itemget_oob.fitsh",
        1,
        [DIAG_KERNEL_ITEMGET_OOB],
        None,
        "m06_itemget_oob_ok.fitsh",
        "out of bounds"
    ),
    row_image!(
        "kernel-itemset-bytes-receiver",
        "vm/src/ir/rv64/plan.rs:1995",
        "Kernel plan law: element-writing into a bytes variable is outside the \
         translatable kernel subset (the receiver must be a list variable).",
        "n06_bytes_itemset_bool.fitsh",
        1,
        [DIAG_KERNEL_ITEMSET_RECEIVER],
        None,
        "n06_bytes_itemset_bool_ok.fitsh",
        "receiver must be a list variable"
    ),
    row_image!(
        "kernel-choose-dynamic-d3",
        "vm/src/lang/syntax/context.rs:241",
        "D3 exact-type law under the kernel track: choose() with mixed arms is a \
         dynamic value that cannot bind a pinned var (kernel keeps runtime values; \
         the build track constant-folds this shape clean).",
        "m07_choose_mismatch.fitsh",
        1,
        ["`var x: u64`", DIAG_KERNEL_D3_DYNAMIC],
        Some("m07_choose_mismatch.fitsh:3:92:"),
        "ok_kernel_passthrough.fitsh",
        "requires an exact type match"
    ),
];

#[test]
fn d2_kernel_family_matrix() {
    for r in D2_KERNEL_ROWS {
        exercise_row(r);
    }
}

/// Raw-bytecode (`function bytecode k() { .. }`) faces: symbolic form-2 text
/// or hex bodies, lexed/assembled at build time. OBSERVED: these faces carry
/// no file:line:col prefix (the body is opaque bytecode text) — pinned as
/// observed, same policy as the H1 `retired-register-r0` row.
const DIAG_ASM_EMPTY_HEX: &str = "assembler: empty hex literal at 0";
const DIAG_ASM_UNEXPECTED_TOKEN: &str = "assembler: unexpected token Some(Integer(300))";
const DIAG_ASM_LONE_DOT: &str = "assembler: lone '.' at 0";
const DIAG_ASM_MNEMONIC_NOT_FOUND: &str = "bytecode nope not found";
const DIAG_ASM_DUP_LABEL: &str = "duplicate label .x";
const DIAG_ASM_EXCEEDS_U8: &str = "integer 300 exceeds 255";

macro_rules! row_asm {
    ($key:literal, $point:literal, $doc:literal, $fx:literal, $exit:literal,
     [$($contains:expr),* $(,)?], $ok_fx:literal, $forbid:expr) => {
        Row {
            key: $key,
            point: $point,
            doc: $doc,
            fx: ($fx, concat!("asm/", $fx)),
            args: &["build", $fx],
            exit: $exit,
            contains: &[$($contains),*],
            loc: None,
            ok_fx: ($fx, concat!("asm/", $ok_fx)),
            forbid: $forbid,
        }
    };
}

/// Family: raw-bytecode bodies through `fitshc build`. Lawful near-neighbor
/// bodies end in `end` (the nil-return terminal) or are valid hex payloads.
static D2_ASM_ROWS: &[Row] = &[
    row_asm!(
        "asm-empty-hex",
        "vm/src/rt/asm_lex.rs:63",
        "An empty hex literal (bare `0x`) is a lexer fault.",
        "a02.fitsh",
        1,
        [DIAG_ASM_EMPTY_HEX],
        "a02_empty_hex_ok.fitsh",
        DIAG_ASM_EMPTY_HEX
    ),
    row_asm!(
        "asm-unexpected-token",
        "vm/src/rt/asm_pretty.rs:264",
        "A bare integer operand is not a form-2 token; the face echoes the token.",
        "a04.fitsh",
        1,
        [DIAG_ASM_UNEXPECTED_TOKEN],
        "a04_unexpected_token_ok.fitsh",
        "unexpected token"
    ),
    row_asm!(
        "asm-lone-dot",
        "vm/src/rt/asm_lex.rs:49",
        "A lone '.' is a lexer fault; a real label plus instructions is the repair.",
        "a05.fitsh",
        1,
        [DIAG_ASM_LONE_DOT],
        "a05_lone_dot_ok.fitsh",
        "lone '.'"
    ),
    row_asm!(
        "asm-mnemonic-not-found",
        "vm/src/rt/asm_pretty.rs:251",
        "An unknown mnemonic names itself (`bytecode nope not found`).",
        "a07.fitsh",
        1,
        [DIAG_ASM_MNEMONIC_NOT_FOUND],
        "a07_mnemonic_not_found_ok.fitsh",
        "not found"
    ),
    row_asm!(
        "asm-duplicate-label",
        "vm/src/rt/asm_pretty.rs:268",
        "Two labels with no instruction between them collide at the body tail.",
        "a08.fitsh",
        1,
        [DIAG_ASM_DUP_LABEL],
        "a08_dup_label_ok.fitsh",
        "duplicate label"
    ),
    row_asm!(
        "asm-exceeds-u8",
        "vm/src/rt/asm_pretty.rs:474",
        "A u8 operand beyond 255 is rejected with the bound.",
        "a10.fitsh",
        1,
        [DIAG_ASM_EXCEEDS_U8],
        "a10_exceeds_u8_ok.fitsh",
        "exceeds 255"
    ),
];

#[test]
fn d2_asm_family_matrix() {
    for r in D2_ASM_ROWS {
        exercise_row(r);
    }
}

/// Const-fold address-cast law: a literal shorter than 21 bytes dies at the
/// value decode (the CastFail(71) CLI wrap; observed: no file:line:col).
const DIAG_ADDR_LEN: &str = "address bytes length 2 invalid, expected 21";
/// Struct schema law: a field naming an undeclared struct is a build error.
const DIAG_STRUCT_NESTS_UNKNOWN: &str =
    "nests 'bogustype', which is not a declared struct in scope";

/// `row!` with an explicit fixture subdirectory.
macro_rules! row_in {
    ($dir:literal, $key:literal, $point:literal, $doc:literal, $fx:literal, $exit:literal,
     [$($contains:expr),* $(,)?], $loc:expr, $ok_fx:literal, $forbid:expr) => {
        Row {
            key: $key,
            point: $point,
            doc: $doc,
            fx: ($fx, concat!($dir, "/", $fx)),
            args: &["build", $fx],
            exit: $exit,
            contains: &[$($contains),*],
            loc: $loc,
            ok_fx: ($fx, concat!($dir, "/", $ok_fx)),
            forbid: $forbid,
        }
    };
}

/// Family: value/struct-schema faces through `fitshc build` (const fold and
/// schema resolution).
static D2_VALUE_ROWS: &[Row] = &[
    row_in!(
        "value",
        "value-addr-cast-len",
        "vm/src/value/mod.rs:135",
        "Const-fold `as address` on a short literal dies at the 21-byte value decode \
         (no position prefix — pinned as observed).",
        "v01_addr_len.fitsh",
        1,
        [DIAG_ADDR_LEN],
        None,
        "v01_addr_len_ok.fitsh",
        "address bytes length"
    ),
    row_in!(
        "value",
        "struct-nests-unknown",
        "vm/src/ir/struct_schema.rs:323",
        "D-S7: a struct field naming an undeclared struct is a schema-resolution error \
         anchored at the struct declaration.",
        "v06_struct_unknown_type.fitsh",
        1,
        ["struct 'P'", DIAG_STRUCT_NESTS_UNKNOWN],
        Some("v06_struct_unknown_type.fitsh:3:5:"),
        "v06_struct_unknown_type_ok.fitsh",
        "not a declared struct"
    ),
];

#[test]
fn d2_value_family_matrix() {
    for r in D2_VALUE_ROWS {
        exercise_row(r);
    }
}

/// §3.8 compound-assignment uint RHS law.
const DIAG_COMPOUND_UINT_RHS: &str = "requires a uint right-hand side";
/// §3.5 D3 field-write exact-type law.
const DIAG_FIELD_WRITE_EXACT: &str = "field write must match the field's type exactly";
/// G1/G2/C2 return-cluster law.
const DIAG_RETURN_TYPE_MISMATCH: &str = "return value expects 'u64', got 'bool'";
/// C4 literal-width law (observed: no position prefix).
const DIAG_LIT_OVERFLOW_U8: &str = "integer 300 overflows u8 (max: 255)";
/// log argv arity law (observed: no position prefix).
const DIAG_LOG_ARGV: &str = "log argv number invalid";

/// Family: walk/exit-guard faces — the statement-level type-op law surface
/// (brief priority family 1), through plain `fitshc build`.
static D2_WALK_ROWS: &[Row] = &[
    row!(
        "walk-compound-uint-rhs",
        "vm/src/lang/syntax/context.rs:435",
        "§3.8: `+=` needs a uint RHS; the face names the operand types.",
        "w01_compound_bool_rhs.fitsh",
        1,
        [
            DIAG_COMPOUND_UINT_RHS,
            "cannot apply '+=' to 'u64' and 'bool'"
        ],
        Some("w01_compound_bool_rhs.fitsh:3:64:"),
        "w01_compound_bool_rhs_ok.fitsh",
        "uint right-hand side"
    ),
    row!(
        "walk-field-write-exact",
        "vm/src/lang/syntax/expr.rs:2449",
        "§3.5 D3: field writes are exact-type; names both sides plus the width hint.",
        "w05_field_mismatch.fitsh",
        1,
        [
            DIAG_FIELD_WRITE_EXACT,
            "the field is 'u64' but the value is 'bool'"
        ],
        Some("w05_field_mismatch.fitsh:4:58:"),
        "w05_field_mismatch_ok.fitsh",
        "field write must match"
    ),
    row!(
        "walk-return-mismatch",
        "vm/src/lang/syntax/expr.rs:3660",
        "G1/G2/C2: the function exit guard rejects cross-cluster returns.",
        "w06_ret_mismatch.fitsh",
        1,
        [DIAG_RETURN_TYPE_MISMATCH],
        Some("w06_ret_mismatch.fitsh:3:43:"),
        "w06_ret_mismatch_ok.fitsh",
        "return value expects"
    ),
    row!(
        "walk-lit-u8-overflow",
        "vm/src/lang/syntax/expr.rs:4112",
        "C4: a 300u8 literal overflows its own width. DEF-h1-1 fixed the loc \
         gap: the suffix face answers at the literal token.",
        "w07_lit_u8_overflow.fitsh",
        1,
        [DIAG_LIT_OVERFLOW_U8],
        Some("w07_lit_u8_overflow.fitsh:3:42:"),
        "w07_lit_u8_overflow_ok.fitsh",
        "overflows u8"
    ),
    row!(
        "walk-log-argv-empty",
        "vm/src/lang/syntax/stmt.rs:387",
        "log() with no argv is an arity fault. OBSERVED LOC GAP: no prefix. The \
         2-argv form (topic, payload) is the lawful shape.",
        "w10_log_noargs.fitsh",
        1,
        [DIAG_LOG_ARGV],
        None,
        "w10_log_noargs_ok.fitsh",
        "log argv"
    ),
];

#[test]
fn d2_walk_family_matrix() {
    for r in D2_WALK_ROWS {
        exercise_row(r);
    }
}

// ---------------------------------------------------------------------------
// Drift self-checks (run with the matrix, no separate tooling needed)
// ---------------------------------------------------------------------------

#[test]
fn matrix_points_are_live_source_lines() {
    for c in CASES {
        let Some((rel, line)) = c.point.rsplit_once(':') else {
            panic!("point {:?} must be `path:line`", c.point);
        };
        let Ok(n) = line.parse::<usize>() else {
            panic!("point {:?} line must be numeric", c.point);
        };
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fullnode")
            .join(rel);
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("point {}: {e}", c.point));
        let line_text = text
            .lines()
            .nth(n.saturating_sub(1))
            .unwrap_or_else(|| panic!("point {} beyond EOF", c.point));
        assert!(
            !line_text.trim().is_empty(),
            "point {} is now an empty line — the copy moved, re-pin the case",
            c.point
        );
    }
}

#[test]
fn tsv_case_tokens_match_matrix() {
    let tsv = fs::read_to_string(fixtures_root().join("diagnostics.tsv")).expect("read TSV");
    // h1 cases plus the d2 family rows: one key space, every `case:` token in
    // the TSV must resolve to a matrix row with the matching point.
    let by_key: std::collections::HashMap<&str, &str> = CASES
        .iter()
        .map(|c| (c.diag_key, c.point))
        .chain(D2_BUILD_ROWS.iter().map(|r| (r.key, r.point)))
        .chain(D2_KERNEL_ROWS.iter().map(|r| (r.key, r.point)))
        .chain(D2_ASM_ROWS.iter().map(|r| (r.key, r.point)))
        .chain(D2_VALUE_ROWS.iter().map(|r| (r.key, r.point)))
        .chain(D2_WALK_ROWS.iter().map(|r| (r.key, r.point)))
        .collect();
    let mut referenced = 0usize;
    for l in tsv.lines().skip(1) {
        let cols: Vec<&str> = l.split('\t').collect();
        if cols.len() != 4 || !cols[3].starts_with("case:") {
            continue;
        }
        let key = cols[3].trim_start_matches("case:");
        let point = by_key
            .get(key)
            .unwrap_or_else(|| panic!("TSV marks {key} as a case but the matrix has no such key"));
        assert_eq!(
            *point, cols[0],
            "TSV row {key} pins {} but the matrix case pins {} — re-sync",
            cols[0], point
        );
        referenced += 1;
    }
    assert!(
        referenced >= 8,
        "TSV should carry case: status for the inventory-pinned points, got {referenced}"
    );
}

// ---------------------------------------------------------------------------
// The matrix itself
// ---------------------------------------------------------------------------

#[test]
fn diagnostics_matrix() {
    use std::sync::{Arc, Mutex};
    let captured: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hook_captured = Arc::clone(&captured);
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = match info.payload().downcast_ref::<&str>() {
            Some(s) => (*s).to_string(),
            None => match info.payload().downcast_ref::<String>() {
                Some(s) => s.clone(),
                None => "opaque panic".to_string(),
            },
        };
        hook_captured
            .lock()
            .expect("panic capture lock")
            .push(match info.location() {
                Some(loc) => format!("{}:{}: {}", loc.file(), loc.line(), msg),
                None => msg,
            });
    }));
    for c in CASES {
        let before = captured.lock().expect("panic capture lock").len();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exercise(c))).ok();
        let after = captured.lock().expect("panic capture lock").len();
        if after > before {
            let mut all = captured.lock().expect("panic capture lock");
            let chunk: Vec<String> = all.drain(before..).collect();
            for line in chunk {
                all.push(format!("[{}] {} — {}", c.diag_key, line, c.doc));
            }
        }
    }
    std::panic::set_hook(prev);
    let failures = captured.lock().expect("panic capture lock").join("\n");
    assert!(failures.is_empty(), "matrix cases failed:\n{}", failures);
}
