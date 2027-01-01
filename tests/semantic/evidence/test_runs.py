"""Prove actual Rust test membership for a completed, freshly stamped run.

The static plan records assigned names. Independently parse libtest's
per-test output and summary. Preserve the observed red assertion as failed.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re

from assurance import rows
from journals import ROOT, tsv

SUMMARY = re.compile(r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
                     r"(\d+) measured; (\d+) filtered out; finished in [0-9.]+s$", re.M)
ITEM = re.compile(r"^test ([^ \n]+) \.\.\. (ok|FAILED|ignored)(?:, .*)?$", re.M)
FROZEN = sha256((ROOT/"tests/semantic/baseline.sha256").read_bytes()).hexdigest()
FAILED = ("semantic_contracts", "ir::structured")


def sha(path):
    h = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024*1024), b""):
            h.update(chunk)
    return h.hexdigest()


def parse(log, expected):
    summary, = SUMMARY.findall(log)
    start, = re.findall(r"^running (\d+) tests?$", log, flags=re.M)
    parsed = ITEM.findall(log)
    assert len(parsed) == int(start) == len(dict(parsed))
    stats = Counter(v for name, v in parsed)
    for n, label in enumerate(("ok", "FAILED", "ignored"), 1):
        assert int(summary[n]) == stats[label]
    assert int(summary[4]) == 0 and bool(stats["FAILED"]) == (summary[0] == "FAILED")
    ran = {k:v for k,v in parsed if v != "ignored"}
    assert ran.keys() == expected, (ran.keys()-expected, expected-ran.keys())
    return ran, stats["ignored"], int(summary[5])


def inventory(root, controls):
    plans = defaultdict(set)
    for r in rows(root / "tests.tsv"):
        assert r["test"] not in plans[r["job"]]
        plans[r["job"]].add(r["test"])
    if controls:
        assert len(plans) == 7 and sum(map(len, plans.values())) == 19
        for name in list(plans):
            plans[f"frames/{name}/semantic_frames"].add("instrumented_blocks")
            plans[f"recheck/{name}/semantic_envelopes"].update({
                "validate_envelopes", "validation::synthetic_history_accepts_full_checks"})
    else:
        assert len(plans) in (100, 118)
        assert sum(map(len, plans.values())) == 292 + len(plans)-100
        assert len({(Path(p).name,t) for p,names in plans.items() for t in names}) == 233
    return plans


def check(root, controls):
    plans = inventory(root, controls)
    group = "controls" if controls else "core"
    base = root / "journals"
    assert {str(p.relative_to(base))[:-10] for p in base.rglob("*.jsonl.zst")} == plans.keys()
    assert not any(p.is_fifo() for p in base.rglob("*.jsonl"))
    errors = set()
    binaries = defaultdict(set)
    for job, expected in sorted(plans.items()):
        tag = Path(job).name
        record = base / (job+".json")
        stamp = json.loads(record.read_text())
        path = base / (job+".jsonl.zst")
        assert stamp["frozen_sha256"] == FROZEN and stamp["name"] == tag
        assert stamp["zstd_exit"] == 0 and path.stat().st_size == stamp["bytes"] > 0
        assert stamp["journal_sha256"] == sha(path)
        assert re.fullmatch(r"[a-f0-9]{64}", stamp["executable_sha256"])
        binaries[tag].add(stamp["executable_sha256"])
        log = base / (job+".log")
        text = log.read_text()
        ran, ignored, filtered = parse(text, expected)
        try:
            parse(text.replace(" ... ok", " ... FAILED", 1) if " ... ok" in text
                  else text.replace(" ... FAILED", " ... ok", 1), expected)
        except AssertionError:
            pass
        else:
            raise AssertionError(f"{job} did not detect an inconsistent test summary")
        failures = {(job,name) for name,v in ran.items() if v=="FAILED"}
        assert stamp["exit"] == (101 if failures else 0)
        if failures:
            assert failures == {FAILED} and not controls
            assert text.count("1 semantic discrepancies") == 1
            assert text.count("IR-015 expected error:CodeNotWithEnd (CodeNotWithEnd), "
                              'got ItrErr(JumpOverflow, "jump outside function at 0")') == 1
        errors.update(failures)
        log_hash = sha(log)
        for test, status in sorted(ran.items()):
            yield dict(group=group, job=job, binary=tag, test=test, result=status,
                       rust_exit=stamp["exit"], ignored_in_job=ignored, filtered_in_job=filtered,
                       executable_sha256=stamp["executable_sha256"], log_sha256=log_hash,
                       journal_sha256=stamp["journal_sha256"])
    assert all(len(ids)==1 for ids in binaries.values())
    assert errors == (set() if controls else {FAILED})
    assert len(binaries) == (9 if controls else 30)


def supplemental(auxiliary, guards):
    definitions = (
        ("auxiliary", auxiliary, "semantic_witnesses", {"primary_histories"}, "input"),
        ("auxiliary", auxiliary, "semantic_frames", {"instrumented_blocks"}, "input"),
        ("guards", guards, "auxiliary_guards",
         {"signed_controls", "validation::synthetic_history_accepts_full_checks"}, "plan"),
    )
    for group, root, binary, expected, plan in definitions:
        digests = set()
        for domain in ("receivers", "contracts", "assets", "ledger"):
            base = root/"journals"/domain
            stamp = json.loads((base/(binary+".json")).read_text())
            assert stamp["name"] == binary and stamp["frozen_sha256"] == FROZEN
            assert stamp["exit"] == stamp["zstd_exit"] == 0
            assert stamp["args"] == ["--test-threads=1"]
            capture = base/(binary+".jsonl.zst")
            assert capture.stat().st_size == stamp["bytes"] > 16
            assert sha(capture) == stamp["journal_sha256"]
            assert not capture.with_suffix("").is_fifo()
            digests.add(stamp["executable_sha256"])
            log = base/(binary+".log")
            tests, ignored, filtered = parse(log.read_text(), expected)
            assert ignored == filtered == 0 and all(r == "ok" for r in tests.values())
            input_file = base/(plan+".jsonl.zst")
            inputs = stamp["variables"]
            name = "SEMANTIC_AUXILIARY_PLAN" if plan == "plan" else "SEMANTIC_JOURNALS"
            assert Path(inputs[name]).parts[-2:] == (domain, input_file.name)
            if binary == "semantic_frames":
                assert inputs["SEMANTIC_FRAME_ALL"] == "1"
            if binary == "semantic_witnesses":
                assert inputs["SEMANTIC_CONTROLS"] == "1"
            pin = sha(input_file)
            for test in sorted(tests):
                yield dict(group=group, domain=domain, binary=binary, test=test,
                           result=tests[test], rust_exit=stamp["exit"], input_sha256=pin,
                           executable_sha256=stamp["executable_sha256"],log_sha256=sha(log),
                           journal_sha256=stamp["journal_sha256"])
        assert len(digests) == 1


def run(root, dest, controls):
    observed = list(check(root, False))
    if controls:
        observed += list(check(controls, True))
    tsv(dest, observed)
    for group in sorted({r["group"] for r in observed}):
        chosen = [r for r in observed if r["group"]==group]
        stats = Counter(r["result"] for r in chosen)
        print(group, len({r["job"] for r in chosen}), "jobs,", len(chosen),
              "observed assignments", dict(stats))
    print("Distinct target and name pairs", len({(r["binary"], r["test"]) for r in observed}))
    print("Matched the complete plan, including the red IR-015 assertion.")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("root", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument("--controls", type=Path)
    ap.add_argument("--supplement", type=Path, nargs=3, metavar=("AUXILIARY","GUARDS","TABLE"),
                    help="Additionally check the separate auxiliary and guard runs")
    args = ap.parse_args()
    run(args.root, args.output, args.controls)
    if args.supplement:
        extra, guards, table = args.supplement
        assert table.resolve() != args.output.resolve()
        jobs = list(supplemental(extra,guards))
        tsv(table,jobs)
        print("Extra assignments",len(jobs))

