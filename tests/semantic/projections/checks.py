"""Recompute finite predictions separately from the Rust execution evidence.

Only inputs and fixed parameters come from a prediction. Output columns
are compared by name. Missing, duplicate and surplus coordinates fail too.
"""
import csv
import hashlib
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "semantics"
SOURCES = {}
COUNTS = Counter()
FAILURES = Counter()
SINK = None


def read(name):
    path = BASE / (name if "/" in name else "review/" + name)
    with path.with_suffix(".tsv").open(encoding="utf8", newline="") as f:
        header = next(f).rstrip("\n\r").split("\t")
        assert len(header) == len(set(header)), name
        return [dict(zip(header, line.rstrip("\n\r").split("\t"), strict=True)) for line in f]


def field(v):
    return str(int(v)) if isinstance(v, bool) else str(v)


def joined(seq, sep=",", empty="-"):
    return sep.join(map(str, seq)) or empty


class Table:
    def __init__(self, name, *keys, ignore=("id",)):
        self.name = name
        self.keys = keys
        self.ignore = set(ignore)
        rows = read(name)
        self.rows = {tuple(r[k] for k in keys): r for r in rows}
        self.size = len(rows)
        assert self.size and self.size == len(self.rows), (name, keys)
        assert name not in SOURCES, name
        SOURCES[name] = self

    def compare(self, *coord, links=(), **computed):
        pos = tuple(map(field, coord))
        expected = self.rows.pop(pos, None)
        got = {k: field(v) for k, v in computed.items()}
        got.update(zip(self.keys, pos, strict=True))
        assert expected is not None, (self.name, pos, got)
        missing = set(expected) - got.keys() - self.ignore
        assert not missing, (self.name, missing)
        assert got.keys() <= expected.keys(), (self.name, set(got) - expected.keys())
        diff = {k: (expected[k], v) for k, v in got.items() if expected[k] != v}
        row_id = expected.get("id", "|".join(pos))
        if diff:
            if FAILURES[self.name] < 4:
                print(f"{self.name} {row_id} {diff}")
            FAILURES[self.name] += 1
        COUNTS[self.name] += 1
        if SINK:
            body = json.dumps(got, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
            record = dict(id=f"R/{self.name}/{row_id}", table=self.name, level="RECALC",
                          columns=sorted(got), digest=hashlib.sha256(body).hexdigest(),
                          status="MISMATCH" if diff else "MATCH", failure=diff or None,
                          dependencies=list(links))
            if diff:
                record["observed"] = got
            print(json.dumps(record, separators=(",", ":"), ensure_ascii=False), file=SINK)
        return row_id


def finish():
    for t in SOURCES.values():
        assert not t.rows, (t.name, "missing", len(t.rows), next(iter(t.rows)))
        assert COUNTS[t.name] == t.size
    print("Checked", dict(COUNTS), "total", sum(COUNTS.values()), "mismatches", dict(FAILURES))
    if FAILURES:
        raise SystemExit(1)

