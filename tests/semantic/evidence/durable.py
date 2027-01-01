"""Re-execute signed packets on temporary redb snapshots and verify their heads.

The boot store supplies an isolated database member. The Rust integration
test writes production SplitStorage records under disjoint case prefixes.
Rows without a decodable candidate are accounted for at admission only.
"""
import argparse
from collections import Counter
import csv
import io
import os
from pathlib import Path
import subprocess

from journals import ROOT, by_id, contents, journal, source, tsv
from witnesses import MAIN

GROUPS = MAIN + ("recovery editions births portfolio hvm_probes revision revision_numeric "
                 "assets_next ledger_next receivers_next").split()
SUBSET = {"assets", "contracts", "ledger", "receivers"}
FILE = "physical/heads.tsv.zst"


def execute(journals, jobs):
    paths = [source(journals, "semantic_"+tag) for tag in GROUPS]
    assert all(p.name.endswith(".jsonl.zst") for p in paths)
    compressed = journals / FILE
    compressed.parent.mkdir(exist_ok=True)
    raw = compressed.with_suffix("")
    assert not raw.exists() and not compressed.exists()
    env = {k:v for k,v in os.environ.items() if not k.startswith("SEMANTIC_")}
    env.update(SEMANTIC_JOURNALS=os.pathsep.join(map(str, paths)),
               SEMANTIC_REDB_OUTPUT=str(raw), CARGO_INCREMENTAL="0")
    args = ["cargo", "test", "--release", "--locked", "-j", str(jobs), "-p", "fullnode-tests",
            "--test", "semantic_redb", "--", "--ignored", "--nocapture",
            "--exact", "reopened_physical_heads"]
    with (compressed.parent / "redb.log").open("wb") as log:
        subprocess.run(args, env=env, stdout=log, stderr=subprocess.STDOUT, cwd=ROOT, check=True)
    subprocess.run(["zstd", "-q", "-T1", "-3", raw, "-o", compressed], check=True)
    subprocess.run(["zstd", "-qt", compressed], check=True)
    raw.unlink()


def check(journals, heads):
    cases = by_id("catalog/cases")
    seen, total = set(), Counter()
    with contents(heads) as stream:
        reopened = csv.DictReader(io.TextIOWrapper(stream, encoding="utf-8"), delimiter="\t")
        for group in GROUPS:
            src = source(journals, "semantic_"+group)
            counts = Counter()
            for line, row, _ in journal(src):
                k = row["id"]
                if group in SUBSET and k not in cases:
                    continue
                if k in cases:
                    assert k not in seen
                    seen.add(k)
                for i, b in enumerate(row["blocks"]):
                    if "stage" in b:
                        assert b["outcome"] == "REJECT"
                        counts["admission"] += 1
                        continue
                    actual = next(reopened)
                    accepted = b["outcome"] == "ACCEPT"
                    final_rows = b["publication"]["rows_after" if accepted else "rows_before"]
                    expected = dict(source=src.name, line=str(line), id=k, ordinal=str(i),
                                    hash=b["hash"], decision=b["outcome"],
                                    head_height=str(b["height"]-int(not accepted)),
                                    snapshot=b["child" if accepted else "parent"],
                                    generation="2" if accepted else "1", rows=str(final_rows),
                                    receipts=str(int("receipts" in b)))
                    assert actual == expected, (actual, expected)
                    counts["candidates"] += 1
                    counts[b["outcome"]] += 1
                    counts["rows"] += final_rows
                    counts["receipts"] += "receipts" in b
            total.update(counts)
            yield dict(journal=src.name, **{k:counts[k] for k in
                       "admission candidates ACCEPT REJECT rows receipts".split()})
        assert next(reopened, None) is None
    assert seen == cases.keys()
    print("Persistent readback", len(seen), "primary IDs represented", dict(total))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("action", choices=("run", "check"))
    ap.add_argument("journals", type=Path)
    ap.add_argument("output", type=Path, nargs="?")
    ap.add_argument("--build-jobs", type=int, default=2)
    opt = ap.parse_args()
    folder = opt.journals.resolve(strict=True)
    if opt.action == "run":
        execute(folder, opt.build_jobs)
    else:
        if not opt.output:
            ap.error("check needs the output TSV")
        tsv(opt.output, check(folder, folder/FILE))
