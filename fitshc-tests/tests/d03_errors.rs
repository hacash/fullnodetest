//! Diagnostics for invalid input at command boundaries.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fitshc"));
    cmd.args(["--address-policy", "35:0:1:5"]);
    cmd
}

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("d03-{}-{}", tag, std::process::id()));
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(dir: &PathBuf, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    fs::write(&p, body).unwrap();
    p
}

#[test]
fn compile_error_goes_to_stderr_with_prefix_and_exit_1() {
    let dir = tmp_dir("stderr");
    let src = "pragma fitsh 1.0.0\ncontract D {\n    function external f(x: bytes) -> bytes { return x }\n";
    let f = write(&dir, "broken.fitsh", src);
    let out = bin().arg("build").arg(&f).output().expect("spawn fitshc");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_ne!(out.status.code(), Some(0), "must exit nonzero");
    assert!(
        stderr.starts_with("fitshc: "),
        "stderr must carry the fitshc: prefix, got: {stderr:?}"
    );
    assert!(
        !stderr.contains("Error: "),
        "old prefix must be gone: {stderr:?}"
    );
    assert!(
        !stdout.contains("fitshc: "),
        "error text must not leak to stdout: {stdout:?}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn success_path_still_prints_to_stdout() {
    let dir = tmp_dir("okpath");
    let src = "pragma fitsh 1.0.0\ncontract D {\n    function external f(x: bytes) -> bytes { return x }\n}\n";
    let f = write(&dir, "ok.fitsh", src);
    let out = bin().arg("build").arg(&f).output().expect("spawn fitshc");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert!(stdout.contains("Generated:"), "{stdout}");
    assert!(!stderr.contains("fitshc: "), "{stderr}");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn unsupported_kernel_type_is_not_debug() {
    let dir = tmp_dir("kerneltype");
    let f = write(&dir, "kernel.ktxt", "not a kernel");
    let out = bin().arg("run").arg(&f).output().expect("spawn fitshc");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_ne!(out.status.code(), Some(0));
    assert!(
        stderr.contains("unsupported kernel type '.ktxt'"),
        "{stderr:?}"
    );
    assert!(!stderr.contains("Some("), "Debug leak: {stderr:?}");
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn unknown_flag_names_flag_and_help() {
    let dir = tmp_dir("flag");
    let f = write(
        &dir,
        "ok.fitsh",
        "pragma fitsh 1.0.0\ncontract D {\n    function external f(x: bytes) -> bytes { return x }\n}\n",
    );
    let out = bin()
        .arg("build")
        .arg(&f)
        .arg("--turbo")
        .output()
        .expect("spawn fitshc");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_ne!(out.status.code(), Some(0));
    assert!(
        stderr.contains("unknown flag '--turbo'") && stderr.contains("--help"),
        "{stderr:?}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn run_reports_arithmetic_fault_exit_code_90() {
    let dir = tmp_dir("exit90");
    let f = write(
        &dir,
        "ovf.fitsh",
        "pragma fitsh 1.0.0\ncontract D {\n    function rv64im k() -> bytes {\n        var z = 0u64\n        var a = z - 1u64\n        return a as bytes\n    }\n}\n",
    );
    let out = bin().arg("run").arg(&f).output().expect("spawn fitshc");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_ne!(out.status.code(), Some(0));
    assert!(
        stderr.contains("arithmetic fault") && stderr.contains("90"),
        "exit code 90 must be decoded, got: {stderr:?}"
    );
    assert!(
        !stderr.contains(": Trap") && !stderr.contains("Trap\n") && !stderr.ends_with("Trap"),
        "bare Debug `Trap` must be gone: {stderr:?}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn run_reports_cast_failure_exit_code_71() {
    let dir = tmp_dir("exit71");
    let f = write(
        &dir,
        "cast.fitsh",
        "pragma fitsh 1.0.0\ncontract D {\n    function rv64im k(data: bytes) -> bytes {\n        var a = (size(data) + 300u64) as u8\n        return a as bytes\n    }\n}\n",
    );
    let out = bin()
        .arg("run")
        .arg(&f)
        .arg("--input")
        .arg("aa")
        .output()
        .expect("spawn fitshc");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_ne!(out.status.code(), Some(0));
    assert!(
        stderr.contains("cast failure") && stderr.contains("71"),
        "exit code 71 must be decoded, got: {stderr:?}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn cycles_flag_reports_expected_format() {
    let dir = tmp_dir("cycles");
    let f = write(
        &dir,
        "k.fitsh",
        "pragma fitsh 1.0.0\ncontract D {\n    function rv64im k() -> bytes { return 0x00 }\n}\n",
    );
    let out = bin()
        .arg("run")
        .arg(&f)
        .arg("--cycles")
        .arg("abc")
        .output()
        .expect("spawn fitshc");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_ne!(out.status.code(), Some(0));
    assert!(
        stderr.contains("--cycles") && stderr.contains("integer") && stderr.contains("'abc'"),
        "must name the flag, the expectation and the offending value: {stderr:?}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn input_flag_reports_hex_expectation() {
    let dir = tmp_dir("input");
    let f = write(
        &dir,
        "k.fitsh",
        "pragma fitsh 1.0.0\ncontract D {\n    function rv64im k(data: bytes) -> bytes { return data }\n}\n",
    );
    let out = bin()
        .arg("run")
        .arg(&f)
        .arg("--input")
        .arg("zz")
        .output()
        .expect("spawn fitshc");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_ne!(out.status.code(), Some(0));
    assert!(
        stderr.contains("--input") && stderr.contains("hex") && stderr.contains("'zz'"),
        "must name flag, expectation and value: {stderr:?}"
    );
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_file_arguments_point_at_help() {
    for sub in ["pack", "run"] {
        let out = bin().arg(sub).output().expect("spawn fitshc");
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        assert_ne!(out.status.code(), Some(0));
        assert!(
            stderr.contains("requires a") && stderr.contains("(try --help)"),
            "{sub}: {stderr:?}"
        );
    }
}
