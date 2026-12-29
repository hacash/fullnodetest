#!/usr/bin/env python3
"""Rehearse an edition from empty directories and keep the actual Cargo locks."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
TOOLS = ROOT / "fullnodetest" / "tools"
PY = sys.executable
RELEASE = ROOT / "fullnode/release/devkit.py"


def run(*command, reject=None, **kwargs):
    p = subprocess.run(command, capture_output=True, text=True, **kwargs)
    if reject:
        if p.returncode and reject in p.stderr:
            return
        raise RuntimeError(f"expected rejection {reject!r}: {p}")
    if p.returncode:
        sys.stderr.write(p.stdout + p.stderr)
        p.check_returncode()
    return p.stdout


def verify(bundle, output, work):
    output.mkdir(parents=True)
    version = json.loads((bundle / "edition.json").read_text())["version"]

    def install(source, *components, **kwargs):
        fragment = run(PY, source / "devkit.py", "install", work / "vendor", *components,
                       cwd=work, **kwargs)
        if fragment:
            entries = tomllib.loads(fragment)["workspace"]["dependencies"]
            for name, spec in entries.items():
                file = work / spec["path"] / "Cargo.toml"
                assert tomllib.loads(file.read_text())["package"]["name"] == name

    def cargo(*args):
        return run("cargo", args[0], "--offline", *args[1:], cwd=work)

    def verify_sources(label):
        host = run("rustc", "-vV").split("host: ")[1].splitlines()[0]
        graph = json.loads(cargo("metadata", "--locked", "--filter-platform", host, "--format-version", "1"))
        seen = set()
        for pkg in graph["packages"]:
            if pkg["source"] is not None:
                continue
            key = pkg["name"]
            if key in seen:
                raise RuntimeError(f"duplicate source: {key}")
            seen.add(key)
            if key.startswith("derived-") or key == "consumer":
                continue
            path = Path(pkg["manifest_path"]).resolve()
            if not path.is_relative_to((work / "vendor/current").resolve()):
                raise RuntimeError(f"unexpected path: {path}")
        shutil.copyfile(work / "Cargo.lock", output / f"{label}.lock")
        print(label, "passed", flush=True)

    # The slim SDK archive and later additions use the identical edition.
    archive = run(PY, ROOT/"sdk/pack-rust.py", "--edition", bundle, work).strip()
    with tarfile.open(archive) as package:
        package.extractall(work, filter="data")
    slim = work / "kit"
    install(slim, "sdk")
    install(slim, "sdk", "--switch-from", "unexpected", reject="unexpected current version")
    install(slim, "unknown", reject="unknown components")
    src = work / "vendor/current"
    key = src / "protocol/base/src/lib.rs"
    original = key.stat().st_ino
    assert not (src / "kit").exists()
    assert not (src / "hvm/src").exists()
    assert not (src / "fitshc/compiler").exists()
    (work / "src").mkdir()
    (work / "src/lib.rs").write_text("pub use hacash_sdk::CodecProfile;\n")
    manifest = work / "Cargo.toml"
    manifest.write_text("""[workspace]
resolver = "2"
exclude = ["vendor"]
[package]
name = "consumer"
version = "0.1.0"
edition = "2021"
[dependencies]
hacash-sdk = { path = "vendor/current/sdk" }
""")
    cargo("check")
    verify_sources("sdk")
    install(bundle, "compiler")
    assert key.stat().st_ino == original
    manifest.write_text(manifest.read_text() + 'fitsh-compiler = { path = "vendor/current/fitshc/compiler" }\n')
    (work/"src/lib.rs").write_text("pub use hacash_sdk::CodecProfile;\npub use fitsh_compiler::lang::bytecode_for;\n")
    cargo("check")
    verify_sources("sdk-compiler")
    install(bundle, "node")
    manifest.write_text(manifest.read_text().split("fitsh-compiler")[0] +
                        'node = { path = "vendor/current/kit/node", features = ["execute"] }\n')
    (work/"src/lib.rs").write_text("pub use hacash_sdk::CodecProfile;\npub use node::*;\n")
    cargo("check")
    verify_sources("sdk-node")
    install(bundle, "hvm", "devchain", "hacash")
    assert key.stat().st_ino == original
    # These are the user's own crates. Only their direct paths are set here.
    # Never edit the installed components.
    for name in ["actions", "wallet", "node", "hvm"]:
        package = work / name
        shutil.copytree(TOOLS/"derived"/name, package, ignore=shutil.ignore_patterns("target", "Cargo.lock"))
        file = package / "Cargo.toml"
        file.write_text(file.read_text().replace("[workspace]", "").replace("../../../../", "../vendor/current/"))
    for helper in ["preset.rs", "network.rs", "diamond-1.hex"]:
        shutil.copy2(TOOLS/"derived"/helper, work/helper)
    manifest.write_text("""[workspace]
resolver = "2"
members = ["actions","wallet","node","hvm"]
exclude = ["vendor"]
""")
    for package in ["derived-wallet", "derived-node", "derived-hosts"]:
        cargo("check", "-p", package)
    cargo("check", "--workspace", "--all-features")
    verify_sources("joint")
    cargo("test", "-p", "derived-wallet", "--locked", "--lib")
    cargo("test", "-p", "derived-node", "--locked", "--test", "network", "--", "--test-threads=1")
    cargo("test", "-p", "derived-hosts", "--locked", "--all-features", "--lib")
    # Same label with a different manifest, accidental upgrade, explicit
    # upgrade, rollback and a user edit. No test changes the source checkout.
    file = slim/"edition.json"
    original_manifest = file.read_bytes()
    file.write_bytes(original_manifest + b"\n")
    install(slim, "sdk", reject="source conflict")
    file.write_bytes(original_manifest)
    other = work / "next"
    run(PY, RELEASE, "freeze", "next-probe", other, "--working-tree")
    regenerated = work / "regenerated"
    run(PY, RELEASE, "freeze", "next-probe", regenerated, "--working-tree")
    assert (regenerated/"edition.json").read_bytes() == (other/"edition.json").read_bytes()
    install(other, "sdk", reject="--switch-from")
    install(other, "sdk", "--switch-from", version)
    cargo("check", "--workspace", "--locked")
    install(bundle, "sdk", "--switch-from", "next-probe")
    cargo("check", "--workspace", "--locked")
    assert key.stat().st_ino == original
    with key.open("a") as f:
        f.write("// local change\n")
    install(other, "sdk", "--switch-from", version, reject="managed sources changed")
    assert key.read_text().endswith("// local change\n")
    shutil.copyfile(bundle/"edition.json", output/"edition.json")
    print("Verified signed action, live nodes, host targets, source conflicts, upgrade and rollback")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("output", type=Path, help="new directory for evidence and locks")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        os.environ.setdefault("CARGO_TARGET_DIR", str(Path(work)/"target"))
        verify(args.bundle.resolve(), args.output.resolve(), Path(work))
