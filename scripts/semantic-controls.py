#!/usr/bin/env python3
"""Supplement the fixed release matrix with distinguishing signed controls.

These experiments depend on the main campaign. Their alternate programs and
additional assertions must not replace the opening of any frozen case.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import json
from pathlib import Path
import runpy
import subprocess
import sys
import traceback

RUN = runpy.run_path(str(Path(__file__).with_name("verify-semantic.py")))
ROOT = RUN["ROOT"]
HERE = ROOT / "tests/semantic/evidence"
sys.path.insert(0,str(HERE))
import frames
import replay
from census import inventory
from journals import source, tsv
from witnesses import table

TARGETS = (
    "approval_identity", "cleanup_identity", "opcode_identity",
    "readback_history", "hvm_history", "cross_history", "ledger_history",
)
OBSERVE = "semantic_frames"
REPLAY = "semantic_envelopes"


def command(program, args, log):
    with log.open("wb") as output:
        rc = subprocess.call([sys.executable, "-B", HERE / (program+".py"), *args],
                             cwd=ROOT, stdout=output, stderr=subprocess.STDOUT)
        if rc:
            raise RuntimeError(f"See {log}, exit {rc}")


def inventory_tests(out, selected, binaries):
    rows = []
    for name in selected:
        tests = subprocess.check_output(
            [binaries[name], "--list", "--format", "terse"], cwd=ROOT, text=True)
        names = [line.removesuffix(": test") for line in tests.splitlines() if line.endswith(": test")]
        assert names and len(names) == len(set(names)), name
        rows.extend(dict(job=name, test=t) for t in sorted(names))
    tsv(out / "tests.tsv", rows)


def capture(root, j, name, threads, binaries):
    variables = {}
    if name == "approval_identity":
        plan = j.parent / "identity.jsonl"
        command("identity", ["plan",root,plan], j.parent / "identity-plan.log")
        variables.update(SEMANTIC_IDENTITY_PLAN=str(plan))
    if name == "readback_history":
        variables.update(SEMANTIC_ASSET_PARENT=str(source(root,"semantic_assets")))
    if RUN["capture"](j,name,binaries[name],threads,["--include-ignored"],variables):
        raise RuntimeError(f"Failed capture of {name}")
    env = dict(SEMANTIC_JOURNALS=str(source(j,name)))
    if RUN["capture"](j/"recheck"/name,REPLAY,binaries[REPLAY],1,[],env):
        raise RuntimeError(f"Envelope control failed for {name}")
    env["SEMANTIC_FRAME_ALL"] = "1"
    if RUN["capture"](j/"frames"/name,OBSERVE,binaries[OBSERVE],1,[],env):
        raise RuntimeError(f"Frame control failed for {name}")


def checked_stamp(p):
    meta = json.loads(Path(str(p).removesuffix(".jsonl.zst")+".json").read_text())
    assert meta["name"]+".jsonl.zst" == p.name
    assert meta["exit"] == meta["zstd_exit"] == 0
    assert meta["bytes"] == p.stat().st_size
    assert meta["frozen_sha256"] == RUN["MANIFEST_HASH"]
    assert meta["journal_sha256"] == RUN["digest"](p)
    return meta["journal_sha256"], meta["executable_sha256"]


def audit(root, j, out, name):
    programs = source(j,name)
    trace = j / "frames" / name
    streams = [programs,source(j/"recheck"/name,REPLAY),source(trace,OBSERVE)]
    for p in streams:
        checked_stamp(p)
    stats = [inventory(j,p) for p in streams]
    tsv(out/(name+"-inventory.tsv"),stats)
    for row in stats:
        assert row["rows"] == row["MATCH"] and row["rows"] > 0
    paired = replay.verify(j,name,supplement=programs)
    tsv(out/(name+"-paired.tsv"),[paired])
    results = out / (name+"-frames")
    results.mkdir()
    with ExitStack() as stack:
        emit = {k:stack.enter_context(table(results,k,("id block tx "+v).split()))
                for k,v in frames.FIELDS.items()}
        measured = list(frames.cases(trace,False,emit,{}, {},supplement=programs))
        assert len(measured) == paired["rows"]
        assert sum(r["blocks"] for r in measured) == paired["Q"]
        tsv(results/"cases.tsv",measured)
    result = out / (name+".tsv")
    reader = "identity" if name=="approval_identity" else name
    cmd = ["check"] if name=="approval_identity" else []
    command(reader,[*cmd,root,j,result],out/(name+".log"))
    return {**paired,"frames":sum(r["prepare"] for r in measured),
            "yields":sum(r["yield"] for r in measured),
            "sha256":RUN["digest"](programs),"checked_sha256":RUN["digest"](result)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--journals",type=Path,required=True,help="Completed primary journals")
    parser.add_argument("--out",type=Path,required=True,help="New output folder")
    parser.add_argument("--audit",type=Path,help="Previously captured supplementary journals")
    parser.add_argument("--only",action="append",choices=TARGETS)
    parser.add_argument("--build-jobs",type=int,default=1)
    parser.add_argument("--parallel",type=int,default=2)
    parser.add_argument("--threads",type=int,default=1)
    opt = parser.parse_args()
    if min(opt.build_jobs,opt.parallel,opt.threads)<1 or not __debug__:
        parser.error("Use positive worker counts and enable Python assertions")
    RUN["assert_frozen"]()
    selected = opt.only or TARGETS
    assert len(set(selected)) == len(selected)
    root = opt.journals.resolve(strict=True)
    out = opt.out.resolve()
    out.mkdir(parents=True)
    checks = out / "checks"
    checks.mkdir()
    j = opt.audit.resolve(strict=True) if opt.audit else out / "journals"
    if not opt.audit:
        binaries = RUN["build"]([*selected,OBSERVE,REPLAY],out,opt.build_jobs)
        inventory_tests(out, selected, binaries)
    def work(name):
        try:
            if not opt.audit:
                capture(root,j,name,opt.threads,binaries)
            return audit(root,j,checks,name)
        except Exception:
            traceback.print_exc()
            return None
    with ThreadPoolExecutor(max_workers=opt.parallel) as workers:
        rows = list(workers.map(work,selected))
    passed = [row for row in rows if row is not None]
    if passed:
        tsv(checks/"controls.tsv",passed)
    failed = [k for k,r in zip(selected,rows) if r is None]
    (out/"failures.json").write_text(json.dumps(failed,indent=2)+"\n")
    RUN["assert_frozen"]()
    return int(bool(failed))


if __name__=="__main__":
    sys.exit(main())
