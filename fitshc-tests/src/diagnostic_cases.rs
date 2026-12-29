//! Diagnostic cases shared by the real CLI tests and the inventory checker.

const DIAG_G4_CROSS_CLUSTER: &str = "crosses scalar clusters";
const DIAG_G4_HINT_ARITH: &str = "cast one side to the other's uint width";
const DIAG_G4_HINT_CMP: &str = "compare like with like";
const DIAG_C3_LITERAL_CAP: &str = "does not fit";
const DIAG_COMPOUND_WIDTH: &str = "must keep its exact pinned width";
const DIAG_COMPOUND_WIDTH_HINT: &str = "write the right-hand side in";
const DIAG_RETIRE_AMOUNT_COLON: &str = "amount literal '100:248' is retired";
const DIAG_RETIRE_AMOUNT_HINT: &str = "write the unit-suffix form";
const DIAG_AMOUNT_RANGE: &str = "amount literal '100h256' is invalid";
const DIAG_RETIRE_DEPLOY_BLOCK: &str = "'deploy { }' is no longer part of the fitsh language";
const DIAG_RETIRE_FUNCTION_INNER: &str =
    "'function inner' is retired — write `function inline` instead";
const DIAG_RETIRE_TUPLE_CALL: &str = "'tuple(a, b)' is retired";
const DIAG_TOML_UNKNOWN_KEY: &str = "unknown field `gas`";
/// fitsh.toml strict schema: the directed expectation list.
const DIAG_TOML_EXPECTED_KEYS: &str =
    "expected one of `fee`, `nonce`, `construct_argv`, `periods`, `protocol_cost`, `by`, `gas_max`";
/// Raw-bytecode assembler lexical fault.
const DIAG_ASM_UNEXPECTED_CHAR: &str = "assembler: unexpected character";
const DIAG_BURN_UNKNOWN_SLOT: &str = "names no slot of this unit";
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
const DIAG_NOT_FOUND: &str = "not found: m";
/// tokenizer unsupported-symbol fault (include-file loc face).
const DIAG_UNSUPPORTED_SYMBOL: &str = "unsupported symbol '!!!'";

/// One file placed into the scratch dir: (scratch-relative destination,
/// fixture-root-relative source).
pub(super) type FileMap = &'static [(&'static str, &'static str)];

pub(super) struct Spec {
    /// scratch-relative files to materialize before running
    pub(super) files: FileMap,
    /// raw files written into the scratch tree (dest <- content), placed
    /// after `files` and before `pre_args` (e.g. a corrupt artifact)
    pub(super) pre_files: &'static [(&'static str, &'static str)],
    /// optional command run first (e.g. the `build` half of a build+deploy
    /// chain); its failure aborts the case loudly
    pub(super) pre_args: Option<&'static [&'static str]>,
    /// the command under test (subcommand + flags + file names)
    pub(super) args: &'static [&'static str],
}

pub(super) struct Expect {
    pub(super) exit: i32,
    /// substrings required on stderr (copy skeletons / hints)
    pub(super) contains: &'static [&'static str],
    /// exact `file:line:col` (or `file: line:col`) anchor required on stderr
    pub(super) loc: Option<&'static str>,
}

pub(super) struct Case {
    pub(super) diag_key: &'static str,
    /// Path relative to the fitshc repository and a stable source fragment.
    pub(super) point: &'static str,
    pub(super) doc: &'static str,
    pub(super) neg: Spec,
    pub(super) neg_expect: Expect,
    /// the legal near-neighbor: same construction, lawful shape, must exit 0
    pub(super) ok: Spec,
    /// substring that must NOT appear on the neighbor's stderr (proves the
    /// specific diagnostic, not just any failure mode, stayed silent)
    pub(super) ok_forbid: Option<&'static str>,
}

const F_PLAIN_BUILD: FileMap = &[("D.fitsh", "cli/D_plain.fitsh")];
/// deploy legal neighbors need an offline fee: [deploy] protocol_cost makes
/// the deploy chain succeed without a node api.
const F_DEPLOY_TREE: FileMap = &[
    ("D.fitsh", "cli/D_plain.fitsh"),
    ("fitsh.toml", "cli/fitsh_deploy_ok.toml"),
];

const OWNER_A: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

pub(super) static CASES: &[Case] = &[
    Case {
        diag_key: "types-g4-u64-bool-add",
        point: "compiler/src/lang/syntax/expr.rs@operator '{}' crosses scalar clusters: '{}' vs '{}' (cross-cluster",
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
        point: "compiler/src/lang/syntax/expr.rs@operator '{}' crosses scalar clusters: '{}' vs '{}' (cross-cluster",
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
        point: "compiler/src/lang/syntax/expr.rs@(a typed literal operation takes the widest operand width;",
        doc: "C3 CAP law: 255u8 + 1u8 is a directed error. The fold error points at the operator cursor.",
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
        point: "compiler/src/lang/syntax/context.rs@the right-hand side in '{}' width (e.g. `1{}`) or cast with `as {}`",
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
    Case {
        diag_key: "retired-amount-colon",
        point: "compiler/src/lang/tokenizer.rs@amount literal '{raw}' is retired",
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
        point: "compiler/src/lang/tokenizer.rs@amount literal '{raw}' is invalid: {reason}",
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
        point: "compiler/src/fitshc/parse_top.rs@(fee, nonce, protocol_cost, construct_argv, periods) in the [deploy] section",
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
        point: "compiler/src/fitshc/parse_func.rs@('inner' stays a reserved keyword: a function named inner",
        doc: "`function inner` retired, `inline` is the spelling; anchor is the \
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
        point: "compiler/src/lang/syntax/expr.rs@'tuple(a, b)' is retired — write the composite literal `tuple {",
        doc: "`tuple(a, b)` call form retired; composite literal is the face.",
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
        point: "src/fitshcfg.rs@#[serde(deny_unknown_fields)] struct RawDeploy",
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
        point: "view/src/rt/asm_lex.rs@assembler: unexpected character {",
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
        point: "src/bin/fitshc/cli_common.rs@--const/state/[const] binding '{n}' names",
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
        point: "src/bin/fitshc/build.rs@--require-burn: value-less const(s)",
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
        point: "src/bin/fitshc/cli_common.rs@no {suffix} in {} — run fitshc build first",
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
        point: "src/bin/fitshc/deploy.rs@decode {}: {e}",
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
        point: "src/bin/fitshc/deploy.rs@--debug and --release are mutually exclusive",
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
        point: "src/bin/fitshc/unlock.rs@unlock takes one --witness",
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
    Case {
        diag_key: "loc-nested-expr-col",
        point: "compiler/src/lang/syntax/expr.rs@operator '{}' crosses scalar clusters: '{}' vs '{}' (cross-cluster",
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
        point: "compiler/src/lang/tokenizer.rs@unsupported symbol",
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
        point: "compiler/src/lang/syntax/expr.rs@operator '{}' crosses scalar clusters: '{}' vs '{}' (cross-cluster",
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
        point: "compiler/src/lang/syntax/call.rs@not found: {",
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

const DIAG_CALL_LOCAL: &str = "it is a local variable, not a function";
const DIAG_CALL_CONST: &str = "it is a constant, not a function";
const DIAG_BUILTIN_PARAM: &str = "argument 1 expects 'bytes', got 'bool'";
const DIAG_SPLICE_PARAM: &str = "parameter 'n' expects 'u8', got 'u16'";
const DIAG_TUPLE_EMPTY: &str = "tuple { } cannot be empty";
const DIAG_TYPE_ANNOT_UNKNOWN: &str = "unknown type annotation";
const DIAG_REF_EXCLUSIVE: &str = "`ref` is exclusive to struct types";
const DIAG_REF_UNDECLARED: &str = "'Ghost' is not a declared struct in scope";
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
const DIAG_C3_DIV_ZERO: &str = "divides by zero";
const DIAG_C3_UNDERFLOW: &str = "is negative";
/// ir func argv law (no position face — pinned as observed).
const DIAG_IR_ARGV_LEN: &str = "ir func call argv length must 1 but got 0";

pub(super) struct Row {
    pub(super) key: &'static str,
    /// diagnostics.tsv point this row pins
    pub(super) point: &'static str,
    pub(super) doc: &'static str,
    /// (scratch file name, fixture path) for the failing face
    pub(super) fx: (&'static str, &'static str),
    pub(super) args: &'static [&'static str],
    pub(super) exit: i32,
    pub(super) contains: &'static [&'static str],
    pub(super) loc: Option<&'static str>,
    /// legal near-neighbor fixture (same construction, lawful shape)
    pub(super) ok_fx: (&'static str, &'static str),
    /// substring that must NOT appear on the neighbor's stderr
    pub(super) forbid: &'static str,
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

pub(super) static D2_BUILD_ROWS: &[Row] = &[
    row!(
        "syntax-call-local",
        "compiler/src/lang/syntax/call.rs@}': it is a local variable, not a function",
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
        "compiler/src/lang/syntax/call.rs@}': it is a constant, not a function",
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
        "compiler/src/lang/syntax/call.rs@ir func call argv length must {} but got {}",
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
        "compiler/src/lang/syntax/call.rs@parameters with a unique declared type are checked at compile time;",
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
        "compiler/src/lang/syntax/splice.rs@inline function '{}': parameter '{}' expects '{}', got '{}'",
        "inline (splice) parameter exact-type law; untyped literal widens to u16.",
        "s07_framed_lit_overflow.fitsh",
        1,
        ["inline function 'g'", DIAG_SPLICE_PARAM],
        Some("s07_framed_lit_overflow.fitsh:3:32:"),
        "s07_framed_lit_overflow_ok.fitsh",
        "expects 'u8', got 'u16'"
    ),
    row!(
        "syntax-tuple-empty",
        "compiler/src/lang/syntax/call.rs@} cannot be empty",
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
        "compiler/src/lang/syntax/container.rs@bytes, bool, tuple, list, map, list<T>, map<K, V>, a declared struct name,",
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
        "compiler/src/lang/syntax/container.rs@`ref` is exclusive to struct types: {} is already a container type",
        "`ref` is exclusive to struct types.",
        "s13_ref_on_container.fitsh",
        1,
        [DIAG_REF_EXCLUSIVE],
        Some("s13_ref_on_container.fitsh:3:53:"),
        "s13_ref_on_container_ok.fitsh",
        "`ref` is exclusive"
    ),
    row!(
        "syntax-map-comma",
        "compiler/src/lang/syntax/container.rs@expected ',' between key and value types in `map<K, V>`, got {}",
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
        "compiler/src/lang/syntax/container.rs@`tuple<T...>` generic annotation is not supported: tuple",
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
        "compiler/src/lang/syntax/container.rs@}' is not a declared struct in scope",
        "`ref <Name>` needs a declared struct in scope.",
        "s18_ref_undeclared.fitsh",
        1,
        ["`ref Ghost`", DIAG_REF_UNDECLARED],
        Some("s18_ref_undeclared.fitsh:3:47:"),
        "s18_ref_undeclared_ok.fitsh",
        "not a declared struct"
    ),
    row!(
        "syntax-nested-container",
        "compiler/src/lang/syntax/container.rs@container element types are flat (only scalars or value-form",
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
        "compiler/src/lang/syntax/context.rs@symbol '{}' already bound; hint: rename the variable or drop the earlier",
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
        "compiler/src/lang/syntax/context.rs@unreachable code after terminal statement",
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
        "compiler/src/lang/syntax/expr.rs@(constant division by zero is a compile error,",
        "C3: constant division by zero is a compile error. The fold error points at the operator cursor.",
        "t03_div_zero.fitsh",
        1,
        [DIAG_C3_DIV_ZERO, "5 / 0"],
        Some("t03_div_zero.fitsh:3:50:"),
        "t03_div_zero_ok.fitsh",
        "divides by zero"
    ),
    row!(
        "c3-const-underflow",
        "compiler/src/lang/syntax/expr.rs@(constant underflow is a compile error, even in",
        "C3: constant underflow is a compile error. The fold error points at the operator cursor.",
        "t04_underflow.fitsh",
        1,
        ["underflows", "0 - 1", DIAG_C3_UNDERFLOW],
        Some("t04_underflow.fitsh:3:50:"),
        "t04_underflow_ok.fitsh",
        "underflows"
    ),
    row!(
        "c3-const-shift-count",
        "compiler/src/lang/syntax/expr.rs@invalid constant shift:",
        "A u16 shift count cannot widen a u8 left operand. A valid shift may discard high bits.",
        "t05_shift_count.fitsh",
        1,
        [
            "invalid constant shift:",
            "shift amount 8 must be less than 8 for 'u8'"
        ],
        Some("t05_shift_count.fitsh:3:51:"),
        "t05_shift_count_ok.fitsh",
        "invalid constant shift:"
    ),
    row!(
        "syntax-ternary-colon",
        "compiler/src/lang/syntax/expr.rs@ternary expression missing ':' after '?'",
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
        "compiler/src/lang/syntax/expr.rs@operator '{}' cannot start expression",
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
        "compiler/src/lang/syntax/container.rs@`append()` requires a `list`, got `map<{}, {}>` (use `insert(m, k, v)`",
        "append() is list-only; the map face points at insert().",
        "t08_append_map.fitsh",
        1,
        [DIAG_APPEND_NEEDS_LIST, "insert(m, k, v)"],
        Some("t08_append_map.fitsh:3:77:"),
        "t08_append_map_ok.fitsh",
        "requires a `list`"
    ),
    row!(
        "container-keys-list",
        "compiler/src/lang/syntax/container.rs@`keys()` requires a `map`, got `list<{}>`",
        "keys() is map-only.",
        "t09_keys_list.fitsh",
        1,
        [DIAG_KEYS_NEEDS_MAP],
        Some("t09_keys_list.fitsh:3:66:"),
        "t09_keys_list_ok.fitsh",
        "requires a `map`"
    ),
    row!(
        "container-index-uint",
        "compiler/src/lang/syntax/container.rs@} on `list<{}>` expects an unsigned integer index, got `{}`",
        "list index must be an unsigned integer.",
        "t10_index_bool.fitsh",
        1,
        [DIAG_CONTAINER_INDEX_UINT],
        Some("t10_index_bool.fitsh:3:80:"),
        "t10_index_bool_ok.fitsh",
        "unsigned integer index"
    ),
    row!(
        "container-covariance",
        "compiler/src/lang/syntax/container.rs@}: expects `{}`, got `{}` (container types require",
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
        "compiler/src/lang/syntax/call.rs@but is called with {",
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
        "compiler/src/lang/syntax/context.rs@}' is a function of this unit; call it as {",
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
        "compiler/src/lang/syntax/container.rs@}` requires a uint element type, but element",
        "compound element assignment needs a uint element type.",
        "t15_list_bool_compound.fitsh",
        1,
        [DIAG_CONTAINER_COMPOUND_UINT],
        Some("t15_list_bool_compound.fitsh:3:69:"),
        "t15_list_bool_compound_ok.fitsh",
        "uint element type"
    ),
    row!(
        "container-nil-elem",
        "compiler/src/lang/syntax/container.rs@`nil` is not a valid {",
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
        "compiler/src/lang/syntax/context.rs@cannot assign to immutable symbol '{}'; hint: declare it with `var` to make",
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
        "compiler/src/lang/syntax/container.rs@}: expects `map<{}, {}>`, got a `list` literal",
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
        "compiler/src/lang/syntax/container.rs@} requires exact type `{}`, got `{}` (exact match",
        "D9: list literal elements need the exact element type, zero implicit cast.",
        "t20_container_elem_scalar_op.fitsh",
        1,
        ["element 0", DIAG_CONTAINER_ELEM_EXACT],
        Some("t20_container_elem_scalar_op.fitsh:3:53:"),
        "t20_container_elem_scalar_op_ok.fitsh",
        "exact type `u64`, got `bool`"
    ),
];

/// Kernel-body return law: the rv64 lowering emits a bytes buffer; an int
/// return value is a lower-time error (observed: no file:line:col prefix).
const DIAG_KERNEL_RET_BYTES: &str = "rv64 lower: expected a bytes value, got int";
/// Kernel ITEMGET constant-index bound check.
const DIAG_KERNEL_ITEMGET_OOB: &str =
    "ITEMGET constant index 5 is out of bounds for a list of length 2";
/// Kernel bytes-receiver element write: bytes are not a list variable.
const DIAG_KERNEL_ITEMSET_RECEIVER: &str = "opcode ITEMSET is outside the translatable kernel subset (the receiver must be a list variable)";
const DIAG_KERNEL_D3_DYNAMIC: &str = "requires an exact type match";

pub(super) static D2_KERNEL_ROWS: &[Row] = &[
    row_image!(
        "kernel-ret-int",
        "compiler/src/ir/rv64/emit/eval.rs@rv64 lower: expected a bytes value, got int",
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
        "compiler/src/ir/rv64/emit/eval.rs@rv64 lower: ITEMGET constant index {",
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
        "compiler/src/ir/rv64/plan.rs@rv64 lower: opcode ITEMSET is outside the translatable",
        "Writing an element into a bytes variable is outside the \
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
        "compiler/src/lang/syntax/context.rs@} requires an exact type match: expected '{",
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
pub(super) static D2_ASM_ROWS: &[Row] = &[
    row_asm!(
        "asm-empty-hex",
        "view/src/rt/asm_lex.rs@assembler: empty hex literal at {}",
        "An empty hex literal (bare `0x`) is a lexer fault.",
        "a02.fitsh",
        1,
        [DIAG_ASM_EMPTY_HEX],
        "a02_empty_hex_ok.fitsh",
        DIAG_ASM_EMPTY_HEX
    ),
    row_asm!(
        "asm-unexpected-token",
        "view/src/rt/asm_pretty.rs@assembler: unexpected token {",
        "A bare integer operand is not a form-2 token; the face echoes the token.",
        "a04.fitsh",
        1,
        [DIAG_ASM_UNEXPECTED_TOKEN],
        "a04_unexpected_token_ok.fitsh",
        "unexpected token"
    ),
    row_asm!(
        "asm-lone-dot",
        "view/src/rt/asm_lex.rs@assembler: lone '.' at {}",
        "A lone '.' is a lexer fault; a real label plus instructions is the repair.",
        "a05.fitsh",
        1,
        [DIAG_ASM_LONE_DOT],
        "a05_lone_dot_ok.fitsh",
        "lone '.'"
    ),
    row_asm!(
        "asm-mnemonic-not-found",
        "view/src/rt/asm_pretty.rs@bytecode {} not found",
        "An unknown mnemonic names itself (`bytecode nope not found`).",
        "a07.fitsh",
        1,
        [DIAG_ASM_MNEMONIC_NOT_FOUND],
        "a07_mnemonic_not_found_ok.fitsh",
        "not found"
    ),
    row_asm!(
        "asm-duplicate-label",
        "view/src/rt/asm_pretty.rs@duplicate label .{}",
        "Two labels with no instruction between them collide at the body tail.",
        "a08.fitsh",
        1,
        [DIAG_ASM_DUP_LABEL],
        "a08_dup_label_ok.fitsh",
        "duplicate label"
    ),
    row_asm!(
        "asm-exceeds-u8",
        "view/src/rt/asm_pretty.rs@integer {} exceeds 255",
        "A u8 operand beyond 255 is rejected with the bound.",
        "a10.fitsh",
        1,
        [DIAG_ASM_EXCEEDS_U8],
        "a10_exceeds_u8_ok.fitsh",
        "exceeds 255"
    ),
];

/// Const-fold address-cast law: a literal shorter than 21 bytes dies at the
/// value decode (the CastFail(501) CLI wrap; observed: no file:line:col).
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
pub(super) static D2_VALUE_ROWS: &[Row] = &[
    row_in!(
        "value",
        "value-addr-cast-len",
        "../hvm/wire/src/rt/value/cast.rs@address bytes length {} invalid, expected {}",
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
        "compiler/src/ir/struct_schema/resolve.rs@nests '{}', which is not a declared struct in scope",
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

const DIAG_COMPOUND_UINT_RHS: &str = "requires a uint right-hand side";
const DIAG_FIELD_WRITE_EXACT: &str = "field write must match the field's type exactly";
const DIAG_RETURN_TYPE_MISMATCH: &str = "return value expects 'u64', got 'bool'";
const DIAG_LIT_OVERFLOW_U8: &str = "integer 300 overflows u8 (max: 255)";
/// log argv arity law (observed: no position prefix).
const DIAG_LOG_ARGV: &str = "log argv number invalid";

pub(super) static D2_WALK_ROWS: &[Row] = &[
    row!(
        "walk-compound-uint-rhs",
        "compiler/src/lang/syntax/context.rs@}= ..` requires a uint right-hand side",
        "`+=` needs a uint RHS; the face names the operand types.",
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
        "compiler/src/lang/syntax/expr.rs@is '{}' but the value is '{}'; hint: write the literal in the field's width",
        "field writes are exact-type; names both sides plus the width hint.",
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
        "compiler/src/lang/syntax/expr.rs@(cross-cluster return at every guard level;",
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
        "compiler/src/lang/syntax/expr.rs@integer {} overflows u8 (max: {})",
        "C4: a 300u8 literal overflows its own width. The error points at the literal token.",
        "w07_lit_u8_overflow.fitsh",
        1,
        [DIAG_LIT_OVERFLOW_U8],
        Some("w07_lit_u8_overflow.fitsh:3:42:"),
        "w07_lit_u8_overflow_ok.fitsh",
        "overflows u8"
    ),
    row!(
        "walk-log-argv-empty",
        "compiler/src/lang/syntax/stmt.rs@log argv number invalid",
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

pub(super) fn diagnostic_points() -> impl Iterator<Item = (&'static str, &'static str)> {
    CASES.iter().map(|c| (c.diag_key, c.point)).chain(
        [
            D2_BUILD_ROWS,
            D2_KERNEL_ROWS,
            D2_ASM_ROWS,
            D2_VALUE_ROWS,
            D2_WALK_ROWS,
        ]
        .into_iter()
        .flatten()
        .map(|row| (row.key, row.point)),
    )
}
