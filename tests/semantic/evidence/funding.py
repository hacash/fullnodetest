"""Check live shared-payer R12 journals against frozen transition data.

No calculator from the execution fixture is imported. Carry available cash,
stage the individual legs in order and post the accumulated work only at
the specified boundaries. A refusal trims every unposted leg.
"""
from collections import Counter, defaultdict
from itertools import product
import argparse
import json
from pathlib import Path

from journals import by_id, journal, observe, source, summary, tsv

FEE = 10000
PRICE = 500
RESERVE = {m: PRICE*(138*107**m // 100**m) for m in (57, 58, 99)}
HEIGHT = 900000
DONOR = 200000000
ADJUST = 40000000000
REWARD = 800000000
LOCAL = {}
for source_table in ("double", "grant", "owner", "ticket"):
    LOCAL.update(by_id("hvm/" + source_table + "-reuse"))
ROUTE = by_id("review/routes-12")
SPAN = by_id("review/paths-12")


def gas(row):
    return sum(int(row[k]) for k in "CRSJ")


def vertices(r):
    x0, x1, z0, z1, g0, g1 = (int(r[k]) for k in
        ("x_lo", "x_hi", "z_lo", "z_hi", "credit_lo", "credit_hi"))
    count = len(r["gas"].split("-"))
    for positive in (0, 1):
        start, end = max(g0, positive), g1 if positive else 0
        if end < start:
            continue
        breaks = {start, end} | {z-x for z in (z0, z1) for x in (x0, x1) if start <= z-x <= end}
        for grant in breaks:
            for x in {max(x0, z0-grant), min(x1, z1-grant)}:
                assert x0 <= x <= x1 and z0 <= x+grant <= z1
                for cut in product("CJ", repeat=count-1+positive):
                    yield x, grant, "".join(cut)


def route(r, level):
    position = dict(high="hi", low="lo")[level]
    path = [LOCAL[k] for k in r["path"].split(">")]
    anchor = lambda t: RESERVE[57] + int(t[position])
    opening = payer = anchor(path[0])
    moves = []
    cuts = ""
    for i, step in enumerate(path):
        offset = anchor(step) - payer
        if i:
            if offset == 0:
                legs = []
            elif offset > 0:
                legs = [offset]
            elif -offset > FEE:
                legs = [offset+FEE]
            else:
                legs = [FEE+1, offset-1]
            moves.append(legs)
            cuts += "C"+"J"*len(legs)
        payer = anchor(step) + int(step["delta"]) - FEE - PRICE*gas(step)
    return opening, moves, cuts, [57]*len(path), ADJUST


def parsed(identifier, r):
    tag, key, *values = identifier.split(".")
    assert tag == "R12" and r["id"] == key
    if key in ROUTE:
        level, = values
        return route(r, level)
    x, grant, cuts = values
    x, grant = int(x), int(grant)
    meters = list(map(int, r["gas"].split("-")))
    legs = [[grant] if grant and j == 0 else [] for j in range(len(meters)-1)]
    return x, legs, cuts, meters, DONOR


def execute(record, r):
    opening, moves, cuts, meters, donor = parsed(record["id"], r)
    path = r["path"].split(">")
    schedule = []
    for j in range(len(meters)):
        if j:
            schedule.extend(("transfer", a) for a in moves[j-1])
        schedule.append(("request", j))
    posted = []
    state = (opening, donor, 0, 0)
    p, d, m, u = state
    stop = None
    live = []
    charges = [[0, 0]]
    count = 0
    blocks = iter(record["blocks"])
    for i, ((op, a), cut) in enumerate(zip(schedule, cuts+"C", strict=True)):
        units = 0
        if op == "transfer":
            assert a
            d -= a + FEE*(a > 0)
            p += a - FEE*(a < 0)
        else:
            y = p - RESERVE[meters[a]]
            key = path[a]
            live.append((key, y))
            if y < 0:
                assert key == "RESERVE"
                stop = "RESERVE"
            else:
                t = LOCAL[key]
                assert int(t["lo"]) <= y <= int(t["hi"])
                assert t["before"] == ("ROOT" if not a else LOCAL[path[a-1]]["after"])
                units = gas(t)
                if t["decision"] == "REJECT":
                    stop = t["stop"]
                else:
                    p += int(t["delta"]) - FEE - PRICE*units
        charges.append([units, units])
        m += FEE
        u += units
        if cut == "C" or stop:
            block = next(blocks)
            assert block["height"] == HEIGHT + count
            if stop:
                assert block["outcome"] == "REJECT"
                break
            assert block["outcome"] == "ACCEPT" and block["gas"] == charges
            posted.extend((n, HEIGHT+count) for n in range(len(posted), i+1))
            charges = [[0, 0]]
            count += 1
            m += REWARD
            state = (p, d, m, u)
    assert (r["decision"] == "REJECT") == bool(stop)
    assert (stop or "-") == r["stop"]
    assert len(live) == len(path)
    # Both endpoints for routes and the fully joined span request also have
    # a subsequent independent paid balance observation.
    if r["id"] in ROUTE or "C" not in cuts:
        b = next(blocks)
        assert b["outcome"] == "ACCEPT" and b["height"] == HEIGHT+count
    assert next(blocks, None) is None
    p, d, m, u = state
    reason = "None" if not stop else f'Some("{stop}")'
    live = ", ".join(f'("{name}", {value})' for name, value in live)
    expected = (f"x={opening} cuts={cuts} moves={moves} live=[{live}] stop={reason} "
                f"kept={posted} P={p} D={d} M={m} U={u}")
    assert expected == record["notes"][-1], (expected, record["notes"][-1])
    if r["id"] in ROUTE and record["id"].endswith(".low"):
        assert (p, d, m, u*PRICE) == tuple(int(r[k]) for k in ("split_P","split_D","split_M","split_burn"))
    return len(posted), len(record["blocks"])


def campaign(folder):
    expected = {}
    for key, r in SPAN.items():
        names = {f"R12.{key}.{x}.{g}.{cuts}" for x,g,cuts in vertices(r)}
        assert names
        expected[key] = names
    for key in ROUTE:
        expected[key] = {f"R12.{key}.low", f"R12.{key}.high"}
    counts = defaultdict(Counter)
    for binary in ("contracts", "receivers"):
        file = source(folder / "shared", "semantic_" + binary)
        stats = Counter()
        for i, record, _ in journal(file):
            try:
                name = record["id"]
                key = name.split(".")[1]
                expected[key].remove(name)
                assert record["status"] == "MATCH" and record["level"] == "BLOCK"
                posted, blocks = execute(record, SPAN.get(key) or ROUTE[key])
                observe(record, stats)
                counts[key].update(trials=1, credited=int(posted > 0), blocks=blocks)
            except Exception as e:
                raise ValueError((file, i, record["id"])) from e
        print(summary("shared/"+binary, stats), flush=True)
    assert not any(expected.values()), {k:len(v) for k,v in expected.items() if v}
    for k in expected:
        r = SPAN.get(k) or ROUTE[k]
        yield dict(id=k, topic=r["topic"], profile=r["profile"], decision=r["decision"],
                   trials=counts[k]["trials"], blocks=counts[k]["blocks"],
                   any_publication=counts[k]["credited"], status="MATCH")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("output", type=Path)
    args = ap.parse_args()
    tsv(args.output, campaign(args.journals))

