#!/usr/bin/env python3
"""Verify the 122 FitSH compatibility entries with their original state and flags."""

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
PACKS = {
    "defi-tests": 19,
    "fitshc-tests/tests/guard-matrix": 78,
    "fitshc-tests/tests/golden": 12,
    "fitshc-tests/tests/p2sh_accept": 1,
    "fitshc-tests/tests/painpoints-corpus": 6,
    "fitshc-tests/tests/rv64-struct": 6,
}

def defi_states():
    directory = ROOT / "defi-tests"
    states = {}
    for row in (directory / "cases.tsv").read_text().splitlines():
        entry, state = row.split("\t")
        if entry in states or not (directory / entry).is_file() or not (directory / state).is_file():
            raise SystemExit(f"invalid DeFi fixture: {entry} / {state}")
        states[entry] = state
    if len(states) != PACKS["defi-tests"]:
        raise SystemExit("DeFi state map and entry count differ")
    return states


def cases():
    states = defi_states()
    for pack, expected in PACKS.items():
        files = sorted((ROOT / pack).rglob("*.test.fitsh"))
        if len(files) != expected:
            raise SystemExit(f"{pack}: expected {expected} test files, found {len(files)}")
        for path in files:
            name = path.relative_to(ROOT / pack).as_posix().removesuffix(".test.fitsh")
            flags = []
            if pack == "defi-tests":
                state = states[f"{name}.test.fitsh"]
                flags = ["--state", f"defi-tests/{state}"]
            elif pack.endswith("/guard-matrix"):
                level = re.search(r"_l([0-3])$", name)
                flags = ["--guard-level", f"L{level[1] if level else 2}"]
            elif pack.endswith("/rv64-struct") and name == "s3_param":
                flags = ["--guard-level", "L3"]
            elif pack.endswith("/golden") and name == "release":
                flags = ["--release"]
            yield path.relative_to(ROOT).as_posix(), flags


def lock_path(name, flags):
    return ROOT / (name + (".release.lock" if "--release" in flags else ".lock"))


def snapshot(directories):
    files = {}
    for directory in directories:
        for path in directory.rglob("*"):
            if ".testvariant" in path.name:
                raise SystemExit(f"unexpected test variant: {path}")
            if path.is_file():
                files[path] = (path.stat().st_mtime_ns, hashlib.sha256(path.read_bytes()).digest())
    return files


def run(binary, mode, name, flags):
    lock = lock_path(name, flags)
    cmd = [binary, "--address-policy", "35:0:1:5", "test", name, *flags, *mode, "--json"]
    # Only this entry builds Rust. The compiler version changes the image
    # hash and deployment cost, both of which the original baseline pins.
    env = None
    if name.endswith("/golden/kernel.test.fitsh"):
        env = dict(os.environ, RUSTUP_TOOLCHAIN=os.getenv("FITSHC_TEST_TOOLCHAIN", "1.92.0"))
    result = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True, text=True)
    report = json.loads(result.stdout) if result.stdout else {}
    if (result.returncode or not report.get("passed") or report.get("failed")
            or report.get("errors") or report.get("lock_mismatch") or report.get("not_blessed")):
        raise RuntimeError(result.stderr + result.stdout)
    with lock.open() as stream:
        if stream.readline().strip() != "# fitshc test lock":
            raise RuntimeError(f"expected a structured lock at {lock}")
    return report["passed"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("filters", nargs="*", help="run paths containing any of these strings")
    parser.add_argument("--fitshc", default=os.getenv("FITSHC", Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target")) / "release/fitshc"))
    parser.add_argument("--jobs", type=int, default=2, help="concurrent test files")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--locked", action="store_true", help="check existing locks (default)")
    mode.add_argument("--bless", action="store_true", help="write structured locks")
    mode.add_argument("--check-readonly", action="store_true",
                      help="run default and locked modes and check for changes to fixture files")
    args = parser.parse_args()
    binary = Path(args.fitshc).resolve()
    if not os.access(binary, os.X_OK) or not binary.is_file():
        parser.error(f"missing executable {binary}, use --fitshc PATH")
    entries = [(name, flags) for name, flags in cases()
               if not args.filters or any(part in name for part in args.filters)]
    if not entries or args.jobs < 1:
        parser.error("select at least one entry and use a positive --jobs")
    modes = [["--bless"]] if args.bless else [["--locked"]]
    if args.check_readonly:
        for name, flags in entries:
            if not lock_path(name, flags).is_file():
                parser.error(f"missing lock for {name}")
        directories = {ROOT / pack for pack in PACKS
                       if any(name.startswith(pack + "/") for name, _ in entries)}
        before = snapshot(directories)
        modes = [[], ["--locked"]]
    passed = failed = 0
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        tasks = {}
        for name, flags in entries:
            for options in modes:
                label = name
                if args.check_readonly:
                    label += " " + (options[0] if options else "default")
                tasks[pool.submit(run, binary, options, name, flags)] = label
        for task in as_completed(tasks):
            try:
                count = task.result()
                passed += count
                print(f"PASS {tasks[task]} ({count})", flush=True)
            except (ValueError, OSError, RuntimeError) as err:
                failed += 1
                print(f"FAIL {tasks[task]}\n{err}", flush=True)
    unit = "runs" if args.check_readonly else "files"
    print(f"{len(tasks) - failed}/{len(tasks)} {unit} passed, {passed} roots")
    if args.check_readonly:
        after = snapshot(directories)
        changes = [str(p) for p in before.keys() | after.keys() if before.get(p) != after.get(p)]
        if changes:
            raise SystemExit(f"fixture files changed: {sorted(changes)}")
        print("Fixture files unchanged")
    return int(failed > 0)


if __name__ == "__main__":
    raise SystemExit(main())
