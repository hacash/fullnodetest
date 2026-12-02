//! T5 inspection tools: `fitshc fn` / `fitshc show` / `fitshc fmt`.
//!
//! Covers the PLAN acceptance list:
//! - golden files for every view (tests/fixtures/inspect/, FITSHC_BLESS=1
//!   rewrites them)
//! - a contract with an error elsewhere still inspects a single function
//! - `fmt` is idempotent and `--check` exits 0 clean / 1 dirty
//! - disassemble → assemble reproduces the bytes (bytecode and IR)
//! - decompile → recompile is byte-identical (the format_ircode_to_lang
//!   fixed-point facility)
//! - `fn --all --json` is byte-stable across runs
//!
//! No rust toolchain is involved (no external rv64im kernels), so these run
//! in every default `cargo test` invocation.

use std::path::{Path, PathBuf};
use std::process::Command;

use vm::IRNode as _;
use vm::lang::Tokenizer;
use vm::lang::asm::{
    AsmFormat, assemble_bytecode_as, decode_bytecode, disassemble_bytecode_asm,
    disassemble_ircode_asm,
};

/// A readable CONTRACT-type address for inherit/library lines.
const CADDR: &str = "Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9";

/// The demo contract: an ircode function (decompilable), a bytecode
/// function, an untyped-parameter function, and a *broken* one — `fn` must
/// still inspect the others.
const POOL: &str = r#"pragma fitsh 1.0.0
contract Pool {
    const BASE = 10
    function ircode calc(a: u64, b: u64) -> u64 {
        var t = a * b
        if t > 100 { return t - 100 }
        return t + BASE
    }
    function external echo(x: bytes) -> bytes { return x }
    function pair(a, b) { }
    function broken(q: u64) -> u64 { return missing_var }
}
"#;

/// A split contract: `ping` lives in a sibling .fi, `other` is bodyless
/// without a file (unfinished — must not block inspecting `ping`).
const SPLIT_ENTRY: &str = "pragma fitsh 1.0.0\ncontract Split {\n    function ping(a: u64) -> u64\n    function other(b: u64) -> u64\n}\n";
const PING_FI: &str = "function ping(a: u64) -> u64 {\n    return a + 1\n}\n";

/// Ugly-but-valid source for `fmt`: bad indentation, crowded spacing,
/// comments, blank-line runs, an address literal and a bytes literal.
const UGLY: &str = "pragma   fitsh 1.0.0\n\n\n\ncontract   Ugly {\n        define  double($x,$out){\nvar t=$x+$x\nvar   $out=t\n}\n    const ADDR = Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9\n        function ircode   ping( a : u64 )->u64{  // trailing comment\n        var t=a+a   /* inline block */\n        macro double(a,out)\n            return out\n    }\n  function ext2(y:bytes)->bytes{return \"ok\"}\n}\n";

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(tag: &str) -> Project {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-inspect-{tag}-{}-{}",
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

    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("run fitshc");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn run_code(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("run fitshc");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inspect")
}

/// Compare against the golden file (or rewrite it under FITSHC_BLESS=1).
fn check_golden(name: &str, actual: &str) {
    let path = golden_dir().join(name);
    if std::env::var("FITSHC_BLESS").is_ok() {
        std::fs::create_dir_all(golden_dir()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expect = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!("golden '{name}' is missing or unreadable ({e}); regenerate with FITSHC_BLESS=1")
    });
    assert_eq!(expect, actual, "golden '{name}' mismatch");
}

/// Byte payload of one function of a compiled contract (by name), for the
/// blob views: the CLI builds the contract, the test lifts the stored code.
fn function_payload(project: &Project, entry: &str, name: &str) -> Vec<u8> {
    let (_, out, _) = project.run(&["fn", entry, name, "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    // The `asm` section disassembles the *runtime* stream; rebuild the exact
    // bytes through the same path the CLI uses.
    let asm = doc["asm"].as_str().unwrap();
    assemble_bytecode_as(asm, AsmFormat::Asm).expect("re-assemble the golden disassembly")
}

// ---------------- golden views ----------------

#[test]
fn golden_fn_views() {
    let p = Project::new("fn");
    p.write("pool.fitsh", POOL);
    let cases = [
        (
            "fn_stats.golden",
            vec!["fn", "pool.fitsh", "calc", "--stats"],
        ),
        ("fn_asm.golden", vec!["fn", "pool.fitsh", "calc", "--asm"]),
        ("fn_raw.golden", vec!["fn", "pool.fitsh", "calc", "--raw"]),
        ("fn_lang.golden", vec!["fn", "pool.fitsh", "calc", "--lang"]),
        ("fn_ir.golden", vec!["fn", "pool.fitsh", "calc", "--ir"]),
        ("fn_map.golden", vec!["fn", "pool.fitsh", "calc", "--map"]),
        (
            "fn_bytecode.golden",
            vec!["fn", "pool.fitsh", "echo", "--stats", "--asm", "--lang"],
        ),
        (
            "fn_untyped.golden",
            vec!["fn", "pool.fitsh", "pair", "--stats"],
        ),
    ];
    for (golden, args) in cases {
        let (ok, out, err) = p.run(&args);
        assert!(ok, "{args:?}: {err}");
        check_golden(golden, &out);
    }
}

#[test]
fn golden_fn_all_json() {
    let p = Project::new("all");
    p.write("pool.fitsh", POOL);
    let (ok, out, err) = p.run(&["fn", "pool.fitsh", "--all", "--json"]);
    assert!(ok, "{err}");
    check_golden("fn_all_json.golden", &out);
    // parse-level sanity: the broken function reports its own error only
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let funcs = doc["functions"].as_array().unwrap();
    assert_eq!(funcs.len(), 4);
    let status = |n: &str| {
        funcs.iter().find(|f| f["name"] == n).unwrap()["status"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(status("calc"), "ok");
    assert_eq!(status("echo"), "ok");
    assert_eq!(status("pair"), "ok");
    assert_eq!(status("broken"), "error");
}

#[test]
fn fn_all_json_is_byte_stable_across_runs() {
    let p = Project::new("stable");
    p.write("pool.fitsh", POOL);
    let (ok1, out1, _) = p.run(&["fn", "pool.fitsh", "--all", "--json"]);
    let (ok2, out2, _) = p.run(&["fn", "pool.fitsh", "--all", "--json"]);
    assert!(ok1 && ok2);
    assert_eq!(out1, out2, "two runs must be byte-identical");
    assert!(!out1.is_empty());
}

#[test]
fn golden_show_source_views() {
    let p = Project::new("show-src");
    p.write("pool.fitsh", POOL);
    for (golden, args) in [
        (
            "show_tokens.golden",
            vec!["show", "pool.fitsh", "--as", "tokens"],
        ),
        ("show_asm.golden", vec!["show", "pool.fitsh", "--as", "asm"]),
        (
            "show_lang.golden",
            vec!["show", "pool.fitsh", "calc", "--as", "lang"],
        ),
        (
            "show_ir.golden",
            vec!["show", "pool.fitsh", "calc", "--as", "ir"],
        ),
        ("show_lang_default.golden", vec!["show", "pool.fitsh"]),
    ] {
        let (ok, out, err) = p.run(&args);
        assert!(ok, "{args:?}: {err}");
        check_golden(golden, &out);
    }
    // unknown view reports the menu and exits 1
    let (code, _, err) = p.run_code(&["show", "pool.fitsh", "--as", "bogus"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("available views"), "{err}");
}

#[test]
fn golden_show_blob_views() {
    let p = Project::new("show-blob");
    p.write("pool.fitsh", POOL);
    // bytecode blob: the stored body of `echo`
    let echo = function_payload(&p, "pool.fitsh", "echo");
    std::fs::write(p.dir.join("echo.bc"), &echo).unwrap();
    // IR blob: the stored IR of `calc` (raw stored payload; its first byte
    // is an ordinary opcode, so the .ir extension routes it)
    let (_, json, _) = p.run(&["fn", "pool.fitsh", "calc", "--json"]);
    let doc: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(doc["lang"].is_string(), "calc is ircode and decompiles");
    let ir = vm::fitshc::compile_only_fn_at("pool.fitsh", POOL, "calc", &[], &[], &[]).unwrap();
    let sto = ir.0.0.into_sto();
    let calc_ir = sto
        .userfuncs
        .iter()
        .find(|f| f.sign.0 == vm::calc_func_sign("calc"))
        .unwrap()
        .code_stuff
        .data
        .to_vec();
    std::fs::write(p.dir.join("calc.ir"), &calc_ir).unwrap();

    for (golden, args) in [
        ("blob_asm.golden", vec!["show", "echo.bc", "--as", "asm"]),
        ("blob_raw.golden", vec!["show", "echo.bc", "--as", "raw"]),
        ("blob_map.golden", vec!["show", "echo.bc", "--as", "map"]),
        ("blob_hex.golden", vec!["show", "echo.bc", "--as", "hex"]),
        (
            "blob_hex_offsets.golden",
            vec!["show", "echo.bc", "--as", "hex", "--offsets"],
        ),
        ("blob_ir_asm.golden", vec!["show", "calc.ir", "--as", "asm"]),
        ("blob_default.golden", vec!["show", "echo.bc"]),
    ] {
        let (ok, out, err) = p.run(&args);
        assert!(ok, "{args:?}: {err}");
        check_golden(golden, &out);
    }
}

#[test]
fn golden_show_code_views() {
    let p = Project::new("show-code");
    // A buildable variant of the demo (no `broken`) plus a header library
    // so the ABI lists it (and T3 checks stay quiet).
    p.write(
        "MathLib.fitsh",
        "pragma fitsh 1.0.0\ncontract MathLib {\n    function echo(x: bytes) -> bytes { return x }\n}\n",
    );
    p.write(
        "lib.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Pool {{\n    const BASE = 10\n    library [MathLib]\n    function ircode calc(a: u64, b: u64) -> u64 {{\n        var t = a * b\n        if t > 100 {{ return t - 100 }}\n        return t + BASE\n    }}\n    function external echo(x: bytes) -> bytes {{ return x }}\n    function pair(a, b) {{ }}\n}}\n"
        ),
    );
    p.write("fitsh.toml", &format!("[addr]\nMathLib = \"{CADDR}\"\n"));
    // BTP WP4 sync: --target <dir>; artifacts land as <target>/release/<unit>.*
    let (ok, out, err) = p.run(&["build", "lib.fitsh", "--target", "out"]);
    assert!(ok, "build: {out}{err}");
    let code_path = "out/release/Pool.code";
    for (golden, args) in [
        (
            "code_sizes.golden",
            vec!["show", code_path, "--as", "sizes"],
        ),
        ("code_abi.golden", vec!["show", code_path, "--as", "abi"]),
        (
            "code_sourcemap.golden",
            vec!["show", code_path, "--as", "sourcemap"],
        ),
        (
            "code_asm_calc.golden",
            vec!["show", code_path, "calc", "--as", "asm"],
        ),
        (
            "code_sizes_json.golden",
            vec!["show", code_path, "--as", "sizes", "--json"],
        ),
    ] {
        let (ok, out, err) = p.run(&args);
        assert!(ok, "{args:?}: {err}");
        check_golden(golden, &out);
    }
    // a function name the .code does not carry
    let (code, _, err) = p.run_code(&["show", code_path, "nosuch", "--as", "asm"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("not in this contract"), "{err}");
}

#[test]
fn golden_show_container_views() {
    let p = Project::new("show-hcf1");
    // a native fitsh kernel body packs without any rust toolchain
    p.write(
        "k.fitsh",
        "pragma fitsh 1.0.0\ncontract K {\n    function rv64im size8(data: bytes) -> bytes { var n = size(data)\nreturn n as bytes }\n}\n",
    );
    let (ok, out, err) = p.run(&["image", "k.fitsh"]);
    assert!(ok, "image: {out}{err}");
    // BTP WP4 sync: the default -o for image is <target>/release/<name>.hcf1
    // (name = the kernel body's function name for a fitsh-body source)
    let hcf1_path = "target/release/size8.hcf1";
    for (golden, args) in [
        (
            "hcf1_header.golden",
            vec!["show", hcf1_path, "--as", "header"],
        ),
        (
            "hcf1_sections.golden",
            vec!["show", hcf1_path, "--as", "sections"],
        ),
        (
            "hcf1_memory.golden",
            vec!["show", hcf1_path, "--as", "memory"],
        ),
        ("hcf1_default.golden", vec!["show", hcf1_path]),
    ] {
        let (ok, out, err) = p.run(&args);
        assert!(ok, "{args:?}: {err}");
        check_golden(golden, &out);
    }
    // fn on the rv64im kernel: signature-only, points at the container view
    let (code, _, err) = p.run_code(&["fn", "k.fitsh", "size8"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("rv64im kernel"), "{err}");
    // and the --all table marks it
    let (ok, out, _) = p.run(&["fn", "k.fitsh", "--all", "--json"]);
    assert!(ok);
    assert!(out.contains("\"status\": \"rv64im\""), "{out}");
}

#[test]
fn golden_show_elf_header_view() {
    let p = Project::new("show-elf");
    // A minimal ELF64 LE header with one PT_LOAD at 0x1000.
    let mut e = vec![0u8; 64 + 56];
    e[0..4].copy_from_slice(b"\x7fELF");
    e[4] = 2; // ELF64
    e[5] = 1; // LE
    e[16..18].copy_from_slice(&2u16.to_le_bytes()); // EXEC
    e[18..20].copy_from_slice(&243u16.to_le_bytes()); // RISC-V
    e[24..32].copy_from_slice(&0x1000u64.to_le_bytes()); // entry
    e[32..40].copy_from_slice(&64u64.to_le_bytes()); // phoff
    e[52..54].copy_from_slice(&64u16.to_le_bytes()); // ehsize
    e[54..56].copy_from_slice(&56u16.to_le_bytes()); // phentsize
    e[56..58].copy_from_slice(&1u16.to_le_bytes()); // phnum
    e[64..68].copy_from_slice(&1u32.to_le_bytes()); // PT_LOAD
    e[72..80].copy_from_slice(&0x1000u64.to_le_bytes()); // vaddr
    e[80..88].copy_from_slice(&0u64.to_le_bytes()); // paddr
    e[88..96].copy_from_slice(&4u64.to_le_bytes()); // filesz
    e[96..104].copy_from_slice(&4u64.to_le_bytes()); // memsz
    std::fs::write(p.dir.join("mini.elf"), &e).unwrap();
    for (golden, args) in [
        (
            "elf_header.golden",
            vec!["show", "mini.elf", "--as", "header"],
        ),
        (
            "elf_memory.golden",
            vec!["show", "mini.elf", "--as", "memory"],
        ),
        (
            "elf_sections.golden",
            vec!["show", "mini.elf", "--as", "sections"],
        ),
    ] {
        let (ok, out, err) = p.run(&args);
        assert!(ok, "{args:?}: {err}");
        check_golden(golden, &out);
    }
}

// ---------------- errors elsewhere ----------------

#[test]
fn fn_inspects_a_function_despite_errors_elsewhere() {
    let p = Project::new("errors");
    p.write("pool.fitsh", POOL);
    // calc is fully inspectable while `broken` does not compile
    for name in ["calc", "echo", "pair"] {
        let (ok, out, err) = p.run(&["fn", "pool.fitsh", name, "--stats"]);
        assert!(ok, "{name}: {err}");
        assert!(out.contains("encoding:"), "{name}: {out}");
    }
    // the broken function's own error surfaces with its position
    let (code, _, err) = p.run_code(&["fn", "pool.fitsh", "broken", "--stats"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("missing_var"), "{err}");
    assert!(err.contains("pool.fitsh:11:"), "{err}");
    // unknown name lists the declared functions
    let (code, _, err) = p.run_code(&["fn", "pool.fitsh", "nosuch"]);
    assert_eq!(code, Some(1));
    assert!(
        err.contains("declared functions: calc, echo, pair, broken"),
        "{err}"
    );
}

#[test]
fn fn_target_in_fi_body_file() {
    let p = Project::new("fi");
    p.write("split.fitsh", SPLIT_ENTRY);
    p.write("ping.fi", PING_FI);
    // the target's body file is mandatory and found
    let (ok, out, err) = p.run(&["fn", "split.fitsh", "ping", "--stats"]);
    assert!(ok, "{err}");
    assert!(out.contains("function ping(a: u64) -> u64"), "{out}");
    assert!(out.contains("lines:        3-3"), "{out}");
    // a .fi file is directly inspectable too (wrapped in a shell contract)
    let (ok, out, err) = p.run(&["fn", "ping.fi", "ping", "--stats"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("lines:        1-3"),
        "{out}: .fi lines are file-local"
    );
    // `other` has no body file: that is only fatal for `other` itself
    let (code, _, err) = p.run_code(&["fn", "split.fitsh", "other", "--stats"]);
    assert_eq!(code, Some(1));
    assert!(
        err.contains("no body file found for function 'other'"),
        "{err}"
    );
    // --body override supplies it
    p.write("other.fi", "function other(b: u64) -> u64 { return b }\n");
    let (ok, out, err) = p.run(&[
        "fn",
        "split.fitsh",
        "other",
        "--stats",
        "--body",
        "other=other.fi",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("encoding:"), "{out}");
}

#[test]
fn fn_broken_header_degrades_to_a_warning() {
    let p = Project::new("hdr");
    let entry = POOL.replace(
        "    const BASE = 10\n",
        &format!("    const BASE = 10\n    library [MathLib]\n"),
    );
    p.write("pool.fitsh", &entry);
    p.write("fitsh.toml", &format!("[addr]\nMathLib = \"{CADDR}\"\n"));
    p.write(
        "MathLib.fitsh",
        "pragma fitsh 1.0.0\ncontract MathLib {\n    function echo(x: bytes) -> bytes { return x }\n    function echo(y: bytes) -> bytes { return y }\n}\n",
    );
    // the header itself is broken (duplicate function) — under the opt-in
    // switch (golden T7 C2: header loading is `--header-check`, default off)
    // inspection warns on stderr but still compiles the target; the default
    // run never loads the header at all.
    let (ok, out, err) = p.run(&["fn", "pool.fitsh", "calc", "--stats"]);
    assert!(ok, "{err}");
    assert!(out.contains("encoding:"), "{out}");
    assert!(!err.contains("Warning: header"), "{err}");
    let (ok, out, err) = p.run(&["fn", "pool.fitsh", "calc", "--stats", "--header-check"]);
    assert!(ok, "{err}");
    assert!(out.contains("encoding:"), "{out}");
    assert!(err.contains("Warning: header"), "{err}");
}

#[test]
fn fn_and_show_accept_the_tab_indent_option() {
    let p = Project::new("tabs");
    p.write("pool.fitsh", POOL);
    let (ok, out, err) = p.run(&["fn", "pool.fitsh", "calc", "--lang", "--tab"]);
    assert!(ok, "{err}");
    assert!(out.contains("\treturn t - 100"), "{out}");
    let (ok, out, err) = p.run(&["show", "pool.fitsh", "calc", "--as", "lang", "--tab"]);
    assert!(ok, "{err}");
    assert!(out.contains("\treturn t - 100"), "{out}");
}

// ---------------- round trips ----------------

#[test]
fn disassemble_assemble_round_trip_is_byte_identical() {
    let p = Project::new("rt");
    p.write("pool.fitsh", POOL);
    for name in ["calc", "echo", "pair"] {
        let payload = function_payload(&p, "pool.fitsh", name);
        let asm = disassemble_bytecode_asm(&payload).unwrap();
        let back = assemble_bytecode_as(&asm, AsmFormat::Asm).unwrap();
        assert_eq!(back, payload, "{name}: asm round trip");
        // decoded stream agrees with the CLI instruction count
        let (_, json, _) = p.run(&["fn", "pool.fitsh", name, "--json"]);
        let doc: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            doc["instructions"].as_u64().unwrap() as usize,
            decode_bytecode(&payload).unwrap().len(),
            "{name}: instruction count"
        );
    }
    // IR form of the ircode function
    let (out, _, _) =
        vm::fitshc::compile_only_fn_at("pool.fitsh", POOL, "calc", &[], &[], &[]).unwrap();
    let sto = out.0.into_sto();
    let ir = sto
        .userfuncs
        .iter()
        .find(|f| f.sign.0 == vm::calc_func_sign("calc"))
        .unwrap()
        .code_stuff
        .data
        .to_vec();
    let text = disassemble_ircode_asm(&ir).unwrap();
    let back = vm::lang::asm::assemble_ircode_as(&text, vm::lang::asm::AsmFormat::Asm).unwrap();
    assert_eq!(back, ir, "ir round trip");
}

#[test]
fn decompile_recompile_is_byte_identical() {
    // The format_ircode_to_lang fixed point (same facility as
    // compile_body_tests): decompile → recompile must converge to identical
    // IR bytes for the ircode function.
    let (out, _, _) =
        vm::fitshc::compile_only_fn_at("pool.fitsh", POOL, "calc", &[], &[], &[]).unwrap();
    let smaps = out.1;
    let sto = out.0.into_sto();
    let func = sto
        .userfuncs
        .iter()
        .find(|f| f.sign.0 == vm::calc_func_sign("calc"))
        .unwrap();
    assert_eq!(
        func.code_stuff.parse_conf().unwrap().code_type(),
        vm::CodeType::IRNode
    );
    let mut ircodes = func.code_stuff.data.to_vec();
    let mut smap = smaps
        .iter()
        .find(|(n, _)| n == "calc")
        .map(|(_, m)| m.clone())
        .unwrap_or_default();
    let mut converged = false;
    for _ in 0..3 {
        let text = vm::lang::format_ircode_to_lang(&ircodes, Some(&smap)).unwrap();
        // the decompiled text is self-contained (param { .. } prelude), so
        // recompile without re-injecting args
        let tokens = Tokenizer::new(text.as_bytes()).parse().unwrap();
        let (irnodes, _, next_smap) =
            vm::fitshc::compile_body(tokens, vec![], &[], &[], true).unwrap();
        let next_ir = vm::ir::drop_irblock_wrap(irnodes.serialize().unwrap()).unwrap();
        if next_ir == ircodes {
            converged = true;
            break;
        }
        ircodes = next_ir;
        smap = next_smap;
    }
    assert!(converged, "decompile/recompile did not converge");
}

// ---------------- fmt ----------------

#[test]
fn golden_fmt_output_and_idempotence() {
    let p = Project::new("fmt");
    p.write("ugly.fitsh", UGLY);
    // check first: needs formatting → exit 1
    let (code, out, _) = p.run_code(&["fmt", "ugly.fitsh", "--check"]);
    assert_eq!(code, Some(1), "dirty --check must exit 1: {out}");
    assert!(out.contains("needs formatting"), "{out}");
    // format (writes the file), golden the result
    let (ok, out, err) = p.run(&["fmt", "ugly.fitsh"]);
    assert!(ok, "{err}");
    assert!(out.contains("formatted ugly.fitsh"), "{out}");
    let formatted = std::fs::read_to_string(p.dir.join("ugly.fitsh")).unwrap();
    check_golden("fmt_formatted.golden", &formatted);
    // second format is a no-op (idempotent) and --check now exits 0
    let (ok, out, err) = p.run(&["fmt", "ugly.fitsh"]);
    assert!(ok, "{err}");
    assert!(out.contains("already formatted"), "{out}");
    let again = std::fs::read_to_string(p.dir.join("ugly.fitsh")).unwrap();
    assert_eq!(again, formatted, "fmt must be idempotent");
    let (code, out, _) = p.run_code(&["fmt", "ugly.fitsh", "--check"]);
    assert_eq!(code, Some(0), "clean --check must exit 0: {out}");
    // the formatted output still compiles (fn inspects it fine)
    let (ok, out, err) = p.run(&["fn", "ugly.fitsh", "ping", "--stats"]);
    assert!(ok, "formatted source must still compile: {err}");
    assert!(out.contains("encoding:     ircode"), "{out}");
}

#[test]
fn fmt_tab_option_and_fi_files() {
    let p = Project::new("fmt2");
    p.write("ugly.fitsh", UGLY);
    let (ok, _, err) = p.run(&["fmt", "ugly.fitsh", "--tab"]);
    assert!(ok, "{err}");
    let tabbed = std::fs::read_to_string(p.dir.join("ugly.fitsh")).unwrap();
    assert!(tabbed.contains("\tfunction ircode ping"), "{tabbed}");
    // idempotent under --tab too
    let (ok, _, _) = p.run(&["fmt", "ugly.fitsh", "--tab"]);
    assert!(ok);
    assert_eq!(
        std::fs::read_to_string(p.dir.join("ugly.fitsh")).unwrap(),
        tabbed
    );
    // .fi files format as well
    p.write(
        "ping.fi",
        "function   ping( a: u64 )->u64{\n        return a\n}\n",
    );
    let (ok, _, err) = p.run(&["fmt", "ping.fi"]);
    assert!(ok, "{err}");
    let fi = std::fs::read_to_string(p.dir.join("ping.fi")).unwrap();
    check_golden("fmt_fi.golden", &fi);
}

#[test]
fn fmt_preserves_comments_and_literals_verbatim() {
    let p = Project::new("fmt3");
    let src = "pragma fitsh 1.0.0\n/* header\n   lines */\ncontract C {\n    function f() { } // keep me\n}\n";
    p.write("c.fitsh", src);
    let (ok, _, err) = p.run(&["fmt", "c.fitsh"]);
    assert!(ok, "{err}");
    let out = std::fs::read_to_string(p.dir.join("c.fitsh")).unwrap();
    assert!(
        out.contains("/* header\n   lines */"),
        "block comment verbatim: {out}"
    );
    assert!(out.contains("// keep me"), "line comment verbatim: {out}");
}
