//! `fitshc pack` / `image --hex` / `run` positive paths (IA-FNT-06 and
//! IA-FNT-10). The existing coverage was rejection-only for `pack`
//! (`e2e_build::pack_guards_and_flag_validation`) and dead-test-only for
//! `--hex` / `--no-input` / `.elf` packing; this file pins the green sides
//! against the real binary.
//!
//! Fixture: `tests/fixtures/prebuilt/pack.elf` — a minimal RV64 (rv64im,
//! non-RVC, `e_flags = 0`) static ELF whose `calc_entry` echoes the input.
//! (Not `hash.elf`: that is F-FNT-2A's e2e fixture with different bytes;
//! the container sizes / `--mem auto` KiB values asserted below are
//! content-sensitive, so pack tests pin their own ELF — see the merge
//! repair in F-FNT-2C. One-time generation recipe (rustc/cargo offline, no
//! fitshc run needed — the CLI leaves no ELF behind):
//!
//! ```text
//! # container.ld extracted verbatim from fitshc/src/recipe.rs
//! #   (pub const CONTAINER_LD); hash.rs is the plain README-signature module:
//! #     pub fn hash(input: &[u8], out: &mut [u8]) -> usize { copy }
//! # main.rs mirrors fitshc::recipe::wrapper_source(.., "hash", true);
//! # Cargo.toml mirrors WRAPPER_CARGO_TOML; riscv64im_zicclsm.json mirrors the
//! # rv64im recipe target (+m,-a,-c,-d,-f). Then, with the extracted files:
//! RUSTC_BOOTSTRAP=1 \
//! RUSTFLAGS="-Crelocation-model=static -Clink-arg=-Tcontainer.ld -Clink-arg=-n" \
//! cargo build --release --offline --target riscv64im_zicclsm.json \
//!   -Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem
//! cp target/riscv64im_zicclsm/release/calc_kernel pack.elf
//! ```
//!
//! The RVC-profile variant used below is derived at runtime by setting the
//! EF_RISCV_RVC bit in the committed ELF's header — no second fixture.
//!
//! Only the `--no-input` test drives the real rust toolchain (a `.rs`
//! kernel cannot exist without it); everything else is toolchain-free.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The committed echo-kernel ELF (see the generation recipe above). This is
/// the pack tests' own fixture — byte-stable across the F-FNT-2A/2B merge;
/// `hash.elf` belongs to e2e_build and has different (1472-byte) content.
fn prebuilt_elf() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prebuilt/pack.elf")
}

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fitshc-pack-run-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(prebuilt_elf(), dir.join("hash.elf")).unwrap();
    dir
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(dir: &Path, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run fitshc");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

/// `show <file> --as header` rendered as `field: value` pairs of interest.
fn header_fields(dir: &Path, file: &str) -> String {
    let o = run(dir, &["show", file, "--as", "header"]);
    assert_eq!(
        o.code, 0,
        "show --as header must parse the container: {}",
        o.stderr
    );
    o.stdout
}

/// Set EF_RISCV_RVC (bit 0 of `e_flags`, ELF64 header offset 48) in a copy.
fn with_rvc_flag(dir: &Path) -> PathBuf {
    let mut bytes = std::fs::read(prebuilt_elf()).unwrap();
    assert_eq!(&bytes[..4], b"\x7fELF", "fixture is an ELF");
    bytes[48] |= 0x01;
    let path = dir.join("hash_rvc.elf");
    std::fs::write(&path, &bytes).unwrap();
    path
}

/// The score_sum-shaped fold the `.fitsh` body kernels compute
/// (Σ bᵢ·31ⁱ mod P over u64; same reference as fitsh_body.rs).
fn fold_reference(input: &[u8]) -> u64 {
    let mut s: u64 = 0;
    for &b in input {
        s = (s.wrapping_mul(31).wrapping_add(b as u64)) % 1_000_000_007;
    }
    s
}

const FOLD_BODY: &str = r#"pragma fitsh 1.0.0
contract Fold {
    function rv64im fold(data: bytes) -> bytes {
        // fitshc: input_max = 4800
        // fitshc: output_max = 8
        var s = 0u64
        var i = 0u64
        var n = size(data)
        while i < n {
            s = (s * 31 + byte(data, i)) % 1000000007
            i += 1
        }
        return s as bytes
    }
    function external run(x: bytes) -> bytes { return self::fold(x) }
}
"#;

// ---------------------------------------------------------------------------
// IA-FNT-06 — pack positive paths
// ---------------------------------------------------------------------------

#[test]
fn pack_writes_a_verified_container_to_the_default_target() {
    let dir = project("pack-default");
    // Current law: the default `-o` path does NOT create the flavor
    // directory (unlike `image`, which create_dir_all's its parent), so a
    // pack into a fresh tree fails with a write error and no output.
    let o = run(&dir, &["pack", "hash.elf"]);
    assert_eq!(o.code, 1, "stdout: {} stderr: {}", o.stdout, o.stderr);
    assert!(
        o.stderr.contains("write target/release/hash.hcf1"),
        "{}",
        o.stderr
    );
    assert!(!dir.join("target/release/hash.hcf1").exists());
    // With the flavor directory in place the default path works: every flag
    // defaulted (profile rv64im, in 1024, out 1024, mem auto).
    std::fs::create_dir_all(dir.join("target/release")).unwrap();
    let o = run(&dir, &["pack", "hash.elf"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert_eq!(
        o.stderr, "",
        "a green pack keeps stderr clean: {}",
        o.stderr
    );
    assert!(
        o.stdout.contains(
            "packed hash.elf -> target/release/hash.hcf1 \
             (profile 0x00, mem 7 KiB, in 1024, out 1024",
        ),
        "{}",
        o.stdout
    );
    let out = dir.join("target/release/hash.hcf1");
    let bytes = std::fs::read(&out).expect("default -o path materialized");
    assert_eq!(&bytes[..4], b"HCF1", "the container carries the HCF1 magic");
    // The default-path container is format-valid: `show --as header` decodes
    // it and reports the packing parameters verbatim.
    let header = header_fields(&dir, "target/release/hash.hcf1");
    assert!(header.contains("profile: 0x00"), "{header}");
    assert!(
        header.contains("mem: 7 KiB"),
        "auto memory admission: {header}"
    );
    assert!(header.contains("input_max: 1024"), "{header}");
    assert!(header.contains("output_max: 1024"), "{header}");
    // `run` consumes the packed file green (prebuilt-container origin).
    let o = run(
        &dir,
        &[
            "run",
            "target/release/hash.hcf1",
            "--input",
            "0x686163617368",
        ],
    );
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("kernel: prebuilt-container"),
        "{}",
        o.stdout
    );
    assert!(o.stdout.contains("output: 0x686163617368"), "{}", o.stdout);
}

#[test]
fn pack_flag_forms_profile_in_out_mem_explicit_and_auto() {
    let dir = project("pack-flags");
    // Explicit form: every packing parameter on the CLI, container header
    // carries them verbatim.
    let o = run(
        &dir,
        &[
            "pack",
            "hash.elf",
            "--profile",
            "rv64im",
            "--in",
            "512",
            "--out",
            "64",
            "--mem",
            "12",
            "-o",
            "mini.hcf1",
        ],
    );
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let header = header_fields(&dir, "mini.hcf1");
    assert!(header.contains("profile: 0x00"), "{header}");
    assert!(
        header.contains("mem: 12 KiB"),
        "explicit --mem overrides the auto fit: {header}"
    );
    assert!(header.contains("input_max: 512"), "{header}");
    assert!(header.contains("output_max: 64"), "{header}");
    // `--mem auto` is the minimum FIT (image + guard + stack + IO), so it
    // shrinks when the IO regions shrink — 6 KiB for in 512 / out 64 vs the
    // 7 KiB default packing of the same image.
    let o = run(
        &dir,
        &[
            "pack",
            "hash.elf",
            "--in",
            "512",
            "--out",
            "64",
            "--mem",
            "auto",
            "-o",
            "auto.hcf1",
        ],
    );
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("mem 6 KiB, in 512, out 64"),
        "{}",
        o.stdout
    );
    let header = header_fields(&dir, "auto.hcf1");
    assert!(header.contains("mem: 6 KiB"), "{header}");
    // An RVC-flagged ELF packs under `--profile rv64imc` and runs green.
    with_rvc_flag(&dir);
    let o = run(
        &dir,
        &[
            "pack",
            "hash_rvc.elf",
            "--profile",
            "rv64imc",
            "--in",
            "64",
            "--out",
            "64",
            "--mem",
            "auto",
            "-o",
            "rvc.hcf1",
        ],
    );
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let header = header_fields(&dir, "rvc.hcf1");
    assert!(header.contains("profile: 0x02"), "{header}");
    let o = run(&dir, &["run", "rvc.hcf1", "--input", "0x0102"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("profile 0x02"), "{}", o.stdout);
    assert!(o.stdout.contains("output: 0x0102"), "{}", o.stdout);
}

#[test]
fn pack_rejects_unpackable_inputs_without_writing_output() {
    let dir = project("pack-bad");
    // Not an ELF at all: the parse error names the file with the `calc elf:`
    // prefix.
    std::fs::write(dir.join("garbage.elf"), "GARBAGE\n").unwrap();
    let o = run(&dir, &["pack", "garbage.elf", "-o", "g.hcf1"]);
    assert_eq!(o.code, 1);
    assert!(o.stderr.contains("calc elf:"), "{}", o.stderr);
    assert!(
        !dir.join("g.hcf1").exists(),
        "a rejected pack must not write output"
    );
    // Profile/flag mismatch: RVC set in the header but rv64im has no C.
    with_rvc_flag(&dir);
    let o = run(
        &dir,
        &[
            "pack",
            "hash_rvc.elf",
            "--profile",
            "rv64im",
            "-o",
            "rvc.hcf1",
        ],
    );
    assert_eq!(o.code, 1);
    assert!(
        o.stderr.contains("EF_RISCV_RVC set but profile has no C"),
        "{}",
        o.stderr
    );
    assert!(!dir.join("rvc.hcf1").exists());
    // Explicit admission below the minimum fit: the container does not fit
    // the memory window, nothing is written.
    let o = run(
        &dir,
        &["pack", "hash.elf", "--mem", "4", "-o", "small.hcf1"],
    );
    assert_eq!(o.code, 1);
    assert!(
        o.stderr.contains("calc container memory overflows"),
        "{}",
        o.stderr
    );
    assert!(!dir.join("small.hcf1").exists());
}

// ---------------------------------------------------------------------------
// IA-FNT-10 — image --hex and the run green paths
// ---------------------------------------------------------------------------

#[test]
fn image_hex_prints_the_container_literal() {
    let dir = project("image-hex");
    std::fs::write(dir.join("fold.fitsh"), FOLD_BODY).unwrap();
    // `--hex` turns stdout into the `= 0x` literal; the summary moves to
    // stderr. The fitsh body path needs no rust toolchain.
    let o = run(&dir, &["image", "fold.fitsh", "--hex", "-o", "fold.hcf1"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let hex = o.stdout.trim();
    assert!(
        hex.starts_with("0x4843463101"),
        "HCF1 + version 1 literal on stdout: {o}",
        o = o.stdout
    );
    // The printed literal IS the file: decode and compare byte for byte.
    let file = std::fs::read(dir.join("fold.hcf1")).expect("image wrote the container");
    let printed = hex::decode(&hex[2..]).expect("stdout is pure hex");
    assert_eq!(printed, file);
    assert_eq!(&file[..4], b"HCF1");
    assert_eq!(file[4], 0x01, "v1 container version byte");
    assert!(
        o.stderr.contains("image fold.fitsh") && o.stderr.contains("profile 0x02"),
        "the summary went to stderr: {}",
        o.stderr
    );
    // Without --hex the summary stays on stdout (and no hex line is added).
    let o = run(&dir, &["image", "fold.fitsh", "-o", "fold2.hcf1"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("image fold.fitsh (kernel 'fold')"),
        "{}",
        o.stdout
    );
    assert!(!o.stdout.contains("0x48434631"), "{}", o.stdout);
}

#[test]
fn run_on_fitsh_bodies_prints_the_folded_output() {
    let dir = project("run-fitsh");
    std::fs::write(dir.join("fold.fitsh"), FOLD_BODY).unwrap();
    let input = [0x00u8, 0x01];
    let o = run(&dir, &["run", "fold.fitsh", "--input", "0x0001"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(
        o.stdout
            .contains("built fold.fitsh (kernel 'fold', profile 0x02"),
        "{}",
        o.stdout
    );
    assert!(o.stdout.contains("kernel: fitsh-source"), "{}", o.stdout);
    let expect = format!("output: 0x{:016x}", fold_reference(&input));
    assert!(
        o.stdout.contains(&expect),
        "want {expect} in:\n{}",
        o.stdout
    );
    assert!(o.stdout.contains("cycles:"), "{}", o.stdout);
    // A zero-arg body runs green with no --input at all (the ABI shape comes
    // from the declaration).
    std::fs::write(
        dir.join("tick.fitsh"),
        "pragma fitsh 1.0.0\ncontract Tick {\n    function rv64im tick() -> bytes {\n        return 0x07\n    }\n}\n",
    )
    .unwrap();
    let o = run(&dir, &["run", "tick.fitsh"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("kernel: fitsh-source"), "{}", o.stdout);
    assert!(o.stdout.contains("output: 0x07"), "{}", o.stdout);
}

#[test]
fn run_rs_kernel_zero_arg_form_flag_and_signature_inference() {
    // The only toolchain-driving test here: the zero-arg `.rs` form
    // (`pub fn tick(out: &mut [u8]) -> usize`) runs green when pinned with
    // `--no-input` AND when inferred from the signature without it.
    let dir = project("run-noinput");
    std::fs::write(
        dir.join("tick.rs"),
        "// fitshc: input_max = 64\n// fitshc: output_max = 8\n\npub fn tick(out: &mut [u8]) -> usize {\n    out[0] = 7;\n    1\n}\n",
    )
    .unwrap();
    let o = run(&dir, &["run", "tick.rs", "--no-input"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("kernel: rust-source"), "{}", o.stdout);
    assert!(o.stdout.contains("output: 0x07"), "{}", o.stdout);
    // Same kernel, no flag: the signature scan infers the zero-arg form.
    let o = run(&dir, &["run", "tick.rs"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("output: 0x07"), "{}", o.stdout);
}
