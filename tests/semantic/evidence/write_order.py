"""Independently prove the extent of each differing observer write sequence.

A segment closes at the first index where the two complete multisets of
operations agree. Keys in the segment must be distinct on both sides.
Unchanged reads, checkpoints and other barriers never join two segments.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path

from assurance import rows
from journals import journal, tsv


def cut(encoded, name):
    marker = '"'+name+'":'
    assert encoded.count(marker) == 1
    start = encoded.index(marker)+len(marker)
    part, end = json.JSONDecoder().raw_decode(encoded, start)
    return part, encoded[:start], encoded[end:]


def ops_at(events, i):
    op = events[i]
    assert (op[0] == "write" and len(op) == 3) or (op[0] == "delete" and len(op) == 2)
    key = bytes.fromhex(op[1])
    return key, None if len(op) == 2 else bytes.fromhex(op[2])


def segments(a, b):
    assert len(a) == len(b)
    i = 0
    while i < len(a):
        if a[i] == b[i]:
            i += 1
            continue
        start = i
        x, y = {}, {}
        while True:
            assert i < len(a)
            k, u = ops_at(a, i)
            l, v = ops_at(b, i)
            assert k not in x and l not in y
            x[k] = u
            y[l] = v
            i += 1
            if x == y:
                break
        assert len(x) >= 2
        # Equality also has to hold on the exact operations, so a different
        # key spelling, tombstone or value cannot pass as a reordering.
        assert sorted(a[start:i]) == sorted(b[start:i])
        yield start, i, x, y


def encode(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


def prove(first, second, prefix):
    a, left, right = cut(first.decode(), "notes")
    b, start, end = cut(second.decode(), "notes")
    assert (left, right) == (start, end)
    assert len(a) == len(b)
    for idx, (l, r) in enumerate(zip(a, b, strict=True)):
        if l == r:
            continue
        assert l.startswith(prefix) and r.startswith(prefix)
        x, left, right = cut(l, "events")
        y, start, end = cut(r, "events")
        assert (left, right) == (start, end)
        assert x != y
        assert l == left + encode(x) + right and r == start + encode(y) + end
        for low, high, u, v in segments(x, y):
            order = {k:i for i,k in enumerate(u)}
            mapping = [order[k] for k in v]
            assert sorted(mapping) == list(range(len(mapping)))
            yield dict(note=idx, start=low, end=high,
                       predecessor=x[low-1][0] if low else "-",
                       successor=x[high][0] if high < len(x) else "-",
                       keys=[k.hex() for k in u], permutation=mapping,
                       changed=sum(x[t] != y[t] for t in range(low, high)),
                       tombstones=sum(item is None for item in u.values()),
                       digest=sha256(encode(sorted(x[low:high])).encode()).hexdigest())


def collect(folder, selected, side):
    by_file = defaultdict(dict)
    for key, item in selected.items():
        by_file[item[side+"_journal"]][item["id"]] = key
    for filename, group in by_file.items():
        for n, row, raw in journal(folder / filename, set(group)):
            k = group.pop(row["id"])
            item = selected[k]
            assert int(item[side+"_line"]) == n
            assert sha256(raw).hexdigest() == item[side+"_sha256"]
            yield k, raw
        assert not group


def negative():
    a, b = ["write", "01", "00"], ["delete", "02"]
    c = ["write", "03", ""]
    assert len(list(segments([a,c,b], [b,c,a]))) == 1
    controls = [
        ([a,b], [b,["write","01","01"]]),
        ([a,b], [["write","02",""],a]),
        ([a,b], [b]),
        ([a,["write","01","01"]], [["write","01","01"],a]),
        ([a,a,b], [b,a,a]),
    ]
    for barrier in ["read", "fork", "checkpoint", "undo", "commit", "verify"]:
        controls.append(([a,[barrier],b], [b,[barrier],a]))
    for x, y in controls:
        try:
            list(segments(x, y))
        except AssertionError:
            continue
        raise AssertionError((x, y))
    return len(controls)


def check(first, second, residuals, out):
    changed = [v for v in rows(residuals) if v["difference"] == "WRITE_ORDER"]
    index = {(r["job"], r["id"]):r for r in changed}
    assert len(index) == len(changed)
    left = dict(collect(first, index, "first"))
    cases = []
    digest = Counter()
    for key, raw in collect(second, index, "second"):
        job, k = key
        if job in {"semantic_witnesses.jsonl.zst", "controls/semantic_witnesses.jsonl.zst",
                   "links/semantic_witnesses.jsonl.zst", "samples/semantic_witnesses.jsonl.zst"}:
            assert k.startswith("WITNESS.")
            prefix = "OBSERVED "
        elif job == "origin/semantic_assets.jsonl.zst":
            assert k.startswith(("ORIGIN.PRICE-", "ORIGIN.VINT-"))
            prefix = "TAIL "
        else:
            assert job in {"semantic_revision_numeric.jsonl.zst",
                           "samples/semantic_revision_numeric.jsonl.zst"} and k.startswith("NUMERIC.NUM-")
            prefix = "STEP "
        spans = list(prove(left.pop(key), raw, prefix))
        assert spans
        summary = dict(record=k, job=job, segments=len(spans),
                       positions=sum(s["changed"] for s in spans),
                       operations=sum(len(s["keys"]) for s in spans),
                       tombstones=sum(s["tombstones"] for s in spans),
                       largest=max(len(s["keys"]) for s in spans))
        digest.update({k:v for k,v in summary.items() if isinstance(v,int) and k!="largest"})
        cases.append(dict(**summary, sequences=encode(spans)))
    assert not left and len(cases) == len(index)
    out.mkdir(exist_ok=True, parents=True)
    keys = ["record","job","segments","positions","operations","tombstones","largest","sequences"]
    if cases:
        tsv(out / "write-order.tsv", sorted(cases, key=lambda r:(r["record"], r["job"])))
    else:
        (out / "write-order.tsv").write_text("\t".join(keys)+"\n")
    print("Observer records", len(cases), "largest group", max((r["largest"] for r in cases),default=0))
    print(dict(digest))
    print("Detected", negative(), "non-equivalent changes")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("first", type=Path)
    ap.add_argument("second", type=Path)
    ap.add_argument("residuals", type=Path)
    ap.add_argument("output", type=Path)
    args = ap.parse_args()
    check(args.first,args.second,args.residuals,args.output)

