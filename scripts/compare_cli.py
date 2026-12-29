#!/usr/bin/env python3
"""Compare CLI flags, builds and unsigned deployments from two fitshc binaries."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

GOLDEN = Path(__file__).resolve().parents[2] / "fullnodetest/fitshc-tests/tests/golden"


def compiler(binary):
    """Select the fixture policy on compilers exposing the role-aware CLI."""
    help_text = subprocess.run([binary, "--help"], capture_output=True, text=True, check=True)
    if "--address-policy" in help_text.stdout + help_text.stderr:
        return [binary, "--address-policy", "35:0:1:5"]
    return [binary]


def check_commands(work, binaries):
    """Check the reference surface without pinning help text or its language."""
    def help_output(binary, args):
        result = subprocess.run([*binary, *args, "--help"], cwd=work,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                text=True, timeout=30)
        return result.returncode, result.stdout

    def commands(help_text):
        return set(re.findall(r"^\s*fitshc ([a-z][a-z-]*)\b", help_text, re.MULTILINE))

    def flags(help_text):
        return set(re.findall(r"(?<![\w-])--[a-z][a-z0-9-]*", help_text))

    def check(args):
        status, reference = help_output(binaries["old"], args)
        current_status, current = help_output(binaries["new"], args)
        missing = flags(reference) - flags(current)
        # Some commands only have global help and deliberately return 1.
        if status != current_status or missing:
            raise RuntimeError(f"fitshc {' '.join(args)} --help: exit {status} -> "
                               f"{current_status}, missing flags {sorted(missing)}")
        return reference, current

    reference, current = check([])
    expected = commands(reference)
    missing = expected - commands(current)
    if not expected or missing:
        raise RuntimeError(f"Check reference command list, missing {sorted(missing)}")
    for command in sorted(expected):
        check([command])
    print(f"CLI: {len(expected)} reference commands, no missing help flags", flush=True)


def kernel_env(work, variant):
    # The committed kernel manifests pin this Rust version.
    return dict(os.environ, FITSHC_CACHE=str(work / ("cache-" + variant)),
                RUSTUP_TOOLCHAIN=os.environ.get("FITSHC_TEST_TOOLCHAIN", "1.92.0"))


def build_artifacts(work, golden, binaries, targets):
    for name, binary in binaries.items():
        for flags in ([], ["--debug"]):
            subprocess.run([*binary, "build", "--all", *flags, "--target", targets[name]],
                           cwd=golden, env=kernel_env(work, name),
                           stdout=subprocess.DEVNULL, check=True)
    # The signing hash depends on the five-byte wall-clock timestamp after
    # the transaction type. Run both deploys together and retry if they
    # straddle a second boundary, so we can compare every byte.
    for unit in ("App", "Client"):
        for _ in range(5):
            jobs = [subprocess.Popen([*binary, "deploy", "--unit", unit, "--target", targets[name]],
                                     cwd=golden, env=kernel_env(work, name),
                                     stdout=subprocess.DEVNULL)
                    for name, binary in binaries.items()]
            statuses = [job.wait() for job in jobs]
            if any(statuses):
                raise RuntimeError(f"deploy failed for {unit}, old and new exit codes {statuses}")
            stamps = {(target / "release" / f"{unit}.tx").read_bytes()[1:6]
                      for target in targets.values()}
            if len(stamps) == 1:
                break
        else:
            raise RuntimeError(f"Could not get matching transaction timestamps for {unit}")
    return {name: {p.relative_to(target): p.read_bytes()
                   for p in target.rglob("*") if p.is_file()}
            for name, target in targets.items()}


def dependency_index(files):
    # Release is built first. A debug kernel identical to the release image
    # can hit its cache even during the initial build.
    index = {}
    for path, content in files.items():
        if path.name.endswith(".build.json"):
            for kernel in json.loads(content).get("kernels", []):
                if kernel.get("deps"):
                    index[kernel["name"], kernel["image_id"]] = kernel["deps"]
    return index


def normalized_manifest(golden, raw, first_build):
    """Resolve dependencies from the cold reference when a cache hit omitted them."""
    doc = json.loads(raw)
    for kernel in doc.get("kernels", []):
        key = kernel["name"], kernel["image_id"]
        if key in first_build and "deps" not in kernel:
            kernel["deps"] = [dict(item) for item in first_build[key]]
        for dep in kernel.get("deps", []):
            path = (golden / dep["path"]).resolve(strict=True)
            if hashlib.sha256(path.read_bytes()).hexdigest() != dep["sha256"]:
                raise ValueError(f"Wrong dependency digest for {path}")
            dep["path"] = str(path.relative_to(golden) if path.is_relative_to(golden) else path)
    return doc


def compare(work, binaries):
    check_commands(work, binaries)
    golden = work / "golden"
    shutil.copytree(GOLDEN, golden, ignore=shutil.ignore_patterns("target"))
    different = False
    cold = {}
    for phase in ("cold", "warm"):
        targets = {name: work / f"{phase}-{name}" for name in binaries}
        results = build_artifacts(work, golden, binaries, targets)
        if phase == "cold":
            cold = results
            dependencies = dependency_index(cold["old"])
        old, new = results["old"], results["new"]
        normalized = []
        mismatches = []
        for path in sorted(old.keys() | new.keys()):
            if old.get(path) == new.get(path):
                continue
            if path.name.endswith(".build.json") and path in old and path in new:
                reference = normalized_manifest(golden, old[path], dependencies)
                if reference == json.loads(new[path]):
                    normalized.append(str(path))
                    continue
            mismatches.append(str(path))
        print(f"{phase}: {len(new)} files, dependency paths/lists normalized in {normalized}, "
              f"unexpected differences {mismatches}", flush=True)
        different |= bool(mismatches)
    # Deployment files contain a timestamp. All other output from the current
    # compiler must be identical across builds, including manifest bytes.
    def builds(files):
        return {p: data for p, data in files.items()
                if p.suffix != ".tx" and not p.name.endswith(".submit.json")}

    if builds(cold["new"]) != builds(results["new"]):
        print("Cached build differs from uncached build")
        different = True
    return int(different)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    args = parser.parse_args()
    binaries = {n: getattr(args, n).resolve(strict=True) for n in ("old", "new")}
    if binaries["old"].samefile(binaries["new"]):
        parser.error("old and new must be distinct executables")
    with tempfile.TemporaryDirectory(prefix="fitshc-artifacts-") as work:
        return compare(Path(work), {k: compiler(v) for k, v in binaries.items()})


if __name__ == "__main__":
    raise SystemExit(main())
