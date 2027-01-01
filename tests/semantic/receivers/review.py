"""Check the expanded R10 and R11 evidence and emit a table-to-result index."""

import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import re

from audit import evidence, load


def records(files):
    for path in files:
        with evidence(path) as stream:
            for line in stream:
                result = json.loads(line)
                if result["status"] != "MATCH" or result["failure"] or not result["blocks"]:
                    raise ValueError(f"{path} {result['id']} {result['status']} {result['failure']}")
                for block in result["blocks"]:
                    status = block["publication"]["status"]
                    if (block["outcome"], status) not in {
                        ("REJECT", "UNCHANGED"), ("ACCEPT", "COMMIT_REOPEN"),
                    }:
                        raise ValueError(f"{result['id']} missing publication check")
                yield result


def endpoints(bands):
    for part in bands.split("|"):
        if part != "-":
            yield from map(int, part.split("=")[0].split(".."))


def index_cash(add):
    def selected(table):
        rows = load("review", table + "-10")
        return [r for r in rows.values() if r[1] in ("HFL", "SGX")]

    schedules = defaultdict(list)
    plans = defaultdict(list)
    boxes = {}
    probes = defaultdict(set)
    for row in selected("cash"):
        key = "R10." + row[0]
        add("cash-10", row[0], [key])
        schedules[tuple(row[1:5])].append(key)
        plans[row[1], row[2], row[5]].append(key)
        probes[key].update(endpoints(row[10]))
    for row in selected("boxes"):
        group = tuple(row[1:5])
        if len(schedules[group]) != 27:
            raise ValueError(f"expected 27 signed gas assignments for {row[0]}")
        add("boxes-10", row[0], schedules[group])
        boxes[group] = row[11]
    for group, keys in schedules.items():
        for key in keys:
            probes[key].update(endpoints(boxes[group]))
    for row in selected("cuts"):
        keys = []
        for choice in row[4:6]:
            keys.extend(schedules[tuple(row[1:4]) + (choice,)])
        if len(keys) != 54:
            raise ValueError(f"missing left or right assignments for {row[0]}")
        add("cuts-10", row[0], keys)
        if row[20] != "-":
            for key in row[21:23]:
                probes["R10." + key].add(int(row[20]))
    for row in selected("plans"):
        keys = plans[tuple(row[1:4])]
        if len(keys) != 24:
            raise ValueError(f"expected 24 layouts for {row[0]}")
        add("plans-10", row[0], keys)
    for row in selected("twins"):
        add("twins-10", row[0], ["R10." + key for key in row[3:5]])
    for row in load("review", "examples-10").values():
        if row[2] in ("HFL", "SGX"):
            key = "R10." + row[8]
            probes[key].add(int(row[7]))
            add("examples-10", row[0], [key], row[1])
    return probes


def bands(intervals):
    merged = []
    for lo, hi in sorted(intervals):
        if merged and merged[-1][1] + 1 == lo:
            merged[-1][1] = hi
        else:
            merged.append([lo, hi])
    return "|".join(f"{lo}..{hi}" for lo, hi in merged) or "-"


def population(points):
    """Count lattice points from the observed hull, including its boundary."""
    points = sorted(points)
    if len(points) == 1:
        return 1

    def half(sequence):
        hull = []
        for x, y in sequence:
            while len(hull) >= 2:
                (a, b), (c, d) = hull[-2:]
                if (c - a) * (y - b) > (x - a) * (d - b):
                    break
                hull.pop()
            hull.append((x, y))
        return hull[:-1]

    hull = half(points) + half(reversed(points))
    if len(hull) != len(points):
        raise ValueError("duplicate or non-extreme vertex")
    twice_area = boundary = 0
    for (x, y), (u, v) in zip(hull, hull[1:] + hull[:1]):
        twice_area += x * v - u * y
        boundary += math.gcd(x - u, y - v)
    # Pick's theorem, also valid for a segment walked in both directions.
    return 1 + (twice_area + boundary) // 2


ESCROW = {"57": 3_263_500, "58": 3_492_000, "99": 55_955_500}


def check_pairs(row, result, traces):
    """Reconstruct the population and zero-credit bands from measured vertices."""
    key = row[0]
    one, two = ESCROW[row[3]], ESCROW[row[4]]
    seen = set()
    point = 0
    counts = [0] * 5
    direct, met, all_points = [], [], []
    pending = 0
    for note in result["notes"]:
        if note.startswith("cell "):
            _, cell, left, right, size, _ = note.split()
            if pending or int(cell) != len(seen) + 1 or (left, right) in seen:
                raise ValueError(f"duplicate or truncated cell for {key}")
            seen.add((left, right))
            pending = int(size)
            vertices = []
            a, b = traces[left], traces.get(right)
            if row[1] != a[1] or (b and row[2] != b[1]):
                raise ValueError(f"wrong profile in {key}")
            if a[4] == "REJECT":
                expected = 0
            elif right == "RESERVE":
                expected = 1
            elif b[4] == "REJECT":
                expected = 2
            elif a[12] == b[12] == "MET":
                expected = 4
            else:
                expected = 3
            gross = sum(map(int, a[6:10]))
            change = int(a[10]) - gross * 500 - 10_000
        elif note.startswith("r="):
            point += 1
            r, g, x, y2 = (field.split("=")[1] for field in note.split())
            r, g, x = int(r), int(g), int(x)
            if x != r + one or not (int(a[2]) <= r <= min(9_000_000_000, int(a[3]))):
                raise ValueError(f"wrong opening for {key}")
            if not 0 <= g <= 100_000_000:
                raise ValueError(f"invalid credit for {key}")
            if expected == 0:
                valid = y2 == "-" and right == "-"
            else:
                y = x + change + g - two
                valid = y2 == str(y) and (y < 0 if expected == 1 else int(b[2]) <= y <= int(b[3]))
            if not valid:
                raise ValueError(f"wrong second read for {key} {note}")
            block = result["blocks"][point]
            passed = block["outcome"] == "ACCEPT"
            if passed != (expected >= 3):
                raise ValueError(f"unexpected outcome for {key} {note}")
            if passed:
                remainder = sum(map(int, b[6:10]))
                expected_gas = [0, gross] + ([0] if g else []) + [remainder]
                if block["gas"] != [[n, n] for n in expected_gas]:
                    raise ValueError(f"receipt costs differ for {key} {note}")
            vertices.append((r, g))
            pending -= 1
            if pending:
                continue
            counts[expected] += population(vertices)
            span = [r for r, g in vertices if not g]
            if span:
                limits = min(span), max(span)
                all_points.append(limits)
                if passed:
                    direct.append(limits)
                if expected == 4:
                    met.append(limits)
    if pending or len(seen) != int(row[5]) or len(all_points) != int(row[6]):
        raise ValueError(f"inconsistent cell counts for {key}")
    if counts != list(map(int, row[9:14])):
        raise ValueError(f"signed hull populations differ for {key} {counts}")
    if (bands(all_points), bands(direct), bands(met)) != ("0..9000000000", row[7], row[8]):
        raise ValueError(f"zero credit unions differ for {key}")


def check_examples(examples, cash, steps, result):
    """Read the focal gross and the retained balances back out of signed histories."""
    row = cash[result["id"][4:]]
    probes = {}
    active = None
    for note in result["notes"]:
        if note.startswith("x="):
            x, gate = note.split()
            active = (gate, [], [])
            if int(x[2:]) in probes:
                raise ValueError(f"duplicate cash opening for {row[0]} {x}")
            probes[int(x[2:])] = active
        elif active and note.startswith("H9"):
            active[1].append(int(note.split(" gross ")[1].split()[0]))
        elif active and note.startswith("head="):
            active[2].append([int(n) for n in re.findall(r"=(\d+)", note)])
    local = [steps[key] for key in row[6].split(",")]
    blocks = iter(b for b in result["blocks"] if b["height"] >= 900_000)
    for x, (gate, gross, heads) in probes.items():
        stop, retained = gate.split("/")
        kept = int(retained)
        last = int(stop[0])
        passed = stop.endswith(".PASS")
        if row[3][last - 1] != stop[1] or len(gross) != last:
            raise ValueError(f"wrong terminal transaction for {row[0]} x={x}")
        h, p, m, start = 899_999, x, 0, 0
        for i, head in enumerate(heads):
            block = next(blocks)
            success = i < len(heads) - 1 or passed
            if block["height"] != h + 1 or (block["outcome"] == "ACCEPT") != success:
                raise ValueError(f"unexpected candidate for {row[0]} x={x}")
            burn = 0
            if success:
                h += 1
                end = start + len(block["gas"]) - 1
                charges = [0] + gross[start:end]
                if block["gas"] != [[n, n] for n in charges]:
                    raise ValueError(f"receipt costs differ for {row[0]} x={x}")
                burn = 500 * sum(charges)
                fee = 10_000 * (end - start)
                p += sum(int(step[16]) for step in local[start:end]) - fee - burn
                m += 800_000_000 + fee
                start = end
            if head != [h, p, m, burn]:
                raise ValueError(f"retained ledger differs for {row[0]} x={x}")
        if start != kept or len(heads) != 1 + row[4][:last - 1].count("C"):
            raise ValueError(f"wrong surviving prefix for {row[0]} x={x}")
    if next(blocks, None) is not None:
        raise ValueError(f"unexpected extra candidate for {row[0]}")
    for example in examples.get(row[0], []):
        gate, gross, heads = probes[int(example[7])]
        event, n = gate.split("/")
        letter, kind = event.split(".")
        n = int(n)
        idx = int(letter[0]) - 1
        op = letter[1]
        before = int(example[7])
        for attempt in range(idx):
            before += int(local[attempt][16]) - 500 * gross[attempt] - 10_000
        reserve = ESCROW[row[5].split("-")[ord(op) - ord("A")]]
        if kind == "PASS" or kind == "FEE":
            pre_fee = str(before + int(local[idx][16]) - 500 * gross[idx])
        else:
            pre_fee = "-"
        observed = [
            str(before), str(reserve), str(before - reserve) if before >= reserve else "-",
            local[idx][17], pre_fee, str(gross[-1]), row[3][:n] or "-",
            row[3][n:idx] or "-", row[3][idx+1:] or "-",
            *map(str, heads[-1][:3]), str(sum(h[3] for h in heads)), str(10_000 * n),
        ]
        if observed != example[14:28] or idx + 1 != len(gross):
            raise ValueError(f"cash details differ for {example[0]} {observed} vs {example[14:28]}")


def check_readings(row, result, traces):
    """Check both credit boundaries, both jump readings and all specified budgets."""
    key = row[0]
    logs = result["notes"]
    blocks = [b for b in result["blocks"] if b["height"] == 900_000]
    heads = [tuple(map(int, re.findall(r"=(\d+)", s))) for s in logs if s.startswith("head=")]
    points = [
        tuple(int(v.split("=")[1]) if not v.endswith("=-") else None for v in s.split())
        for s in logs if s.startswith("r=")
    ]
    if len(heads) != len(blocks):
        raise ValueError(f"missing balance observations in {key}")
    for block, (height, _, miner, burn) in zip(blocks, heads):
        if block["outcome"] == "ACCEPT":
            fees = (len(block["gas"]) - 1) * 10_000
            charged = sum(cost[1] for cost in block["gas"])
            want = 900_000, 800_000_000 + fees, 500 * charged
        else:
            want = 899_999, 0, 0
        if (height, miner, burn) != want:
            raise ValueError(f"inconsistent public ledger {key}")
    observations = []
    for line in logs:
        trace = line.split(" ", 1)[0]
        if trace in traces and " y=" in line:
            observations.append((trace, int(line.split()[1][2:])))
    if key.startswith("FALLX-"):
        expected = []
        for reserve in ESCROW.values():
            for g in sorted(set(map(int, row[10:12]))):
                for i in (0, 1):
                    y = int(row[4 + i])
                    expected.append((y, g, y + reserve, int(row[12 + i]) + g - int(row[10])))
        if points != expected or len(points) != len(blocks):
            raise ValueError(f"incomplete loss endpoints {key}")
        if [b["outcome"] for b in blocks] != ["ACCEPT", "REJECT"] * (len(points) // 2):
            raise ValueError(f"expected success then loss at each endpoint {key}")
    elif key.startswith("NEEDY-"):
        if row[3] in ("NO_FIRST", "NO_SECOND"):
            missing = row[1] if row[3] == "NO_FIRST" else row[2]
            expected = [
                (trace, y)
                for trace, info in traces.items() if info[1] == missing
                for y in sorted(set(map(int, info[2:4])))
            ]
            if not expected or observations != expected or len(blocks) != len(expected):
                raise ValueError(f"incomplete impossible-profile checks {key}")
        else:
            outside = {"SHORT": 100_000_000, "EXCESS": 0}
            credits = {outside[row[3]]} if row[3] in outside else set(endpoints(row[4]))
            if sorted(credits) != sorted(p[1] for p in points) or len(blocks) != len(points):
                raise ValueError(f"missing funding endpoint {key}")
            if points[0] != (int(row[10]), min(credits), int(row[9]), int(row[12])):
                raise ValueError(f"missing funding witness {key}")
    elif key.startswith("JUMPX-"):
        if observations != [(row[5], int(row[3])), (row[6], int(row[4]))]:
            raise ValueError(f"wrong transition readings {key}")
        if [h[1] for h in heads] != list(map(int, row[15:17])):
            raise ValueError(f"wrong transition payer balances {key}")
    elif key.startswith("LOCKX-"):
        expected = []
        xs = sorted(set(map(int, row[5:7])))
        for x in xs:
            for gas, trace in zip(row[3:5], row[7:9]):
                if trace != "RESERVE":
                    expected.append((trace, x - ESCROW[gas]))
        if observations != expected or len(heads) != 2 * len(xs):
            raise ValueError(f"incomplete reserve endpoints {key}")
        if any(h[1] - l[1] != int(row[14]) for l, h in zip(heads[::2], heads[1::2])):
            raise ValueError(f"inconsistent reserve balances {key}")
    elif key.startswith("BINDY-"):
        if observations != [(row[4], int(row[7]))] or len(blocks) != 1:
            raise ValueError(f"missing signed example {key}")
        if blocks[0]["outcome"] != row[8] or heads[0][1:3] != tuple(map(int, row[17:19])):
            raise ValueError(f"inconsistent signed example {key}")
    elif key.startswith("READX-"):
        values = {0, 10_000_000_000, int(row[12])}
        for field in row[6:9]:
            for interval in field.split("|"):
                if interval != "-":
                    l, h = map(int, interval.split(".."))
                    values.update([l, h, max(0, l - 1), min(10_000_000_000, h + 1)])
        if [y for _, y in observations] != sorted(values) or len(values) != len(blocks):
            raise ValueError(f"incomplete read boundaries {key}")
    else:
        raise ValueError(f"unrecognized reading {key}")


def audit(args):
    mapping = {}
    expected = set()

    def add(table, item, groups, case="-"):
        expected.update(groups)
        mapping[table, item] = case, groups

    readings = {}
    if args.campaign in ("all", "cash"):
        probes = index_cash(add)
    if args.campaign in ("all", "details"):
        for table in ("examples", "profiles", "turns", "reserves", "funding", "loss"):
            for row in load("review", table + "-11").values():
                if table not in ("funding", "loss") and "RDR" in row[1:3]:
                    continue
                readings[row[0]] = row
                case = row[1] if table == "examples" else "-"
                add(table + "-11", row[0], ["R11." + row[0]], case)
    traces = {}
    for model, topic in (("live", "LIV"), ("script", "PIV"), ("message", "TIL"), ("resume", "RDR")):
        for trace in load("hvm", f"{model}-reads").values():
            trace[1] = topic + "." + trace[1]
            traces[trace[0]] = trace
    cash = load("review", "cash-10")
    steps = load("hvm", "float-sequence") | load("hvm", "grant-sequence")
    examples = defaultdict(list)
    for example in load("review", "examples-10").values():
        examples[example[8]].append(example)
    pairs = load("review", "pairs-11")
    if args.campaign in ("all", "pairs"):
        for item in pairs:
            add("pairs-11", item, ["R11." + item])
    seen = set()
    blocks = 0
    vertices = 0
    cells = 0
    openings = 0
    for result in records(args.files):
        key = result["id"]
        if key not in expected or key in seen:
            raise ValueError(f"unexpected or duplicate group {key}")
        seen.add(key)
        notes = result["notes"]
        blocks += len(result["blocks"])
        if key.startswith("R11.LINKY-"):
            row = pairs[key[4:]]
            details = re.fullmatch(
                r"cells=(\d+) vertices=(\d+) zero_credit=(\d+) counts=\[(.*)\]", notes[-1]
            )
            if details is None:
                raise ValueError(f"missing cell report for {key}")
            n, points, zero = map(int, details.groups()[:3])
            population = list(map(int, details[4].split(", ")))
            if (n, zero) != (int(row[5]), int(row[6])) or population != list(map(int, row[9:14])):
                raise ValueError(f"trace partition differs for {key}")
            if sum(note.startswith("r=") for note in notes) != points:
                raise ValueError(f"missing vertex for {key}")
            if len(result["blocks"]) != points + 1:
                raise ValueError(f"expected one signed setup and one block per vertex for {key}")
            check_pairs(row, result, traces)
            cells += n
            vertices += points
        elif key.startswith("R11."):
            check_readings(readings[key[4:]], result, traces)
        elif key.startswith("R10.CASHX-"):
            points = {int(note.split()[0][2:]) for note in notes if note.startswith("x=")}
            missing = probes[key] - points
            if missing:
                raise ValueError(f"{key} missing openings {sorted(missing)}")
            check_examples(examples, cash, steps, result)
            openings += len(points)
    if seen != expected:
        raise ValueError(f"missing {len(expected - seen)} groups including {sorted(expected - seen)[:8]}")
    if args.index:
        args.index.write("table\tid\tprimary\tverified_in\n")
        for (table, item), (case, groups) in sorted(mapping.items()):
            args.index.write(f"{table}\t{item}\t{case}\t{','.join(groups)}\n")
    print(f"{len(mapping):,} table rows map to {len(seen):,} successful result groups")
    print(f"{blocks:,} strict block observations across the supplied files")
    print(f"{openings:,} cash openings and {vertices:,} vertices of {cells:,} pair cells")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--campaign", choices=("all", "cash", "details", "pairs"), default="all")
    parser.add_argument("--index", type=argparse.FileType("w", encoding="utf8"))
    audit(parser.parse_args())
