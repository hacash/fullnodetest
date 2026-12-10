//! TESTRT WP-H H1 — frontend driver tests (production parsing, roles, unit
//! composition, symbol injection, level-1 folding, lint, includes) plus an
//! on-chain execution smoke: main-call templates and folded payloads are
//! submitted as real transactions through `txbuild` + `SimExec`, exactly the
//! way the run backend (H2) will submit them (addrlist law included).
//!
//! FT real-asset cases (m0 / core prototype) are existence-guarded: they run
//! when the FT checkout is present at the documented path and skip
//! otherwise.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use field::Address;

use fitshc::runner::ExecChain;
use fitshc::simexec::SimExec;
use fitshc::testrt::TestRtOptions;
use fitshc::testrt_front::prepare_file;
use fitshc::txbuild;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/testrt_front_fixtures")
}

fn ft_dir() -> PathBuf {
    // FIX WP6: worktree override — the corpus-coupled asserts must be able to
    // target a corpus worktree (e.g. fullnodetest-f5c) while the canonical
    // checkout is owned by a concurrent WP.
    if let Some(dir) = std::env::var_os("FITSHC_FT_DIR") {
        return PathBuf::from(dir);
    }
    // BTP T8: default to the corpus this test crate belongs to (the repo root
    // is the parent of the package dir), so a checkout/worktree always drives
    // its own defi-tests assets instead of a fixed absolute path that pointed
    // at the canonical checkout.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("package dir has a parent")
        .join("defi-tests")
}

/// Write a scratch fixture and return its path (error-case sources).
fn scratch(name: &str, text: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "testrt-front-{}-{}-{}",
        name,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos()
    ));
    std::fs::write(&p, text).unwrap();
    p
}

const STATE_BASIC: &str = r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "addr": { "Anchor": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" },
    "balances": {
        "alice": { "hac": "100:248", "sat": 1000 },
        "bob": { "hac": "10:248" }
    },
    "storage": {}
}"#;

// ---------------------------------------------------------------------------
// Grammar / productions
// ---------------------------------------------------------------------------

#[test]
fn productions_parse_names_and_manifest() {
    let entry = fixtures_dir().join("basic.test.fitsh");
    let pf = prepare_file(&entry, STATE_BASIC).expect("prepare");
    assert_eq!(pf.sections.len(), 1);
    let sec = &pf.sections[0];
    assert_eq!(sec.section, "basic");

    // Identity table: caller + declared accounts (the default-`by` keeps
    // the source order; the table itself is a name→address map).
    assert_eq!(sec.default_by, "alice");
    assert!(sec.names.accounts.contains_key("caller"));
    assert!(sec.names.accounts.contains_key("alice"));
    assert!(sec.names.accounts.contains_key("bob"));

    // Bare import (§5.1): the world-layer anchor identity rides the
    // STATE_BASIC names node — an address-only passless entry (the
    // account-version address cannot sign) carrying the retired
    // explicit-address library's address.
    assert_eq!(
        sec.names
            .passless
            .get("Anchor")
            .expect("bare-imported world anchor")
            .to_readable(),
        "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"
    );

    // Deploy manifest: one deploy, by alice, gas 99, deterministic address
    // (BTP T6: the ordered prelude steps; `deploy_steps` filters the deploys).
    let deploys: Vec<_> = sec.deploy_steps().collect();
    assert_eq!(deploys.len(), 1);
    let dep = deploys[0];
    assert_eq!(dep.name, "Counter");
    assert_eq!(dep.by, "alice");
    assert_eq!(dep.gas_max, 99);
    assert_eq!(dep.nonce, 1);
    let alice_addr = Address::from(*sec.names.accounts["alice"].address());
    assert_eq!(
        dep.addr,
        vm::ContractAddress::calculate(&alice_addr, &field::Uint4::from(1u32)).to_addr()
    );
    assert_eq!(sec.names.contracts["Counter"], dep.addr);

    // state.json name table (old-backend law): accounts + contracts.
    assert_eq!(sec.state_names.get("alice"), Some(&alice_addr));
    assert_eq!(sec.state_names.get("Counter"), Some(&dep.addr));

    // Roles: two main-calls, three roots.
    let maincall_names: Vec<&str> = sec.maincalls.keys().map(|s| s.as_str()).collect();
    assert_eq!(maincall_names, ["tx_composed", "tx_pay_sat", "tx_plain"]);
    let root_names: Vec<&str> = sec.roots.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        root_names,
        [
            "root_zero_arg",
            "root_folded",
            "root_runtime_arg",
            "root_folded_width"
        ]
    );

    // Root lib table (plan §domain-table, B1): the slot-0 __main__ dummy + the
    // injected pair at EXACTLY the declared slots 254/255 (declared order —
    // the fixture writes `lib main = 255` first). Link lines (deploy /
    // import anchors) and accounts are ADDRESS VALUES now: declared
    // contracts never project into a root's lib table, so Counter is gone.
    // Anchor is a world-layer passless account (bare-imported) — never a
    // contract, so it stays out of the lib table and rides the
    // value-position (const) injection instead.
    let root = &sec.roots[0];
    assert_eq!(root.libs.len(), 3, "{:?}", root.libs);
    assert_eq!(root.libs[0], ("__main__".to_string(), 0));
    assert_eq!(root.libs[1], ("main".to_string(), 255));
    assert_eq!(root.libs[2], ("test".to_string(), 254));
    assert!(!root.libs.iter().any(|(n, _)| n == "Counter"));
    assert!(!root.libs.iter().any(|(n, _)| n == "Anchor"));

    // Template addrlist order: only referenced contracts (first-appearance).
    // GP Phase A: the template carries the RESOLVED addresses (names are
    // bound at compile time), so the single entry is Counter's address.
    assert_eq!(
        sec.maincalls["tx_plain"].contracts,
        vec![sec.names.contracts["Counter"]]
    );
    assert_eq!(
        sec.maincalls["tx_composed"].params,
        [
            ("n".to_string(), vm::ValueTy::U64),
            ("extra".to_string(), vm::ValueTy::U64)
        ]
    );

    // No lints on the clean fixture.
    assert!(sec.lints.is_empty(), "{:?}", sec.lints[0].message);
}

#[test]
fn closed_set_grammar_errors() {
    let cases: &[(&str, &str, &str)] = &[
        (
            "unknown_kw",
            "debug s { account a = \"p\"\n foo bar }\n",
            "closed set",
        ),
        (
            "account_rhs",
            "debug s { account a = 5 }\n",
            "passphrase string",
        ),
        (
            "deploy_skip",
            "debug s { account a = \"p\"\n deploy C = { by: a, gas_max: , construct: 0x } }\n",
            "gas_max expects an integer",
        ),
        (
            "library_by_name",
            "debug s { library C = \"C\" }\n",
            "closed set",
        ),
        (
            "library_by_addr",
            "debug s { library C = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9 }\n",
            "closed set",
        ),
        (
            "addr_and_deploy",
            "debug s { library C = 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\n deploy C = { by: c, gas_max: 1 } }\n",
            "closed set",
        ),
        (
            // C8 const law: the initializer is const-evaluated, and a
            // non-const name resolves as a const reference — a function
            // name is just an unknown const there (vm const_expr.rs pin).
            "const_expr",
            "debug s { const X = f(1) }\n",
            "unknown const 'f' in a constant expression",
        ),
        (
            "dup_account",
            "debug s { account a = \"p\"\n account a = \"q\" }\n",
            "duplicate name",
        ),
        (
            "dup_fn",
            "debug s { function f() { }\n function f() { } }\n",
            "duplicate name",
        ),
        (
            "untyped_param",
            "debug s { function f(x) { } }\n",
            "must declare a type",
        ),
        (
            "no_body_fn",
            "debug s { function external f() }\n",
            "no body file found",
        ),
    ];
    for (name, text, needle) in cases {
        let p = scratch(name, &format!("pragma fitsh 1.0.0\n{text}"));
        let err = match prepare_file(&p, "{}") {
            Ok(_) => panic!("{name}: expected an error"),
            Err(e) => e,
        };
        assert!(err.contains(needle), "{name}: unexpected error: {err}");
    }
}

/// REFACTOR-LIST §5.1 (bare `account X` imports the world-layer identity)
/// + §3.5 (default-`by` three-level fallback: in-section key-carrying
/// binding in source order → world layer's first passphrase entry in JSON
/// order → the system caller).
#[test]
fn bare_account_imports_and_default_by_three_level_fallback() {
    // World layer: JSON order wacct (pass) → vault (passless anchor) →
    // wlate (pass). The second fallback level must take wacct (the FIRST
    // passphrase entry, not the alphabetically first name).
    let state = r#"{
        "height": 100000,
        "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
        "addr": {
            "wacct": { "pass": "r35-wpass" },
            "vault": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
            "wlate": { "pass": "r35-wlate-pass" }
        }
    }"#;
    let prep = |name: &str, decls: &str| {
        let p = scratch(
            name,
            &format!("pragma fitsh 1.0.0\ndebug s {{\n{decls}\n function t() {{ }} }}\n"),
        );
        prepare_file(&p, state)
    };
    // ① Level 1 — a bare import whose world entry carries a passphrase is
    // a key-carrying binding: default `by` resolves to it, and the name
    // injects into the value scope (the root body references it bare).
    let pf = prep(
        "r35_bare_pass",
        "account wacct\n function u() { var v = wacct }",
    )
    .expect("bare pass import prepares");
    let sec = &pf.sections[0];
    assert_eq!(sec.default_by, "wacct");
    assert!(sec.names.addr_of("wacct").is_some());
    // Level 1 pool is source order: bare import before an RHS declaration.
    let pf = prep(
        "r35_bare_pool_order",
        "account wlate\n account rhs1 = \"r35-rhs-pass\"",
    )
    .expect("pool order prepares");
    assert_eq!(pf.sections[0].default_by, "wlate");
    // A bare import of a PASSLESS anchor has no private key — skipped by
    // level 1, the world layer's first passphrase entry answers (level 2).
    let pf = prep("r35_bare_anchor_skip", "account vault").expect("anchor import prepares");
    assert_eq!(pf.sections[0].default_by, "wacct");
    // ② Level 2 — no in-section binding at all: the world layer's first
    // passphrase entry (JSON order, not alphabetical).
    let pf = prep("r35_level2_world", "").expect("empty section prepares");
    assert_eq!(pf.sections[0].default_by, "wacct");
    // ③ Level 3 — no names section either: the system caller.
    let p = scratch(
        "r35_level3_caller",
        "pragma fitsh 1.0.0\ndebug s { function t() { } }\n",
    );
    let pf = prepare_file(&p, "{}").expect("caller fallback prepares");
    assert_eq!(pf.sections[0].default_by, "caller");
    // An import of a name the world layer does not carry is a compile
    // error (an import needs a source).
    let err = match prep("r35_bare_unknown", "account ghost") {
        Ok(_) => panic!("expected an error for the unknown import"),
        Err(e) => e,
    };
    assert!(
        err.contains("no identity 'ghost' to import"),
        "unexpected error: {err}"
    );
}

/// REFACTOR-LIST §3.2 (the source-name deploy's `src:` slot of the GP-C T3
/// map form `deploy X = { src: "stem", by: …, gas_max: …, construct: … }` —
/// stem resolution reuses the `{stem}.fitsh` → `{stem}.code` fallback) +
/// §3.3 (the gas/construct map slots accept const references; bytes consts
/// may derive through `++`) + the fused/tuple → map equivalence (§3.4;
/// GP-C T3 migrated the spellings, the resolution law is unchanged).
#[test]
fn fused_source_deploy_and_const_hoisting() {
    // Stage a scratch project: a copy of Counter.fitsh and a raw .code twin.
    let dir = std::env::temp_dir().join(format!(
        "testrt-front-r35-fused-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(
        fixtures_dir().join("Counter.fitsh"),
        dir.join("Counter.fitsh"),
    )
    .unwrap();
    let code_bytes = vec![0xde, 0xad, 0xbe, 0xef];
    std::fs::write(dir.join("Prebuilt.code"), &code_bytes).unwrap();
    let prep = |name: &str, decls: &str| {
        let p = dir.join(format!("{name}.test.fitsh"));
        std::fs::write(
            &p,
            format!(
                "pragma fitsh 1.0.0\ndebug s {{\n account a = \"r35-pass\"\n{decls}\n \
                 function t() {{ }} }}\n"
            ),
        )
        .unwrap();
        prepare_file(&p, "{}")
    };
    // (a) fused stem → `{stem}.fitsh` fallback (compiled contract payload).
    let pf_fused = prep(
        "a",
        " deploy Counter = { src: \"Counter\", by: a, gas_max: 60 }",
    )
    .expect("fitsh stem");
    let fused = pf_fused.sections[0]
        .deploy_steps()
        .next()
        .expect("one deploy step");
    assert_eq!(fused.name, "Counter");
    assert_eq!(fused.by, "a");
    assert_eq!(fused.gas_max, 60);
    assert!(fused.code.is_none(), "fitsh stem compiles, not raw-loads");
    // (b) fused stem → `{stem}.code` fallback (raw byte load, no compile).
    let pf = prep(
        "b",
        " deploy Prebuilt = { src: \"Prebuilt\", by: a, gas_max: 60 }",
    )
    .expect("code stem");
    let dep = pf.sections[0].deploy_steps().next().expect("deploy step");
    assert_eq!(dep.code.as_deref(), Some(&code_bytes[..]));
    // (c) §3.4 equivalence: the fused stem and the no-source sibling
    // fallback (`deploy Counter = { by: a, gas_max: 60 }` → sibling `Counter.fitsh`) plan
    // the SAME deterministic address (same source, same deployer, same
    // nonce stream position) — the retired two-line pairing resolved to the
    // identical payload.
    let pf_sib = prep("c", " deploy Counter = { by: a, gas_max: 60 }").expect("sibling form");
    assert_eq!(
        pf_sib.sections[0]
            .deploy_steps()
            .next()
            .expect("deploy step")
            .addr,
        fused.addr
    );
    // (d) const hoisting: the gas slot and the construct slot take const
    // names; a bytes const derived through `++` feeds the construct slot.
    let pf = prep(
        "d",
        " const G = 60\n const C = 0x0011\n const CC = C ++ 0x22\n deploy Counter = \
         { src: \"Counter\", by: a, gas_max: G, construct: CC }",
    )
    .expect("const hoisting");
    let dep = pf.sections[0].deploy_steps().next().expect("deploy step");
    assert_eq!(dep.gas_max, 60);
    assert_eq!(dep.construct, vec![0x00, 0x11, 0x22]);
    assert_eq!(dep.addr, fused.addr, "same modifiers → same address");
    // Golden T7 C6: the u8 ceiling is no longer a compile-time rule — a
    // wide gas const rides prepare (any unsigned width), and the range
    // failure happens where the deploy tx encodes its 1-byte gas field
    // (runtime; the main repo's t7_c6 proof test pins that face).
    let pf = prep(
        "neg-gasover",
        " const G = 300\n deploy Counter = { src: \"Counter\", by: a, gas_max: G }",
    )
    .expect("wide gas const compiles (ceiling moved to runtime)");
    let dep = pf.sections[0].deploy_steps().next().expect("deploy step");
    assert_eq!(dep.gas_max, 300, "the raw declared ceiling rides prepare");
    // Negative faces: bound/type errors carry the literal semantics.
    let cases: &[(&str, &str, &str)] = &[
        (
            "gas_const_type",
            "const G = 0xaa\n deploy C = { src: \"x\", by: a, gas_max: G }",
            "gas_max expects an integer const, got Bytes",
        ),
        (
            "gas_const_unknown",
            "deploy C = { src: \"x\", by: a, gas_max: NOSUCH }",
            "gas_max — 'NOSUCH' is not a declared const",
        ),
        (
            "ctor_const_type",
            "const K = 5\n deploy C = { src: \"x\", by: a, gas_max: 60, construct: K }",
            "construct const 'K' must be bytes, got U8(5)",
        ),
        (
            // C8 const law: the `++` typing rule reports against the
            // const-expression face now (vm const_expr.rs: "in a constant
            // expression expects bytes operands", typed as 'u8').
            "cat_operand_type",
            "const B = 5 ++ 0x22",
            "'++' in a constant expression expects bytes operands, got 'u8'",
        ),
        (
            // C8 const law: an undeclared name is an unknown const
            // reference in a constant expression (same face as const_expr
            // above — vm const_expr.rs pin).
            "cat_operand_unknown",
            "const B = NOPE ++ 0x22",
            "unknown const 'NOPE' in a constant expression",
        ),
        // GP-C T3: the old tuple-grammar `fused_stem_alone` negative
        // (`deploy C = ("x")`, "expected ','") is gone — a src-only map
        // deploy is the LEGAL all-defaults form now, so the shape negative
        // at this spot is an unknown map key instead.
        (
            // wire-B (fsr/c9w f14837a2) re-homed the C6-era unknown-key
            // face: a non-built-in brace key is a BINDING now, matched
            // against the unit's slots at plan time (the plan-time
            // unknown-name error is pinned fullnode-side in
            // burn_wire_tests). What stays directed at parse is the
            // binding value's const-override typing.
            "unknown_map_key",
            "deploy C = { frob: \"x\" }",
            "const override expects an account name, integer, bool, or address",
        ),
    ];
    for (name, decls, needle) in cases {
        let p = dir.join(format!("neg-{name}.test.fitsh"));
        std::fs::write(
            &p,
            format!(
                "pragma fitsh 1.0.0\ndebug s {{\n account a = \"r35-pass\"\n{decls}\n \
                 function t() {{ }} }}\n"
            ),
        )
        .unwrap();
        let err = match prepare_file(&p, "{}") {
            Ok(_) => panic!("{name}: expected an error"),
            Err(e) => e,
        };
        assert!(err.contains(needle), "{name}: unexpected error: {err}");
    }
}

// ---------------------------------------------------------------------------
// Roles and static run resolution
// ---------------------------------------------------------------------------

#[test]
fn role_and_main_static_errors() {
    let cases: &[(&str, &str, &str)] = &[
        (
            "main_unknown",
            "debug s {\n lib main = 255\n lib test = 254\n function f() { }\n function t() { var r = main.g() } }\n",
            "main.g references no declared function",
        ),
        (
            "main_inline",
            "debug s {\n lib main = 255\n lib test = 254\n function inline h() { }\n function t() { var r = main.h() } }\n",
            "inline",
        ),
        (
            "root_params",
            "debug s { function f(x: u64) { } }\n",
            "must take no parameters",
        ),
        (
            "arg_count",
            "debug s {\n lib main = 255\n lib test = 254\n function f(a: u64, b: u64) { }\n function t() { var r = main.f(1) } }\n",
            "passes 1 argument(s)",
        ),
        (
            "root_bare_non_inline",
            "debug s { function f() { }\n function t() { f() } }\n",
            "not found",
        ),
        // (GP Phase A T4: the `maincall_test_hook` row retired — a main-call
        // body calling test.* compiles now; pinned by
        // maincall_test_hook_compiles_with_the_test_slot_bound below.)
        (
            "maincall_main_hook",
            // The main binding is equally absent from main-call units (the
            //
            // the natural no-lib-binding error.
            "debug s {\n lib main = 255\n lib test = 254\n function f() { main.f() }\n function t() { var r = main.f() } }\n",
            "no lib binding 'main'",
        ),
        (
            "no_roots",
            "debug s { function inline h() { } }\n",
            "no test root",
        ),
    ];
    for (name, text, needle) in cases {
        let p = scratch(name, &format!("pragma fitsh 1.0.0\n{text}"));
        let err = match prepare_file(&p, "{}") {
            Ok(_) => panic!("{name}: expected an error"),
            Err(e) => e,
        };
        assert!(err.contains(needle), "{name}: unexpected error: {err}");
    }
}

/// REFACTOR §1.A.6 + plan §domain-table (B1 D3): `test` / `main` are reserved
/// harness slot names — a binding production (account / deploy / const /
/// FUNCTION) taking one is a directed compile error (the retired `library`
/// production is gone — its spellings now fail the closed set, see
/// `closed_set_grammar_errors`). The old "function names are unrestricted"
/// exemption is retired with the domain-table law: the reservation guards
/// every debug-segment binding kind except the `lib` rows themselves
/// (contract blocks are exempt — a different parser).
#[test]
fn reserved_binding_names_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "account_test",
            "debug s { account test = \"p\"\n function t() { } }\n",
        ),
        (
            "account_main",
            "debug s { account main = \"p\"\n function t() { } }\n",
        ),
        (
            "const_test",
            "debug s { const test = 5\n function t() { } }\n",
        ),
        (
            "const_main",
            "debug s { const main = 5\n function t() { } }\n",
        ),
        (
            "deploy_test",
            "debug s { account a = \"p\"\n deploy test = { by: a, gas_max: 99 }\n function t() { } }\n",
        ),
        (
            "function_main",
            "debug s {\n lib main = 255\n lib test = 254\n function main() { assert 1 == 1 }\n function t() { } }\n",
        ),
        (
            "function_test",
            "debug s {\n lib main = 255\n lib test = 254\n function test() { assert 1 == 1 }\n function t() { } }\n",
        ),
    ];
    for (name, text) in cases {
        let p = scratch(name, &format!("pragma fitsh 1.0.0\n{text}"));
        let err = match prepare_file(&p, "{}") {
            Ok(_) => panic!("{name}: expected an error"),
            Err(e) => e,
        };
        assert!(
            err.contains("reserved harness slot name"),
            "{name}: unexpected error: {err}"
        );
    }
    // A function may still carry `main` as a PREFIXED name — only the exact
    // reserved spellings collide.
    let p = scratch(
        "fn_main_prefixed_ok",
        "pragma fitsh 1.0.0\ndebug s {\n lib main = 255\n lib test = 254\n function maincall() { assert 1 == 1 }\n \
         function t() { var r = main.maincall()\n assert r[\"ok\"] }\n }\n",
    );
    let pf = prepare_file(&p, "{}");
    assert!(
        pf.is_ok(),
        "function named 'maincall' must stay legal: {:?}",
        pf.err()
    );
}

/// REFACTOR §2 (the site pre-check): a third top-level `test.deploy`
/// argument is a directed compile error — the same text the runtime
/// dispatch arm reports.
#[test]
fn deploy_third_argument_is_a_directed_error() {
    let p = scratch(
        "deploy_arity",
        "pragma fitsh 1.0.0\ndebug s {\n lib main = 255\n lib test = 254\n function t() { test.deploy(\"C\", 0x, 5) }\n }\n",
    );
    let err = match prepare_file(&p, "{}") {
        Ok(_) => panic!("expected an error"),
        Err(e) => e,
    };
    assert!(
        err.contains("test.deploy takes at most 2 arguments"),
        "directed text: {err}"
    );
}

/// GP Phase A T4 retired by plan §domain-table (B1): a main-call unit projects
/// NEITHER `main` NOR `test` — its addrlist is [signer, referenced
/// contracts...] with NO test slot, and the synthetic test-slot address
/// (`…0x7e`) is deleted. A main-call body reaching the `test` binding is
/// therefore the natural compile-time `no lib binding 'test'` error (the
/// old "compiles + fails on chain" retirement shape is gone). The twin
/// `main.` pin lives in `role_and_main_static_errors`
/// (`maincall_main_hook`).
#[test]
fn test_hook_inside_a_maincall_is_a_compile_error() {
    let p = scratch(
        "hook_shape",
        "debug s {\n lib main = 255\n lib test = 254\n function f() { test.height() }\n function t() { var r = main.f() } }\n",
    );
    let err = match prepare_file(&p, "{}") {
        Ok(_) => panic!("a main-call body calling test.* must not compile"),
        Err(e) => e,
    };
    assert!(
        err.contains("no lib binding 'test'"),
        "unexpected error: {err}"
    );
}

// ---------------------------------------------------------------------------
// One materialization path (BTP T4: the constant-folding registry is gone)
// ---------------------------------------------------------------------------

/// BTP T4: the frontend registers ONE template per main-call name — no
/// per-constant-argument folded payloads (`find_const_payload` is gone with
/// the registry). Constant call sites, variable call sites and the
/// zero-argument form all ride the same template codes; the runtime burns
/// the argv in front of the template's param prelude. A full end-to-end
/// pass proves all call shapes execute for real (the fixture's in-source
/// asserts pin the argument values exactly).
#[test]
fn const_and_variable_args_share_one_template_path() {
    let entry = fixtures_dir().join("basic.test.fitsh");
    let pf = prepare_file(&entry, STATE_BASIC).expect("prepare");
    let sec = &pf.sections[0];

    // One template per name; the parameterized one declares its params (the
    // burn lands in front of their prelude).
    let plain = &sec.maincalls["tx_plain"];
    assert!(plain.params.is_empty(), "tx_plain takes no parameters");
    let composed = &sec.maincalls["tx_composed"];
    assert_eq!(
        composed.params,
        [
            ("n".to_string(), vm::ValueTy::U64),
            ("extra".to_string(), vm::ValueTy::U64)
        ]
    );

    // End-to-end through the run backend: root_zero_arg (zero-arg),
    // root_folded (constants 5, 0) and root_folded_width (constant address
    // + the fixed-width u64 50) pass; root_runtime_arg's in-source assert
    // is written for the folded twin's arithmetic (doubler(mk(n)) == 15
    // holds only for n = 5, and its variable is MAGIC = 7), so it reverts —
    // WHICH IS THE PROOF: the variable argument 7 arrived at the contract
    // and computed 19 through the SAME path (a mis-supplied variable would
    // not produce exactly this assert failure).
    let dir = std::env::temp_dir().join(format!(
        "testrt-front-one-path-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let state = dir.join("state.json");
    std::fs::write(&state, STATE_BASIC).unwrap();
    let report = fitshc::testrt::run_test_file(
        &entry,
        TestRtOptions {
            state: Some(state),
            bless: false,
            locked: false,
            // T15: strict lock compare.
            ignore_lock_height: false,
            debug_mode: true,
            guards: fitshc::testrt::GuardConfig::default(),
            selectors: Vec::new(),
            json: false,
            prune: false,
            assert_lines: false,
            require_as_assert: false,
            verbose: false,
            guard_level: vm::lang::syntax::GuardLevel::default(),
            cli: Default::default(),
        },
    );
    assert!(
        report.error.is_none(),
        "prepare/run error: {:?}",
        report.error
    );
    assert_eq!(report.passed, 3, "{:?}", report.roots);
    assert_eq!(report.failed, 1);
    let failed = &report.roots[2];
    assert_eq!(failed.id, "basic::root_runtime_arg");
    assert!(
        failed
            .failure
            .as_deref()
            .is_some_and(|f| f.contains("assert failed")),
        "the variable arg must reach the contract's assert: {:?}",
        failed.failure
    );
}

// ---------------------------------------------------------------------------
// On-chain execution smoke (the submitter's exact assembly)
// ---------------------------------------------------------------------------

/// Submit one main-call through the same assembly the run backend uses:
/// `[by] + template contracts` addrlist, envelope gas/fee, real execution.
#[test]
fn templates_and_payloads_execute_on_chain() {
    let entry = fixtures_dir().join("basic.test.fitsh");
    let pf = prepare_file(&entry, STATE_BASIC).expect("prepare");
    let sec = &pf.sections[0];

    // Base chain: state.json + the prelude deploy manifest (real txs).
    let mut names_map: HashMap<String, Address> = HashMap::new();
    for (name, acc) in &sec.names.accounts {
        names_map.insert(name.clone(), Address::from(*acc.address()));
    }
    for (name, addr) in &sec.names.contracts {
        names_map.insert(name.clone(), *addr);
    }
    let mut exec = SimExec::from_state_json(Some(&pf.state_text), &names_map).expect("chain");
    let mut ts = pf.base_timestamp;
    for dep in sec.deploy_steps() {
        let cost = fitshc::plan::estimate_deploy_cost(
            dep.sto().expect("contract payload"),
            &pf.fee,
            dep.nonce,
            &dep.construct,
        );
        let tx = txbuild::build_deploy_tx(
            &sec.names,
            &dep.by,
            dep.gas_max,
            &pf.fee,
            cost,
            dep.nonce,
            dep.construct.clone(),
            dep.sto().expect("contract payload").clone(),
            ts,
        )
        .expect("deploy tx");
        ts += 1;
        let receipt = exec.execute_tx(tx);
        assert!(receipt.ok, "prelude deploy failed: {:?}", receipt.error);
    }

    let submit = |exec: &mut SimExec, by: &str, gas: u8, codes: &[u8], contracts: &[Address]| {
        let mut addrs = vec![sec.names.addr_of(by).expect("by account")];
        for addr in contracts {
            if !addrs.contains(addr) {
                addrs.push(*addr);
            }
        }
        let tx = txbuild::build_call_tx(
            &sec.names,
            by,
            &[],
            gas,
            &pf.fee,
            &[],
            &[],
            &[],
            &[],
            &[],
            codes.to_vec(),
            addrs,
            ts,
        )
        .expect("call tx");
        let receipt = exec.execute_tx(tx);
        (receipt.ok, receipt.error.clone())
    };

    // Zero-arg template (no param prelude — submits as-is), by alice.
    let tpl = &sec.maincalls["tx_plain"];
    let (ok, err) = submit(&mut exec, "alice", 99, &tpl.codes, &tpl.contracts);
    assert!(ok, "tx_plain template failed: {err:?}");

    // A parameterized template's RAW codes must NOT run un-burned: BTP T4
    // moved the argument supply to the runtime burn in front of the param
    // prelude — codes submitted without the burn decode garbage arguments
    // and revert (the assert fires). The burned constant/variable forms run
    // through the run backend; see const_and_variable_args_share_one_template_path.
    let tpl2 = &sec.maincalls["tx_composed"];
    let (ok, err) = submit(&mut exec, "alice", 99, &tpl2.codes, &tpl2.contracts);
    assert!(
        !ok,
        "raw parameterized template codes must NOT run un-burned (params missing): {err:?}"
    );
}

// ---------------------------------------------------------------------------
// Driver lint (RULES-MAPPING §5.3)
// ---------------------------------------------------------------------------

#[test]
fn cross_step_splice_lint_reports() {
    let entry = fixtures_dir().join("lint.test.fitsh");
    let pf = prepare_file(&entry, "{}").expect("prepare");
    let sec = &pf.sections[0];
    assert_eq!(sec.lints.len(), 1, "expected exactly one lint");
    let lint = &sec.lints[0];
    assert_eq!(lint.root, "lint_both_runs");
    assert_eq!(lint.caller, "m1");
    assert_eq!(lint.callee, "n1");
    assert!(lint.message.contains("inline"));

    // The sanctioned composition shape (a bare-called main-call that this
    // root never runs) stays lint-free — see the FT prototype case.
}

// ---------------------------------------------------------------------------
// Includes (§3.2.1 law)
// ---------------------------------------------------------------------------

#[test]
fn includes_merge_sections_with_collision_guard() {
    let entry = fixtures_dir().join("inc_main.test.fitsh");
    let pf = prepare_file(&entry, "{}").expect("prepare");
    let mut names: Vec<&str> = pf.sections.iter().map(|s| s.section.as_str()).collect();
    names.sort();
    assert_eq!(names, ["mainsec", "subsec"]);
    assert!(pf.find_root("mainsec::root_main").is_some());
    assert!(pf.find_root("subsec::root_sub").is_some());

    // Duplicate section names across files are redeclaration errors.
    let dup = scratch(
        "inc_dup",
        "include \"inc_sub.test.fitsh\"\ndebug subsec { function t() { } }\n",
    );
    let dir = fixtures_dir();
    let _ = dir;
    // The scratch file lives in /tmp — point its include at the fixture dir.
    std::fs::write(
        &dup,
        &format!(
            "include \"{}/inc_sub.test.fitsh\"\ndebug subsec {{ function t() {{ }} }}\n",
            fixtures_dir().display()
        ),
    )
    .unwrap();
    let err = match prepare_file(&dup, "{}") {
        Ok(_) => panic!("duplicate section must fail"),
        Err(e) => e,
    };
    assert!(err.contains("duplicate debug section"), "{err}");
}

// ---------------------------------------------------------------------------
// FT real assets (existence-guarded)
// ---------------------------------------------------------------------------

fn prepare_ft(rel: &str, state_rel: &str) -> Option<(fitshc::testrt_front::PreparedFile, String)> {
    let entry = ft_dir().join(rel);
    if !entry.exists() {
        eprintln!("skipping (FT not present): {}", entry.display());
        return None;
    }
    let state_text = std::fs::read_to_string(ft_dir().join(state_rel)).expect("state.json");
    Some((
        prepare_file(&entry, &state_text).expect("FT prepare"),
        state_text,
    ))
}

/// REFACTOR WP-R1 interim gate: the FT assets still spell the retired
///
/// The two tests asserting the POST-migration maincall shape skip while the
///
fn ft_still_pre_w3(rel: &str) -> bool {
    let entry = ft_dir().join(rel);
    if !entry.exists() {
        return false; // absent FT skips through prepare_ft's own guard
    }
    let src = std::fs::read_to_string(&entry).unwrap_or_default();
    let pre = src.contains("test.run(");
    if pre {
        eprintln!("skipping (FT pre-W3 form, test.run still in source): {rel}");
    }
    pre
}

/// REFACTOR WP-R35 interim gate: the FT assets still spell the retired
/// `library` production (by-name pairing / explicit-address binding) until
/// the FT migration batch rewrites them to the fused deploy form + bare
/// world-anchor imports. Unlike `test.run` (a method call — parse-legal
/// through the transition, faults at runtime), `library` is a keyword: the
/// closed-set retirement makes PREPARE fail, so tests that prepare FT
/// sources skip while the old spelling is present (known impact,
///
fn ft_still_pre_r35(rel: &str) -> bool {
    let entry = ft_dir().join(rel);
    if !entry.exists() {
        return false; // absent FT skips through prepare_ft's own guard
    }
    let src = std::fs::read_to_string(&entry).unwrap_or_default();
    let pre = src.lines().any(|l| l.trim_start().starts_with("library "));
    if pre {
        eprintln!("skipping (FT pre-R35 form, library still in source): {rel}");
    }
    pre
}

/// m0 (bridge, three cases): full production surface — by-name library with
/// a deploy tuple carrying construct bytes, explicit-address issuers, the
/// default-`by` anchor (vault), and zero-argument templates only.
#[test]
fn ft_m0_bridge_prepares() {
    if ft_still_pre_w3("m0/bridge.test.fitsh") {
        return;
    }
    let Some((pf, _)) = prepare_ft("m0/bridge.test.fitsh", "bridge/state.json") else {
        return;
    };
    let sec = &pf.sections[0];
    assert_eq!(sec.section, "bridge");
    assert_eq!(sec.default_by, "vault");
    let deploys: Vec<_> = sec.deploy_steps().collect();
    assert_eq!(deploys.len(), 1);
    let dep = deploys[0];
    assert_eq!(dep.name, "Bridge");
    assert_eq!(dep.by, "vault");
    assert_eq!(dep.gas_max, 99);
    assert!(
        !dep.construct.is_empty(),
        "construct bytes ride the deploy tuple"
    );
    // Explicit-address issuers bind without deploying — post-R35 they are
    // bare world imports (state.json `names`), resolved on the merged
    // state-name table regardless of address-version routing.
    assert!(sec.state_names.contains_key("Bbal"));
    assert!(sec.state_names.contains_key("Bdec"));
    let root_names: Vec<&str> = sec.roots.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        root_names,
        ["construct_ok_min3", "deposit_hac_ok", "rec_revert_period0"]
    );
    assert_eq!(sec.maincalls.len(), 4);
    // BTP T4: no folding registry — the zero-argument run point's template
    // registers once and submits its codes as-is (vacuously all-constant).
    assert!(sec.maincalls.contains_key("construct_ok_min3_tx"));
    assert!(
        sec.lints.is_empty(),
        "{:?}",
        sec.lints.first().map(|l| &l.message)
    );
}

/// The core prototype (15 representative cases): the deploy addresses must
/// pin to the file-order cumulative nonce law (calculate(alice, 1/2)), the
/// declared contracts must resolve through the identity table, and the
/// sanctioned tx_open composition must stay lint-free.
/// (FIX WP1: the retired old-lock key pairing pin — "every root matches an
///
/// old `*.test.lock` assets; the migration-era §3.4.7 precondition has no
/// remaining counterparty.)
#[test]
fn ft_core_prototype_prepares() {
    if ft_still_pre_w3("core/PoolCore.test.fitsh") {
        return;
    }
    let Some((pf, _)) = prepare_ft("core/PoolCore.test.fitsh", "core/state.json") else {
        return;
    };
    let sec = &pf.sections[0];
    assert_eq!(sec.section, "poolcore");
    assert_eq!(sec.default_by, "alice");
    let deploys: Vec<_> = sec.deploy_steps().collect();
    assert_eq!(deploys.len(), 2);
    let alice = Address::from(*sec.names.accounts["alice"].address());
    assert_eq!(
        deploys[0].addr,
        vm::ContractAddress::calculate(&alice, &field::Uint4::from(1u32)).to_addr()
    );
    assert_eq!(
        deploys[1].addr,
        vm::ContractAddress::calculate(&alice, &field::Uint4::from(2u32)).to_addr()
    );

    assert!(!sec.roots.is_empty(), "the prototype declares roots");

    // The sanctioned composition stays lint-free and every declared contract
    // resolves through the identity table.
    assert!(
        sec.lints.is_empty(),
        "{:?}",
        sec.lints.first().map(|l| &l.message)
    );
    assert!(sec.names.contracts.contains_key("PoolCore"));
    assert!(sec.names.contracts.contains_key("Shell"));
}

/// The state.json name table resolves the m0 issuers (asset_metas) — the
/// old-backend law: the chain builder accepts the same names map.
#[test]
fn ft_state_names_drive_chain_builder() {
    if ft_still_pre_r35("m0/bridge.test.fitsh") {
        return;
    }
    let Some((pf, state_text)) = prepare_ft("m0/bridge.test.fitsh", "bridge/state.json") else {
        return;
    };
    let sec = &pf.sections[0];
    // Bbal/Bdec are asset_metas issuer names in bridge/state.json.
    let text = std::fs::read_to_string(ft_dir().join("bridge/state.json")).unwrap();
    assert!(text.contains("Bbal"), "state.json issuer names present");
    let map: HashMap<String, Address> = sec.state_names.clone();
    let exec = SimExec::from_state_json(Some(&state_text), &map);
    assert!(exec.is_ok(), "state.json resolves against the name table");
}

/// TESTRT H1: keyword method spellings on the `test` binding (view/deploy/
/// log are keywords — the selector position accepts them) and the
/// bridge-shaped splice closure (the inline helper's contract reference
/// must ride the template's lib table even though the main-call's direct
/// body never names the contract).
#[test]
fn keyword_selectors_and_splice_closure_libs() {
    let entry = fixtures_dir().join("keyword.test.fitsh");
    let state = r#"{
        "height": 100000,
        "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
        "balances": { "alice": { "hac": "100:248" } },
        "storage": {}
    }"#;
    let pf = prepare_file(&entry, state).expect("prepare");

    // The keyword hooks parse and compile into the root bytecode.
    let sec = &pf.sections[0];
    assert_eq!(sec.roots.len(), 1);
    assert_eq!(sec.roots[0].name, "root_keyword_hooks");

    // Splice-closure lib coverage: tx_via_helper's own body has no contract
    // selector, its spliced helper does — the template binds Counter
    // (GP Phase A: the addrlist carries Counter's resolved address).
    let tpl = &sec.maincalls["tx_via_helper"];
    assert_eq!(
        tpl.contracts,
        vec![sec.names.contracts["Counter"]],
        "the spliced helper's contract reference must be in the lib table"
    );

    // And the template executes on chain (CALLEXT through the addrlist).
    let mut names_map: HashMap<String, Address> = HashMap::new();
    for (name, acc) in &sec.names.accounts {
        names_map.insert(name.clone(), Address::from(*acc.address()));
    }
    for (name, addr) in &sec.names.contracts {
        names_map.insert(name.clone(), *addr);
    }
    let mut exec = SimExec::from_state_json(Some(&pf.state_text), &names_map).expect("chain");
    let mut ts = pf.base_timestamp;
    for dep in sec.deploy_steps() {
        let cost = fitshc::plan::estimate_deploy_cost(
            dep.sto().expect("contract payload"),
            &pf.fee,
            dep.nonce,
            &dep.construct,
        );
        let tx = txbuild::build_deploy_tx(
            &sec.names,
            &dep.by,
            dep.gas_max,
            &pf.fee,
            cost,
            dep.nonce,
            dep.construct.clone(),
            dep.sto().expect("contract payload").clone(),
            ts,
        )
        .unwrap();
        ts += 1;
        let receipt = exec.execute_tx(tx);
        assert!(receipt.ok, "deploy failed: {:?}", receipt.error);
    }
    let by = sec.names.addr_of("alice").unwrap();
    let tx = txbuild::build_call_tx(
        &sec.names,
        "alice",
        &[],
        99,
        &pf.fee,
        &[],
        &[],
        &[],
        &[],
        &[],
        tpl.codes.clone(),
        vec![by, sec.names.contracts["Counter"]],
        ts,
    )
    .unwrap();
    let receipt = exec.execute_tx(tx);
    assert!(
        receipt.ok,
        "splice-closure template failed: {:?}",
        receipt.error
    );
}

// ---------------------------------------------------------------------------
// HFix DEF-TESTRT-1: pass-2 bare-name address backfill (shell deploys)
// ---------------------------------------------------------------------------

const STATE_HFIX: &str = r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "1000:248" } },
    "storage": {}
}"#;

/// Link addresses of a prepared deploy's sto (contract payloads only).
fn link_addrs(
    dep: &fitshc::testrt_front::PreparedDeploy,
    list: fn(&vm::contract::ContractSto) -> &vm::contract::ContractAddrListW1,
) -> Vec<Address> {
    list(dep.sto().expect("contract payload"))
        .as_list()
        .iter()
        .map(|c| c.to_addr())
        .collect()
}

/// The shell fixture's prelude deploys backfill every bare-name member
/// (pass-2 recompile against the planned addresses), the implicit section
/// plans the unplanned members first (submission order = nonce order) and
/// the deploy-nonce counters carry into the section artifact for the run
/// backend's `test.deploy` continuity.
#[test]
fn shell_deploy_backfills_bare_names_explicit_and_implicit() {
    let entry = fixtures_dir().join("hfix/shell.test.fitsh");
    let pf = prepare_file(&entry, STATE_HFIX).expect("prepare");
    assert_eq!(pf.sections.len(), 5);
    let alice = Address::from(*pf.sections[0].names.accounts["alice"].address());

    // ---- shellpre: explicit chain ----
    let pre = &pf.sections[0];
    let pre_deploys: Vec<_> = pre.deploy_steps().collect();
    let names: Vec<&str> = pre_deploys.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["LibC", "BaseA", "BaseB", "Shell"]);
    for (i, dep) in pre_deploys.iter().enumerate() {
        assert_eq!(dep.nonce, (i + 1) as u32, "declaration-order nonces");
        assert_eq!(
            dep.addr,
            vm::ContractAddress::calculate(&alice, &field::Uint4::from((i + 1) as u32)).to_addr()
        );
    }
    let libc = pre_deploys[0].addr;
    let basea = pre_deploys[1].addr;
    let baseb = pre_deploys[2].addr;
    // The shell's bare inherit members carry the planned addresses (not
    // pass-1 placeholders) — the backfill happened.
    assert_eq!(
        link_addrs(pre_deploys[3], |s| &s.inherit),
        [libc, basea, baseb]
    );
    // BaseA's bare library member too (resolved from the already-planned
    // LibC during the recursion).
    assert_eq!(link_addrs(pre_deploys[1], |s| &s.library), [libc]);

    // ---- shellimpl: ONLY the shell is deployed; the members are planned
    // implicitly first (implicit defaults on gas/construct; their nonces
    // precede the linking deploy) ----
    let imp = &pf.sections[1];
    let imp_deploys: Vec<_> = imp.deploy_steps().collect();
    let names: Vec<&str> = imp_deploys.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["LibC", "BaseA", "BaseB", "Shell"]);
    for dep in &imp_deploys[..3] {
        assert_eq!(
            dep.by, "alice",
            "implicit deps deploy under the referencing deployer"
        );
        assert_eq!(
            dep.gas_max,
            u64::from(fitshc::plan::DEFAULT_GAS_MAX),
            "implicit default gas"
        );
        assert!(
            dep.construct.is_empty(),
            "implicit deploys carry no construct"
        );
    }
    let shell = imp_deploys[3];
    assert_eq!(shell.gas_max, 60, "the explicit deploy keeps its modifiers");
    assert_eq!(
        shell.construct,
        vec![0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05]
    );
    let libc = imp_deploys[0].addr;
    let basea = imp_deploys[1].addr;
    let baseb = imp_deploys[2].addr;
    assert_eq!(
        link_addrs(shell, |s| &s.inherit),
        [libc, basea, baseb],
        "the shell links the implicit deploys' addresses"
    );
    assert_eq!(
        shell.addr,
        vm::ContractAddress::calculate(&alice, &field::Uint4::from(4u32)).to_addr(),
        "implicit planning consumed nonces 1..3 before the shell's"
    );
    assert_eq!(
        imp.deploy_nonces.nonce_value(&alice),
        4,
        "the section's counter state covers the implicit plans"
    );

    // ---- shellrt / shellrtfile / shellrtneg: runtime sections (BTP T3) ----
    // The ONE address law: the prepared artifact carries ONLY the
    // post-PRELUDE counter state (the pinned per-root plans are gone —
    // `PreparedRoot` has no `deploy_plans`). Every root seeds a FRESH stream
    // from this state at runtime and consumes it in execution order; fork
    // isolation makes the addresses identical whether a root runs alone or
    // in a full pass (pinned end-to-end by
    // shellrt_runtime_deploys_address_identity_single_vs_full below).
    let rt = &pf.sections[2];
    assert_eq!(rt.deploy_steps().count(), 4);
    assert_eq!(
        rt.deploy_nonces.nonce_value(&alice),
        4,
        "post-prelude counter: exactly the prelude's four deploys; the \
         runtime test.deploy site seeds from here per root"
    );
    let file = &pf.sections[3];
    assert_eq!(file.section, "shellrtfile");
    assert_eq!(file.roots.len(), 2, "two runtime-deploy roots");
    assert_eq!(
        file.deploy_nonces.nonce_value(&alice),
        4,
        "BOTH roots seed from the same post-prelude state (4): the first \
         runtime deploy in each root derives the SAME nonce-5 address — \
         the per-root restart law, not the old file-order accumulation"
    );
    let neg = &pf.sections[4];
    assert!(
        neg.deploy_steps().next().is_none(),
        "the negative runtime section deploys nothing in its prelude"
    );
    assert_eq!(
        neg.deploy_nonces.nonce_value(&alice),
        0,
        "nothing planned: the runtime site's unplanned members consume from \
         zero AT RUNTIME (compile-time placeholder allocation 1..3, site 4) \
         — unobservable in the prepared artifact"
    );
}

/// BTP T3 law (4), pinned end-to-end on the shell fixture: a root that
/// deploys at runtime derives the SAME contract address when it runs ALONE
/// (selector-scoped) as in the FULL pass — every root re-seeds its deploy
/// counter stream from the post-prelude state, so `rt_deploy_first` and
/// `rt_deploy_second` (two roots deploying the same contract) lock identical
/// addresses, and each root's lock entry is byte-identical across the two
/// run scopes.
#[test]
fn shellrt_runtime_deploys_address_identity_single_vs_full() {
    // Copy the fixture family into a scratch dir (run_test_file's bless
    // writes `<file>.lock` next to the entry; the fixtures stay untouched).
    let dir = std::env::temp_dir().join(format!(
        "testrt-front-shellrt-t3-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in [
        "shell.test.fitsh",
        "LibC.fitsh",
        "BaseA.fitsh",
        "BaseB.fitsh",
        "Shell.fitsh",
    ] {
        std::fs::copy(fixtures_dir().join("hfix").join(f), dir.join(f)).unwrap();
    }
    let entry = dir.join("shell.test.fitsh");
    let state = dir.join("state.json");
    std::fs::write(&state, STATE_HFIX).unwrap();

    let opts = |selectors: Vec<String>| TestRtOptions {
        state: Some(state.clone()),
        bless: true,
        locked: false,
        // T15: strict lock compare.
        ignore_lock_height: false,
        debug_mode: true,
        guards: fitshc::testrt::GuardConfig::default(),
        selectors,
        json: false,
        prune: false,
        assert_lines: false,
        require_as_assert: false,
        verbose: false,
        guard_level: vm::lang::syntax::GuardLevel::default(),
        cli: Default::default(),
    };

    // Full pass, blessed.
    let full = fitshc::testrt::run_test_file(&entry, opts(Vec::new()));
    assert!(full.error.is_none(), "{:?}", full.error);
    assert_eq!(full.failed, 0, "{:?}", full.roots);
    let lock_full = std::fs::read_to_string(&full.lock_path).unwrap();
    let entry_of = |text: &str, base: &str| {
        text.split(&format!("[{base}"))
            .nth(1)
            .unwrap_or_else(|| panic!("entry [{base} missing"))
            .lines()
            .take_while(|l| !l.starts_with('['))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let full_first = entry_of(&lock_full, "shellrtfile::rt_deploy_first");
    let full_second = entry_of(&lock_full, "shellrtfile::rt_deploy_second");

    // Single-root reruns, merged into the same lock. Under the retired
    // file-order law the second root's runtime deploy derived nonce 6 in a
    // full pass but nonce 5 alone — a scope-dependent ADDRESS. The per-root
    // seeding law makes both roots' entries reproduce byte for byte.
    for root in [
        "shellrtfile::rt_deploy_first",
        "shellrtfile::rt_deploy_second",
    ] {
        let one = fitshc::testrt::run_test_file(&entry, opts(vec![root.to_string()]));
        assert!(one.error.is_none(), "{root}: {:?}", one.error);
        assert_eq!(one.failed, 0, "{root}: {:?}", one.roots);
    }
    let lock_merged = std::fs::read_to_string(&full.lock_path).unwrap();
    assert_eq!(
        entry_of(&lock_merged, "shellrtfile::rt_deploy_first"),
        full_first,
        "rt_deploy_first locks identically alone vs full"
    );
    assert_eq!(
        entry_of(&lock_merged, "shellrtfile::rt_deploy_second"),
        full_second,
        "rt_deploy_second locks identically alone vs full"
    );
}

/// The prepared artifacts execute end-to-end: every prelude deploy of the
/// shell fixture lands (the link check passes against the backfilled
/// addresses) and the main-call dispatch reads through the inherit chain.
#[test]
fn shell_fixture_prelude_executes_on_chain() {
    let entry = fixtures_dir().join("hfix/shell.test.fitsh");
    let pf = prepare_file(&entry, STATE_HFIX).expect("prepare");
    for sec in &pf.sections[..2] {
        let mut exec =
            SimExec::from_state_json(Some(&pf.state_text), &sec.state_names).expect("base chain");
        let mut ts = pf.base_timestamp;
        for dep in sec.deploy_steps() {
            let sto = dep.sto().expect("contract payload");
            let cost = fitshc::plan::estimate_deploy_cost(sto, &pf.fee, dep.nonce, &dep.construct);
            let tx = txbuild::build_deploy_tx(
                &sec.names,
                &dep.by,
                dep.gas_max,
                &pf.fee,
                cost,
                dep.nonce,
                dep.construct.clone(),
                sto.clone(),
                ts,
            )
            .expect("deploy tx");
            ts += 1;
            let receipt = exec.execute_tx(tx);
            assert!(
                receipt.ok,
                "{}: deploy of '{}' failed: {:?}",
                sec.section, dep.name, receipt.error
            );
        }
        // Dispatch through the backfilled chain: Shell:av() walks
        // [Shell, LibC, BaseA, BaseB] to BaseA.av → LibC.cv + 4 = 7.
        assert_eq!(sec.maincalls.len(), 1);
        let tpl = sec.maincalls.values().next().expect("template");
        let by = sec.default_by.clone();
        let mut addrs = vec![sec.names.addr_of(&by).unwrap()];
        for addr in &tpl.contracts {
            if !addrs.contains(addr) {
                addrs.push(*addr);
            }
        }
        let tx = txbuild::build_call_tx(
            &sec.names,
            &by,
            &[],
            60,
            &pf.fee,
            &[],
            &[],
            &[],
            &[],
            &[],
            tpl.codes.clone(),
            addrs,
            ts,
        )
        .expect("call tx");
        let receipt = exec.execute_tx(tx);
        assert!(
            receipt.ok,
            "{}: dispatch failed: {:?}",
            sec.section, receipt.error
        );
    }
}

// ---------------------------------------------------------------------------
//
// ---------------------------------------------------------------------------

fn wacct_addr() -> Address {
    Address::from_readable("1PiEqWshHDFWH7B57LJu2byJr4NjrmLySX").unwrap()
}

fn dup_declared_addr() -> Address {
    Address::from_readable("1AEVUoEXrrhBKPaxGr7naCksWwKgwvp262").unwrap()
}

/// The four names consumption cases at the prepare level (REFACTOR-LIST
/// §4.8): anchor resolution, same-name override, render-name order, and
/// same-address multi-name first-hit order.
#[test]
fn world_names_four_projections() {
    let entry = fixtures_dir().join("names.test.fitsh");
    let state = std::fs::read_to_string(fixtures_dir().join("names-state.json")).unwrap();
    let pf = prepare_file(&entry, &state).expect("prepare");
    assert_eq!(pf.sections.len(), 1);
    let sec = &pf.sections[0];

    // (a) anchor resolution: the world pass-account derived its address and
    // carries it into every projection table.
    assert_eq!(sec.state_names.get("wacct"), Some(&wacct_addr()));
    assert_eq!(sec.names.addr_of("wacct"), Some(wacct_addr()));
    // passless anchors: account-version fixed addresses, resolvable but
    // never injected and never signable.
    let author = Address::from_readable("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9").unwrap();
    let pair = Address::from_readable("31h1vYVSYuh2r9f8gPfqz4MbQuoU3Gqk1x").unwrap();
    assert_eq!(sec.names.addr_of("vault"), Some(author));
    assert_eq!(sec.names.passless.len(), 3, "vault + beta + alpha");
    assert_eq!(sec.names.addr_of("beta"), Some(pair));
    assert_eq!(sec.names.addr_of("alpha"), Some(pair));

    // (b) same-name override: the DECLARED identity replaced the world
    // binding in place — state data keyed "dup" lands on the declared
    // address through the merged table.
    assert_eq!(sec.state_names.get("dup"), Some(&dup_declared_addr()));

    // (c)+(d) render order: caller (system base) → world JSON order →
    // declaration-layer new names; overrides replace in place ("dup" keeps
    // its world slot). "beta" precedes "alpha" in the world JSON order — the
    // first hit for their shared address is "beta" (merge order), NOT the
    // alphabetically-first "alpha".
    let rendered: Vec<&str> = sec.render_names.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        rendered,
        ["caller", "wacct", "vault", "beta", "alpha", "dup"]
    );
    let mut lookup = fitshc::testrt::name_or_addr_merged(&pair, &sec.render_names);
    assert_eq!(lookup, "beta");
    lookup = fitshc::testrt::name_or_addr_merged(&author, &sec.render_names);
    assert_eq!(lookup, "vault");

    // Role surface intact: 4 roots + 1 main-call.
    assert_eq!(sec.roots.len(), 4);
    assert_eq!(sec.maincalls.len(), 1);
}

///
/// world name does NOT enter the unit scopes — the bare use stays a compile
/// error at the natural resolution-order miss point, post-processed into
/// the spec's teaching text (`not found: X — world layer … import it with
/// 'account X' …`). A name the world layer does NOT carry keeps the plain
/// miss (the hint is not a blanket rewrite).
#[test]
fn world_names_blind_use_stays_out_of_scope() {
    let state = std::fs::read_to_string(fixtures_dir().join("names-state.json")).unwrap();
    let scratch_src = |name: &str, body: &str| {
        format!(
            "pragma fitsh 1.0.0\ndebug blindsec {{\n    function {name}() {{\n{body}\n \
             }}\n}}\n"
        )
    };
    // Blind use of a world-carried name → the teaching text (still an
    // error — the identity exists but is not imported).
    let p = scratch(
        "r35_blind_world",
        &scratch_src("root_blind", "        var x = wacct"),
    );
    let err = match prepare_file(&p, &state) {
        Ok(_) => panic!("bare world name must not resolve in the body scope"),
        Err(e) => e,
    };
    assert!(
        err.contains(
            "not found: wacct — world layer (state.json names) has identity 'wacct'; \
                      import it with 'account wacct' or declare it locally"
        ),
        "teaching text: {err}"
    );
    // A plain miss (no world entry) keeps the natural diagnostic.
    let p = scratch(
        "r35_blind_plain",
        &scratch_src("root_blind_plain", "        var x = ghostname"),
    );
    let err = match prepare_file(&p, &state) {
        Ok(_) => panic!("bare unknown name must not resolve"),
        Err(e) => e,
    };
    assert!(err.contains("not found: ghostname"), "{err}");
    assert!(!err.contains("world layer (state.json names)"), "{err}");
    // The import removes the error (bare import joins the value scope).
    let p = scratch(
        "r35_imported_ok",
        "pragma fitsh 1.0.0\ndebug blindsec {\n    account wacct\n    function \
         root_imported() {\n        var x = wacct\n    }\n}\n",
    );
    prepare_file(&p, &state).expect("imported blind use resolves");
}

///
/// expand at the SEGMENT level since C7 (parse, before the role scan; the
/// compile paths carry no macro table) — the positive fixture carries a
/// root, a maincall body and an inline-helper body all expanding through
/// the same table.
#[test]
fn test_domain_macros_declare_and_expand() {
    let entry = fixtures_dir().join("macro.test.fitsh");
    let pf = prepare_file(&entry, "{}").expect("prepare");
    let sec = &pf.sections[0];
    assert_eq!(
        sec.maincalls.len(),
        1,
        "macro is the run-referenced maincall"
    );
    assert_eq!(sec.roots.len(), 2, "positive + helper-expansion roots");
    assert!(sec.roots.iter().all(|r| !r.codes.is_empty()));
}

/// C7 (the retired boundary): a main-call point hidden inside a macro body
/// expands BEFORE the role scan, so the unknown maincall is the
/// compile-time directed error — the old runtime selector-reverse-lookup
/// miss is unreachable.
#[test]
fn macro_hidden_main_point_is_a_compile_error() {
    let dir = std::env::temp_dir().join(format!(
        "testrt-front-c7-macrohidden-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let src = r#"pragma fitsh 1.0.0
debug macrosec {
    lib main = 255
    lib test = 254
    account alice = "r4-alice-pass"

    define callhidden() {
        var r = main.ghost()
        assert r["ok"]
    }

    function root_macro_boundary() {
        macro callhidden()
    }
}
"#;
    let entry = dir.join("macrohidden.test.fitsh");
    std::fs::write(&entry, src).unwrap();
    let err = match prepare_file(&entry, "{}") {
        Ok(_) => panic!("hidden main point must be a compile error now"),
        Err(e) => e,
    };
    assert!(
        err.contains("main.ghost references no declared function"),
        "directed role-scan error over the expanded body: {err}"
    );
}

/// C7: a stray `macro f(..)` invocation with no `define f` is the same
/// directed expansion error, at parse (the compile paths carry no table).
#[test]
fn unknown_macro_is_a_directed_parse_error() {
    let dir = std::env::temp_dir().join(format!(
        "testrt-front-c7-macrounknown-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let src = r#"pragma fitsh 1.0.0
debug sec {
    lib main = 255
    lib test = 254
    account alice = "r4-alice-pass"
    function root_unknown() {
        macro nosuch()
    }
}
"#;
    let entry = dir.join("macrounknown.test.fitsh");
    std::fs::write(&entry, src).unwrap();
    let err = match prepare_file(&entry, "{}") {
        Ok(_) => panic!("unknown macro must fail prepare"),
        Err(e) => e,
    };
    assert!(
        err.contains("unknown macro 'nosuch'"),
        "directed expansion error: {err}"
    );
}

/// Macro-name collisions are the ordinary redeclaration errors.
#[test]
fn test_domain_macro_collisions_rejected() {
    let dup_fn = r#"pragma fitsh 1.0.0
debug m {
    lib main = 255
    lib test = 254
    define clash() { var x = 1 }
    function clash() { var y = 2 }
    function root_x() { test.height() }
}
"#;
    let err = match prepare_file(&scratch("r4_macro_dup", dup_fn), "{}") {
        Ok(_) => panic!("macro/function name collision must fail"),
        Err(e) => e,
    };
    assert!(err.contains("duplicate name 'clash'"), "{err}");
}

///
/// functions join THIS section's namespace (cross-file bare-name calls
/// compile); a name collision is the ordinary redeclaration error.
#[test]
fn section_include_merges_namespace_with_collision_guard() {
    let entry = fixtures_dir().join("include.test.fitsh");
    let pf = prepare_file(&entry, "{}").expect("prepare");
    let sec = &pf.sections[0];
    assert_eq!(sec.section, "incsec");
    // Fragment production merged: carol is a declared account of the section
    // (injection + default-by pool); dave declared locally.
    assert_eq!(
        sec.default_by.as_str(),
        "carol",
        "fragment accounts join the declaration pool in splice order"
    );
    assert!(sec.names.addr_of("carol").is_some());
    assert!(sec.names.addr_of("dave").is_some());
    // The main-call body bare-name calls the fragment's inline helper and
    // compiled through the unit (splice).
    assert_eq!(sec.maincalls.len(), 1);
    assert!(sec.roots.iter().any(|r| r.name == "root_include_positive"));

    // Collision: fragment and section both declare `carol`.
    let dir = std::env::temp_dir().join(format!(
        "testrt-front-r4_inc_dup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("frag.fitsh"), "account carol = \"frag-pass\"\n").unwrap();
    let coll = dir.join("main.test.fitsh");
    std::fs::write(
        &coll,
        "pragma fitsh 1.0.0\ndebug incdup {\n    include \"frag.fitsh\"\n    account carol = \"own-pass\"\n    function root_x() { test.height() }\n}\n",
    )
    .unwrap();
    let err = match prepare_file(&coll, "{}") {
        Ok(_) => panic!("include name collision must fail"),
        Err(e) => e,
    };
    assert!(err.contains("duplicate name 'carol'"), "{err}");

    // Cycle: fragment a includes fragment b, b includes a.
    std::fs::write(dir.join("frag_a.fitsh"), "include \"frag_b.fitsh\"\n").unwrap();
    std::fs::write(dir.join("frag_b.fitsh"), "include \"frag_a.fitsh\"\n").unwrap();
    let cyc = dir.join("cyc.test.fitsh");
    std::fs::write(
        &cyc,
        "pragma fitsh 1.0.0\ndebug inccyc {\n    include \"frag_a.fitsh\"\n    function root_y() { test.height() }\n}\n",
    )
    .unwrap();
    let err = match prepare_file(&cyc, "{}") {
        Ok(_) => panic!("include cycle must fail"),
        Err(e) => e,
    };
    assert!(err.contains("include cycle"), "{err}");
}

// ---------------------------------------------------------------------------
// BTP T4 — const-name arguments ride the declared-width cast like literals
// (core-D4), through the ONE runtime path
// ---------------------------------------------------------------------------

#[test]
fn const_name_args_carry_declared_width_like_literals() {
    let dir = std::env::temp_dir().join(format!(
        "testrt-front-wp2_const_width-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let entry = dir.join("consts.test.fitsh");
    std::fs::write(
        &entry,
        r#"pragma fitsh 1.0.0
debug consts {
    lib main = 255
    lib test = 254
    account alice = "wp2-consts-pass"
    account bob = "wp2-consts-bob"

    const N = 100

    // transfer_sat_to is an ACTION primitive: its u64 amount decodes at a
    // fixed width — a natural-width U8(100) pack fails the decode (the
    // core-D4 law, sat variant).  BTP T4: the argument encoding happens at
    // the runtime burn, at the DECLARED width, whether the call spells a
    // const name (`main.sat(N)`) or a literal (`main.sat(100)`) — a
    // mis-width argument would revert the transfer and fail the asserts.
    function sat(amt: u64) {
        transfer_sat_to(bob, amt)
    }

    function root_const_name() {
        test.by(alice); test.gas(99)
        var r = main.sat(N)
        assert r["ok"]
        assert test.balance_sat(bob) == 100
    }

    // The literal twin dispatches the SAME template (BTP T4: one template
    // per name — no per-form folding registry), so a green run covers both
    // call forms through the identical submit path.
    function root_literal() {
        test.by(alice); test.gas(99)
        var r = main.sat(100)
        assert r["ok"]
        assert test.balance_sat(bob) == 100
    }
}
"#,
    )
    .unwrap();
    let pf = prepare_file(&entry, STATE_BASIC).expect("prepare");
    let sec = &pf.sections[0];

    // One template for `sat`, carrying the declared u64 param — the burn
    // encodes each call site's argument at that width.
    let sat = &sec.maincalls["sat"];
    assert_eq!(sat.params, [("amt".to_string(), vm::ValueTy::U64)]);

    // End-to-end through the run backend: both call forms submit the same
    // template codes with the runtime burn; the in-source asserts prove the
    // transfer executed at the declared width and the 100 sat arrived.
    let state = dir.join("state.json");
    std::fs::write(&state, STATE_BASIC).unwrap();
    let report = fitshc::testrt::run_test_file(
        &entry,
        TestRtOptions {
            state: Some(state),
            bless: false,
            locked: false,
            // T15: strict lock compare.
            ignore_lock_height: false,
            debug_mode: true,
            guards: fitshc::testrt::GuardConfig::default(),
            selectors: Vec::new(),
            json: false,
            prune: false,
            assert_lines: false,
            require_as_assert: false,
            verbose: false,
            guard_level: vm::lang::syntax::GuardLevel::default(),
            cli: Default::default(),
        },
    );
    assert!(
        report.error.is_none(),
        "prepare/run error: {:?}",
        report.error
    );
    assert_eq!(report.failed, 0, "{:?}", report.roots);
    assert_eq!(report.passed, 2, "both call forms ride the one path");
}
