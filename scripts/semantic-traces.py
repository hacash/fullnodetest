#!/usr/bin/env python3
"""Check ordered derived traces independently of the two report summaries.

Run after reproduction.py and the evidence checks on both captures. The
only sequence changes permitted in the typed evidence are the exact event
permutations proved over the original observer records by write_order.py.
"""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import groupby
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests/semantic/evidence"))
from assurance import rows
from journals import contents, tsv
from write_order import check as prove_order


FRAMES = ("transactions", "frames", "sites")
OBSERVATIONS = ("transactions", "postings", "checkpoints", "events", "writes", "balances")
MOVABLE = {"witnesses/writes", "witnesses/balances"}


def position_map(report, second):
    """Map an event in this capture to its first-capture position and key."""
    moves = {}
    for r in rows(report):
        if r["job"] not in {"semantic_witnesses.jsonl.zst", "controls/semantic_witnesses.jsonl.zst"}:
            # Tails, numeric steps, history links and smoke captures are
            # checked directly by prove_order. These have no witness table.
            continue
        assert r["record"].startswith("WITNESS.")
        name = r["record"].removeprefix("WITNESS.").encode()
        assert name not in moves
        moves[name] = group = {}
        for part in json.loads(r["sequences"]):
            # This one history starts with a diagnostic note before block 0.
            block = part["note"] - int(name == b"DIA-032")
            assert block >= 0
            keys = part["keys"]
            size = len(keys)
            assert size == part["end"] - part["start"] == len(set(keys))
            assert sorted(part["permutation"]) == list(range(size))
            for i in range(size):
                ref = part["permutation"][i] if second else i
                point = (block, part["start"] + i)
                assert point not in group
                group[point] = (part["start"] + ref, keys[ref].encode())
    return moves


def remap(history, group, kind):
    """Retain original order, changing only positions inside a proved segment."""
    writes = kind == "witnesses/writes"
    consumed = set()
    shifted = 0
    aligned = []
    previous = None
    for raw in history:
        fields = raw.split(b"\t")
        block, seq = int(fields[1]), int(fields[4])
        point = block, seq
        if previous is not None:
            assert previous < point or (previous == point and not writes)
        previous = point
        if point in group:
            target, key = group[point]
            if writes:
                assert fields[7] == key and point not in consumed
                consumed.add(point)
            else:
                assert b"0b" + fields[5] == key
            if target != seq:
                shifted += 1
                fields[4] = str(target).encode()
                raw = b"\t".join(fields)
                seq = target
        aligned.append(((block, seq), raw))
    if writes:
        assert consumed == group.keys()
    # Keep all rows of each balance observation in their original order.
    aligned.sort(key=lambda item:item[0])
    return [raw for _, raw in aligned], shifted


def record_id(raw):
    return raw[:raw.index(b"\t")]


def measure(path, kind, moves):
    """Bind each ID to the complete ordered bytes, including row terminators."""
    ordered = {}
    raw_hash = sha256()
    changed = 0
    with contents(path) as stream:
        header = next(stream)
        assert header.startswith(b"id\t")
        fields = header.count(b"\t")
        raw_hash.update(header)
        for key, group in groupby(stream, record_id):
            assert key and key not in ordered, (kind, key)
            lines = list(group)
            assert all(s.endswith(b"\n") and s.count(b"\t") == fields for s in lines)
            raw_hash.update(b"".join(lines))
            if kind in MOVABLE and key in moves:
                lines, repositioned = remap(lines, moves[key], kind)
                changed += repositioned
            ordered[key] = len(lines), sha256(b"".join(lines)).digest()
        assert ordered
    if kind == "witnesses/writes":
        assert moves.keys() <= ordered.keys()
    canonical = sha256(header)
    for key, (n, digest) in sorted(ordered.items()):
        canonical.update(key + b"\0" + n.to_bytes(8, "big") + digest)
    return ordered, raw_hash.hexdigest(), canonical.hexdigest(), changed


def compare(kind, first, second, a, b):
    left, raw_a, digest_a, moved_a = measure(first, kind, a)
    right, raw_b, digest_b, moved_b = measure(second, kind, b)
    assert moved_a == 0
    assert left.keys() == right.keys(), (kind, left.keys() ^ right.keys())
    for key in left:
        assert left[key] == right[key], (kind, key)
    assert digest_a == digest_b, kind
    return dict(table=kind, records=len(left), rows=sum(n for n, _ in left.values()),
                mapped_positions=moved_b, first_raw_sha256=raw_a, second_raw_sha256=raw_b,
                first_ordered_sha256=digest_a, second_ordered_sha256=digest_b, verdict="SAME")


def sources(first, second, control):
    names = [*("frames/"+n for n in FRAMES), *("witnesses/"+n for n in OBSERVATIONS), "focal-state"]
    for name in names:
        yield name, first / (name+".tsv.zst"), second / (name+".tsv.zst")
    if control:
        x, y = control
        families = {p.name for p in x.glob("*-frames") if p.is_dir()}
        assert len(families) == 7 and families == {p.name for p in y.glob("*-frames") if p.is_dir()}
        for family in sorted(families):
            for f in FRAMES:
                relative = family + "/" + f + ".tsv.zst"
                yield "controls/" + family + "/" + f, x / relative, y / relative


def details(first, second, control, out):
    report = out / "write-order.tsv"
    a = position_map(report, False)
    b = position_map(report, True)
    metrics = []
    for kind, x, y in sources(first, second, control):
        entry = compare(kind, x, y, a, b)
        metrics.append(entry)
        print(kind, entry["rows"], "rows,", entry["mapped_positions"], "moved", flush=True)
    tsv(out / "ordered-traces.tsv", metrics)
    print("Compared", len(metrics), "tables,", sum(m["rows"] for m in metrics), "rows")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("first", type=Path, help="First capture and audit root")
    ap.add_argument("second", type=Path, help="Second capture and audit root")
    ap.add_argument("residuals", type=Path, help="Core residuals.tsv from reproduction.py")
    ap.add_argument("out", type=Path, help="New output directory")
    ap.add_argument("--with-controls", action="store_true")
    args = ap.parse_args()
    assert not args.out.exists()
    prove_order(args.first / "journals", args.second / "journals", args.residuals, args.out)
    controls = None
    if args.with_controls:
        controls = (args.first / "controls/checks", args.second / "controls/checks")
    details(args.first / "checks", args.second / "checks", controls, args.out)
