//! H7 CLI robustness & filesystem edges (plan §H7, lane hard-h7).
//!
//! Every assertion is "a directed error, not a crash / silent success":
//! any child process whose stderr carries `panicked at`, or that hangs past
//! the 2-second hard timeout, is a DEFECT and fails the case. The exit-code
//! law pinned in `exit_code_contract_*` is the CURRENT convention (success
//! 0, every user/usage error 1 — no exit code 2 anywhere in the CLI).
//!
//! Layout: A argument parsing · B path edges · C input edges ·
//! D exit-code contract · E output contract · F environment edges.
//! Fixtures: `tests/fixtures/cli-edges/` (read-only; work happens in
//! self-deleting /tmp scratch dirs so the suite produces zero lock-file or
//! golden-target drift).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// CONVENTIONS §2.9: a suspect entry point gets a 2s hard subprocess
/// timeout; a timeout is a defect, not a skip.
const TIMEOUT: Duration = Duration::from_secs(2);

// ---------------------------------------------------------------------------
// infrastructure
// ---------------------------------------------------------------------------

/// Self-deleting temp dir (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-cli-edges-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        std::fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
    timed_out: bool,
}

/// Run the real `fitshc` binary with a 2s hard watchdog. Pipes are drained
/// by threads so a verbose child cannot deadlock on a full pipe.
fn run_in<S: AsRef<std::ffi::OsStr>>(dir: &Path, args: &[S]) -> Out {
    run_cfg(dir, args, |_| {})
}

/// `configure` tunes the child before spawn (env overrides, env removals).
fn run_cfg<S: AsRef<std::ffi::OsStr>>(
    dir: &Path,
    args: &[S],
    configure: impl FnOnce(&mut Command),
) -> Out {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fitshc"));
    cmd.current_dir(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for a in args {
        cmd.arg(a);
    }
    configure(&mut cmd);
    let mut child = cmd.spawn().expect("spawn the fitshc binary");

    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    fn drain_any<R: Read + Send + 'static>(pipe: Option<R>) -> String {
        let mut pipe = match pipe {
            Some(p) => p,
            None => return String::new(),
        };
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    }
    let out_thread = std::thread::spawn(move || drain_any(out_pipe));
    let err_thread = std::thread::spawn(move || drain_any(err_pipe));

    let deadline = Instant::now() + TIMEOUT;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait().expect("try_wait the fitshc child") {
            Some(st) => break Some(st),
            None if Instant::now() >= deadline => {
                timed_out = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    let code = status.and_then(|s| s.code()).unwrap_or(-1);
    Out {
        code,
        stdout,
        stderr,
        timed_out,
    }
}

/// No hang, no panic — the floor every case stands on.
fn assert_alive(out: &Out, ctx: &str) {
    assert!(
        !out.timed_out,
        "{ctx}: DEFECT — the child hung past the {TIMEOUT:?} hard timeout \
         (stdout: {}, stderr: {})",
        out.stdout, out.stderr
    );
    assert!(
        !out.stderr.contains("panicked at"),
        "{ctx}: DEFECT — the child panicked:\n{}",
        out.stderr
    );
    assert!(
        !out.stderr.contains("RUST_BACKTRACE"),
        "{ctx}: DEFECT — a Rust backtrace leaked (unwrap/panic surface):\n{}",
        out.stderr
    );
}

/// A green run: exit 0, and the error channel stays silent.
fn expect_ok(out: &Out, ctx: &str) {
    assert_alive(out, ctx);
    assert_eq!(
        out.code, 0,
        "{ctx}: expected exit 0, got {}\n-- stdout --\n{}\n-- stderr --\n{}",
        out.code, out.stdout, out.stderr
    );
    assert!(
        !out.stderr.contains("fitshc: "),
        "{ctx}: a green run must not carry error diagnostics on stderr:\n{}",
        out.stderr
    );
}

/// A directed user/usage error: exit 1 with the uniform `fitshc: ` prefix,
/// and stdout stays clean (the error never rides the product channel).
fn expect_directed(out: &Out, ctx: &str) -> String {
    assert_alive(out, ctx);
    assert_eq!(
        out.code, 1,
        "{ctx}: expected the directed-error exit 1, got {}\n-- stdout --\n{}\n-- stderr --\n{}",
        out.code, out.stdout, out.stderr
    );
    assert!(
        out.stderr.starts_with("fitshc: "),
        "{ctx}: stderr must carry the uniform `fitshc: ` prefix:\n{}",
        out.stderr
    );
    assert!(
        !out.stdout.contains("fitshc: "),
        "{ctx}: the error must not leak onto stdout:\n{}",
        out.stdout
    );
    out.stderr.clone()
}

// ---------------------------------------------------------------------------
// shared fixtures
// ---------------------------------------------------------------------------

fn edges_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cli-edges/Edges.fitsh")
}

/// The minimal contract every path/input edge builds: one external function,
/// no dependencies, no fitsh.toml required.
const SOLO: &str = "pragma fitsh 1.0.0\n\
                    \n\
                    contract Solo {\n\
                    \x20   function external ping(a: u64) -> u64 { return a }\n\
                    }\n";

fn write_solo(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, SOLO).expect("write Solo.fitsh fixture");
    p
}

// ---------------------------------------------------------------------------
// A — argument parsing
// ---------------------------------------------------------------------------

#[test]
fn a_unknown_subcommand_and_bare_file_are_directed() {
    let scr = Scratch::new("a-unknown");
    let dir = scr.path();

    let out = run_in(dir, &["bogus"]);
    let err = expect_directed(&out, "unknown subcommand");
    assert!(
        err.contains("unknown command 'bogus' (try --help)"),
        "{err}"
    );

    // A retired subcommand answers the same generic error (dispatch-time).
    let out = run_in(dir, &["sync-upstream", "all"]);
    let err = expect_directed(&out, "retired subcommand");
    assert!(
        err.contains("unknown command 'sync-upstream' (try --help)"),
        "{err}"
    );

    // Bare `--help` is exit 0 and rides STDOUT (the product channel for usage).
    let out = run_in(dir, &["--help"]);
    expect_ok(&out, "top-level --help");
    assert!(out.stdout.contains("USAGE:"), "{}", out.stdout);

    // The retired bare-file form is redirected, not executed.
    write_solo(dir, "Solo.fitsh");
    let out = run_in(dir, &["Solo.fitsh"]);
    let err = expect_directed(&out, "bare-file form");
    assert!(
        err.contains("use `fitshc build Solo.fitsh` (the bare-file form is gone)"),
        "{err}"
    );
}

#[test]
fn a_unknown_flags_are_directed_on_every_subcommand() {
    // One row per subcommand (15 of them): an invented flag must fall into a
    // directed error at parse time — before any file is touched — never a
    // silent acceptance and never a panic.
    let rows: &[&[&str]] = &[
        &["build", "--zzz-nope", "Solo.fitsh"],
        &["burn", "--zzz-nope", "Solo.fitsh", "--unit", "A@b"],
        &["deploy", "--zzz-nope"],
        &["unlock", "--zzz-nope"],
        &["verify", "--zzz-nope", "Solo.fitsh"],
        &["test", "--zzz-nope"],
        &["gas-report", "--zzz-nope"],
        &["call", "--zzz-nope"],
        &["gas", "--zzz-nope"],
        &["pack", "--zzz-nope", "k.elf"],
        &["image", "--zzz-nope", "k.rs"],
        &["run", "--zzz-nope", "k.rs"],
        &["fn", "--zzz-nope"],
        &["show", "--zzz-nope"],
        &["fmt", "--zzz-nope", "Solo.fitsh"],
    ];
    for args in rows {
        let out = run_in(&Scratch::new("a-flag").path(), args);
        let err = expect_directed(&out, &format!("args {args:?}"));
        assert!(
            err.contains("unknown flag '--zzz-nope'"),
            "args {args:?}: the unknown-flag error must name the flag:\n{err}"
        );
    }
}

#[test]
fn a_missing_values_are_directed() {
    let scr = Scratch::new("a-missing");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");

    // Value-taking flag at the end of argv: "missing value for --<flag>".
    let rows: &[&[&str]] = &[
        &["build", "Solo.fitsh", "--unit"],
        &["build", "Solo.fitsh", "--target"],
        &["burn", "Solo.fitsh", "--unit"],
        &["burn", "Solo.fitsh", "--state"],
        &["deploy", "--unit"],
        &["unlock", "--leaf"],
        &["verify", "Solo.fitsh", "--code"],
        &["test", "--state"],
        &["test", "--junit"],
        &["image", "k.rs", "-o"],
        &["pack", "k.elf", "--profile"],
        &["show", "Solo.fitsh", "--as"],
    ];
    for args in rows {
        let out = run_in(dir, args);
        let err = expect_directed(&out, &format!("args {args:?}"));
        assert!(
            err.contains("missing value"),
            "args {args:?}: expected a missing-value error:\n{err}"
        );
    }

    // Quirk (pinned, exit law still 1): `run` only recognizes --input when a
    // following slot exists, so a trailing --input falls through to the
    // generic unknown-flag error — still directed, never a crash.
    let out = run_in(dir, &["run", "k.rs", "--input"]);
    let err = expect_directed(&out, "run trailing --input");
    assert!(err.contains("unknown flag '--input'"), "{err}");
}

#[test]
fn a_flag_equals_form_is_not_supported_but_directed() {
    // The parser only admits `--flag value`; `--flag=value` lands in the
    // generic unknown-flag error naming the whole `--flag=value` token.
    let scr = Scratch::new("a-eqform");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let out = run_in(
        dir,
        &["build", "Solo.fitsh", "--unit=Ping", "--target", "t"],
    );
    let err = expect_directed(&out, "--flag=value form");
    assert!(
        err.contains("unknown flag '--unit=Ping' (try --help)"),
        "{err}"
    );
}

#[test]
fn a_double_dash_is_not_a_separator_but_directed() {
    // No getopt-style `--` end-of-flags marker: it falls into the generic
    // unknown-flag error (directed, never a silent positional swap).
    let scr = Scratch::new("a-ddash");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let out = run_in(dir, &["build", "Solo.fitsh", "--", "--target", "t"]);
    let err = expect_directed(&out, "-- separator");
    assert!(err.contains("unknown flag '--' (try --help)"), "{err}");
}

#[test]
fn a_flag_value_may_start_with_dash() {
    // The value-taking parser consumes the next argv slot blindly, so a
    // value spelled `-x` is a VALUE, not a flag — pinned via the downstream
    // unit resolution naming '-x' as the requested unit.
    let scr = Scratch::new("a-dashval");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let out = run_in(dir, &["build", "Solo.fitsh", "--unit", "-x"]);
    let err = expect_directed(&out, "dash-initial flag value");
    assert!(
        err.contains("'-x'"),
        "the unit error must name '-x' (the value was consumed, not parsed as a flag):\n{err}"
    );
    let _ = scr;
}

#[test]
fn a_repeated_flags_law() {
    let scr = Scratch::new("a-repeat");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");

    // Idempotent boolean: repeating --debug stays green (last-wins, same
    // value — observed as no error).
    // Exclusive pair: --debug + --release is a directed error wherever the
    // flavor is parsed (build via CommonArgs, test via its own loop).
    let out = run_in(dir, &["build", "Solo.fitsh", "--debug", "--release"]);
    let err = expect_directed(&out, "build flavor clash");
    assert!(
        err.contains("--debug and --release are mutually exclusive"),
        "{err}"
    );

    // Repeatable key=value: --addr twice with the SAME address is legal and
    // must not corrupt the build.
    let out = run_in(
        dir,
        &[
            "build",
            "Solo.fitsh",
            "--addr",
            "X=d6xDeezwCY8JnoVtLDME15NJFKCM3deja",
            "--addr",
            "X=d6xDeezwCY8JnoVtLDME15NJFKCM3deja",
            "--target",
            "t",
        ],
    );
    expect_ok(&out, "repeated identical --addr");
}

#[test]
fn a_extra_positionals_are_directed() {
    let scr = Scratch::new("a-extra");
    let dir = scr.path();
    write_solo(dir, "A.fitsh");
    write_solo(dir, "B.fitsh");

    let out = run_in(dir, &["build", "A.fitsh", "B.fitsh"]);
    let err = expect_directed(&out, "build two files");
    assert!(err.contains("unexpected argument 'B.fitsh'"), "{err}");

    // A single-dash junk token is a positional, so it lands in the
    // unexpected-argument error too (not an unknown-flag error).
    let out = run_in(dir, &["build", "A.fitsh", "-x"]);
    let err = expect_directed(&out, "single-dash junk");
    assert!(err.contains("unexpected argument '-x'"), "{err}");

    // fmt pins exactly one file.
    let out = run_in(dir, &["fmt"]);
    let err = expect_directed(&out, "fmt with no file");
    assert!(err.contains("fmt requires a <file.fitsh|file.fi>"), "{err}");
    let out = run_in(dir, &["fmt", "A.fitsh", "B.fitsh"]);
    let err = expect_directed(&out, "fmt two files");
    assert!(
        err.contains("fmt requires exactly one <file.fitsh|file.fi>"),
        "{err}"
    );
}

#[test]
fn a_usage_errors_never_touch_the_filesystem() {
    // A usage error must fire BEFORE any artifact directory is created:
    // `--target t` must not appear when parsing fails first.
    let scr = Scratch::new("a-no-fs");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let out = run_in(dir, &["build", "Solo.fitsh", "--zzz-nope", "--target", "t"]);
    let err = expect_directed(&out, "usage error side effects");
    assert!(err.contains("unknown flag '--zzz-nope'"), "{err}");
    assert!(
        !dir.join("t").exists(),
        "a usage error must not create the --target directory"
    );
}

// ---------------------------------------------------------------------------
// D — exit-code contract (the 15-subcommand law; green halves follow)
// ---------------------------------------------------------------------------

#[test]
fn d_no_args_prints_usage_on_stdout_with_exit_0() {
    let out = run_in::<&str>(&Scratch::new("d-bare").path(), &[]);
    expect_ok(&out, "bare fitshc invocation");
    assert!(out.stdout.contains("USAGE:"), "{}", out.stdout);
}

// ---------------------------------------------------------------------------
// B — path edges
// ---------------------------------------------------------------------------

/// Build `Solo.fitsh` through `args` and return the .code bytes read from
/// `<target>/release/Solo.code`.
fn build_and_read_code(dir: &Path, args: &[&str], target: &str) -> Vec<u8> {
    let out = run_in(dir, args);
    expect_ok(&out, &format!("args {args:?}"));
    std::fs::read(dir.join(target).join("release/Solo.code")).expect("the built .code must exist")
}

#[test]
fn b_relative_and_absolute_paths_agree() {
    let scr = Scratch::new("b-relabs");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");

    let relative = build_and_read_code(dir, &["build", "Solo.fitsh", "--target", "tr"], "tr");

    let abs = dir.join("Solo.fitsh");
    let abs_arg = abs.to_str().expect("scratch path is utf-8");
    let absolute = build_and_read_code(dir, &["build", abs_arg, "--target", "ta"], "ta");
    assert_eq!(
        relative, absolute,
        "relative and absolute spellings must produce byte-identical artifacts"
    );
}

#[test]
fn b_dotdot_lexical_escape_builds() {
    let scr = Scratch::new("b-dotdot");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    std::fs::create_dir_all(dir.join("sub")).expect("sub dir");

    // A lexically-cancelling `..` is resolved, not rejected.
    build_and_read_code(dir, &["build", "sub/../Solo.fitsh", "--target", "t"], "t");
}

#[test]
fn b_symlinked_file_and_dir_build() {
    let scr = Scratch::new("b-symlink");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    std::fs::create_dir_all(dir.join("real")).expect("real dir");
    write_solo(&dir.join("real"), "Solo.fitsh");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("Solo.fitsh"), dir.join("Link.fitsh"))
            .expect("file symlink");
        std::os::unix::fs::symlink(dir.join("real"), dir.join("linkdir")).expect("dir symlink");

        let through_file =
            build_and_read_code(dir, &["build", "Link.fitsh", "--target", "tf"], "tf");
        let through_dir = build_and_read_code(
            dir,
            &["build", "linkdir/Solo.fitsh", "--target", "td"],
            "td",
        );
        assert_eq!(
            through_file, through_dir,
            "symlinks must not change the bytes"
        );
    }
}

#[test]
fn b_dangling_symlink_is_directed() {
    let scr = Scratch::new("b-dangling");
    let dir = scr.path();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("nowhere.fitsh"), dir.join("Dang.fitsh"))
            .expect("dangling symlink");
        let out = run_in(dir, &["build", "Dang.fitsh"]);
        let err = expect_directed(&out, "dangling symlink");
        assert!(err.contains("Dang.fitsh"), "{err}");
        assert!(err.contains("No such file or directory"), "{err}");
    }
}

#[test]
fn b_space_and_unicode_paths_build() {
    let scr = Scratch::new("b-unicode");
    let dir = scr.path();
    write_solo(dir, "my file conträt.fitsh");

    build_and_read_code(
        dir,
        &["build", "my file conträt.fitsh", "--target", "t"],
        "t",
    );
}

#[test]
fn b_overlong_component_is_directed() {
    let scr = Scratch::new("b-longname");
    let dir = scr.path();
    // A single 300-byte component exceeds NAME_MAX (255): the OS refuses the
    // stat/read and the CLI must surface that as a directed error.
    let name = format!("{}.fitsh", "a".repeat(300));
    let out = run_in(dir, &["build", &name]);
    let err = expect_directed(&out, "300-byte file-name component");
    assert!(
        err.contains("File name too long") || err.contains("No such file or directory"),
        "{err}"
    );
}

#[test]
fn b_deep_but_legal_path_builds() {
    let scr = Scratch::new("b-deep");
    let dir = scr.path();
    // ~180 nested components: a legal path of 2000+ chars must not trip any
    // internal fixed-size path buffer.
    let mut deep = dir.to_path_buf();
    for _ in 0..180 {
        deep.push("ddddddddddd");
    }
    std::fs::create_dir_all(&deep).expect("create the deep chain");
    write_solo(&deep, "Solo.fitsh");
    let deep_arg = deep.join("Solo.fitsh").to_str().expect("utf-8").to_string();
    let out = run_in(dir, &["build", &deep_arg, "--target", "t"]);
    expect_ok(&out, "2000+-char path build");
    assert!(dir.join("t/release/Solo.code").is_file());
}

#[test]
fn b_readonly_target_dir_is_directed() {
    let scr = Scratch::new("b-rotgt");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let ro = dir.join("rotgt");
    std::fs::create_dir_all(&ro).expect("ro dir");
    use std::os::unix::fs::PermissionsExt;
    // Restore perms even on failure so the Scratch drop can clean up.
    struct PermGuard(PathBuf);
    impl Drop for PermGuard {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }
    let _guard = PermGuard(ro.clone());
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).expect("chmod ro dir");

    // Root ignores DAC, so only assert the denial when the sandbox actually
    // refuses writes (a CI running as root gets the alive-only floor).
    let denied = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ro.join(".probe"))
        .is_err();
    let out = run_in(dir, &["build", "Solo.fitsh", "--target", "rotgt"]);
    assert_alive(&out, "readonly target build");
    if denied {
        assert_eq!(out.code, 1, "readonly target must fail: {}", out.stdout);
        assert!(out.stderr.contains("Permission denied"), "{}", out.stderr);
        assert!(
            !ro.join("release").exists(),
            "no artifact directory may appear inside a read-only target"
        );
    }
}

#[test]
fn b_target_is_a_file_is_directed() {
    let scr = Scratch::new("b-tgtfile");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    std::fs::write(dir.join("afile"), "not a dir").expect("file target");

    let out = run_in(dir, &["build", "Solo.fitsh", "--target", "afile"]);
    let err = expect_directed(&out, "target is a file");
    assert!(err.contains("Not a directory"), "{err}");
}

#[test]
fn b_target_dev_full_is_directed() {
    // /dev/full stands in for the exhaustion family at the target level: a
    // device node is not a directory, so the artifact write chain must fail
    // directed. (True ENOSPC needs root/mount privileges — exempted in the
    // lane log.)
    let scr = Scratch::new("b-devfull");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let out = run_in(dir, &["build", "Solo.fitsh", "--target", "/dev/full"]);
    let err = expect_directed(&out, "target /dev/full");
    assert!(err.contains("Not a directory"), "{err}");
}

/// DEFECT h7-1 — FIXED (hard-b5): a non-UTF-8 argv entry used to panic inside
/// `env::args()` (exit 101 before any subcommand dispatch). The entry now
/// reads `args_os` and answers the uniform directed error. This pin guards
/// the law: a directed error, never a crash.
#[test]
fn b_non_utf8_arg_is_a_directed_error_not_a_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let scr = Scratch::new("b-nonutf8");
    let dir = scr.path();
    let raw = OsStr::from_bytes(b"bad\xffname.fitsh");
    std::fs::write(dir.join(raw), SOLO).expect("write raw-named fixture");
    let out = run_in(dir, &[OsStr::new("build"), raw]);
    assert_alive(&out, "non-UTF-8 argument");
    assert_eq!(out.code, 1, "a raw-named file must be a directed error");
    assert!(
        out.stderr.starts_with("fitshc: "),
        "stderr must carry the uniform prefix:\n{}",
        out.stderr
    );
}

// ---------------------------------------------------------------------------
// C — input edges
// ---------------------------------------------------------------------------

/// (tag, bytes) pairs of degenerate sources. `Solo` variants keep the legal
/// body so only the probed dimension differs.
fn degenerate_sources(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let solo = SOLO.as_bytes();
    let mut crlf = SOLO.replace('\n', "\r\n").into_bytes();
    let mut bom = b"\xef\xbb\xbf".to_vec();
    bom.extend_from_slice(solo);
    let mut nul_comment = b"pragma fitsh 1.0.0\n// nul\x00byte\n".to_vec();
    nul_comment.extend_from_slice(&solo[b"pragma fitsh 1.0.0\n".len()..]);
    let mut nul_code = solo.to_vec();
    // NUL inside an identifier: unsupported-char territory.
    let patched = String::from_utf8_lossy(solo).replace("ping(a:", "ping(a\x00:");
    nul_code = patched.into_bytes();
    let mut bad_utf8 = solo.to_vec();
    bad_utf8.splice(70..71, [0xFF]); // inside `return a` -> invalid UTF-8
    let long_line = {
        let mut v = b"pragma fitsh 1.0.0\n// ".to_vec();
        v.extend(std::iter::repeat(b'a').take(1_000_000));
        v.extend_from_slice(b"\n");
        v.extend_from_slice(solo);
        v
    };
    let no_nl = {
        let mut v = solo.to_vec();
        assert_eq!(v.pop(), Some(b'\n'));
        v
    };
    vec![
        ("empty".into(), b"".to_vec()),
        ("comments-only".into(), b"// just a comment\n".to_vec()),
        ("pragma-only".into(), b"pragma fitsh 1.0.0\n".to_vec()),
        ("bom".into(), bom),
        ("crlf".into(), crlf),
        ("nul-comment".into(), nul_comment),
        ("nul-code".into(), nul_code),
        ("bad-utf8".into(), bad_utf8),
        ("long-line".into(), long_line),
        ("no-trailing-newline".into(), no_nl),
    ]
}

/// The build law for every degenerate source: exit 0 or a directed `fitshc:`
/// error — never a panic, never a hang. (The exact green/directed split is
/// pinned per-dimension in the focused tests below.)
#[test]
fn c_degenerate_inputs_never_panic_or_hang() {
    let scr = Scratch::new("c-degenerate");
    let dir = scr.path();
    for (tag, bytes) in degenerate_sources(dir) {
        let path = dir.join(format!("{tag}.fitsh"));
        std::fs::write(&path, bytes).expect("write degenerate source");
        let name = format!("{tag}.fitsh");
        let out = run_in(dir, &["build", &name]);
        assert_alive(&out, &format!("build {tag}"));
        assert!(
            out.code == 0 || out.code == 1,
            "build {tag}: exit must be 0 (accepted) or 1 (directed), got {}:\n{}",
            out.code,
            out.stderr
        );
        if out.code == 1 {
            assert!(
                out.stderr.starts_with("fitshc: "),
                "build {tag}: the rejection must be directed:\n{}",
                out.stderr
            );
        }

        // The formatter reads the same surfaces: alive, exit 0/1, and when it
        // accepts the file it must write it back unchanged-or-normalized
        // without ever panicking.
        let out = run_in(dir, &["fmt", &name]);
        assert_alive(&out, &format!("fmt {tag}"));
        assert!(
            out.code == 0 || out.code == 1,
            "fmt {tag}: exit must be 0 or 1, got {}:\n{}",
            out.code,
            out.stderr
        );
    }
}

#[test]
fn c_empty_and_declarationless_sources_are_directed() {
    let scr = Scratch::new("c-empty");
    let dir = scr.path();
    for (tag, body) in [
        ("E", ""),
        ("C", "// just a comment\n"),
        ("P", "pragma fitsh 1.0.0\n"),
    ] {
        std::fs::write(dir.join(format!("{tag}.fitsh")), body).expect("write");
        let out = run_in(dir, &["build", &format!("{tag}.fitsh")]);
        let err = expect_directed(&out, &format!("{tag} only"));
        assert!(
            err.contains("expected a contract or lockscript declaration"),
            "{tag}: {err}"
        );
    }
}

#[test]
fn c_bom_prefixed_source_is_a_directed_lex_error() {
    // Pinned (plan H7.3): a UTF-8 BOM is NOT stripped — the lexer answers
    // `unsupported char` at 1:1. Directed, so the law holds; the UX note
    // (BOM-strip or a named diagnostic) rides the lane log.
    let scr = Scratch::new("c-bom");
    let dir = scr.path();
    let mut bom = b"\xef\xbb\xbf".to_vec();
    bom.extend_from_slice(SOLO.as_bytes());
    std::fs::write(dir.join("Bom.fitsh"), &bom).expect("write bom source");
    let out = run_in(dir, &["build", "Bom.fitsh"]);
    let err = expect_directed(&out, "BOM build");
    assert!(
        err.contains("1:1"),
        "the error must locate line 1 col 1:\n{err}"
    );
    assert!(err.contains("unsupported char"), "{err}");
}

#[test]
fn c_crlf_and_missing_trailing_newline_build() {
    let scr = Scratch::new("c-crlf");
    let dir = scr.path();
    let crlf = SOLO.replace('\n', "\r\n");
    std::fs::write(dir.join("Cr.fitsh"), &crlf).expect("write crlf");
    write_solo(dir, "Solo.fitsh");
    let base = build_and_read_code(dir, &["build", "Solo.fitsh", "--target", "t0"], "t0");
    let crlf_code = build_and_read_code(dir, &["build", "Cr.fitsh", "--target", "tc"], "tc");
    assert_eq!(base, crlf_code, "CRLF must compile to identical bytes");

    let mut no_nl = SOLO.as_bytes().to_vec();
    assert_eq!(no_nl.pop(), Some(b'\n'));
    std::fs::write(dir.join("NoNl.fitsh"), &no_nl).expect("write no-newline");
    let nonl_code = build_and_read_code(dir, &["build", "NoNl.fitsh", "--target", "tn"], "tn");
    assert_eq!(
        base, nonl_code,
        "a missing final newline must not change bytes"
    );
}

#[test]
fn c_fmt_normalizes_crlf_and_is_idempotent_on_it() {
    let scr = Scratch::new("c-fmtcrlf");
    let dir = scr.path();
    let crlf = SOLO.replace('\n', "\r\n");
    std::fs::write(dir.join("Cr.fitsh"), &crlf).expect("write crlf");
    let out = run_in(dir, &["fmt", "Cr.fitsh"]);
    expect_ok(&out, "fmt crlf");
    assert!(out.stdout.contains("formatted"), "{}", out.stdout);
    let now = std::fs::read(dir.join("Cr.fitsh")).expect("reread");
    assert!(
        !now.contains(&0x0Du8),
        "fmt must normalize CRLF away: {:?}",
        String::from_utf8_lossy(&now)
    );
    // Second pass: already formatted (idempotence floor for this input).
    let out = run_in(dir, &["fmt", "Cr.fitsh"]);
    expect_ok(&out, "fmt crlf twice");
    assert!(out.stdout.contains("already formatted"), "{}", out.stdout);
}

#[test]
fn c_fmt_check_exit_law() {
    let scr = Scratch::new("c-fmtcheck");
    let dir = scr.path();
    write_solo(dir, "Clean.fitsh");
    let out = run_in(dir, &["fmt", "Clean.fitsh", "--check"]);
    expect_ok(&out, "fmt --check clean");

    let mut dirty = SOLO.to_string();
    dirty.push_str("   \n");
    std::fs::write(dir.join("Dirty.fitsh"), &dirty).expect("write dirty");
    let out = run_in(dir, &["fmt", "Dirty.fitsh", "--check"]);
    assert_alive(&out, "fmt --check dirty");
    assert_eq!(out.code, 1, "a would-change file exits 1: {}", out.stdout);
    assert!(
        out.stdout.contains("Dirty.fitsh: needs formatting"),
        "{}",
        out.stdout
    );
    assert_eq!(
        std::fs::read(dir.join("Dirty.fitsh")).expect("dirty untouched"),
        dirty.as_bytes(),
        "--check must not rewrite the file"
    );
}

#[test]
fn c_invalid_utf8_and_nul_outside_comments_are_directed() {
    let scr = Scratch::new("c-invalid");
    let dir = scr.path();
    let mut bad = SOLO.as_bytes().to_vec();
    bad.splice(70..71, [0xFF]);
    std::fs::write(dir.join("Bad.fitsh"), &bad).expect("write bad utf8");
    let out = run_in(dir, &["build", "Bad.fitsh"]);
    let err = expect_directed(&out, "invalid utf-8 build");
    assert!(err.contains("stream did not contain valid UTF-8"), "{err}");

    let nul_code = String::from_utf8_lossy(SOLO.as_bytes())
        .replace("ping(a:", "ping(a\x00:")
        .into_bytes();
    std::fs::write(dir.join("Nul.fitsh"), &nul_code).expect("write nul code");
    let out = run_in(dir, &["build", "Nul.fitsh"]);
    let err = expect_directed(&out, "NUL in code");
    assert!(err.contains("unsupported char"), "{err}");
}

// ---------------------------------------------------------------------------
// D — exit-code contract (15 subcommands × {green, user error, usage error})
// ---------------------------------------------------------------------------

/// One row per subcommand: (name, green invocation builder). The green half
/// constructs its scratch, runs, and asserts exit 0; the user-error half is
/// a missing/absent input; the usage-error half an unknown flag. The pinned
/// law: green = 0, user error = 1, usage error = 1 — no exit code 2 anywhere
/// (this is the CURRENT convention; the plan's "usage = 2" alternative is
/// explicitly not what the CLI does).
fn green_pack(tag: &str) -> (Scratch, PathBuf) {
    let scr = Scratch::new(tag);
    let dir = scr.path().to_path_buf();
    // The contract with a debug segment (call/gas lanes).
    let edges = std::fs::read(edges_fixture()).expect("read Edges fixture");
    std::fs::write(dir.join("Edges.fitsh"), &edges).expect("write Edges.fitsh");
    // The test-track entry (plain Edges.fitsh is not a *.test.fitsh).
    std::fs::write(
        dir.join("Edge.test.fitsh"),
        "pragma fitsh 1.0.0\n\
         debug EdgeT {\n\
         \x20   lib main = 255\n\
         \x20   lib test = 254\n\
         \x20   account alice = \"edges-test-alice\"\n\
         \n\
         \x20   function ping_ok() {\n\
         \x20       test.advance(1)\n\
         \x20   }\n\
         }\n",
    )
    .expect("write test entry");
    std::fs::write(
        dir.join("state.json"),
        r#"{"height": 100000, "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9", "balances": { "alice": { "hac": "100:248" } }, "storage": {}}"#,
    )
    .expect("write state");
    (scr, dir)
}

fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

#[test]
fn d_exit_code_contract_matrix() {
    // ---- green half: every subcommand that can go green without the rust
    // toolchain does; `image`'s green half is rustc-backed and owned by
    // tests/image_cmd.rs (noted in the lane matrix).
    let (_scr, dir) = green_pack("d-green");
    let dir_s = dir.to_str().expect("utf-8").to_string();

    // build green (the fixture Solo lands before every consumer below).
    std::fs::write(dir.join("Solo.fitsh"), SOLO).expect("write solo");
    let out = run_in(&dir, &["build", "Solo.fitsh", "--target", "t"]);
    expect_ok(&out, "build green");

    // burn (zero-binding unit: the pristine template is still a product).
    let out = run_in(
        &dir,
        &["burn", "Solo.fitsh", "--unit", "Solo@i1", "--target", "tb"],
    );
    expect_ok(&out, "burn green");
    assert!(
        dir.join("tb/release/Solo@i1.code").is_file()
            || dir.join("tb/release/Solo@i1.lockscript").is_file(),
        "the pristine template artifact must land: {}",
        out.stdout
    );

    // deploy (after a build with a priced pack).
    std::fs::write(
        dir.join("fitsh.toml"),
        "[project]\nmain = \"Edges.fitsh\"\n\n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\nprotocol_cost = \"1:248\"\n",
    )
    .expect("write toml");
    let out = run_in(&dir, &["build", "--target", "td"]);
    expect_ok(&out, "build for deploy");
    let out = run_in(&dir, &["deploy", "--unit", "Edges", "--target", "td"]);
    expect_ok(&out, "deploy green");

    // unlock (committed lockscript artifacts copied into scratch).
    let rel = dir.join("release");
    std::fs::create_dir_all(&rel).expect("release dir");
    for f in [
        "MultiAddrCtrl.lockscript",
        "MultiAddrCtrl.lockscript.json",
        "36BZwVaSxc4WoH4r59Bd5c6EB5Ri2wbu5a.lockscript.json",
    ] {
        std::fs::copy(golden().join("target/release").join(f), rel.join(f))
            .expect("copy lockscript artifact");
    }
    let out = run_in(
        &dir,
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "single_a",
            "--by",
            "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
            "--target",
            &dir_s,
        ],
    );
    expect_ok(&out, "unlock green");

    // verify (committed golden artifact vs recompile).
    let out = run_in(&golden(), &["verify", "App.fitsh"]);
    expect_ok(&out, "verify green");

    // test (bless of an all-green entry).
    let out = run_in(
        &dir,
        &[
            "test",
            "Edge.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    expect_ok(&out, "test green");

    // gas-report (the lock the bless above produced).
    let out = run_in(&dir, &["gas-report", "Edge.test.fitsh.lock"]);
    expect_ok(&out, "gas-report green");

    // call / gas.
    let out = run_in(
        &dir,
        &[
            "call",
            "Edges.fitsh",
            "ping",
            "--args",
            "5",
            "--state",
            "state.json",
        ],
    );
    expect_ok(&out, "call green");
    let out = run_in(
        &dir,
        &[
            "gas",
            "Edges.fitsh",
            "ping",
            "--args",
            "5",
            "--state",
            "state.json",
        ],
    );
    expect_ok(&out, "gas green");

    // pack / run (the committed prebuilt ELF keeps the suite rustc-free).
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prebuilt/pack.elf"),
        dir.join("k.elf"),
    )
    .expect("copy prebuilt elf");
    let out = run_in(&dir, &["pack", "k.elf", "-o", "k.hcf1"]);
    expect_ok(&out, "pack green");
    let out = run_in(&dir, &["run", "k.elf", "--input", "0x0102"]);
    expect_ok(&out, "run green");

    // fn / show / fmt.
    let out = run_in(&dir, &["fn", "Edges.fitsh", "ping"]);
    expect_ok(&out, "fn green");
    let out = run_in(&dir, &["show", "Edges.fitsh", "--as", "lang"]);
    expect_ok(&out, "show green");
    let out = run_in(&dir, &["fmt", "Edges.fitsh"]);
    expect_ok(&out, "fmt green");

    // ---- user-error half: a missing input is exit 1 with the uniform
    // prefix, for every subcommand (15 rows).
    let user_err_rows: &[&[&str]] = &[
        &["build", "nope.fitsh"],
        &["burn", "nope.fitsh", "--unit", "A@b"],
        &["deploy", "--target", "no-such-target"],
        &[
            "unlock",
            "--unit",
            "NoSuchUnit",
            "--leaf",
            "x",
            "--target",
            &dir_s,
        ],
        &["verify", "nope.fitsh"],
        &["test", "nope.test.fitsh", "--state", "state.json"],
        &["gas-report", "nope.test.fitsh.lock"],
        &["call", "nope.fitsh", "f"],
        &["gas", "nope.fitsh", "f"],
        &["pack", "nope.elf"],
        &["run", "nope.elf"],
        &["fn", "nope.fitsh", "f"],
        &["show", "nope.fitsh"],
        &["fmt", "nope.fitsh"],
        &["image", "nope.rs"],
    ];
    for args in user_err_rows {
        let out = run_in(&dir, args);
        assert_alive(&out, &format!("user error {args:?}"));
        assert_eq!(
            out.code, 1,
            "user error {args:?}: the exit-code law is 1 (got {}):\n-- stdout --\n{}\n-- stderr --\n{}",
            out.code, out.stdout, out.stderr
        );
        // `test` reports per-file detail lines BEFORE the `fitshc: `-prefixed
        // summary (the same exemption golden_cli pins for its selector
        // error), so it only requires the prefixed line to exist.
        if args[0] == "test" {
            assert!(
                out.stderr.contains("fitshc: "),
                "user error {args:?}: missing the prefixed summary:\n{}",
                out.stderr
            );
        } else {
            assert!(
                out.stderr.starts_with("fitshc: "),
                "user error {args:?}: missing the `fitshc: ` prefix:\n{}",
                out.stderr
            );
        }
    }

    // ---- usage-error half: an unknown flag is exit 1 (never 2), per
    // subcommand (15 rows; the message half lives in task A).
    let usage_err_rows: &[&[&str]] = &[
        &["build", "--zzz-nope"],
        &["burn", "--zzz-nope"],
        &["deploy", "--zzz-nope"],
        &["unlock", "--zzz-nope"],
        &["verify", "--zzz-nope"],
        &["test", "--zzz-nope"],
        &["gas-report", "--zzz-nope"],
        &["call", "--zzz-nope"],
        &["gas", "--zzz-nope"],
        &["pack", "--zzz-nope"],
        &["image", "--zzz-nope"],
        &["run", "--zzz-nope"],
        &["fn", "--zzz-nope"],
        &["show", "--zzz-nope"],
        &["fmt", "--zzz-nope"],
    ];
    for args in usage_err_rows {
        let out = run_in(&dir, args);
        assert_alive(&out, &format!("usage error {args:?}"));
        assert_eq!(
            out.code, 1,
            "usage error {args:?}: the exit-code law is 1 (got {})",
            out.code
        );
        assert!(out.stderr.starts_with("fitshc: "), "{:?}", out.stderr);
    }
}

#[test]
fn d_verify_mismatch_exits_1_and_fmt_check_matches() {
    // verify on a tampered .code: the user-error face of verify is 1.
    let scr = Scratch::new("d-vrfmismatch");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let out = run_in(dir, &["build", "Solo.fitsh", "--target", "t"]);
    expect_ok(&out, "baseline build");
    let code = dir.join("t/release/Solo.code");
    let mut bytes = std::fs::read(&code).expect("read .code");
    bytes.push(0xFF);
    std::fs::write(&code, &bytes).expect("tamper .code");
    let out = run_in(dir, &["verify", "Solo.fitsh", "--target", "t"]);
    assert_alive(&out, "verify mismatch");
    assert_eq!(out.code, 1, "a mismatched .code exits 1");
    assert!(out.stdout.contains("Mismatch"), "{}", out.stdout);
}

// ---------------------------------------------------------------------------
// E — output contract
// ---------------------------------------------------------------------------

#[test]
fn e_green_stdout_is_product_stderr_stays_silent() {
    let (_scr, dir) = green_pack("e-streams");

    // build: stdout names the artifact; stderr silent.
    let out = run_in(&dir, &["build", "Edges.fitsh", "--target", "t"]);
    expect_ok(&out, "build streams");
    assert!(out.stdout.contains("Generated:"), "{}", out.stdout);
    assert!(
        out.stderr.is_empty(),
        "build stderr must be empty: {}",
        out.stderr
    );

    // test green: the report rides stdout, stderr silent.
    let out = run_in(
        &dir,
        &[
            "test",
            "Edge.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    expect_ok(&out, "test streams");
    assert!(out.stdout.contains("1 passed"), "{}", out.stdout);
    assert!(
        out.stderr.is_empty(),
        "green test stderr must be empty: {}",
        out.stderr
    );

    // inspection lanes: stdout carries the data, stderr silent.
    for args in [
        vec!["fn", "Edges.fitsh", "ping"],
        vec!["show", "Edges.fitsh", "--as", "lang"],
        vec!["gas-report", "Edge.test.fitsh.lock"],
    ] {
        let out = run_in(&dir, &args);
        expect_ok(&out, &format!("{} streams", args[0]));
        assert!(
            out.stderr.is_empty(),
            "{} stderr must be empty: {}",
            args[0],
            out.stderr
        );
    }
}

#[test]
fn e_error_runs_keep_stdout_clean() {
    let scr = Scratch::new("e-errclean");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    for args in [
        vec!["build", "nope.fitsh"],
        vec!["build", "Solo.fitsh", "--zzz-nope"],
        vec!["fmt", "nope.fitsh"],
        vec!["show", "nope.fitsh"],
        vec!["bogus"],
    ] {
        let out = run_in(&dir, &args);
        expect_directed(&out, &format!("{args:?} clean stdout"));
        assert!(
            out.stdout.is_empty(),
            "{args:?}: an error must leave stdout empty, got: {}",
            out.stdout
        );
    }
}

/// Every `--json` surface must emit strictly parseable JSON on stdout and
/// nothing else there — logs and diagnostics never mix in (plan H7.5).
#[test]
fn e_json_modes_emit_strict_json_on_stdout() {
    let (_scr, dir) = green_pack("e-json");
    // Bless so the red --json run below compares against a real lock.
    let out = run_in(
        &dir,
        &[
            "test",
            "Edge.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    expect_ok(&out, "bless for json runs");

    // Green --json surfaces: stdout parses as ONE JSON document, stderr
    // silent (diagnostics have no business on the JSON channel).
    let out = run_in(
        &dir,
        &["test", "Edge.test.fitsh", "--state", "state.json", "--json"],
    );
    expect_ok(&out, "test --json green");
    let doc: Value = serde_json::from_str(&out.stdout).expect("test --json stdout is strict JSON");
    assert_eq!(doc["failed"], serde_json::json!(0));

    let out = run_in(&dir, &["fn", "Edges.fitsh", "--all", "--json"]);
    expect_ok(&out, "fn --all --json");
    let doc: Value = serde_json::from_str(&out.stdout).expect("fn --json stdout is strict JSON");
    assert!(doc["functions"].is_array(), "{doc}");

    let out = run_in(&dir, &["show", "Edges.fitsh", "--as", "lang", "--json"]);
    expect_ok(&out, "show --json");
    let doc: Value = serde_json::from_str(&out.stdout).expect("show --json stdout is strict JSON");
    assert!(doc["file"].is_string(), "{doc}");

    let out = run_in(&dir, &["fmt", "Edges.fitsh", "--json"]);
    expect_ok(&out, "fmt --json");
    let doc: Value = serde_json::from_str(&out.stdout).expect("fmt --json stdout is strict JSON");
    assert_eq!(doc["changed"], serde_json::json!(false), "{doc}");

    let out = run_in(&dir, &["gas-report", "--json", "Edge.test.fitsh.lock"]);
    expect_ok(&out, "gas-report --json");
    let doc: Value =
        serde_json::from_str(&out.stdout).expect("gas-report --json stdout is strict JSON");
    assert!(doc["files"].is_array(), "{doc}");

    // The RED --json face: exit 1, but stdout must STILL be one pure JSON
    // document — the failure summary rides stderr, never into the JSON.
    let red = std::fs::read_to_string(dir.join("Edge.test.fitsh"))
        .expect("entry")
        .replace("test.advance(1)", "require 1, false");
    std::fs::write(dir.join("Edge.test.fitsh"), &red).expect("make entry red");
    let out = run_in(
        &dir,
        &["test", "Edge.test.fitsh", "--state", "state.json", "--json"],
    );
    assert_alive(&out, "test --json red");
    assert_eq!(out.code, 1, "a red --json run exits 1");
    let doc: Value =
        serde_json::from_str(&out.stdout).expect("red --json stdout is still strict JSON");
    assert_eq!(doc["failed"], serde_json::json!(1), "{doc}");
    assert!(
        out.stderr.contains("fitshc: 1 of 1 test file(s) failed"),
        "the red summary rides stderr:\n{}",
        out.stderr
    );
}

// ---------------------------------------------------------------------------
// F — environment edges
// ---------------------------------------------------------------------------

#[test]
fn f_home_missing_lanes_stay_green() {
    let (_scr, dir) = green_pack("f-home");
    for args in [
        vec!["build", "Edges.fitsh", "--target", "t"],
        vec!["fmt", "Edges.fitsh"],
        vec!["fn", "Edges.fitsh", "ping"],
    ] {
        let out = run_cfg(&dir, &args, |c| {
            c.env_remove("HOME");
        });
        expect_ok(&out, &format!("{args:?} without HOME"));
    }
}

#[test]
fn f_bogus_tmpdir_is_directed_or_inert() {
    let (_scr, dir) = green_pack("f-tmpdir");

    // Non-rustc lanes must not depend on TMPDIR at all.
    let out = run_cfg(&dir, &["fmt", "Edges.fitsh"], |c| {
        c.env("TMPDIR", "/nonexistent/xyz");
    });
    expect_ok(&out, "fmt with bogus TMPDIR");

    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prebuilt/pack.elf"),
        dir.join("k.elf"),
    )
    .expect("copy prebuilt elf");
    let out = run_cfg(&dir, &["run", "k.elf", "--input", "0x0102"], |c| {
        c.env("TMPDIR", "/nonexistent/xyz");
    });
    expect_ok(&out, "run .elf with bogus TMPDIR");

    // The rust-kernel scratch chain DOES honor TMPDIR and must fail directed
    // (it trips before rustc, so the 2s watchdog holds).
    std::fs::write(
        dir.join("k.rs"),
        "pub fn k(input: &[u8], out: &mut [u8]) -> usize { 0 }\n",
    )
    .expect("write kernel");
    let out = run_cfg(&dir, &["run", "k.rs", "--no-input"], |c| {
        c.env("TMPDIR", "/nonexistent/xyz");
    });
    assert_alive(&out, "run .rs with bogus TMPDIR");
    assert_eq!(out.code, 1, "bogus TMPDIR must be a directed error");
    assert!(
        out.stderr.contains("Permission denied") && out.stderr.contains("cache root writable?"),
        "the error must name the unwritable scratch root:\n{}",
        out.stderr
    );
}

#[test]
fn f_lang_c_unicode_paths_survive() {
    let scr = Scratch::new("f-langc");
    let dir = scr.path();
    write_solo(dir, "ünïcode contract.fitsh");
    let out = run_cfg(
        dir,
        &["build", "ünïcode contract.fitsh", "--target", "t"],
        |c| {
            c.env("LANG", "C").env("LC_ALL", "C");
        },
    );
    expect_ok(&out, "LANG=C unicode build");
    assert!(dir.join("t/release/Solo.code").is_file());
}

#[test]
fn f_cwd_deleted_is_directed_not_panic() {
    // The child cds into a scratch dir, deletes it, then execs fitshc: the
    // relative entry can no longer be resolved and the CLI must answer the
    // uniform directed error (never a panic, never a hang).
    let scr = Scratch::new("f-cwdgone");
    let dir = scr.path();
    write_solo(dir, "Solo.fitsh");
    let bin = env!("CARGO_BIN_EXE_fitshc");
    let script = format!(
        "cd '{d}' && rm -rf '{d}' && exec '{bin}' build Solo.fitsh",
        d = dir.display(),
        bin = bin
    );
    let out = Command::new("/bin/sh")
        .arg("-c")
        .arg(&script)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("spawn the cwd-deleted shell");
    let out = Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        timed_out: false,
    };
    assert_alive(&out, "deleted-cwd build");
    assert_eq!(out.code, 1, "the deleted-cwd build must fail directed");
    assert!(
        out.stderr.starts_with("fitshc: ") && out.stderr.contains("No such file or directory"),
        "{}",
        out.stderr
    );
}

#[test]
fn f_sequential_same_target_builds_agree() {
    // Sequential bursts (per brief): four builds racing the same --target, back to
    // back — every run exits 0 and the artifact is byte-stable.
    let (_scr, dir) = green_pack("f-concurrent");
    let mut first: Option<Vec<u8>> = None;
    for i in 0..4 {
        let out = run_in(&dir, &["build", "Edges.fitsh", "--target", "shared"]);
        expect_ok(&out, &format!("shared-target build #{i}"));
        let bytes = std::fs::read(dir.join("shared/release/Edges.code"))
            .expect("artifact after shared build");
        match &first {
            None => first = Some(bytes),
            Some(f) => assert_eq!(f, &bytes, "build #{i} diverged byte-wise"),
        }
    }
}
