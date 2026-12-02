//! T2: function/abstract bodies in sibling `.fi` files — split compilation,
//! signature comparison, missing-file diagnostics, `--body name=path`
//! overrides and entry-inline precedence. No rust toolchain is involved, so
//! these run in every default `cargo test` invocation.

use std::path::{Path, PathBuf};
use std::process::Command;

use field::Encode;
use fitshc::{BuildConfig, compile_fitsh_with_calcs};

/// A readable CONTRACT-type address (base58check of version byte 1 + 20
/// body bytes), as `library [Kern: ...]` demands.
const KERN_ADDR: &str = "Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9";

/// The multi-file demo contract, entry form: two split functions (external +
/// internal), one split abstract, one inline function reusing the same
/// const / define / library.
const SPLIT_ENTRY: &str = r#"pragma fitsh 1.0.0
contract Demo {
    const BASE = 10
    library [Kern]
    define double($x, $out) {
        var t = $x + $x
        var $out = t
    }
    function external ping(a: u64) -> u64
    function helper(x: u32) -> u32
    abstract PermitHACD(to: address, count: u32, names: bytes)
    function external mixed(a: u64) -> u64 { macro double(a, out) return out + BASE }
}
"#;

const PING_FI: &str = "function external ping(a: u64) -> u64 {\n    Kern::echo8(0x0102)\n    macro double(a, out)\n    return out + BASE\n}\n";
const HELPER_FI: &str = "function helper(x: u32) -> u32 {\n    return x * 2 + 1\n}\n";
const PERMIT_FI: &str = "abstract PermitHACD(to: address, count: u32, names: bytes) {\n    require 1001, count > 0\n}\n";

/// The same contract with every body inline — the build outputs of the two
/// forms must be byte-identical.
const ALL_INLINE: &str = r#"pragma fitsh 1.0.0
contract Demo {
    const BASE = 10
    library [Kern]
    define double($x, $out) {
        var t = $x + $x
        var $out = t
    }
    function external ping(a: u64) -> u64 {
        Kern::echo8(0x0102)
        macro double(a, out)
        return out + BASE
    }
    function helper(x: u32) -> u32 {
        return x * 2 + 1
    }
    abstract PermitHACD(to: address, count: u32, names: bytes) {
        require 1001, count > 0
    }
    function external mixed(a: u64) -> u64 { macro double(a, out) return out + BASE }
}
"#;

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(tag: &str) -> Project {
        let dir =
            std::env::temp_dir().join(format!("fitshc-bodyfiles-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Project { dir }
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::write(&p, content).unwrap();
        p
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

/// Encode a built contract exactly the way `fitshc build` does, so equality
/// of these strings is byte equality of the deploy payload.
fn deploy_action_hex(source: &str, fitsh: &Path) -> String {
    // Addresses live in fitsh.toml `[addr]` / `--addr` now (the
    // address-in-source prohibition); the lib API takes them as overrides.
    let cfg = BuildConfig {
        addr_overrides: vec![(
            "Kern".to_string(),
            field::Address::from_readable(KERN_ADDR).unwrap(),
        )],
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
    build_text(out)
}

/// The relative invocation form: cwd is the project dir, the entry is a
/// bare file name (used by the invocation-independence assertion below).
fn run_build_cwd(dir: &Path, fitsh: &str, extra: &[&str]) -> (bool, String) {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir).arg("build").arg(fitsh);
    for a in extra {
        cmd.arg(a);
    }
    let out = cmd.output().expect("run fitshc build (cwd form)");
    build_text(out)
}

fn build_text(out: std::process::Output) -> (bool, String) {
    let text = format!(
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The `funcs[].source` column of a build's contractmap.
fn contractmap_sources(dir: &Path, name: &str) -> Vec<(String, String)> {
    let map: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            dir.join("target/release")
                .join(format!("{name}.contractmap.json")),
        )
        .unwrap(),
    )
    .unwrap();
    map["funcs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_string(),
                f["source"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

/// Acceptance: the multi-file demo contract (external + internal function,
/// abstract split, const/define/library reuse, inline and split mixed)
/// builds, and its output is byte-identical to the all-inline contract.
#[test]
fn multi_file_contract_builds_byte_identical_to_inline() {
    let kern_toml = format!("[addr]\nKern = \"{KERN_ADDR}\"\n");
    let split = Project::new("split");
    split.write("fitsh.toml", &kern_toml);
    let fitsh = split.write("demo.fitsh", SPLIT_ENTRY);
    split.write("ping.fi", PING_FI);
    split.write("helper.fi", HELPER_FI);
    split.write("PermitHACD.fi", PERMIT_FI);

    let inline = Project::new("inline");
    inline.write("fitsh.toml", &kern_toml);
    let inline_fitsh = inline.write("demo.fitsh", ALL_INLINE);

    let a = deploy_action_hex(SPLIT_ENTRY, &fitsh);
    let b = deploy_action_hex(ALL_INLINE, &inline_fitsh);
    assert_eq!(a, b, "split and inline builds must be byte-identical");
    assert!(!a.is_empty());
}

/// The binary path end to end: one build passes, the deploy payload matches
/// the inline build's, and the contractmap records each function's source
/// file (`source`), with the entry itself for inline functions.
#[test]
fn binary_build_records_sources_and_matches_inline() {
    let split = Project::new("bin-split");
    split.write("fitsh.toml", &format!("[addr]\nKern = \"{KERN_ADDR}\"\n"));
    split.write("demo.fitsh", SPLIT_ENTRY);
    split.write("ping.fi", PING_FI);
    split.write("helper.fi", HELPER_FI);
    split.write("PermitHACD.fi", PERMIT_FI);
    let (ok, text) = run_build(&split.dir, "demo.fitsh", &[]);
    assert!(ok, "{text}");
    assert!(text.contains("Generated:"), "{text}");

    let inline = Project::new("bin-inline");
    inline.write("fitsh.toml", &format!("[addr]\nKern = \"{KERN_ADDR}\"\n"));
    inline.write("demo.fitsh", ALL_INLINE);
    let (ok, text) = run_build(&inline.dir, "demo.fitsh", &[]);
    assert!(ok, "{text}");

    // BTP WP4/WP5 sync: artifacts live under <target>/<flavor>/ and the old
    // `*.deploy.json` product is gone — the deploy payload equality is the
    // .code bytes (the deploy action wraps exactly these).
    let split_code = std::fs::read(split.path("target/release/Demo.code")).unwrap();
    let inline_code = std::fs::read(inline.path("target/release/Demo.code")).unwrap();
    assert_eq!(
        split_code, inline_code,
        "deploy payloads must be byte-identical"
    );

    let map: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(split.path("target/release/Demo.contractmap.json")).unwrap(),
    )
    .unwrap();
    let sources = contractmap_sources(&split.dir, "Demo");
    // IA-BUILD-14 (F-BUILD): contractmap `source` is normalized to the
    // fitsh.toml base dir, so provenance no longer echoes the caller's
    // absolute invocation spelling — sibling files record as base-dir
    // relative names even when the build was driven by an absolute path.
    assert_eq!(
        sources,
        vec![
            ("ping".to_string(), "ping.fi".to_string()),
            ("helper".to_string(), "helper.fi".to_string()),
            (
                "abstract::PermitHACD".to_string(),
                "PermitHACD.fi".to_string()
            ),
            ("mixed".to_string(), "demo.fitsh".to_string()),
        ],
        "every function entry records its base-dir-relative source file"
    );
    // The relative invocation form (cwd = project dir, bare entry name)
    // must land on the exact same provenance record — that is the
    // invocation-independence contract IA-BUILD-14 introduced.
    let rel = Project::new("bin-rel");
    rel.write("fitsh.toml", &format!("[addr]\nKern = \"{KERN_ADDR}\"\n"));
    rel.write("demo.fitsh", SPLIT_ENTRY);
    rel.write("ping.fi", PING_FI);
    rel.write("helper.fi", HELPER_FI);
    rel.write("PermitHACD.fi", PERMIT_FI);
    let (ok, text) = run_build_cwd(&rel.dir, "demo.fitsh", &[]);
    assert!(ok, "{text}");
    assert_eq!(
        contractmap_sources(&rel.dir, "Demo"),
        sources,
        "absolute and relative invocation forms must agree on contractmap source"
    );
    // const/define/library flow into the split bodies too: the ping entry
    // carries the Kern lib alias and the macro's slots.
    let ping = &map["funcs"][0];
    assert_eq!(ping["libs"][0]["name"], "Kern");
    assert!(ping["slots"].to_string().contains("out"), "{ping}");
}

/// A signature mismatch between the entry declaration and the body file
/// reports the position on both sides.
#[test]
fn signature_mismatch_reports_both_files() {
    let p = Project::new("badsig");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function helper(x: u32) -> u32\n}\n",
    );
    p.write("helper.fi", "function helper(x: u64) -> u32 { return x }\n");
    let (ok, text) = run_build(&p.dir, "demo.fitsh", &[]);
    assert!(!ok, "{text}");
    assert!(text.contains("demo.fitsh:3:24"), "{text}");
    assert!(text.contains("helper.fi:1:20"), "{text}");
    assert!(text.contains("'u32'") && text.contains("'u64'"), "{text}");
}

/// A missing body file lists the searched paths and the declaration the
/// file should carry.
#[test]
fn missing_body_file_lists_searched_paths_and_declaration() {
    let p = Project::new("missing");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function external ping(a: u64) -> u64\n}\n",
    );
    let (ok, text) = run_build(&p.dir, "demo.fitsh", &[]);
    assert!(!ok, "{text}");
    assert!(
        text.contains("no body file found for function 'ping'"),
        "{text}"
    );
    let ping_path = p.path("ping.fi").display().to_string();
    assert!(text.contains(&ping_path), "{text}");
    assert!(
        text.contains("function external ping(a: u64) -> u64 { ... }"),
        "{text}"
    );
    assert!(text.contains("--body ping="), "{text}");
}

/// `--body name=path` beats the sibling `<name>.fi`.
#[test]
fn body_override_beats_sibling_fi() {
    let p = Project::new("override");
    let fitsh = p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function ping(x: u32) -> u32\n}\n",
    );
    p.write("ping.fi", "function ping(x: u32) -> u32 { return x + 1 }\n");
    p.write("alt.fi", "function ping(x: u32) -> u32 { return x + 77 }\n");

    let inline_alt = Project::new("override-alt");
    let inline_alt_fitsh = inline_alt.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function ping(x: u32) -> u32 { return x + 77 }\n}\n",
    );

    let mut cfg = BuildConfig {
        emit_artifacts: false,
        ..BuildConfig::default()
    };
    cfg.body_overrides
        .insert("ping".to_string(), p.path("alt.fi"));
    let ((contract, _, _), _, _, _, _) =
        compile_fitsh_with_calcs(&std::fs::read_to_string(&fitsh).unwrap(), &fitsh, &cfg).unwrap();
    let mut action = vm::action::ContractDeploy::default();
    action.contract = contract.into_sto();
    let got = hex::encode(action.encode());
    let want = deploy_action_hex(
        &std::fs::read_to_string(&inline_alt_fitsh).unwrap(),
        &inline_alt_fitsh,
    );
    assert_eq!(got, want, "--body override must supply the body");
}

/// An entry declaration with its own `{ ... }` never looks at the `.fi`
/// file, even when one exists with a different body.
#[test]
fn inline_entry_beats_fi_file() {
    let p = Project::new("inline-wins");
    let fitsh = p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function ping(x: u32) -> u32 { return x + 1 }\n}\n",
    );
    // A sibling .fi with a *different* body (and a signature that would
    // mismatch): the entry body must win without any lookup.
    p.write("ping.fi", "function ping(x: u64) -> u32 { return 999 }\n");

    let (ok, text) = run_build(&p.dir, "demo.fitsh", &[]);
    assert!(ok, "{text}");

    let inline_only = Project::new("inline-only");
    let inline_fitsh = inline_only.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function ping(x: u32) -> u32 { return x + 1 }\n}\n",
    );
    assert_eq!(
        deploy_action_hex(&std::fs::read_to_string(&fitsh).unwrap(), &fitsh),
        deploy_action_hex(
            &std::fs::read_to_string(&inline_fitsh).unwrap(),
            &inline_fitsh
        ),
        "inline entry output must be untouched by the sibling .fi"
    );
}

/// `--body` flag plumbing: `name=path` form required, build-only.
#[test]
fn body_flag_validation() {
    let p = Project::new("flagval");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function ping(x: u32) -> u32\n}\n",
    );
    let exe = env!("CARGO_BIN_EXE_fitshc");
    for args in [
        vec!["build", "demo.fitsh", "--body", "ping"],
        vec![
            "build",
            "demo.fitsh",
            "--body",
            "ping=definitely-missing.fi",
        ],
        vec!["run", "demo.fitsh", "--body", "ping=ping.fi"],
        vec!["image", "demo.fitsh", "--body", "ping=ping.fi"],
    ] {
        let mut cmd = Command::new(exe);
        for a in &args {
            if *a == "demo.fitsh" {
                cmd.arg(p.dir.join(a));
            } else {
                cmd.arg(a);
            }
        }
        let out = cmd.output().unwrap();
        assert!(!out.status.success(), "accepted args: {args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.starts_with("fitshc:"), "args {args:?}: {stderr}");
    }
}

/// `--body` overrides for a function that has an inline body are simply
/// unused: the build succeeds via the inline body.
#[test]
fn body_override_for_inline_function_is_unused() {
    let p = Project::new("unused-ov");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function ping(x: u32) -> u32 { return x + 1 }\n}\n",
    );
    p.write("alt.fi", "function ping(x: u32) -> u32 { return x + 5 }\n");
    let (ok, text) = run_build(&p.dir, "demo.fitsh", &["--body", "ping=alt.fi"]);
    assert!(ok, "{text}");
}
