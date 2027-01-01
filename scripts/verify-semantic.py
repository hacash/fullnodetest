#!/usr/bin/env python3
"""Build the semantic integration targets and capture each directly in Zstandard.

The frozen digest is checked before any execution. A failing assertion keeps
its journal and its exit status. Each output directory must be new.
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
FROZEN = ROOT / "tests/semantic/baseline.sha256"
MANIFEST_HASH = "7ce9e3ad0c55d1d8d2fe0a6f85d424e6f19f3bb40b606d06a6e303a12becb997"


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as fp:
        for chunk in iter(lambda: fp.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def assert_frozen():
    if digest(FROZEN) != MANIFEST_HASH:
        raise SystemExit("The frozen baseline manifest changed")
    expected = {p: h for h, p in (l.split("  ", 1)
                for l in FROZEN.read_text().splitlines())}
    actual = {p.relative_to(ROOT).as_posix(): digest(p)
              for p in (ROOT / "semantics").rglob("*") if p.is_file()}
    if expected != actual:
        raise SystemExit(f"Frozen semantics changed: "
                         f"{sorted(set(expected.items()) ^ set(actual.items()))[:10]}")


def build(names, dest, jobs):
    binaries = {}
    cmd = ["cargo", "test", "--release", "--locked", "--no-run",
           "--message-format=json-render-diagnostics", "-j", str(jobs), "-p", "fullnodetest"]
    for name in names:
        cmd += ["--test", name]
    with (dest / "build.log").open("wb") as log:
        proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=log, cwd=ROOT,
                                env={**os.environ, "CARGO_INCREMENTAL": "0"})
        for line in proc.stdout:
            event = json.loads(line)
            name = event.get("target", {}).get("name")
            if name in names and event.get("executable"):
                binaries[name] = Path(event["executable"])
        rc = proc.wait()
    if rc or set(binaries) != set(names):
        raise SystemExit((dest / "build.log").read_text()[-3200:])
    return binaries


def capture(dest, name, binary, threads, filters, variables):
    dest.mkdir(exist_ok=True, parents=True)
    fifo = dest / (name + ".jsonl")
    journal = fifo.with_suffix(".jsonl.zst")
    if journal.exists():
        raise FileExistsError(journal)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SEMANTIC_")}
    env.update(variables)
    env["SEMANTIC_OUT"] = str(dest.resolve())
    cmd = [str(binary), f"--test-threads={threads}", *filters]
    run = {"name": name, "executable_sha256": digest(binary), "args": cmd[1:],
           "variables": variables, "frozen_sha256": digest(FROZEN)}
    stamp = dest / (name + ".json")
    stamp.write_text(json.dumps(run, indent=2) + "\n")
    started = time.monotonic()
    os.mkfifo(fifo)
    # Open both ends in this process so a binary that fails before its
    # first observation cannot leave the compressor blocked in open().
    r = os.open(fifo, os.O_RDONLY | os.O_NONBLOCK)
    w = os.open(fifo, os.O_WRONLY)
    os.set_blocking(r, True)
    with journal.open("xb") as output, (dest / (name + ".log")).open("wb") as log:
        zipper = subprocess.Popen(["zstd", "-T1", "-3", "-q", "-c"], stdin=r, stdout=output)
        os.close(r)
        try:
            proc = subprocess.run(cmd, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT, env=env)
        finally:
            os.close(w)
            zrc = zipper.wait()
            fifo.unlink()
    run.update(exit=proc.returncode, zstd_exit=zrc, bytes=journal.stat().st_size,
               journal_sha256=digest(journal), seconds=round(time.monotonic() - started, 3))
    stamp.write_text(json.dumps(run, indent=2) + "\n")
    print(f"{dest.name}/{name} exit={proc.returncode} size={run['bytes']} "
          f"elapsed={run['seconds']}s", flush=True)
    return int(bool(proc.returncode or zrc or run["bytes"] <= 16))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--build-jobs", type=int, default=3)
    ap.add_argument("--threads", type=int, default=3, help="Rust test threads per target")
    ap.add_argument("--parallel", type=int, default=2, help="Concurrent binaries")
    ap.add_argument("--target", action="append", choices=sorted(
        p.stem for p in (ROOT / "tests").glob("semantic_*.rs")))
    ap.add_argument("--var", action="append", default=[], help="SEMANTIC_KEY=value")
    ap.add_argument("filters", nargs=argparse.REMAINDER)
    opts = ap.parse_args()
    if not shutil.which("zstd"):
        ap.error("Install zstd to compress journals")
    assert_frozen()
    out = opts.out.resolve()
    out.mkdir(parents=True)
    var = dict(pair.split("=", 1) for pair in opts.var)
    if any(not k.startswith("SEMANTIC_") or k == "SEMANTIC_OUT" for k in var):
        ap.error("Only SEMANTIC_ controls can be specified")
    filters = opts.filters.copy()
    if filters[:1] == ["--"]:
        del filters[0]
    names = opts.target or sorted(p.stem for p in (ROOT / "tests").glob("semantic_*.rs"))
    binaries = build(names, out, opts.build_jobs)
    with concurrent.futures.ThreadPoolExecutor(max_workers=opts.parallel) as pool:
        jobs = [pool.submit(capture, out, name, binaries[name], opts.threads,
                            filters, var) for name in names]
        statuses = [job.result() for job in jobs]
    assert_frozen()
    return max(statuses)


if __name__ == "__main__":
    sys.exit(main())

