"""Audit expanded gas and funding tests without retaining the full grid in RAM."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re

from audit import evidence, load

GAS = re.compile(r"H900000 tx1 \[\d+, (\d+),")
SHIPMENT = re.compile(r"(DRAING-\d+) n=(\d+) ")
PAD = re.compile(r"(keep|direct|again) pad (\d+),")
CASH = re.compile(r"(CASHX-\d+) \[.+\] x=(\d+)")


def verify_table(name, ranges, seen):
    expected = Counter()
    for key, row in ranges.items():
        expected[key] = int(row[5]) - int(row[4]) + 1
    if expected != seen:
        raise ValueError(f"{name} missing or extra point counts {expected - seen} {seen - expected}")
    print(f"{name} matched {sum(seen.values()):,} points in {len(seen):,} rows")


def require_equal(observed, expected, label):
    if observed != expected:
        raise ValueError(f"{label} observed {observed!r}, expected {expected!r}")


def audit(paths):
    lock = load("hvm", "lock-meter")
    ship = load("hvm", "drain-meter")
    drain = load("hvm", "drain-bounds")
    cash = {k: row for k, row in load("review", "cash-10").items() if row[1] == "HFL"}
    cash_points = {
        (key, int(x))
        for key, row in cash.items()
        for interval in row[10].split("|")
        for x in interval.split("=")[0].split("..")
    }
    lock_counts = Counter()
    shipped = Counter()
    drained = Counter()
    funded = set()
    groups = set()
    blocks = 0
    for path in paths:
        with evidence(path) as stream:
            for line in stream:
                row = json.loads(line)
                key = row["id"]
                require_equal(row["status"], "MATCH", key)
                require_equal(row["failure"], None, key)
                if key in groups or not row["blocks"]:
                    raise ValueError(f"duplicate or empty group {key}")
                groups.add(key)
                blocks += len(row["blocks"])
                notes = row["notes"]
                if key in lock:
                    lo, hi = map(int, lock[key][4:6])
                    base = int(lock[key][10])
                    for note in notes:
                        match = GAS.match(note)
                        if match:
                            require_equal(int(match[1]) - base, lo + lock_counts[key], key)
                            lock_counts[key] += 1
                    require_equal(len(row["blocks"]), hi - lo + 1, key)
                elif key.startswith("DMC-"):
                    # First marker belongs to the primary rerun at its frozen n.
                    points = (m for note in notes if (m := SHIPMENT.match(note)))
                    next(points)
                    for trace, n in (point.groups() for point in points):
                        require_equal(int(n), int(ship[trace][4]) + shipped[trace], trace)
                        shipped[trace] += 1
                elif key in drain:
                    lo, hi = map(int, drain[key][13:15])
                    points = (m.groups() for note in notes if (m := PAD.match(note)))
                    for name in ("keep", "direct", "again"):
                        for n in range(lo, hi + 1):
                            require_equal(next(points), (name, str(n)), key)
                            drained[key] += 1
                    require_equal(next(points, None), None, key)
                    require_equal(drained[key], int(drain[key][15]), key)
                elif key.startswith("HFL-"):
                    points = (m.groups() for note in notes if (m := CASH.match(note)))
                    next(points)
                    for schedule, opening in points:
                        pair = schedule, int(opening)
                        if pair in funded or pair not in cash_points:
                            raise ValueError(f"unexpected endpoint {pair}")
                        funded.add(pair)
                elif not key.startswith("LMR-"):
                    raise ValueError(f"unexpected result group {key}")
                del row
    verify_table("LMR", lock, lock_counts)
    verify_table("DMC", ship, shipped)
    require_equal(set(drained), set(drain), "DRN row IDs")
    require_equal(len(funded), len(cash_points), "HFL endpoints")
    print(f"DRN matched {sum(drained.values()):,} points in {len(drained):,} rows")
    print(f"HFL matched {len(funded):,} endpoints in {len(cash):,} schedules")
    print(f"Verified {len(groups):,} expanded groups containing {blocks:,} block observations.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", type=Path, nargs="+")
    audit(parser.parse_args().files)
