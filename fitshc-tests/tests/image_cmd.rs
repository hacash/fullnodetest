//! `fitshc image` admission. The first two cases fail in metadata
//! validation, before rustc, and must not create the output file. The third
//! (`image_builds_oversize_output_max_without_chain_admission`) drives the
//! real rust toolchain — it compiles a kernel and is the slow case of this
//! target in the default gate.

use std::path::PathBuf;
use std::process::Command;

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fitshc-image-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &std::path::Path, src: &str) -> (bool, String, PathBuf) {
    let rs = dir.join("kern.rs");
    std::fs::write(&rs, src).unwrap();
    let out = dir.join("kern.hcf1");
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let got = Command::new(exe)
        .arg("image")
        .arg(&rs)
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    let text = format!(
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&got.stdout),
        String::from_utf8_lossy(&got.stderr)
    );
    (got.status.success(), text, out)
}

#[test]
fn image_rejects_hash_and_writes_nothing() {
    let dir = project("hash");
    let (ok, text, out) = run(
        &dir,
        "// fitshc: hash = true\n\
         pub fn kern(input: &[u8], out: &mut [u8]) -> usize { 0 }\n",
    );
    assert!(!ok, "{text}");
    assert!(text.contains("hash"), "{text}");
    assert!(
        !out.exists(),
        "rejected image must not create {}",
        out.display()
    );
}

#[test]
fn image_refuses_to_overwrite_the_source() {
    let dir = project("clobber");
    let rs = dir.join("kern.rs");
    let body = "pub fn kern(input: &[u8], out: &mut [u8]) -> usize { 0 }\n";
    std::fs::write(&rs, body).unwrap();
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let got = Command::new(exe)
        .current_dir(&dir)
        .arg("image")
        .arg("kern.rs")
        .arg("-o")
        .arg("./kern.rs")
        .output()
        .unwrap();
    assert!(!got.status.success());
    assert_eq!(std::fs::read_to_string(&rs).unwrap(), body);
}

#[test]
fn image_builds_oversize_output_max_without_chain_admission() {
    // BTP WP2: the compiler no longer applies the chain's resource admission
    // — `image` packs any format-valid container. An output_max above the
    // L1 value_size records verbatim; whether the chain accepts the deploy
    // is `verify_userfunc_code`'s business (deploy-time), not this CLI's.
    let dir = project("outmax");
    let (ok, text, out) = run(
        &dir,
        "// fitshc: output_max = 2000\n\
         pub fn kern(input: &[u8], out: &mut [u8]) -> usize { 0 }\n",
    );
    assert!(ok, "{text}");
    assert!(text.contains("out 2000"), "{text}");
    assert!(out.exists(), "the packed container must exist");
}
