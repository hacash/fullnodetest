//! Regression locks for the kernel-build engine's environment handling and
//! private temp-directory hygiene (audit A1: IA-BUILD-06 / IA-BUILD-07 /
//! IA-BUILD-08).
//!
//! The scenarios call the real engine (`KernelBuildRequest::build`) inside
//! this test process, so `fitshc-build-k-<key>-<pid>-<nanos>` residue can be
//! attributed to our own pid even while other cargo runs share the machine
//! temp directory. Environment variables are process-global, so every test
//! that touches them holds a process-wide mutex; the `unsafe` env writes are
//! justified by that lock (edition 2024 marks them unsafe).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use fitshc::format_space_cap;
use fitshc::meta::{KernelMeta, ProfileName};
use fitshc::rustbuild::KernelBuildRequest;

fn env_lock() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(())).lock().unwrap()
}

/// SAFETY: the calling test holds `env_lock()` for its whole body, so no
/// other test thread in this process reads or writes the variable
/// concurrently. Must not be called without that guard held.
fn set_env(key: &str, value: &str) {
    unsafe { std::env::set_var(key, value) };
}

/// SAFETY: as `set_env` (guard held by the calling test).
fn unset_env(key: &str) {
    unsafe { std::env::remove_var(key) }
}

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fitshc-hygiene-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_kernel(dir: &Path, profile: ProfileName, body: &str) -> PathBuf {
    let p = dir.join("hash.rs");
    std::fs::write(
        &p,
        format!("// fitshc: profile = {}\n{body}", profile.as_str()),
    )
    .unwrap();
    p
}

/// Build one `pub fn hash(input..)` kernel through the real engine.
fn build_kernel(path: &Path) -> Result<(), String> {
    let meta = KernelMeta {
        profile: ProfileName::Rv64imc,
        ..KernelMeta::default()
    };
    let cap = format_space_cap();
    let req = KernelBuildRequest {
        name: "hash",
        source_path: path,
        meta: &meta,
        has_input: true,
        cap: &cap,
        strict: false,
        cache_root: None,
        no_cache: true,
        rustc_pin: None,
        // B10: None = build_at probes the toolchain itself.
        versions: None,
    };
    req.build().map(|_| ())
}

/// Private build dirs of *this* process (pid is part of the directory name),
/// so concurrently running builds of other processes never false-positive.
fn our_build_dirs() -> Vec<PathBuf> {
    let pid = std::process::id().to_string();
    let marker = format!("-{pid}-");
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("fitshc-build-k-") && name.contains(&marker) {
                out.push(e.path());
            }
        }
    }
    out
}

fn assert_no_build_dir_residue() {
    let left = our_build_dirs();
    assert!(left.is_empty(), "private build dirs leaked: {left:?}");
}

fn copy_loop_body() -> &'static str {
    "pub fn hash(input: &[u8], out: &mut [u8]) -> usize {
    let n = input.len().min(out.len());
    out[..n].copy_from_slice(&input[..n]);
    n
}
"
}

/// IA-BUILD-06, leaky path: cargo reports success but the expected
/// `calc_kernel` ELF is missing (simulated by a cargo shim that only
/// materializes the target directory). The engine must clean its private
/// build directory before returning the error.
#[test]
fn missing_elf_failure_cleans_private_build_dir() {
    let _g = env_lock();
    let dir = project("missing-elf");
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());

    let shim = dir.join("cargo-shim");
    std::fs::write(
        &shim,
        "#!/bin/sh
for a in \"$@\"; do
  if [ \"$a\" = \"--version\" ]; then echo \"cargo shim 1.0\"; exit 0; fi
done
prev=\"\"
triple=\"\"
for a in \"$@\"; do
  if [ \"$prev\" = \"--target\" ]; then triple=\"$a\"; fi
  prev=\"$a\"
done
mkdir -p \"$CARGO_TARGET_DIR/$triple/release\"
exit 0
",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    set_env("FITSHC_CARGO", &shim.display().to_string());

    let err = build_kernel(&kernel).expect_err("shim cargo produces no ELF");
    unset_env("FITSHC_CARGO");

    assert!(err.contains("read built ELF"), "{err}");
    assert_no_build_dir_residue();
}

/// IA-BUILD-06, pack-failure path: an rv64imc kernel pulling
/// `core::sync::atomic` links A-extension opcodes the container verifier
/// rejects. The private build directory must be gone after the error.
#[test]
fn pack_failure_cleans_private_build_dir() {
    let _g = env_lock();
    let dir = project("atomic-pack");
    let kernel = write_kernel(
        &dir,
        ProfileName::Rv64imc,
        "pub fn hash(input: &[u8], out: &mut [u8]) -> usize {
    use core::sync::atomic::{AtomicU32, Ordering};
    static SAW: AtomicU32 = AtomicU32::new(0);
    SAW.fetch_add(1, Ordering::Relaxed);
    let n = input.len().min(out.len());
    out[..n].copy_from_slice(&input[..n]);
    n
}
",
    );
    let err = build_kernel(&kernel).expect_err("atomic kernel must fail to pack");
    assert!(err.contains("kernel 'hash'"), "{err}");
    assert_no_build_dir_residue();
}

/// IA-BUILD-07: an ambient RUSTC_WRAPPER must not reach the kernel build
/// (it used to wrap the wrapped rustc and fail every kernel build).
#[test]
fn ambient_rustc_wrapper_does_not_reach_kernel_build() {
    let _g = env_lock();
    let dir = project("wrapper");
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());
    set_env("RUSTC_WRAPPER", "/bin/false");
    let res = build_kernel(&kernel);
    unset_env("RUSTC_WRAPPER");
    res.expect("kernel build must ignore RUSTC_WRAPPER");
    assert_no_build_dir_residue();
}

/// IA-BUILD-08: `FITSHC_RUSTC` cannot carry arguments — cargo runs the value
/// verbatim as one program path, so `rustc -Copt-level=3` (which the probe
/// used to accept by splitting) must be rejected with an error naming the
/// variable, not a bare ENOENT deep inside the build.
#[test]
fn fitshc_rustc_with_arguments_is_rejected_explicitly() {
    let _g = env_lock();
    let dir = project("rustc-args");
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());
    set_env("FITSHC_RUSTC", "rustc -Copt-level=3");
    let err = build_kernel(&kernel).expect_err("argument-bearing FITSHC_RUSTC must be rejected");
    unset_env("FITSHC_RUSTC");
    assert!(err.contains("FITSHC_RUSTC"), "{err}");
    assert!(err.contains("single"), "{err}");
    assert_no_build_dir_residue();
}

/// IA-BUILD-08, the accepted form: a path containing spaces but naming one
/// existing executable (symlink to the real rustc) must build fine — the
/// value travels as a single OsStr, never split.
#[test]
fn fitshc_rustc_with_spaced_path_builds() {
    let _g = env_lock();
    let Some(rustc) = find_rustc_on_path() else {
        eprintln!("skipping: no rustc on PATH");
        return;
    };
    let dir = project("rustc-spaced");
    let spaced = dir.join("my rustc");
    std::os::unix::fs::symlink(&rustc, &spaced).unwrap();
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());
    set_env("FITSHC_RUSTC", &spaced.display().to_string());
    let res = build_kernel(&kernel);
    unset_env("FITSHC_RUSTC");
    res.expect("spaced rustc path must build");
    assert_no_build_dir_residue();
}

fn find_rustc_on_path() -> Option<PathBuf> {
    // `rustc` on PATH is often the rustup *proxy*, which rejects unknown
    // argv[0] names — a symlink named "my rustc" to the proxy is not a
    // rustc. Resolve the real toolchain binary through `rustup which` first.
    if let Ok(out) = std::process::Command::new("rustup")
        .args(["which", "rustc"])
        .output()
    {
        if out.status.success() {
            let p = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("rustc");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
