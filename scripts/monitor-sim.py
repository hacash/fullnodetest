#!/usr/bin/env python3
"""Run one full Linux simulation and correlate resident memory with /latest."""
import argparse
import csv
import http.client
from itertools import groupby
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]


def latest(port):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=0.5)
    try:
        conn.request("GET", "/latest")
        body = json.loads(conn.getresponse().read())
        if body.get("ret") == 0:
            return body["height"], body["stable_height"]
    except (OSError, http.client.HTTPException, ValueError, KeyError):
        # Startup, shutdown, or a publication racing the read. Never carry
        # an old height forward into a new memory measurement.
        pass
    finally:
        conn.close()
    return "", ""


def memory(pid):
    status = Path(f"/proc/{pid}/status").read_text()
    fields = dict(re.findall(r"^(\w+):\s+(\d+) kB$", status, re.M))
    return [fields.get(k, "") for k in ("VmRSS", "RssAnon", "RssFile", "VmSwap", "VmHWM")]


def monitor(proc, port, out, interval):
    start = time.monotonic()
    with (out / "memory.tsv").open("w", buffering=1) as stream, (out / "run.log").open() as log:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(["seconds", "pid", "height", "stable_height", "completed", "failed",
                         "rss_kib", "anon_kib", "file_kib", "swap_kib", "peak_rss_kib", "phase"])
        completed = failed = 0
        phase = "startup"
        while proc.poll() is None:
            for line in log:
                if line.startswith("[AutoTest] Found "):
                    phase = "tests"
                if re.fullmatch(r"\[AutoTest\] \S+ - (PASS|FAIL)\n", line):
                    completed += 1
                    failed += int(line.endswith("FAIL\n"))
                if line.startswith("[AutoTest] Testing completed"):
                    phase = "report"
            height, stable = latest(port)
            try:
                readings = memory(proc.pid)
            except (ProcessLookupError, FileNotFoundError):
                break
            writer.writerow([round(time.monotonic() - start, 3), proc.pid, height, stable,
                             completed, failed, *readings, phase])
            time.sleep(interval)


def height_growth(samples, min_blocks=80):
    """Weight long stretches within a scenario by the number of blocks observed."""
    windows = blocks = growth = 0
    valid = (r for r in samples if r["phase"] == "tests" and r["height"]
             and r["anon_kib"] and r["swap_kib"])
    for _, group in groupby(valid, key=lambda r: r["completed"]):
        rows = list(group)
        start, end = rows[0], rows[-1]
        count = int(end["height"]) - int(start["height"])
        if count >= min_blocks:
            windows += 1
            blocks += count
            growth += sum(int(end[k]) - int(start[k]) for k in ("anon_kib", "swap_kib"))
    return windows, blocks, growth


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "release/fullnodetest")
    parser.add_argument("--out", type=Path, default=Path("target/test_reports/single-chain"))
    parser.add_argument("--expect", type=int)
    parser.add_argument("--interval", type=float, default=1.0)
    parser.add_argument("--port", type=int, default=18088)
    args = parser.parse_args()
    if not Path("/proc/self/status").exists() or not 0 < args.interval < float("inf"):
        parser.error("requires Linux /proc and a positive sampling interval")
    if not 1 <= args.port <= 65535:
        parser.error("use a nonzero TCP port")
    if not args.binary.is_file():
        parser.error(f"build the simulation binary first: {args.binary}")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    cfg = (ROOT / "fullnodetest.sim.ini").read_text()
    cfg = re.sub(r"(?m)^listen_port\s*=.*$", f"listen_port = {args.port}", cfg)
    cfg = re.sub(r"(?m)^report_path\s*=.*$", lambda _: f"report_path = {out / 'report.html'}", cfg)
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / "single.ini"
        path.write_text(cfg)
        # The launcher execs the node in place, so /proc always refers to
        # the process running the scenarios, including with --binary.
        env = dict(os.environ, FULLNODETEST_BIN=str(args.binary.resolve()))
        with (out / "run.log").open("w") as log:
            proc = subprocess.Popen([ROOT / "scripts/run-sim.sh", path], cwd=ROOT, env=env,
                                    stdout=log, stderr=subprocess.STDOUT)
            try:
                monitor(proc, args.port, out, args.interval)
            finally:
                if proc.poll() is None:
                    proc.terminate()
                proc.wait()
    log = (out / "run.log").read_text()
    cases = re.findall(r"^\[AutoTest\] (\S+) - (PASS|FAIL)$", log, re.M)
    found = re.search(r"\[AutoTest\] Found (\d+) tests to run", log)
    failed = sum(s == "FAIL" for _, s in cases)
    print(f"pid={proc.pid} completed={len(cases)} failed={failed} exit={proc.returncode} reports={out}")
    if (not found or not cases or len(cases) != int(found[1])
            or len({name for name, _ in cases}) != len(cases)
            or (args.expect is not None and len(cases) != args.expect)
            or "[AutoTest] Testing completed" not in log):
        sys.exit("Incomplete or duplicate scenario coverage")
    with (out / "memory.tsv").open() as stream:
        readings = [row for row in csv.DictReader(stream, delimiter="\t") if row["rss_kib"]]
    samples = [row for row in readings if row["height"]]
    if len(samples) < 2 or not any(row["phase"] == "report" for row in samples):
        sys.exit("Missing height samples or final measurement. Check the sampling interval.")
    heights = [int(row["height"]) for row in samples]
    if any(a > b for a, b in zip(heights, heights[1:])):
        sys.exit("Height regressed during the simulation")
    # Swapped-out anonymous pages disappear from RSS. Compare the sum at
    # each instant, not the sum of two independent high-water marks.
    anon_swap = [int(row["anon_kib"]) + int(row["swap_kib"]) for row in readings
                 if row["anon_kib"] and row["swap_kib"]]
    peak = max(int(row["peak_rss_kib"]) for row in readings)
    print(f"height={heights[-1]} samples={len(samples)} "
          f"rss={int(samples[-1]['rss_kib']) / 1024:.1f} MiB "
          f"peak_rss={peak / 1024:.1f} MiB")
    if anon_swap:
        print(f"peak_anon_plus_swap={max(anon_swap) / 1024:.1f} MiB")
    windows, blocks, growth = height_growth(samples)
    if blocks:
        print(f"height_windows={windows} observed_blocks={blocks} "
              f"anon_plus_swap_growth={growth / blocks:.3f} KiB/block")
    return int(bool(proc.returncode or failed))


if __name__ == "__main__":
    sys.exit(main())
