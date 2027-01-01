"""Reconcile signed Round 11 pair ledgers from local and strict observations."""

import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
import csv
from pathlib import Path
import re

from review import ESCROW, load, records


LOCAL = re.compile(
    r"H900000 tx(\d) \[(\d+), (\d+), (\d+), (\d+)\] gross (\d+) exit (None|Some\(.+\))"
)
POINT = re.compile(r"r=(\d+) g=(\d+) x=(\d+) y2=(-|-?\d+)")
FIELDS = ("vertices", "fail_first", "fail_escrow", "fail_body", "accepted", "attempted_gas", "burn_zhu")


def profiles():
    """Select traces by live read, independently of the journal's cell labels."""
    table = defaultdict(dict)
    for topic, model in (("LIV", "live"), ("PIV", "script"), ("TIL", "message"), ("RDR", "resume")):
        for row in load("hvm", model + "-reads").values():
            name = topic + "." + row[1]
            table[name][int(row[2])] = row
    bounds = {name: sorted(rows) for name, rows in table.items()}

    def trace(name, read):
        starts = bounds[name]
        index = bisect_right(starts, read) - 1
        row = table[name][starts[index]]
        if index < 0 or read > int(row[3]):
            raise ValueError(f"no trace for {name} at {read}")
        return row

    return trace


def observe(row, trace, record):
    counts = Counter()
    blocks = iter(record["blocks"])
    setup = next(blocks)
    if setup["height"] != 899_999 or setup["outcome"] != "ACCEPT":
        raise ValueError("missing signed deployment")
    notes = record["notes"]
    for i, note in enumerate(notes):
        if not note.startswith("r="):
            continue
        r, credit, opening, second = POINT.fullmatch(note).groups()
        r, credit, opening = int(r), int(credit), int(opening)
        block = next(blocks)
        if block["height"] != 900_000 or opening != r + ESCROW[row[3]]:
            raise ValueError("invalid opening or height")
        left = trace(row[1], r)
        expected = [left]
        retained = opening
        branch = "fail_first"
        if left[4] == "ACCEPT":
            if credit:
                expected.append(None)
            retained += credit + int(left[10]) - 10_000 - 500 * sum(map(int, left[6:10]))
            y = retained - ESCROW[row[4]]
            if str(y) != second:
                raise ValueError("wrong live balance after donor credit")
            if y < 0:
                branch = "fail_escrow"
                expected.append(None)
            else:
                right = trace(row[2], y)
                expected.append(right)
                branch = "accepted" if right[4] == "ACCEPT" else "fail_body"
                retained += int(right[10]) - 10_000 - 500 * sum(map(int, right[6:10]))
        elif second != "-":
            raise ValueError("attempt after first failure")
        counts[branch] += 1
        counts["vertices"] += 1
        passed = branch == "accepted"
        if passed != (block["outcome"] == "ACCEPT"):
            raise ValueError("strict outcome differs from the reached transactions")

        costs = [0]
        for j, step in enumerate(expected, 1):
            match = LOCAL.fullmatch(notes[i + j])
            if not match:
                raise ValueError("missing local transaction")
            tx, *parts, gross, exit_text = match.groups()
            components = list(map(int, parts))
            predicted = [0] * 4 if step is None else list(map(int, step[6:10]))
            if int(tx) != j or components != predicted or sum(components) != int(gross):
                raise ValueError("local gas components differ")
            costs.append(int(gross))
            failed = not passed and j == len(expected)
            if failed != exit_text.startswith("Some("):
                raise ValueError("local stop differs")
            if failed and exit_text[5:-1] not in block["error"]:
                raise ValueError("strict and local errors differ")
        counts["attempted_gas"] += sum(costs)
        if passed:
            if block["gas"] != [[g, g] for g in costs]:
                raise ValueError("charged units differ from local gas")
            head = 900_000, retained, 800_000_000 + 10_000 * len(expected), 500 * sum(costs)
        else:
            head = 899_999, opening, 0, 0
            pub = block["publication"]
            if pub["before"] != pub["after"] or "gas" in block:
                raise ValueError("rejected state or receipt escaped")
        h, p, m, burned = head
        if notes[i + len(expected) + 1] != f"head={h} P={p} M={m} burn={burned}":
            raise ValueError("retained height, payer, miner or burn differs")
        counts["burn_zhu"] += burned
    if not counts["vertices"] or next(blocks, None) is not None:
        raise ValueError("unmatched pair observations")
    return counts


def audit(files, output):
    pairs = load("review", "pairs-11")
    trace = profiles()
    entries = {}
    totals = Counter()
    for path in files:
        for number, record in enumerate(records([path]), 1):
            key = record["id"].removeprefix("R11.")
            if key in entries or key not in pairs:
                raise ValueError(f"unexpected {record['id']}")
            try:
                counts = observe(pairs[key], trace, record)
            except Exception as exc:
                raise ValueError(f"{path} line {number} {key} {exc}") from exc
            entries[key] = [path.parent.name, number, *(counts[k] for k in FIELDS)]
            totals.update(counts)
    if set(pairs) != set(entries):
        raise ValueError("missing pair ledger")
    if output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow(["id", "directory", "line", *FIELDS])
        for key in pairs:
            writer.writerow([key, *entries[key]])
    print(f"{len(entries):,} pairs checked, excluding deployment blocks from counts")
    for field in FIELDS:
        print(field, f"{totals[field]:,}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--index", type=argparse.FileType("w", encoding="utf8"))
    args = parser.parse_args()
    audit(args.files, args.index)
