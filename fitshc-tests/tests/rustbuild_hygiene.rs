//! Verify toolchain overrides and private build directory cleanup.
//! Each case runs in its own process with an isolated environment.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use fitshc::format_space_cap;
use fitshc::meta::{KernelMeta, ProfileName};
use fitshc::rustbuild::KernelBuildRequest;

/// Run this test by name in an isolated process with the desired toolchain
/// overrides. The parent owns the temporary directory and cleans it even if
/// the child reports a test failure.
fn project(name: &str, configure: impl FnOnce(&Path, &mut Command)) -> Option<PathBuf> {
    const PROJECT: &str = "FITSHC_HYGIENE_CHILD_PROJECT";
    if let Some(dir) = std::env::var_os(PROJECT) {
        return Some(dir.into());
    }
    let dir = std::env::temp_dir().join(format!("fitshc-hygiene-{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", name]).env(PROJECT, &dir);
    configure(&dir, &mut cmd);
    let result = cmd.output().unwrap();
    let ran = dir.join("hash.rs").is_file();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        result.status.success() && ran,
        "{name} failed: {} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    None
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
        // None = build_at probes the toolchain itself.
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
#[cfg(unix)]
#[test]
fn missing_elf_failure_cleans_private_build_dir() {
    let Some(dir) = project(
        "missing_elf_failure_cleans_private_build_dir",
        |dir, cmd| {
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
            cmd.env("FITSHC_CARGO", shim);
        },
    ) else {
        return;
    };
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());
    let err = build_kernel(&kernel).expect_err("shim cargo produces no ELF");

    assert!(err.contains("read built ELF"), "{err}");
    assert_no_build_dir_residue();
}

/// IA-BUILD-06, pack-failure path: an rv64imc kernel pulling
/// `core::sync::atomic` links A-extension opcodes the container verifier
/// rejects. The private build directory must be gone after the error.
#[test]
fn pack_failure_cleans_private_build_dir() {
    let Some(dir) = project("pack_failure_cleans_private_build_dir", |_, _| {}) else {
        return;
    };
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

#[test]
fn incremental_compilation_is_disabled_only_for_kernel_builds() {
    let Some(dir) = project(
        "incremental_compilation_is_disabled_only_for_kernel_builds",
        |_, cmd| {
            cmd.env("CARGO_INCREMENTAL", "1");
        },
    ) else {
        return;
    };
    // Observe the value inside rustc, even on hosts where both settings
    // happen to generate identical machine instructions.
    let body = format!(
        r#"const _: () = assert!(matches!(env!("CARGO_INCREMENTAL").as_bytes(), b"0"));
{}"#,
        copy_loop_body()
    );
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, &body);
    build_kernel(&kernel).expect("the kernel must see CARGO_INCREMENTAL=0");
    assert_eq!(std::env::var("CARGO_INCREMENTAL").unwrap(), "1");
    assert_no_build_dir_residue();
}

/// IA-BUILD-07: an ambient RUSTC_WRAPPER must not reach the kernel build
/// (it used to wrap the wrapped rustc and fail every kernel build).
#[cfg(unix)]
#[test]
fn ambient_rustc_wrapper_does_not_reach_kernel_build() {
    let Some(dir) = project(
        "ambient_rustc_wrapper_does_not_reach_kernel_build",
        |_, cmd| {
            cmd.env("RUSTC_WRAPPER", "/bin/false");
        },
    ) else {
        return;
    };
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());
    let res = build_kernel(&kernel);
    res.expect("kernel build must ignore RUSTC_WRAPPER");
    assert_no_build_dir_residue();
}

/// IA-BUILD-08: `FITSHC_RUSTC` cannot carry arguments — cargo runs the value
/// verbatim as one program path, so `rustc -Copt-level=3` (which the probe
/// used to accept by splitting) must be rejected with an error naming the
/// variable, not a bare ENOENT deep inside the build.
#[test]
fn fitshc_rustc_with_arguments_is_rejected_explicitly() {
    let Some(dir) = project(
        "fitshc_rustc_with_arguments_is_rejected_explicitly",
        |_, cmd| {
            cmd.env("FITSHC_RUSTC", "rustc -Copt-level=3");
        },
    ) else {
        return;
    };
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());
    let err = build_kernel(&kernel).expect_err("argument-bearing FITSHC_RUSTC must be rejected");
    assert!(err.contains("FITSHC_RUSTC"), "{err}");
    assert!(err.contains("single"), "{err}");
    assert_no_build_dir_residue();
}

/// IA-BUILD-08, the accepted form: a path containing spaces but naming one
/// existing executable (symlink to the real rustc) must build fine — the
/// value travels as a single OsStr, never split.
#[cfg(unix)]
#[test]
fn fitshc_rustc_with_spaced_path_builds() {
    let Some(dir) = project("fitshc_rustc_with_spaced_path_builds", |dir, cmd| {
        let rustc = find_rustc_on_path().expect("rustc is required");
        let spaced = dir.join("my rustc");
        std::os::unix::fs::symlink(rustc, &spaced).unwrap();
        cmd.env("FITSHC_RUSTC", spaced);
    }) else {
        return;
    };
    let kernel = write_kernel(&dir, ProfileName::Rv64imc, copy_loop_body());
    let res = build_kernel(&kernel);
    res.expect("spaced rustc path must build");
    assert_no_build_dir_residue();
}

#[cfg(unix)]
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
