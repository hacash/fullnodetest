"""Verify completeness and ordered publication of the compact Round 10/11 evidence."""
from collections import Counter
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "projections"))
from checks import read
import cash
import reads


def expected():
    return {
        prefix + r["id"]: r
        for prefix, names, topic in (
            ("R10.", ("cash", "examples", "cuts", "plans", "boxes"), "EDT"),
            ("R11.", ("profiles", "turns", "examples", "reserves"), "RDR"),
        )
        for name in names for r in read(name+"-"+prefix[1:3]) if r["topic"] == topic
    }


def rdr(row, programs):
    name = row["profile"]
    if "x_lo" in row:
        for x in sorted(cash.probe([int(row["x_lo"]), int(row["x_hi"])])):
            for field in ("low_byte", "high_byte"):
                yield reads.find(programs["RDR."+name], x-reads.E[int(row[field])])
        return
    if "sample_y" in row:
        points = [0, cash.MAX, int(row["sample_y"]), *reads.cuts("RDR", name)]
        values = sorted(cash.probe(points))
    elif "left_y" in row:
        values = [int(row["left_y"]), int(row["right_y"])]
    else:
        values = [int(row["y"])]
    for y in values:
        yield reads.find(programs["RDR."+name], y)


def edit(row, prices):
    if "ranges" in row:
        points = (int(p) for band in row["ranges"].split("|") for p in band.split("=")[0].split(".."))
        for x in sorted(cash.probe(points)):
            yield row, x
    elif "case_id" in row:
        yield prices[row["cash_id"]], int(row["x"])
    elif "extra_cut" in row:
        for field in ("left_base", "right_base"):
            yield prices[row[field]], cash.MAX
    elif "budget_boxes" in row:
        schedules = {p["gas_ABC"]: p for p in prices.values()
                     if all(p[k] == row[k] for k in ("profile", "order", "cuts"))}
        base = schedules["57-57-57"]
        if row["min_cash"] == "-":
            yield base, cash.MAX
            return
        yield base, int(row["min_cash"])-1
        for box in row["budget_boxes"].split("|"):
            band, ceiling = box.split("=")
            l, h = map(int, band.split(".."))
            yield schedules[ceiling], l
            yield schedules[ceiling], h
            for i, m in enumerate(ceiling.split("-")):
                if m != "99":
                    above = ceiling.split("-")
                    above[i] = {"57": "58", "58": "99"}[m]
                    yield schedules["-".join(above)], h
    else:
        worst = next(p for p in prices.values() if p["profile"] == row["profile"]
                     and p["gas_ABC"] == row["gas_ABC"] and p["result"] == "ACCEPT"
                     and p["goal"] == "MET" and p["full_from"] == row["worst_met"])
        for key in dict.fromkeys([row["cheap_id"], row["met_id"], row["miss_id"], worst["id"]]):
            if key != "-":
                schedule = prices[key]
                floor = int(schedule["full_from"])
                yield schedule, floor-1
                yield schedule, floor


def check(block, accepted, gross, height=900000, parent=None):
    assert block["height"] == height
    if parent:
        assert block["parent"] == parent
    for name in ("parent", "hash"):
        assert re.fullmatch("[a-f0-9]{64}", block[name])
    pub = block["publication"]
    if accepted:
        assert block["outcome"] == "ACCEPT"
        assert pub["status"] == "COMMIT_REOPEN" and pub["after"] != pub["before"]
        assert block["gas"] == [[0, 0], *([n, n] for n in gross)]
        return block["child"]
    assert block["outcome"] == "REJECT" and block["error"]
    assert pub["status"] == "UNCHANGED" and pub["after"] == pub["before"]
    assert "child" not in block and "gas" not in block


def audit(record, row, prices, programs, paths):
    assert record["status"] == "MATCH" and record["level"] == "BLOCK" and not record["failure"]
    blocks = iter(record["blocks"])
    n = 0
    if row["topic"] == "RDR":
        for order in rdr(row, programs):
            check(next(blocks), order.ok, [order.units])
            n += 1
    else:
        notes = iter(t for t in record["notes"] if " step=EDITX-" in t)
        for schedule, x in edit(row, prices):
            key = tuple(schedule[k] for k in ("topic", "profile", "order", "cuts"))
            steps = paths[key]
            gas = tuple(map(int, schedule["gas_ABC"].split("-")))
            pos, event, keep, _ = cash.simulate(key, steps, gas, x)
            datum = next(notes)
            assert f"m={schedule['gas_ABC']} x={x} step={steps[pos-1]['id']} " in datum
            assert datum.endswith(f"{pos}{key[2][pos-1]}.{event}/{keep}")
            parent, height, start = None, 900000, 0
            for end in range(1, pos+1):
                if end == pos or schedule["cuts"][end-1] == "C":
                    parent = check(next(blocks), end <= keep,
                                   [step["gross"] for step in steps[start:end]], height, parent)
                    start, height = end, height+1
            n += 1
        assert next(notes, None) is None
    assert next(blocks, None) is None
    return n


def main(files):
    todo = expected()
    assert len(todo) == 5004
    prices = {row["id"]: row for row in todo.values() if "ranges" in row}
    programs, paths = reads.load(), cash.load()
    trials, blocks = Counter(), Counter()
    for path in files:
        with open(path) as source:
            for line in source:
                record = json.loads(line)
                key = record["id"]
                row = todo.pop(key)
                try:
                    trials[key.split("-")[0]] += audit(record, row, prices, programs, paths)
                except Exception as exc:
                    raise ValueError(key) from exc
                blocks.update(b["outcome"] for b in record["blocks"])
    assert not todo, (len(todo), list(todo)[:4])
    assert sum(trials.values()) == 60836
    print(f"Verified 5004 rows and {sum(trials.values())} opening trials")
    print(dict(sorted(trials.items())))
    print("Block publications", dict(blocks))


if __name__ == "__main__":
    if not sys.argv[1:]:
        raise SystemExit("Provide semantic_contract_histories.jsonl, or its disjoint filtered files")
    main(sys.argv[1:])
