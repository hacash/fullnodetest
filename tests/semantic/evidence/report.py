"""Reconcile the execution plan, streams, scope tables and publication counts.

Every job has a corresponding journal. A development run may have partitioned
the R11 grid across processes. A fresh campaign emits a single combined file.
A later pass over a block never increases the primary case count.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import runpy

from assurance import rows, unique
from journals import ROOT, tsv
from replay import PRIMARY

CAMPAIGN = runpy.run_path(str(ROOT / "scripts/semantic-campaign.py"))
RUN = CAMPAIGN["RUN"]
COUNTERS = ("rows MATCH MISMATCH BLOCKED INCOMPLETE blocks ACCEPT REJECT admission "
            "model openings receipt_sets observed bytes").split()
VERDICTS = "MATCH MISMATCH INCOMPLETE BLOCKED".split()


def plan(j):
    jobs = list(CAMPAIGN["matrix"](1)) + list(CAMPAIGN["companions"](j))
    jobs += list(CAMPAIGN["probes"](j, 1)) + list(CAMPAIGN["probe_controls"](j))
    expected = {x.label+".jsonl.zst" for x in jobs}
    assert len(expected) == len(jobs)
    chunks = sorted(j.glob("receivers_r11_part*/semantic_receivers.jsonl.zst"))
    if chunks:
        expected.remove("receivers_r11_pairs/semantic_receivers.jsonl.zst")
        expected.add("receivers_r11_first/semantic_receivers.jsonl.zst")
        expected.update(f"receivers_r11_part{i}/semantic_receivers.jsonl.zst" for i in range(1,19))
    return expected


def stamps(j, totals):
    for path, item in sorted(totals.items()):
        file = j / path
        size = file.stat().st_size
        digest = RUN["digest"](file)
        stamp = Path(str(file).removesuffix(".jsonl.zst")+".json")
        if not stamp.is_file():
            stamp = j.parent / "logs" / stamp.relative_to(j)
        binary = rc = duration = "-"
        if stamp.is_file():
            meta = json.loads(stamp.read_text())
            assert meta["name"]+".jsonl.zst" == file.name
            assert meta["zstd_exit"] == 0 and meta["bytes"] == size, path
            assert meta["frozen_sha256"] == RUN["MANIFEST_HASH"]
            assert meta["journal_sha256"] == digest, path
            rc = meta["exit"]
            binary = meta["executable_sha256"]
            duration = meta["seconds"]
            assert (rc != 0) == bool(int(item["MISMATCH"])), (path, rc)
        yield dict(**item, compressed_bytes=size, compressed_sha256=digest,
                   binary_sha256=binary, exit=rc, seconds=duration)


def classify(items):
    groups = defaultdict(Counter)
    for path, item in items.items():
        stats = Counter({key:int(item[key]) for key in COUNTERS})
        assert sum(stats[k] for k in VERDICTS) == stats["rows"]
        assert stats["blocks"] == stats["ACCEPT"] + stats["REJECT"]
        assert stats["admission"] <= stats["REJECT"]
        group = item["category"]
        groups[group].update(stats)
        groups[group]["journals"] += 1
    for group, count in sorted(groups.items()):
        yield dict(category=group, journals=count["journals"],
                   **{key:count[key] for key in COUNTERS}, executes=count["blocks"]-count["admission"])


def paired(q, totals):
    for name in PRIMARY:
        item, = rows(q / ("paired-"+name.replace("/", "-")+".tsv"))
        assert name == item["name"]
        key = "recheck/"+name+"/semantic_envelopes.jsonl.zst"
        n = int(totals[key]["blocks"])
        assert n == int(item["Q"])+int(item["E"]) == int(totals[key]["MATCH"]), key
        executed = int(item["blocks"]) - int(item["admission"]) - int(item["model_blocks"])
        assert int(item["Q"]) == executed, name
        assert int(item["Q"]) == int(item["E"])+int(item["original_headers"]), name
        yield dict(item, rechecked=n)


def rollups(q):
    main = unique(q/"results.tsv")
    claims = unique(q/"assurance.tsv")
    assert main.keys() == claims.keys()
    excluded = list(rows(q/"exceptions.tsv"))
    assert excluded == [r for r in main.values() if r["status"] != "MATCH"]
    columns = ("basis", "reach", "domain", "initial", "portfolio_role", "interpretation")
    for axis in columns:
        groups = defaultdict(Counter)
        for k, r in claims.items():
            assert r["status"] == main[k]["status"]
            group = groups[r[axis]]
            group[r["status"]] += 1
            group.update({key:int(r[key]) for key in ("quantities", "sibling_pairs", "frames")})
        for key, stats in sorted(groups.items()):
            yield dict(dimension=axis, value=key, cases=sum(stats[t] for t in VERDICTS),
                       **{t:stats[t] for t in VERDICTS+["quantities", "sibling_pairs", "frames"]})


def verify(j, q):
    RUN["assert_frozen"]()
    totals = unique(q/"census.tsv", "journal")
    expected = plan(j)
    assert totals.keys() == expected, sorted(totals.keys() ^ expected)
    data = list(stamps(j, totals))
    tsv(q/"campaign.tsv", data)
    groups = list(classify(totals))
    tsv(q/"categories.tsv", groups)
    tsv(q/"dimensions.tsv", rollups(q))
    pairs = list(paired(q, totals))
    tsv(q/"paired.tsv", pairs)
    print("Journals", len(data), "with capture metadata", sum(r["exit"] != "-" for r in data))
    print("Journal rows", sum(g["rows"] for g in groups))
    print("Candidates", sum(g["blocks"] for g in groups), "static", sum(g["admission"] for g in groups))
    print("Observer attempts", sum(g["observed"] for g in groups))
    for field in ("Q", "E", "original_headers"):
        print(field, sum(int(item[field]) for item in pairs))
    physical = list(rows(q/"physical.tsv"))
    print("Additional disk executions", sum(int(v["candidates"]) for v in physical))
    # Primary discrepancies are already signaled by results.py. Any extra
    # Rust failure, including a mismatch on a control, must fail here too.
    findings = Counter(v["journal"] for v in rows(q/"results.tsv") if v["status"] == "MISMATCH")
    actual = Counter({key:int(r["MISMATCH"]) for key, r in totals.items() if int(r["MISMATCH"])})
    assert findings == actual, (findings, actual)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("checks", type=Path)
    opt = ap.parse_args()
    verify(opt.journals.resolve(strict=True), opt.checks.resolve(strict=True))
