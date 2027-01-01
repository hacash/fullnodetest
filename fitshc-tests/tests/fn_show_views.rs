//! Function inspection and artifact views through the CLI.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use vm::lang::asm::{AsmFormat, assemble_bytecode_as};

/// A readable CONTRACT-type address for inherit/library lines.
const CADDR: &str = "Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9";

/// One contract carrying every fn row shape: ircode, external bytecode,
/// untyped params, a broken body, an rv64im kernel and a bodyless decl
/// with a sibling body file.
const POOL: &str = r#"pragma fitsh 1.0.0
contract Pool {
    const BASE = 10
    library [MathLib]
    function ircode calc(a: u64, b: u64) -> u64 {
        var t = a * b
        if t > 100 { return t - 100 }
        return t + BASE
    }
    function external echo(x: bytes) -> bytes { return x }
    function pair(a, b) { }
    function broken(q: u64) -> u64 { return missing_var }
    function rv64im kern(data: bytes) -> bytes { return data }
    function late(p: u64) -> u64
}
"#;
const LATE_FI: &str = "function late(p: u64) -> u64 {\n    return p\n}\n";

/// A readable address literal for the `late` body (unused, but keeps the
/// body realistic).
struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(tag: &str) -> Project {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h8-fnshow-{tag}-{}-{}",
            std::process::id(),
            line!()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Project { dir }
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::write(&p, content).unwrap();
        p
    }

    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(["--address-policy", "35:0:1:5"])
            .args(args)
            .current_dir(&self.dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn fitshc");
        let started = Instant::now();
        let deadline = Duration::from_secs(10);
        let status = loop {
            match child.try_wait().expect("wait fitshc") {
                Some(st) => break st,
                None if started.elapsed() > deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!(
                        "TIMEOUT (defect): `fitshc {}` hung past 10s — a hang is a \
                         defect per conventions §2.9, input: {}",
                        args.join(" "),
                        self.dir.display()
                    );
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
        (status.code(), stdout, stderr)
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
        // the uniform `fitshc: ` prefix marks every directed error
        assert!(
            err.starts_with("fitshc: "),
            "directed errors carry the `fitshc: ` prefix: {err}"
        );
        err
    }
}

/// The exact bytecode payload of one function, rebuilt from the CLI's own
/// disassembly (same path inspect_tools uses).
fn function_payload(project: &Project, entry: &str, name: &str) -> Vec<u8> {
    let out = project.ok(&["fn", entry, name, "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let asm = doc["asm"].as_str().unwrap();
    assemble_bytecode_as(asm, AsmFormat::Asm).unwrap_or_else(|e| panic!("re-assemble {name}: {e}"))
}

/// Build `src` as `unit` in the project and return the `.code` path.
fn build_code(project: &Project, unit: &str, src: &str, extra_toml: Option<&str>) -> String {
    project.write(&format!("{unit}.fitsh"), src);
    if let Some(toml) = extra_toml {
        project.write("fitsh.toml", toml);
    }
    project.ok(&["build", &format!("{unit}.fitsh"), "--target", "out"]);
    format!("out/release/{unit}.code")
}

/// The `--all --json` size table: exact schema per row status, and the
/// whole-table invariants (every declared function present exactly once,
/// the broken function reported on its own, rv64im marked, exit 0).
#[test]
fn fn_all_json_size_table_schema() {
    let p = Project::new("schema");
    p.write("pool.fitsh", POOL);
    p.write("late.fi", LATE_FI);
    let out = p.ok(&["fn", "pool.fitsh", "--all", "--json"]);
    let doc: serde_json::Value =
        serde_json::from_str(&out).expect("`fn --all --json` stdout must be strict JSON");
    let funcs = doc["functions"].as_array().expect("functions array");
    assert_eq!(funcs.len(), 6, "every declared function gets one row");
    let by_name: BTreeMap<String, &serde_json::Value> = funcs
        .iter()
        .map(|f| (f["name"].as_str().unwrap().to_string(), f))
        .collect();
    // top-level fields
    assert_eq!(doc["contract"], "Pool", "contract name is reported");
    assert_eq!(doc["file"], "pool.fitsh", "entry file is reported");

    let full_keys = [
        "name",
        "selector",
        "external",
        "encoding",
        "lines",
        "params",
        "ir_bytes",
        "code_bytes",
        "instructions",
        "slots",
        "status",
    ];
    for (name, row) in &by_name {
        for k in full_keys {
            assert!(
                row.get(k).is_some(),
                "row {name} missing key {k} in:\n{row}"
            );
        }
    }
    // ok row: sizes are numbers, ircode carries ir_bytes
    let calc = by_name["calc"];
    assert_eq!(calc["status"], "ok", "calc compiles");
    assert_eq!(calc["encoding"], "ircode");
    assert!(calc["ir_bytes"].is_u64(), "ircode has an IR size");
    assert!(calc["code_bytes"].is_u64(), "runtime size is a number");
    assert!(calc["instructions"].is_u64());
    assert!(calc["slots"].is_u64());
    assert_eq!(calc["params"], 2);
    assert_eq!(calc["lines"][0], 5, "line range spans the body");
    assert!(calc["selector"].is_string(), "selector is hex text");
    // external row
    assert_eq!(by_name["echo"]["external"], true, "external is flagged");
    assert_eq!(by_name["echo"]["encoding"], "bytecode");
    assert!(
        by_name["echo"]["ir_bytes"].is_null(),
        "bytecode bodies have no IR form"
    );
    // error row: the broken function reports only itself, sizes null
    let broken = by_name["broken"];
    assert_eq!(broken["status"], "error", "broken is an error row");
    assert!(
        broken["error"].as_str().unwrap().contains("missing_var"),
        "the row error quotes the target's own failure: {broken}"
    );
    assert!(broken["encoding"].is_null());
    assert!(broken["code_bytes"].is_null());
    // rv64im row
    let kern = by_name["kern"];
    assert_eq!(kern["status"], "rv64im", "kernel rows are marked rv64im");
    assert_eq!(kern["encoding"], "rv64im");
    assert!(kern["code_bytes"].is_null());
    // late: bodyless decl + sibling body file compiles fine
    assert_eq!(by_name["late"]["status"], "ok", "late.fi supplies the body");
    assert_eq!(by_name["late"]["params"], 1);
}

/// Usage contract of `--all`: it takes no name and no per-function views.
#[test]
fn fn_all_rejects_name_and_view_flags() {
    let p = Project::new("allusage");
    p.write("pool.fitsh", POOL);
    p.fails(
        &["fn", "pool.fitsh", "--all", "calc"],
        "`fn --all` takes no <name> (it reports every function)",
    );
    p.fails(
        &["fn", "pool.fitsh", "--all", "--asm"],
        "`fn --all` reports the size table; drop --asm/--raw/--ir/--lang/--map/--stats",
    );
    p.fails(
        &["fn", "pool.fitsh", "--all", "--json", "--stats"],
        "`fn --all` reports the size table",
    );
    p.fails(
        &["fn", "pool.fitsh", "--all", "--source-body"],
        "`fn --all` reports the size table",
    );
    // a single view needs a name
    p.fails(
        &["fn", "pool.fitsh"],
        "fitshc fn requires a <name> (or --all --json)",
    );
    // unknown flag is directed
    p.fails(
        &["fn", "pool.fitsh", "calc", "--bogus"],
        "unknown flag '--bogus' for `fn`",
    );
    p.fails(
        &["fn", "pool.fitsh", "calc", "--offsets"],
        "--offsets applies to `show --as hex`; the fn pc map already lists byte pcs",
    );
}

/// Unknown function names: the error lists the declared functions; an
/// empty contract reports "(none)".
#[test]
fn fn_unknown_name_lists_declared() {
    let p = Project::new("unknown");
    p.write("pool.fitsh", POOL);
    p.fails(
        &["fn", "pool.fitsh", "nosuch"],
        "function 'nosuch' not found in pool.fitsh; declared functions: \
         calc, echo, pair, broken, kern, late",
    );
    p.write("empty.fitsh", "pragma fitsh 1.0.0\ncontract Void {\n}\n");
    p.fails(
        &["fn", "empty.fitsh", "anything"],
        "function 'anything' not found in empty.fitsh; declared functions: (none)",
    );
    // same for the show source views
    p.fails(
        &["show", "pool.fitsh", "nosuch", "--as", "asm"],
        "function 'nosuch' not found; declared: calc, echo, pair, broken, kern, late",
    );
}

/// Same-name overloads: `fn <name>` answers the directed duplicate error
/// (only_fn parses both signatures, the second hits the duplicate check),
/// and `--all --json` marks both rows error without blocking (exit 0).
#[test]
fn fn_overloaded_same_name_is_directed() {
    let p = Project::new("overload");
    p.write(
        "duo.fitsh",
        "pragma fitsh 1.0.0\ncontract Duo {\n    function f(a: u64) -> u64 { return a }\n    function f(b: bytes) -> bytes { return b }\n    function g() { }\n}\n",
    );
    p.fails(
        &["fn", "duo.fitsh", "f", "--stats"],
        "duplicate function 'f' signature",
    );
    let out = p.ok(&["fn", "duo.fitsh", "--all", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let funcs = doc["functions"].as_array().unwrap();
    assert_eq!(funcs.len(), 3, "both f decls and g get rows");
    let frows: Vec<&serde_json::Value> = funcs.iter().filter(|r| r["name"] == "f").collect();
    assert_eq!(frows.len(), 2, "both same-name decls are reported");
    for r in &frows {
        assert_eq!(r["status"], "error", "each f row reports the conflict");
        assert!(
            r["error"]
                .as_str()
                .unwrap()
                .contains("duplicate function 'f' signature"),
            "row error quotes the duplicate law: {r}"
        );
    }
    assert_eq!(funcs[2]["name"], "g");
    assert_eq!(funcs[2]["status"], "ok", "other functions still compile");
}

#[test]
fn fn_never_reads_fitsh_toml_const_build_does() {
    let p = Project::new("constlaw");
    p.write(
        "KUser.fitsh",
        "pragma fitsh 1.0.0\ncontract KUser {\n    const K = 5\n    function ircode f(a: u64) -> u64 {\n        return a + K\n    }\n}\n",
    );
    p.write("fitsh.toml", "[const]\nK = 7\n");
    // fn: source default (5) is folded
    let out = p.ok(&["fn", "KUser.fitsh", "f", "--asm"]);
    assert!(
        out.contains("push_u8 5"),
        "fn must fold the SOURCE const K = 5, got:\n{out}"
    );
    assert!(
        !out.contains("push_u8 7"),
        "fn must not see the fitsh.toml [const] override"
    );
    // show source views: same law
    let out = p.ok(&["show", "KUser.fitsh", "f", "--as", "asm"]);
    assert!(
        out.contains("push_u8 5"),
        "show follows the same law: {out}"
    );
    // build: the toml override (7) wins on the chain artifacts
    let src = std::fs::read_to_string(p.dir.join("KUser.fitsh")).unwrap();
    let code = build_code(&p, "KUser", &src, Some("[const]\nK = 7\n"));
    let out = p.ok(&["show", &code, "f", "--as", "asm"]);
    assert!(
        out.contains("push_u8 7"),
        "build applies the fitsh.toml [const] override, got:\n{out}"
    );
    // and a const that exists only in the toml is not visible to fn
    p.write(
        "TUser.fitsh",
        "pragma fitsh 1.0.0\ncontract TUser {\n    function ircode g(a: u64) -> u64 {\n        return a + ONLY_TOML\n    }\n}\n",
    );
    p.write("fitsh.toml", "[const]\nONLY_TOML = 3\n");
    p.fails(
        &["fn", "TUser.fitsh", "g", "--stats"],
        "not found: ONLY_TOML",
    );
}

/// The same law on the address side: `fn` compiles `library [MathLib]`
/// with placeholder addresses (no `[addr]` in any toml needed), while the
/// lockscript chain needs the real address.
#[test]
fn fn_compiles_library_without_toml_addr() {
    let p = Project::new("addrlaw");
    p.write(
        "MathLib.fitsh",
        "pragma fitsh 1.0.0\ncontract MathLib {\n    function add1(n: u64) -> u64 { return n + 1 }\n}\n",
    );
    p.write(
        "lib.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract User {{\n    library [MathLib]\n    function doit(n: u64) -> u64 {{\n        return MathLib::add1(n)\n    }}\n}}\n"
        ),
    );
    // no fitsh.toml at all: inspection still compiles the caller
    // (`doit`, not `call` — `call` is a reserved keyword, the decl scan
    // cannot see a function named `call` at all)
    let out = p.ok(&["fn", "lib.fitsh", "doit", "--stats"]);
    // an external call lowers to a bytecode-encoded body (no IR form)
    assert!(out.contains("encoding:     bytecode"), "{out}");
    // build without [addr] answers the directed eager address check —
    // the two tools differ exactly where the law says they do
    p.fails(
        &["build", "lib.fitsh", "--target", "out2"],
        "no address for library 'MathLib'",
    );
    assert!(
        !p.dir.join("out2/release/User.code").is_file(),
        "a failed build leaves no artifacts"
    );
    // With the address the build is green (control).
    p.write("fitsh.toml", &format!("[addr]\nMathLib = \"{CADDR}\"\n"));
    p.ok(&["build", "lib.fitsh", "--target", "out3"]);
    assert!(p.dir.join("out3/release/User.code").is_file());
}

/// Single-function JSON schema: the default selection (stats + asm + lang)
/// and the explicit flags.
#[test]
fn fn_single_json_schema() {
    let p = Project::new("single");
    p.write("pool.fitsh", POOL);
    p.write("late.fi", LATE_FI);
    let out = p.ok(&["fn", "pool.fitsh", "calc", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).expect("strict JSON");
    for k in [
        "name",
        "selector",
        "encoding",
        "file",
        "lines",
        "ir_bytes",
        "code_bytes",
        "params",
        "instructions",
        "slots",
        "asm",
        "lang",
    ] {
        assert!(doc.get(k).is_some(), "fn --json missing key {k}:\n{doc}");
    }
    assert_eq!(doc["name"], "calc");
    assert_eq!(doc["file"], "pool.fitsh");
    assert!(doc["lines"].is_array(), "lines is a [from, to] pair");
    assert!(doc["lang"].is_string(), "ircode decompiles to lang");
    // an explicit single flag drops the others (stats stays off)
    let out = p.ok(&["fn", "pool.fitsh", "echo", "--json", "--asm"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(doc.get("asm").is_some(), "asm present");
    assert!(
        doc.get("code_bytes").is_none(),
        "--asm alone must not carry stats fields:\n{doc}"
    );
    // bytecode function: lang is null, asm present
    let out = p.ok(&["fn", "pool.fitsh", "echo", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(doc["lang"].is_null(), "bytecode bodies do not decompile");
    assert!(doc["asm"].is_string());
}

/// Compile both versions through the CLI with the same signature and unit
/// declarations. Compare the IR and runtime assembly as well as the text.
fn replay_source_body(p: &Project, name: &str, unit: &str, body: &str) -> String {
    let inspect = |source: &str| -> serde_json::Value {
        p.write("App.fitsh", &unit.replace("<body>", source));
        let out = p.ok(&[
            "fn",
            "App.fitsh",
            name,
            "--header-check",
            "--ir",
            "--asm",
            "--source-body",
            "--tab",
            "--json",
        ]);
        serde_json::from_str(&out).unwrap()
    };
    let first = inspect(body);
    let text = first["source_body"]
        .as_str()
        .expect("IRCode has a source body");
    let printed = p.ok(&[
        "fn",
        "App.fitsh",
        name,
        "--header-check",
        "--source-body",
        "--tab",
    ]);
    assert_eq!(printed, format!("source body:\n{text}\n\n"));
    let shown = p.ok(&["show", "App.fitsh", name, "--as", "source-body", "--tab"]);
    assert_eq!(shown, format!("== {name} ==\n{text}\n\n"));
    let json = p.ok(&[
        "show",
        "App.fitsh",
        name,
        "--as",
        "source-body",
        "--tab",
        "--json",
    ]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json).unwrap()["rendered"],
        shown
    );
    let second = inspect(text);
    for key in ["ir", "asm", "source_body"] {
        assert!(first[key].is_string(), "{key}: {first}");
        assert_eq!(
            first[key], second[key],
            "{name}: {key} after replay of {text}"
        );
    }
    text.to_owned()
}

#[test]
fn source_body_preserves_struct_operations_and_constant_origins() {
    let p = Project::new("fitir");
    let unit = r#"pragma fitsh 1.0.0
contract App {
    const FIRST = 1
    const NEXT = 1
    struct Pair { left: u64, right: u64 }
    function ircode broken() { return missing_name }
    function ircode pair(x: u64, y: u64) -> Pair { <body> }
}"#;
    let text = replay_source_body(
        &p,
        "pair",
        unit,
        "var p: Pair = Pair { left: x, right: y }
         if x > y { p.left += FIRST }
         p.right = p.left + NEXT
         return p",
    );
    assert!(
        text.contains("p: Pair = Pair { left: x, right: y }"),
        "{text}"
    );
    assert!(text.contains("\tp.left += FIRST"), "{text}");
    assert!(text.contains("p.right = p.left + NEXT"), "{text}");
    assert!(
        !text.contains("param {") && !text.contains("const "),
        "{text}"
    );
    let no_args = unit.replace("pair(x: u64, y: u64)", "pair()");
    let text = replay_source_body(&p, "pair", &no_args, "return Pair { left: 1, right: 2 }");
    assert!(text.starts_with("return Pair {"), "{text}");
    assert!(!text.contains("bytecode"), "{text}");
    let field = unit.replace(
        "ircode pair(x: u64, y: u64) -> Pair",
        "external ircode pair(p: Pair) -> u64",
    );
    let text = replay_source_body(&p, "pair", &field, "return p.left");
    assert_eq!(text, "return p.left");
}

#[test]
fn source_body_resolves_single_arguments_by_call_target() {
    let p = Project::new("fitir-call");
    p.write(
        "Ledger.fitsh",
        "contract Ledger { function external one(data) -> u8 { return 1 } }",
    );
    let unit = format!(
        "contract App {{
        library [Ledger: {CADDR}]
        function one(a, b) {{ return a + b }}
        function ircode calls() {{ <body> }}
    }}"
    );
    let text = replay_source_body(
        &p,
        "calls",
        &unit,
        "Ledger:one(tuple { 1u64, 2 }) Ledger:one(nil) return self.one(1u64, 2)",
    );
    assert!(text.contains("Ledger:one(tuple { 1u64, 2 })"), "{text}");
    assert!(text.contains("Ledger:one(nil)"), "{text}");
    assert!(text.contains("self.one(1u64, 2)"), "{text}");
    assert!(
        !text.contains("lib Ledger") && !text.contains("pop()"),
        "{text}"
    );
}

#[test]
fn source_body_keeps_explicit_preludes_and_raw_code() {
    let p = Project::new("fitir-raw");
    let unit = "contract App { function ircode f() { <body> } }";
    let text = replay_source_body(&p, "f", unit, "param { data } return data");
    assert!(text.starts_with("param { data }"), "{text}");
    let text = replay_source_body(&p, "f", unit, "bytecode { PU8 17 SQRT RET }");
    assert!(text.starts_with("bytecode { PU8 17 SQRT RET }"), "{text}");
    let untyped = unit.replace("f()", "f(data)");
    assert_eq!(
        replay_source_body(&p, "f", &untyped, "return data"),
        "return data"
    );
    p.write(
        "App.fitsh",
        "contract App {
        function bytecode raw() { POP END }
        function rv64im kern(data: bytes) -> bytes { return data }
    }",
    );
    let raw = p.ok(&["fn", "App.fitsh", "raw", "--source-body", "--json"]);
    let raw: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(raw["encoding"], "bytecode");
    assert_eq!(raw.get("source_body"), Some(&serde_json::Value::Null));
    p.fails(
        &["fn", "App.fitsh", "kern", "--source-body"],
        "rv64im kernel",
    );
    let shown = p.ok(&["show", "App.fitsh", "--as", "source-body"]);
    assert!(shown.contains("only disassembly is available"), "{shown}");
    assert!(shown.contains("rv64im kernel"), "{shown}");
}

fn legal_views(kind: &str) -> &'static [&'static str] {
    match kind {
        "source" => &["tokens", "ir", "asm", "lang", "source-body"],
        "blob" => &["hex", "raw", "asm", "map"],
        "container" | "elf" => &["header", "sections", "memory", "image", "hex"],
        "code" => &["sizes", "abi", "sourcemap", "hex", "asm"],
        other => unreachable!("unknown kind {other}"),
    }
}

/// Every artifact family in one project: a source, a bytecode blob, an IR
/// blob, an hcf1 container, an elf, and a .code. Returns (family, path)
/// pairs — two entries share the blob family.
fn build_all_artifacts(p: &Project) -> Vec<(&'static str, String)> {
    let mut arts: Vec<(&'static str, String)> = Vec::new();
    // source
    p.write("pool.fitsh", POOL);
    p.write("late.fi", LATE_FI);
    arts.push(("source", "pool.fitsh".to_string()));
    // bytecode blob: the stored body of `echo`
    let echo = function_payload(p, "pool.fitsh", "echo");
    std::fs::write(p.dir.join("echo.bc"), &echo).unwrap();
    arts.push(("blob", "echo.bc".to_string()));
    // IR blob: the stored IR of `calc` (first byte an ordinary IR opcode,
    // so the extension routes it to the IR decoder)
    let (_, json, _) = {
        let (c, o, e) = p.run(&["fn", "pool.fitsh", "calc", "--json"]);
        assert_eq!(c, Some(0), "{e}");
        (c, o, e)
    };
    let doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(doc["lang"].is_string(), "calc is ircode and decompiles");
    let compiled = vm::fitshc::compile_only_fn_at(
        "pool.fitsh",
        POOL,
        "calc",
        &[],
        &[],
        &[],
        &hacash_params::address_policy(),
    )
    .expect("calc compiles in only_fn mode");
    let sto = compiled.0.0.into_sto();
    let calc_ir = sto
        .userfuncs
        .iter()
        .find(|f| f.sign.0 == vm::calc_func_sign("calc"))
        .unwrap()
        .code_stuff
        .data
        .to_vec();
    std::fs::write(p.dir.join("calc.ir"), &calc_ir).unwrap();
    arts.push(("blob", "calc.ir".to_string()));
    // container: a native fitsh kernel packs without a rust toolchain
    p.write(
        "k.fitsh",
        "pragma fitsh 1.0.0\ncontract K {\n    function rv64im size8(data: bytes) -> bytes { var n = size(data)\nreturn n as bytes }\n}\n",
    );
    p.ok(&["image", "k.fitsh"]);
    arts.push(("container", "target/release/size8.hcf1".to_string()));
    // elf: minimal ELF64 LE with one PT_LOAD
    let mut e = vec![0u8; 64 + 56];
    e[0..4].copy_from_slice(b"\x7fELF");
    e[4] = 2;
    e[5] = 1;
    e[16..18].copy_from_slice(&2u16.to_le_bytes());
    e[18..20].copy_from_slice(&243u16.to_le_bytes());
    e[24..32].copy_from_slice(&0x1000u64.to_le_bytes());
    e[32..40].copy_from_slice(&64u64.to_le_bytes());
    e[52..54].copy_from_slice(&64u16.to_le_bytes());
    e[54..56].copy_from_slice(&56u16.to_le_bytes());
    e[56..58].copy_from_slice(&1u16.to_le_bytes());
    e[64..68].copy_from_slice(&1u32.to_le_bytes());
    e[72..80].copy_from_slice(&0x1000u64.to_le_bytes());
    e[88..96].copy_from_slice(&4u64.to_le_bytes());
    e[96..104].copy_from_slice(&4u64.to_le_bytes());
    std::fs::write(p.dir.join("mini.elf"), &e).unwrap();
    arts.push(("elf", "mini.elf".to_string()));
    // code: a buildable contract
    let code = build_code(
        p,
        "MathLib",
        "pragma fitsh 1.0.0\ncontract MathLib {\n    function add1(n: u64) -> u64 { return n + 1 }\n}\n",
        Some(&format!("[addr]\nMathLib = \"{CADDR}\"\n")),
    );
    arts.push(("code", code));
    arts
}

/// The legal view matrix: every (family × its legal view) combination
/// exits 0 (and --json variants stay strict JSON where offered).
#[test]
fn show_legal_view_matrix() {
    let p = Project::new("legal");
    let arts = build_all_artifacts(&p);
    let mut cases = 0usize;
    for (kind, file) in arts.iter() {
        for view in legal_views(kind) {
            let (code, out, err) = p.run(&["show", file, "--as", view]);
            assert_eq!(
                code,
                Some(0),
                "{kind} × {view} must be a legal view\nstderr: {err}\nstdout: {out}"
            );
            cases += 1;
        }
    }
    assert!(cases >= 27, "matrix covers all families, got {cases} cells");
    // a name selector on the code family drills into one function
    let code = arts
        .iter()
        .find(|(k, _)| *k == "code")
        .map(|(_, f)| f.clone())
        .unwrap();
    p.ok(&["show", &code, "add1", "--as", "asm"]);
    p.ok(&["show", &code, "add1", "--as", "sourcemap"]);
    // blob default view is asm; source default is lang; code default sizes
    let (c0, out, _) = p.run(&["show", "echo.bc"]);
    assert_eq!(c0, Some(0));
    assert!(
        out.contains("bytecode, ") && out.contains("local_alloc"),
        "blob default is the asm render: {out}"
    );
    let (c1, _, _) = p.run(&["show", "pool.fitsh"]);
    assert_eq!(c1, Some(0), "source default is lang");
    let (c2, out, _) = p.run(&["show", &code]);
    assert_eq!(c2, Some(0));
    assert!(
        out.contains("functions") && out.contains("selector"),
        "code default is the sizes table: {out}"
    );
}

/// The illegal view matrix: every (family × a view of another family)
/// combination is a directed error naming the legal menu — 47 cells,
/// exit 1, no panic, no partial output.
#[test]
fn show_illegal_view_matrix() {
    let p = Project::new("illegal");
    let arts = build_all_artifacts(&p);
    let all: [&str; 15] = [
        "tokens",
        "ir",
        "asm",
        "lang",
        "source-body",
        "hex",
        "raw",
        "map",
        "header",
        "sections",
        "memory",
        "image",
        "sizes",
        "abi",
        "sourcemap",
    ];
    let mut cells = 0usize;
    for (kind, file) in arts.iter() {
        for view in &all {
            if legal_views(kind).contains(view) {
                continue;
            }
            let (code, out, err) = p.run(&["show", file, "--as", view]);
            assert_eq!(
                code,
                Some(1),
                "{kind} × {view} must be rejected\nstderr: {err}\nstdout: {out}"
            );
            assert!(
                err.contains(&format!("unknown view '{view}' for this file type")),
                "{kind} × {view}: the error names the view and the menu: {err}"
            );
            assert!(
                err.contains("available views:"),
                "{kind} × {view}: the menu is listed: {err}"
            );
            cells += 1;
        }
    }
    assert!(cells >= 50, "illegal matrix has 57 cells, got {cells}");
}

#[test]
fn show_corrupted_artifacts_are_directed_errors() {
    let p = Project::new("corrupt");
    // hcf1 with a broken magic
    p.write("bad.hcf1", "XCF1-not-a-container");
    p.fails(
        &["show", "bad.hcf1", "--as", "header"],
        "calc container magic mismatch",
    );
    // elf with a broken magic (extension routes it to the elf loader)
    p.write("badmagic.elf", "not an elf at all........");
    p.fails(
        &["show", "badmagic.elf", "--as", "header"],
        "not an ELF file",
    );
    // elf with a program header table beyond EOF
    let mut e = vec![0u8; 64 + 56];
    e[0..4].copy_from_slice(b"\x7fELF");
    e[4] = 2;
    e[5] = 1;
    e[16..18].copy_from_slice(&2u16.to_le_bytes());
    e[18..20].copy_from_slice(&243u16.to_le_bytes());
    e[32..40].copy_from_slice(&99999u64.to_le_bytes()); // phoff
    e[56..58].copy_from_slice(&1u16.to_le_bytes()); // phnum
    std::fs::write(p.dir.join("badph.elf"), &e).unwrap();
    p.fails(&["show", "badph.elf", "--as", "sections"], "truncated ELF");
    // truncated .code: a valid header cut mid-function-table
    let code = build_code(
        &p,
        "MathLib",
        "pragma fitsh 1.0.0\ncontract MathLib {\n    function add1(n: u64) -> u64 { return n + 1 }\n}\n",
        Some(&format!("[addr]\nMathLib = \"{CADDR}\"\n")),
    );
    let bytes = std::fs::read(p.dir.join(&code)).unwrap();
    assert!(bytes.len() > 30, "control: the real .code is bigger");
    std::fs::write(p.dir.join("trunc.code"), &bytes[..30]).unwrap();
    p.fails(&["show", "trunc.code", "--as", "sizes"], "buffer too short");
    // garbage bytecode blob
    p.write("bad.bc", "garbage!!!\n");
    p.fails(&["show", "bad.bc", "--as", "asm"], "truncated");
    // empty blob: the hex view is legal and says so (0 bytes is data, too)
    p.write("empty.bc", "");
    let out = p.ok(&["show", "empty.bc", "--as", "hex"]);
    assert!(
        out.contains("0 bytes"),
        "an empty blob still renders: {out}"
    );
    // .ir extension with a non-IR payload: the IR decoder answers
    p.write("bad.ir", "\u{f1}garbage");
    p.fails(&["show", "bad.ir", "--as", "asm"], "IR conversion");
    // a missing file is directed, and a name on a code family that does
    // not carry it
    p.fails(&["show", "nosuch.fitsh", "--as", "asm"], "no such file");
    p.fails(
        &["show", &code, "nosuch", "--as", "asm"],
        "not in this contract",
    );
}

/// Flag contracts: `--map` belongs to fn, unknown flags are rejected per
/// subcommand, `--raw`/`--asm` are the --as shorthands.
#[test]
fn show_flag_contracts() {
    let p = Project::new("flags");
    p.write("pool.fitsh", POOL);
    p.fails(
        &["show", "pool.fitsh", "--map"],
        "--map is a flag of `fitshc fn`; `show` uses `--as map`",
    );
    p.fails(
        &["show", "pool.fitsh", "--bogus"],
        "unknown flag '--bogus' for `show`",
    );
    // --raw / --asm shorthands match --as (on a blob, where raw is legal)
    let echo = function_payload(&p, "pool.fitsh", "echo");
    std::fs::write(p.dir.join("echo.bc"), &echo).unwrap();
    let (_, long, _) = {
        let (c, o, e) = p.run(&["show", "echo.bc", "--as", "raw"]);
        assert_eq!(c, Some(0), "{e}");
        (c, o, e)
    };
    let (_, short, _) = {
        let (c, o, e) = p.run(&["show", "echo.bc", "--raw"]);
        assert_eq!(c, Some(0), "{e}");
        (c, o, e)
    };
    assert_eq!(long, short, "--raw is exactly --as raw");
    // at most one name
    p.fails(
        &["show", "pool.fitsh", "a", "b"],
        "`show` takes at most one <name>",
    );
    // fn: --tab renders tab-indented lang for both tools
    let out = p.ok(&["fn", "pool.fitsh", "calc", "--lang", "--tab"]);
    assert!(out.contains("\treturn t - 100"), "{out}");
    let json = p.ok(&["fn", "pool.fitsh", "calc", "--lang", "--json", "--tab"]);
    let doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        out,
        format!("decompiled:\n{}\n\n", doc["lang"].as_str().unwrap())
    );
    assert!(doc.get("source_body").is_none());
}
