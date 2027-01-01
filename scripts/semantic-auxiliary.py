#!/usr/bin/env python3
"""Observe every auxiliary history in the four main domain streams.

Every record outside the primary catalog has an independent observer ID.
Only the outer label is changed for the control filter. The original
JSON bytes, signed blocks, opening and verdict can be recovered exactly.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import sys

RUN = runpy.run_path(str(Path(__file__).with_name("verify-semantic.py")))
HERE = RUN["ROOT"] / "tests/semantic/evidence"
sys.path.insert(0, str(HERE))
import frames
import postings
import witnesses
from journals import by_id, contents, journal, source, tsv
from assurance import rows, unique

# These numbers describe the frozen edition, not a substitute for checking
# each source ID and each original packet in order.
DOMAINS = {"receivers": (1905, 10679), "contracts": (12902, 24336),
           "assets": (9039, 56955), "ledger": (3899, 11626)}
TESTS = ["semantic_frames", "semantic_witnesses"]
PRIMARY = by_id("catalog/cases")
LABEL = b"CONTROL.AUX."


def selected(inputs, domain):
    primary = set()
    observed = set()
    totals = Counter()
    for i, row, raw in journal(source(inputs, "semantic_" + domain)):
        k = row["id"]
        if k in PRIMARY:
            assert k not in primary
            primary.add(k)
            continue
        assert k not in observed and k not in {"RECOVERY.AST-040", "DIA-032"}
        observed.add(k)
        marker = b'"id":"'
        offset = raw.rfind(marker) + len(marker)
        assert offset >= len(marker) and raw[offset:].startswith(k.encode()+b'"')
        copy = raw[:offset] + LABEL + raw[offset:]
        alias = LABEL.decode()+k
        assert json.loads(copy) == dict(row, id=alias)
        counts = Counter()
        for b in row["blocks"]:
            if "stage" in b:
                counts["admission"] += 1
                assert b["outcome"] == "REJECT"
            else:
                assert b["wire"] and "opening" in b["publication"]
            counts[b["outcome"]] += 1
        totals.update(counts)
        info = dict(domain=domain, id=k, observer=alias, source_line=i,
                    source_sha256=sha256(raw).hexdigest(), input_sha256=sha256(copy).hexdigest(),
                    original_status=row["status"], blocks=len(row["blocks"]),
                    accept=counts["ACCEPT"], reject=counts["REJECT"], admission=counts["admission"])
        yield info, copy
    assert primary and (len(observed), totals["ACCEPT"] + totals["REJECT"]) == DOMAINS[domain]


def prepare(inputs, dest, domain):
    dest.mkdir(parents=True)
    manifest = []
    with (dest/"input.jsonl.zst").open("xb") as out:
        with subprocess.Popen(["zstd", "-q", "-3", "-T1", "-c"], stdin=subprocess.PIPE,
                              stdout=out) as proc:
            for meta, data in selected(inputs, domain):
                manifest.append(meta)
                proc.stdin.write(data)
            proc.stdin.close()
            assert proc.wait() == 0
    tsv(dest/"inputs.tsv", manifest)
    print(domain, len(manifest), "selected", flush=True)


def validate(inputs, dest, domain):
    for (meta, data), row, stored in zip(selected(inputs, domain), rows(dest/"inputs.tsv"),
                                         transport(dest), strict=True):
        assert {k:str(v) for k,v in meta.items()} == row
        assert stored == data
    for name in TESTS:
        stamp = json.loads((dest/(name+".json")).read_text())
        assert stamp["name"] == name and stamp["exit"] == stamp["zstd_exit"] == 0
        assert stamp["frozen_sha256"] == RUN["MANIFEST_HASH"]
        path = source(dest, name)
        assert stamp["journal_sha256"] == RUN["digest"](path)
        assert stamp["bytes"] == path.stat().st_size


def transport(dest):
    with contents(dest/"input.jsonl.zst") as stream:
        yield from stream


def collect(dest, name, binaries):
    variable = "SEMANTIC_FRAME_ALL" if name == "semantic_frames" else "SEMANTIC_CONTROLS"
    variables = {"SEMANTIC_JOURNALS":str((dest/"input.jsonl.zst").resolve()), variable:"1"}
    return RUN["capture"](dest, name, binaries[name], 1, (), variables)


def acquire(inputs, root, groups, parallel):
    binaries = RUN["build"](TESTS, root, 2)
    with ThreadPoolExecutor(parallel) as pool:
        futures = []
        for domain in groups:
            dest = root / "journals" / domain
            prepare(inputs, dest, domain)
            for name in TESTS:
                futures.append(pool.submit(collect, dest, name, binaries))
        assert sum(f.result() for f in futures) == 0


def audit_frames(dest, out):
    folder = out/"frames"
    folder.mkdir()
    with ExitStack() as stack:
        tables = {name:stack.enter_context(witnesses.table(folder, name, ("id block tx "+rest).split()))
                  for name, rest in frames.FIELDS.items()}
        records = frames.cases(dest, False, tables, {}, {}, supplement=dest/"input.jsonl.zst")
        tsv(out / "frames.tsv", records)


def audit_overlay(dest, out):
    columns = {
        "checkpoints":"height decision tx_count " + " ".join(witnesses.KEYS)
                      + " budget_start discount budget_after",
        "writes":"tx seq checkpoints op key before_present old after_present new disposition undone_by",
        "balances":"tx seq account symbol before delta after disposition",
        "events":"tx seq path namespace code version raw",
        "transactions":"tx offset bytes sha256 kind tx_id principal addresses required supplied "
                       "action_kinds reward fee tier limit gross net paid_atom earned_atom "
                       "escrow_atom refund_atom charge_atom",
    }
    records = []
    with ExitStack() as stack:
        tables = {name:stack.enter_context(witnesses.table(out, name, ("id block hash "+rest).split()))
                  for name, rest in columns.items()}
        originals = journal(dest/"input.jsonl.zst")
        captured = journal(source(dest, "semantic_witnesses"))
        for (n, row, _), (m, seen, raw) in zip(originals, captured, strict=True):
            k = row["id"]
            assert n == m and seen["id"] == "WITNESS."+k
            assert seen["level"] == "OBSERVER" and seen["status"] == "MATCH"
            assert not seen["blocks"] and not seen["failure"]
            stats = Counter()
            for i, (b, note) in enumerate(zip(row["blocks"], seen["notes"], strict=True)):
                if "stage" in b:
                    assert note == "ADMISSION " + json.dumps(b["stage"])
                    stats["admission"] += 1
                    continue
                assert note.startswith("OBSERVED ")
                try:
                    measured = witnesses.observe(k, i, b, json.loads(note[9:]), tables)
                except Exception as err:
                    raise ValueError((k, i)) from err
                depth = max(stats["max_depth"], measured["max_depth"])
                stats.update(measured)
                stats["max_depth"] = depth
                stats["blocks"] += 1
            records.append(dict(id=k, line=m, digest=sha256(raw).hexdigest(), blocks=stats["blocks"],
                                admission=stats["admission"], **{s:stats[s] for s in witnesses.KEYS}))
    tsv(out/"overlays.tsv", records)


def audit_postings(dest, out):
    """Read back the emitted transaction and write ledgers at each checkpoint."""
    txs = iter(postings.group(postings.entries(out, "transactions")))
    writes = iter(postings.group(postings.entries(out, "writes")))
    pending, data = next(writes, (None, []))
    results = []
    fields = ("id block hash tx fate fee entitlement escrow refund gas accrued liquid locked "
              "interest protocol blackhole rounding")
    with witnesses.table(out, "postings", fields.split()) as log:
        for _, record, _ in journal(source(dest, "semantic_witnesses")):
            k = record["id"].removeprefix("WITNESS.")
            stats = Counter()
            for i, note in enumerate(record["notes"]):
                if note.startswith("ADMISSION "):
                    continue
                assert note.startswith("OBSERVED ")
                obs = json.loads(note[9:])
                ref = (k, i, obs["input"]["hash"])
                actual, group = next(txs)
                assert actual == ref
                try:
                    postings.run_candidate(ref, obs, data if pending == ref else [], group, log, stats)
                except Exception as err:
                    raise ValueError(ref) from err
                if pending == ref:
                    pending, data = next(writes, (None, []))
                stats["checked"] += 1
            results.append(dict(id=k, checked=stats["checked"], frozen=stats["frozen"],
                                unpublished=stats["unpublished"], restored=stats["restored"],
                                unattempted=stats["unattempted"], charged=stats["charged"]))
    assert pending is None and next(txs, None) is None
    tsv(out/"settlement.tsv", results)


def rollup(dest, out):
    fields = "prepare yield resumed interrupted unentered handler handler_error stopped_host return error"
    overlay = "read save commit undo write delete frozen reverted unpublished"
    txs = "frozen unpublished restored unattempted charged"
    keys = ["blocks", "accept", "reject", "admission", "attempts", *fields.split(),
            *overlay.split(), *("transactions_"+k for k in txs.split())]
    inputs = rows(dest/"inputs.tsv")
    f, w, t = (unique(out / (s+".tsv")) for s in ("frames", "overlays", "settlement"))
    assert list(f) == list(w) == list(t)
    summaries = {}
    records = []
    for index, r in enumerate(inputs, 1):
        k = r["observer"]
        assert k == LABEL.decode()+r["id"]
        a, b, c = f.pop(k), w.pop(k), t.pop(k)
        assert int(a["line"]) == int(b["line"]) == int(a["source_line"]) == index
        assert int(a["blocks"]) == int(b["blocks"]) == int(c["checked"])
        assert int(r["blocks"]) == int(a["blocks"])+int(r["admission"])
        assert int(r["blocks"]) == int(r["accept"])+int(r["reject"])
        assert a["admission"] == b["admission"] == r["admission"]
        assert a["attempts"] == b["attempts"], (k, a["attempts"], b["attempts"])
        assert int(a["attempts"]) == sum(int(c[n]) for n in ("frozen", "unpublished", "restored")), k
        assert int(b["write"])+int(b["delete"]) == sum(int(b[n]) for n in ("frozen","reverted","unpublished"))
        assert int(b["save"]) == int(b["commit"]) + int(b["undo"])
        prefix = r["id"].split("-")[0].split(".")[0]
        scope = summaries.setdefault((r["domain"],prefix), Counter())
        stats = dict(blocks=int(r["blocks"]), accept=int(r["accept"]), reject=int(r["reject"]),
                     admission=int(r["admission"]), attempts=int(a["attempts"]))
        stats.update({field:int(a[field]) for field in fields.split()})
        stats.update({field:int(b[field]) for field in overlay.split()})
        stats.update({"transactions_"+field:int(c[field]) for field in txs.split()})
        scope.update(stats)
        scope["records"] += 1
        scope["no_block"] += int(r["blocks"]) == 0
        scope[r["original_status"]] += 1
        records.append(dict(**{field:r[field] for field in ("domain","id","observer","source_line",
                            "source_sha256","input_sha256","original_status")}, frame_line=index,
                            frame_sha256=a["digest"], witness_line=index, witness_sha256=b["digest"], **stats))
    assert not f and not w and not t
    tsv(out/"observations.tsv", records)
    counts = ["records","MATCH","BLOCKED","INCOMPLETE","no_block",*keys]
    result = [dict(domain=d, family=k, **{field:stats[field] for field in counts})
              for (d,k),stats in sorted(summaries.items())]
    for row in result:
        assert row["records"] == row["MATCH"] + row["BLOCKED"] + row["INCOMPLETE"]
    return result


def audit_domain(inputs, dest, out, domain):
    out.mkdir(parents=True)
    validate(inputs, dest, domain)
    print(domain, "inputs verified", flush=True)
    audit_frames(dest, out)
    print(domain, "frames verified", flush=True)
    audit_overlay(dest, out)
    print(domain, "overlay verified", flush=True)
    audit_postings(dest, out)
    print(domain, "postings verified", flush=True)
    return rollup(dest, out)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--journals", required=True, type=Path, help="Completed core journals")
    ap.add_argument("--out", required=True, type=Path, help="New output directory")
    ap.add_argument("--audit", type=Path, help="Existing auxiliary journals directory")
    ap.add_argument("--domain", choices=tuple(DOMAINS), action="append")
    ap.add_argument("--parallel", type=int, default=2)
    ap.add_argument("--capture-only", action="store_true")
    args = ap.parse_args()
    groups = args.domain or list(DOMAINS)
    assert len(groups) == len(set(groups)) and args.parallel > 0
    assert not (args.audit and args.capture_only)
    RUN["assert_frozen"]()
    inputs = args.journals.resolve(strict=True)
    output = args.out.resolve()
    output.mkdir(parents=True)
    if args.audit:
        raw = args.audit.resolve(strict=True)
    else:
        acquire(inputs, output, groups, args.parallel)
        raw = output/"journals"
    if not args.capture_only:
        with ThreadPoolExecutor(args.parallel) as pool:
            jobs = [pool.submit(audit_domain, inputs, raw / d, output / "checks" / d, d)
                    for d in groups]
            metrics = [row for job in jobs for row in job.result()]
        tsv(output/"checks/auxiliary.tsv", metrics)
        print("Checked", sum(r["records"] for r in metrics), "records and",
              sum(r["blocks"] for r in metrics), "block attempts")
    RUN["assert_frozen"]()


if __name__ == "__main__":
    main()
