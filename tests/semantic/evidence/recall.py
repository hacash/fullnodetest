"""Reconcile every R9 resource padding with the frozen RECALL interval."""
from collections import Counter
import argparse
from pathlib import Path
import re

from journals import by_id, journal, observe, source, summary, tsv


TABLE = by_id("hvm/recall-meter")
TRACE = re.compile(r'h900000 tx1 ([a-f0-9]{64}) gas=\[(\d+), (\d+), (\d+), (\d+)\] error=(.*)')


def attributes(row):
    lo, hi = int(row["lo"]), int(row["hi"])
    blocked = bool(set(row["profile"].split("-")[-1]) & set("DE"))
    access = [s for s in row["records"].split(",") if s != "-" and not s.endswith("skip")]
    vector = tuple(int(row[k]) for k in ("C", "R0", "S", "J"))
    return lo, hi, blocked, access, vector


BANDS = {k: attributes(r) for k, r in TABLE.items()}


def check(record):
    tag, key, raw = record["id"].split(".")
    assert tag == "R9" and record["level"] == "MODEL"
    n = int(raw)
    r = TABLE[key]
    lo, hi, blocked, expected, (c, r0, s, j) = BANDS[key]
    assert lo <= n <= hi
    assert record["status"] == ("BLOCKED" if blocked else "MATCH")
    assert len(record["blocks"]) == 1+int(blocked)
    if blocked:
        assert sum(t.startswith("CONTROL complete.") for t in record["notes"]) == 1
    charged = [line for line in record["notes"] if line.startswith("h900000 tx")]
    accesses = [line for line in record["notes"] if line.startswith(key+" stop=")]
    identities = set()
    for block, line, paid in zip(record["blocks"], charged, accesses, strict=True):
        match = TRACE.fullmatch(line)
        assert match and block["height"] == 900000
        identities.add(match[1])
        assert tuple(map(int, match.groups()[1:5])) == (c, r0+n, s, j)
        ok = r["decision"] == "ACCEPT"
        assert block["outcome"] == r["decision"] and (match[6] == "None") == ok
        if ok:
            gross = c+r0+n+s+j
            assert block["gas"] == [[0,0], [gross, gross-int(r["rebate"])]]
        assert paid.startswith(f'{key} stop={r["stop"]} paid accesses=')
        assert re.findall(r'"(\d+[rw]\d+)"', paid) == expected
    assert len(identities) == 1
    return key, n-lo


def campaign(path):
    pending = {k:bytearray(b-a+1) for k,(a,b,*_) in BANDS.items()}
    stats = Counter()
    for i, record, _ in journal(path):
        try:
            key, offset = check(record)
            assert not pending[key][offset]
            pending[key][offset] = 1
            observe(record, stats)
        except Exception as e:
            raise ValueError((path, i, record["id"])) from e
    print(summary("meter/contracts", stats), flush=True)
    assert stats["rows"] == 640605 and stats["BLOCKED"] == 420969
    for key, seen in pending.items():
        assert all(seen), (key, seen.count(0))
        r = TABLE[key]
        yield dict(id=key, profile=r["profile"], decision=r["decision"], lo=r["lo"], hi=r["hi"],
                   tested=len(seen), status="BLOCKED" if BANDS[key][2] else "MATCH",
                   immutable_control=len(seen) if BANDS[key][2] else 0)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("output", type=Path)
    args = ap.parse_args()
    tsv(args.output, campaign(source(args.journals / "meter", "semantic_contracts")))

