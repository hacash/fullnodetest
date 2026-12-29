#!/usr/bin/env python3
"""Run the Rust integration suites, including tests that build real RV64 kernels."""

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

PACK = Path(__file__).resolve().parents[1] / "fitshc-tests"


def compile_tests(suites, close_aot):
    cmd = ["cargo", "test", "--locked", "-p", "fitshc-tests", "--no-run", "--message-format=json"]
    if close_aot:
        cmd += ["--features", "close-rv64-aot"]
    if suites:
        for name in suites:
            cmd += ["--test", name]
    else:
        cmd += ["--tests"]
    binaries = {}
    with subprocess.Popen(cmd, cwd=PACK, stdout=subprocess.PIPE, text=True) as cargo:
        for line in cargo.stdout:
            event = json.loads(line)
            if event["reason"] == "compiler-message":
                print(event["message"]["rendered"], end="")
            if event["reason"] == "compiler-artifact" and event["target"]["kind"] == ["test"]:
                binaries[event["target"]["name"]] = Path(event["executable"])
        if cargo.wait():
            raise SystemExit("Rust integration build failed")
    tests = PACK / "tests"
    expected = set(suites) or ({p.stem for p in tests.glob("*.rs")}
                               | {p.parent.name for p in tests.glob("*/main.rs")})
    if not binaries or expected != binaries.keys():
        raise SystemExit(f"Check integration targets: {sorted(expected ^ binaries.keys())}")
    return binaries


def run(name, exe, cache, quick):
    # Build the harness with the workspace toolchain. Only its test processes
    # need the compiler that produced the reference RV64 images.
    env = dict(os.environ, FITSHC_CACHE=str(cache / name))
    if name != "fmt_hygiene":
        env["RUSTUP_TOOLCHAIN"] = env.get("FITSHC_TEST_TOOLCHAIN", "1.92.0")
    args = [exe, "--test-threads=1"]
    if not quick:
        args += ["--include-ignored"]
    result = subprocess.run(args, cwd=PACK, env=env, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True, errors="replace")
    match = re.search(r"test result: ok\. (\d+) passed; 0 failed; (\d+) ignored", result.stdout)
    if result.returncode or not match or (not quick and int(match[2])):
        print(f"FAIL {name}\n{result.stdout}", flush=True)
        return None
    print(f"PASS {name} ({match[1]} passed, {match[2]} ignored)", flush=True)
    return int(match[1])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suites", nargs="*", help="integration test names, e.g. golden_artifacts")
    parser.add_argument("--jobs", type=int, default=2, help="concurrent suites")
    parser.add_argument("--quick", action="store_true", help="skip the opt-in toolchain tests")
    parser.add_argument("--close-rv64-aot", action="store_true")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    binaries = compile_tests(args.suites, args.close_rv64_aot)
    failed = []
    passed = 0
    with tempfile.TemporaryDirectory(prefix="fitshc-integration-") as cache:
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            tasks = {pool.submit(run, name, exe, Path(cache), args.quick): name
                     for name, exe in sorted(binaries.items())}
            for task in as_completed(tasks):
                count = task.result()
                if count is None:
                    failed.append(tasks[task])
                else:
                    passed += count
    print(f"{len(binaries)-len(failed)}/{len(binaries)} suites passed, {passed} tests")
    if failed:
        print("Failing suites:", ", ".join(sorted(failed)))
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
