//! T3: cross-contract call checks against sibling `<Name>.fitsh` header
//! files — header loading, every call target, the reject rules (contract
//! name mismatch, inherit in a header, cycles, `super` without parents),
//! argument counts, missing-header tolerance, the opt-in `--header-check`
//! switch and zero-false-positives on correct contracts. Golden T7 C2 made
//! the whole feature opt-in (`--header-check`, default off — the misuse
//! shapes build by default and fail at runtime with the deterministic call
//! dispatch error), so every directed-error case below drives the build
//! with the flag. No rust toolchain is involved, so these run in every
//! default `cargo test` invocation.

use std::path::{Path, PathBuf};
use std::process::Command;

use field::Encode;
use fitshc::{BuildConfig, compile_fitsh_with_calcs};

/// Readable CONTRACT-type addresses (distinct: duplicate inherit addresses
/// are rejected by the parser).
const CADDR: &str = "Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9";
const CADDR2: &str = "QRw55if6eNVXspcHiAsRuR9isuk2SmcTg";

/// A parent header: typed / untyped / `()` functions.
const PARENT: &str = r#"pragma fitsh 1.0.0
contract Parent {
    function balance(a: u64) -> u64 { return a }
    function setfee(a: u64, b: u64) { }
    function ping() { }
}
"#;

/// A library header.
const LIB: &str = r#"pragma fitsh 1.0.0
contract MathLib {
    function echo8(x: bytes) -> bytes { return x }
}
"#;

fn entry_with(body: &str) -> String {
    format!(
        "pragma fitsh 1.0.0\ncontract Main {{\n    inherit [Parent]\n    library [MathLib]\n    function external run(x: bytes) -> bytes {{\n        {body}\n        return x\n    }}\n}}\n"
    )
}

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(tag: &str) -> Project {
        let dir = std::env::temp_dir().join(format!("fitshc-headers-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Project { dir }
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::write(&p, content).unwrap();
        p
    }

    /// Addresses for bare `inherit [<name>]` / `library [<name>]` members —
    /// the fitsh.toml `[addr]` table (the address-in-source prohibition).
    fn addr_toml(&self, entries: &[(&str, &str)]) {
        let mut s = String::from("[addr]\n");
        for (name, addr) in entries {
            s.push_str(&format!("{name} = \"{addr}\"\n"));
        }
        self.write("fitsh.toml", &s);
    }
}

/// Encode a built contract exactly the way `fitshc build` does, so equality
/// of these strings is byte equality of the deploy payload.
fn deploy_action_hex(source: &str, fitsh: &Path) -> String {
    // The inline `[Kern: <addr>]` spellings are gone (addresses belong in
    // fitsh.toml `[addr]` / `--addr`); the lib API takes them as overrides.
    let addr = |s: &str| field::Address::from_readable(s).unwrap();
    let cfg = BuildConfig {
        addr_overrides: vec![
            ("Parent".to_string(), addr(CADDR)),
            ("MathLib".to_string(), addr(CADDR)),
        ],
        ..BuildConfig::default()
    };
    let ((contract, _, _), _, _, _, _) = compile_fitsh_with_calcs(source, fitsh, &cfg)
        .unwrap_or_else(|e| panic!("{}: {e}", fitsh.display()));
    let sto = contract.into_sto();
    let mut action = vm::action::ContractDeploy::default();
    action.contract = sto;
    hex::encode(action.encode())
}

fn run_build(dir: &Path, fitsh: &str, extra: &[&str]) -> (bool, String) {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let mut cmd = Command::new(exe);
    cmd.arg("build").arg(dir.join(fitsh));
    for a in extra {
        cmd.arg(a);
    }
    let out = cmd.output().expect("run fitshc build");
    let text = format!(
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// Acceptance: a correct contract with matching headers compiles (zero
/// false positives), and the produced bytes are identical to a build of the
/// same contract in a directory without the header files — headers only add
/// checks, never change output.
#[test]
fn correct_contract_with_headers_builds_byte_identical_to_headerless() {
    let body = "super.balance(1)\n        super.setfee(1, 2)\n        this.ping()\n        upper.balance(3)\n        MathLib.echo8(0x01)";
    let source = entry_with(body);
    let with = Project::new("ok");
    let fitsh = with.write("main.fitsh", &source);
    with.write("Parent.fitsh", PARENT);
    with.write("MathLib.fitsh", LIB);
    with.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    let hex_with = deploy_action_hex(&source, &fitsh);

    // Same source, directory without the header files: identical bytes.
    let without = Project::new("plain");
    let fitsh2 = without.write("main.fitsh", &source);
    without.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    let hex_without = deploy_action_hex(&source, &fitsh2);

    assert_eq!(hex_with, hex_without);
    let (ok, out) = run_build(&with.dir, "main.fitsh", &[]);
    assert!(ok, "{out}");
}

/// Acceptance: every call target checked against the header — a function
/// missing on `self` / `super` / `this` / `upper` / `LibName` fails the
/// `--header-check` build with a message naming the function and the
/// target. Golden T7 C2: the default build does not check — the misuse
/// compiles (its failure moves to runtime dispatch), the opt-in flag keeps
/// the directed compile error.
#[test]
fn unknown_function_on_each_target_fails_the_build() {
    let cases = [
        ("self.nosuch(1)", "not found in this contract"),
        ("super.nosuch()", "not found in parent contracts (Parent)"),
        ("this.nosuch(1)", "not found in this contract or its parent"),
        (
            "upper.nosuch(1)",
            "not found in this contract or its parent",
        ),
        (
            "MathLib.nosuch(1)",
            "not found in library 'MathLib' (header MathLib.fitsh)",
        ),
    ];
    for (body, needle) in cases {
        let p = Project::new("unknown");
        p.write("main.fitsh", &entry_with(body));
        p.write("Parent.fitsh", PARENT);
        p.write("MathLib.fitsh", LIB);
        p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
        // Default path: the whole feature is off — the misuse builds.
        let (ok, out) = run_build(&p.dir, "main.fitsh", &[]);
        assert!(ok, "default build must not check: {body}\n{out}");
        // `--header-check`: the directed error names the function/target.
        let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
        assert!(!ok, "accepted unknown function: {body}\n{out}");
        assert!(out.contains(needle), "{body} -> {needle}\n{out}");
    }
}

/// Acceptance: wrong argument counts fail the `--header-check` build (2
/// declared vs 1 passed, on a parent and on a library); a single untyped
/// parameter accepts anything.
#[test]
fn argument_count_mismatch_fails_the_build() {
    let p = Project::new("arity");
    p.write("main.fitsh", &entry_with("super.setfee(1)"));
    p.write("Parent.fitsh", PARENT);
    p.write("MathLib.fitsh", LIB);
    p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("declares 2 parameter(s) but is called with 1"),
        "{out}"
    );

    let p = Project::new("arity-lib");
    // echo8 takes one typed parameter: zero passed is a mismatch
    p.write("main.fitsh", &entry_with("MathLib.echo8()"));
    p.write("Parent.fitsh", PARENT);
    p.write("MathLib.fitsh", LIB);
    p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("declares 1 parameter(s) but is called with 0"),
        "{out}"
    );

    // A single untyped parameter is not count-checked: build one on the spot.
    let p = Project::new("arity-untyped");
    p.write(
        "Parent.fitsh",
        "pragma fitsh 1.0.0\ncontract Parent {\n    function touch(x) { }\n}\n",
    );
    p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    p.write("main.fitsh", &entry_with("super.touch(x, x)"));
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(ok, "{out}");
}

/// Acceptance: a `()` function called with arguments builds but warns
/// (library target here; the same rule covers parents and this contract).
#[test]
fn zero_param_function_called_with_args_warns() {
    let p = Project::new("zero");
    p.write(
        "main.fitsh",
        &entry_with("super.ping(1)\n        MathLib.echo8(0x02)"),
    );
    p.write("Parent.fitsh", PARENT);
    p.write("MathLib.fitsh", LIB);
    p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(ok, "{out}");
    assert!(
        out.contains("Warning") && out.contains("'ping' is declared '()' but called with 1"),
        "{out}"
    );
}

/// Acceptance: the header's contract name must match the reference name.
#[test]
fn contract_name_mismatch_fails_the_build() {
    let p = Project::new("name");
    p.write("main.fitsh", &entry_with("super.balance(1)"));
    p.addr_toml(&[("Parent", CADDR)]);
    // referenced as Parent, declares itself Other
    p.write("Parent.fitsh", "pragma fitsh 1.0.0\ncontract Other {\n    function balance(a: u64) -> u64 { return a }\n}\n");
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("declares contract 'Other'") && out.contains("references it as 'Parent'"),
        "{out}"
    );
}

/// Acceptance: a header must not declare inherit (a parent's own parents are
/// not loaded).
#[test]
fn header_with_inherit_fails_the_build() {
    let p = Project::new("inherit");
    p.write("main.fitsh", &entry_with("super.balance(1)"));
    p.addr_toml(&[("Parent", CADDR), ("Grand", CADDR2)]);
    p.write(
        "Parent.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Parent {{\n    inherit [Grand]\n    function balance(a: u64) -> u64 {{ return a }}\n}}\n"
        ),
    );
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok, "{out}");
    assert!(out.contains("must not declare inherit"), "{out}");
}

/// Acceptance: headers referencing each other in a cycle fail the build.
#[test]
fn header_cycle_fails_the_build() {
    let p = Project::new("cycle");
    p.write(
        "main.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Main {{\n    library [Alpha]\n    library [Beta]\n    function external run(x: bytes) -> bytes {{ return Alpha.f(x) }}\n}}\n"
        ),
    );
    p.addr_toml(&[("Alpha", CADDR), ("Beta", CADDR)]);
    p.write(
        "Alpha.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Alpha {{\n    library [Beta]\n    function f(x: bytes) -> bytes {{ return x }}\n}}\n"
        ),
    );
    p.write(
        "Beta.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Beta {{\n    library [Alpha]\n    function g(x: bytes) -> bytes {{ return x }}\n}}\n"
        ),
    );
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok, "{out}");
    assert!(out.contains("header files form a cycle"), "{out}");
    assert!(
        out.contains("Alpha -> Beta -> Alpha") || out.contains("Beta -> Alpha -> Beta"),
        "{out}"
    );
}

/// Acceptance: `super.x` without any parent contract fails the
/// `--header-check` build outright; the default build compiles the misuse
/// (its failure moves to the runtime call dispatch) — golden T7 C2.
#[test]
fn super_without_parents_fails_the_build() {
    let p = Project::new("nosuper");
    p.write(
        "main.fitsh",
        "pragma fitsh 1.0.0\ncontract Main {\n    function external run(x: bytes) -> bytes { return super.ping() }\n}\n",
    );
    let (ok, out) = run_build(&p.dir, "main.fitsh", &[]);
    assert!(ok, "default build must not check: {out}");
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok, "{out}");
    assert!(
        out.contains("super.ping() but the contract declares no parent contracts"),
        "{out}"
    );
}

/// Acceptance: a reference whose sibling `<Name>.fitsh` does not exist is
/// skipped — the build proceeds exactly as before T3, with or without the
/// opt-in flag.
#[test]
fn missing_header_files_compile_as_before() {
    let p = Project::new("missing");
    // No Parent.fitsh / MathLib.fitsh next to the entry: no signatures to
    // check, the build must succeed.
    p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    p.write("main.fitsh", &entry_with("super.whatever(x)"));
    let (ok, out) = run_build(&p.dir, "main.fitsh", &[]);
    assert!(ok, "{out}");
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(ok, "{out}");
}

/// Acceptance: golden T7 C2/C11 — the check switch is opt-in, so the
/// default build of the misuse shapes below succeeds (the old
/// `--no-header-check` opt-OUT is retired: it now answers the generic
/// unknown-flag error), and `--header-check` keeps reporting the misuse.
#[test]
fn no_header_check_flag_disables_the_checks() {
    let p = Project::new("flag");
    p.write(
        "main.fitsh",
        &entry_with("super.nosuch()\n        super.setfee(1)"),
    );
    p.write("Parent.fitsh", PARENT);
    p.write("MathLib.fitsh", LIB);
    p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    // Default path: the whole feature is off — the misuse builds.
    let (ok, out) = run_build(&p.dir, "main.fitsh", &[]);
    assert!(ok, "{out}");
    // The retired opt-out flag carries no rename hint: generic unknown flag.
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--no-header-check"]);
    assert!(!ok, "{out}");
    assert!(out.contains("unknown flag '--no-header-check'"), "{out}");
    // `--header-check`: the misuse is a directed compile error again.
    let (ok2, out2) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok2, "{out2}");
    assert!(out2.contains("not found in parent contracts"), "{out2}");
}

/// A header's top-level `debug <section> { .. }` block (T6 syntax) is
/// skipped whole — the header still provides its signatures.
#[test]
fn header_debug_sections_are_skipped() {
    let p = Project::new("debugsec");
    p.write("main.fitsh", &entry_with("super.balance(1)"));
    p.write(
        "Parent.fitsh",
        r#"pragma fitsh 1.0.0
contract Parent {
    function balance(a: u64) -> u64 { return a }
    debug in_or_out {
        account alice = "alice-pass"
        deploy Parent by alice construct 0x01
        test do_swap {
            call by alice { Parent.balance(1) }
        }
    }
}
"#,
    );
    p.addr_toml(&[("Parent", CADDR), ("MathLib", CADDR)]);
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(ok, "{out}");
}

/// Same-name functions in two direct parents: the build succeeds with one
/// warning per name.
#[test]
fn same_name_in_two_parents_builds_with_warning() {
    let p = Project::new("dupname");
    p.addr_toml(&[("Parent", CADDR), ("Other", CADDR2)]);
    p.write(
        "main.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Main {{\n    inherit [Parent, Other]\n    function external run(x: bytes) -> bytes {{ return super.balance(1) as bytes }}\n}}\n"
        ),
    );
    p.write("Parent.fitsh", PARENT);
    p.write(
        "Other.fitsh",
        "pragma fitsh 1.0.0\ncontract Other {\n    function balance(z: u32) -> u32 { return z }\n}\n",
    );
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(ok, "{out}");
    assert!(
        out.contains(
            "'balance' is declared in more than one direct parent contract (Parent and Other)"
        ),
        "{out}"
    );
}

/// Calls inside a `.fi` body file are checked too (with the body file's
/// positions) — the check table is injected into every compiled body.
#[test]
fn calls_inside_fi_body_files_are_checked() {
    let p = Project::new("fibody");
    p.addr_toml(&[("Parent", CADDR)]);
    p.write(
        "main.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Main {{\n    inherit [Parent]\n    function external run(x: bytes) -> bytes\n}}\n"
        ),
    );
    p.write(
        "run.fi",
        "function external run(x: bytes) -> bytes {\n    super.balance(1)\n    return x\n}\n",
    );
    p.write("Parent.fitsh", PARENT);
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(ok, "{out}");

    // and a wrong call inside the .fi fails with the .fi's position
    p.write(
        "run.fi",
        "function external run(x: bytes) -> bytes {\n    super.nosuch(1)\n    return x\n}\n",
    );
    let (ok, out) = run_build(&p.dir, "main.fitsh", &["--header-check"]);
    assert!(!ok, "{out}");
    assert!(out.contains("not found in parent contracts"), "{out}");
    assert!(out.contains("run.fi:2:"), "{out}");
}

/// `--header-check` is rejected for subcommands that do not compile a
/// `.fitsh` contract (the golden T7 C2 opt-in switch).
#[test]
fn no_header_check_is_build_only() {
    let p = Project::new("flagonly");
    let kern = p.write("hash.rs", "// fitshc: input_max = 64\n// fitshc: output_max = 64\npub extern \"C\" fn kern(input: &[u8], out: &mut [u8]) -> usize { out[..input.len()].copy_from_slice(input); input.len() }\n");
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let out = Command::new(exe)
        .arg("image")
        .arg(&kern)
        .arg("--header-check")
        .output()
        .expect("run fitshc image");
    assert!(!out.status.success());
    let text = format!(
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("not valid for `image`"), "{text}");
}
