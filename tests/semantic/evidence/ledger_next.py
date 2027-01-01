"""Audit signed ledger continuations and their precise parent-state bindings.

Run from fullnodetest with JOURNALS OUT.tsv [ALTERNATE_SUPPLEMENT_FOLDER].
The first block is a replay or healthy control. Results are indexed per
additional attempt, including intermediate empty blocks.
"""

from collections import Counter
from fractions import Fraction
from hashlib import sha256
from pathlib import Path
import re
import sys

from journals import block, by_id, journal, source, tsv
from ledger_cases import HAC, TICK, ZHU, ROLES, encode, holding, raw_amount

# S is the original opening, T the published primary child, C the child of
# an extra empty block, V the separate earlier-inscription history.
SHAPES = {
    "AST": {
        "S0R": (3, 6, 9, 14, 15, 16, 19, 20, 35, 41),
        "S0R S0R": (42,), "T1A T1R": (21,), "T1R": (34,),
    },
    "BLK": {
        "S0R": (6, 26), "T1A": (20, 27), "T1A T1R": (19, 31, 34, 35), "T1R": (4, 16, 21, 23),
    },
    "ERA": {
        "S0A": (2, 13, 21, 22, 48), "S0R": (14, 23, 27, 33, 47, 51), "S1250A": (19,),
        "S1A": (18, 25, 50), "S1R": (11, 15, 29, 32), "S1R S2501R": (26,),
        "S2500A": (17,), "T1A": (7,), "T1A T1A": (24,), "T1A T1R": (20,),
        "T1R": (1, 3, 10), "T1R T1A": (8,), "V0A": (44,),
    },
    "GAS": {
        "T1A T1R": (6, 8, 13, 14, 15, 16, 23, 25, 28), "T1A T1R T1A T1R": (19,),
        "T1R": (27,), "T1R T1R": (21,),
    },
    "TX": {
        "S0A": (2, 5, 7, 8, 10, 11, 13, 15, 16, 18, 19, 21, 22, 23, 25, 26, 27, 29, 30,
                31, 32, 33, 35, 36, 39, 40, 42, 46, 47, 48, 49, 50, 51, 54, 56, 58, 59, 62, 64,
                65, 66, 70, 74),
        "S0A C1R": (71, 72), "S0R": (43, 44, 52, 53, 67), "T1A": (34,), "T1A T1R": (20, 38),
        "T1R": (1, 6, 9, 12, 14, 17, 24, 28, 37, 41, 45, 55, 57, 60, 61, 68, 69, 73),
        "T1R T1A": (63,), "T1R T1R": (3, 4),
    },
}


def first(t, i, j, msg):
    if t == "AST":
        rule = "satoshi 4 is lower than floor 5" if i == 21 else "0:0 is lower than floor 1:240"
    elif t == "BLK":
        rule = {4: "already exists in height 900000", 6: "payload 1048577", 16: "system address",
                19: "at least 2000001:240", 31: "at least 2000001:240", 21: "at least 2:248",
                23: "fee size", 26: "TexCellRepeat not enabled", 34: "lower than floor",
                35: "lower than floor"}[i]
    elif t == "GAS":
        if i in (14, 23, 25, 28):
            rule = "asset is insufficient"
        elif (i, j) in {(19, 4), (21, 2)}:
            rule = "balance .*insufficient"
        else:
            rule = "lower than floor"
    elif t == "ERA":
        rule = {
            1: "already exists in height 33033", 3: "already exists in height 33034",
            8: "at least 2:248", 10: "already exists in height 200001", 11: "gas has run out",
            14: "already exists in height 200000", 15: "InstDisabled", 20: "at least 2:248",
            23: "InstDisabled", 26: "TexCellRepeat not enabled" if j == 1 else "cell condition",
            27: "InstDisabled", 29: "cell condition", 32: "cell condition", 33: "TexCellRepeat not enabled",
            47: "425:246 is insufficient", 51: "cost expected.*105",
        }[i]
    else:
        rule = {
            9: "deprecated", 12: "fee size", 17: "index 235 out of range",
            20: "at least 9700000001:240", 28: "overlap", 37: "not open", 38: "at least 10000000001:240",
            41: "size 16447", 43: "size 23645", 44: "signer count 200", 45: "size 16385",
            52: "diamond number expected 1 but got 20000", 53: "gas not initialized",
            57: "depth 7", 61: "between 900000 and 900000", 67: "already exists in height 899999",
            69: "already exists in height 63449", 71: "already exists in height 63447",
            72: "already exists in height 63448", 73: "balance 0:0 is insufficient",
        }.get(i, "already exists in height 200001" if i == 14 else "already exists in height 900000")
    assert re.search(rule, msg.split(" | secondary:")[0]), (t, i, j, rule, msg)
    return rule


def state(b, after=False):
    x = dict(b["publication"]["opening"])
    if after:
        for k, old, new in b.get("changes", []):
            assert x.get(k) == old
            if new is None:
                x.pop(k, None)
            else:
                x[k] = new
    return x


def predicates(t, i, j, anchor, b):
    """Read business effects and exact boundary conditions from signed bytes."""
    before, after = state(b), state(b, True)
    wire, parent = bytes.fromhex(b["wire"]), bytes.fromhex(anchor["wire"])
    checks = {}

    def eq(key, value, expected):
        assert value == expected, (t, i, j, key, value, expected)
        assert key not in checks
        checks[key] = expected

    def moved(role, n, factor=HAC, symbol="HAC"):
        address = ROLES.get(role, role)
        amount = holding(after, address, symbol)-holding(before, address, symbol)
        eq(f"{role}.{symbol}.delta@{len(str(factor))-1}", str(Fraction(amount, factor)), str(n))

    def closing(role, n, factor=HAC, symbol="HAC"):
        eq(f"{role}.{symbol}.final@{len(str(factor))-1}", str(Fraction(holding(after, ROLES[role], symbol), factor)), str(n))

    def threshold(role, amount):
        raw = wire[163:]
        assert raw[:2].hex() == "0413"
        address = ROLES.get(role, role)
        eq("floor.recipient", raw[2:23].hex(), address)
        eq("floor.amount", raw_amount(raw[23:25+raw[24]].hex()), amount)

    ok = b["outcome"] == "ACCEPT"
    if not ok:
        checks["error"] = first(t, i, j, b["error"])
    if t == "AST":
        if i == 21:
            threshold("B", 2*HAC if ok else 0)
            closing("B", 4, 1, "SAT")
        else:
            who = ("B" if i in (3, 9, 15, 19) or (i, j) == (42, 1) else
                   parent[170:191].hex() if i in (34, 35) else "C")
            threshold(who, ZHU)
            eq("initial", holding(before, ROLES.get(who, who)), 0)
    elif t == "GAS":
        if i in (6, 8, 13, 15, 16, 27) or i == 19 and j <= 2 or i == 21 and j == 1:
            amount = {6: 800_000_000_011, 8: 1000, 13: 800_100_000_010, 15: 800_100_000_010,
                      16: 800_081_000_001, 19: 108_500_000, 21: 0, 27: 0}[i] * 10**237
            unit = TICK if i in (8, 19, 21, 27) else 10**237
            who = "B" if i in (8, 27) else "A" if i in (19, 21) else "M"
            threshold(who, amount+(0 if ok else unit))
            eq("opening", holding(before, ROLES[who]), amount)
        elif i in (14, 23, 25, 28):
            n = {14: 101, 23: 1, 25: 100, 28: 102}[i]
            closing("A", 0 if ok else n, 1, 1025)
            if ok:
                moved("W", n, 1, 1025)
        elif ok:
            closing("A", 0)
            moved("B", 9_850_000, TICK)
    elif t == "BLK":
        if i in (34, 35):
            q = 10**224
            value = 8*HAC+(10*q if i == 35 else 0)
            eq("opening", holding(before, ROLES["M"]), value)
            threshold("M", value+(0 if ok else q))
        elif i == 6:
            eq("size", len(wire)-89, 1_048_577)
        elif i == 16:
            eq("author", wire[90:111].hex(), "00"*21)
        elif i == 4:
            eq("last.X", wire[131:] == parent[-159:], True)
        elif ok and i in (19, 31):
            moved("M", -2_000_000, ZHU)
        elif ok and i == 20:
            moved("M", 1)
        elif ok and i == 27:
            eq("gas", b["gas"][1:], [[0, 0], [6, 6]])
            moved("B", 1)
    elif t == "ERA":
        if i in (11, 15, 17, 18, 19, 25, 26, 29, 32, 44, 50):
            eq("untouched.payload", wire[131:] == parent[131:], True)
        if ok:
            if i in (2, 7, 8, 20, 24):
                who, amount = {2: ("C", 1), 7: ("C", -2), 8: ("B", -2), 20: ("C", -2),
                               24: ("B", -2) if j == 1 else ("D", -3)}[i]
                moved(who, amount)
            if i == 13:
                moved("D", 3)
                closing("C", 2)
            if i in (17, 18, 19, 21, 22, 25):
                gas = {18: 314, 19: 303, 22: 314}.get(i, 294)
                eq("gas", b["gas"][1:], [[gas, gas]])
                moved("A", -10000-500*gas, ZHU)
                moved("B", -2)
                moved("C", 2)
            if i in (44, 48, 50):
                closing("A", {44: 338000000, 48: 42500000, 50: 55000000}[i], ZHU)
    elif t == "TX":
        if i in (6, 7, 14, 55, 60, 68, 69):
            eq("identical", wire[131:] == parent[131:], True)
        if i in (41, 42, 43, 45, 46):
            eq("bytes", len(wire)-131, {41: 16447, 42: 16329, 43: 23645, 45: 16385, 46: 16384}[i])
        if i == 2:
            eq("unchanged.partner", wire[-99:] == parent[-99:], True)
            eq("changed.primary", wire[-196:-99] != parent[-196:-99], True)
        if i == 15:
            eq("unchanged.signature", wire[131:-2] == parent[131:-2], True)
        if i == 61:
            eq("time.increment", int.from_bytes(wire[132:137], "big")-int.from_bytes(parent[132:137], "big"), 1)
        if ok:
            if i in (71, 72):
                eq("intervening.empty", len(wire), 131)
            elif i == 70:
                moved("000a1dc92ba8452c7c7bf3d3aed66783226e213332", 221176776, ZHU)
                moved("00f1d51d569f16508aebd61ea2f078452a6b37aaee", 225000000, ZHU)
            elif i in (20, 38):
                moved("B", -97 if i == 20 else -100)
            else:
                quantity = {34: -3, 35: 4, 36: 4, 54: 0, 56: 200, 74: 0}.get(i, 1)
                moved("C", quantity)
                if i in (2, 18, 22, 25, 26, 27, 29, 65, 66):
                    moved("B", -1)
                if i in (19, 34, 35, 36):
                    moved("B", {19: 2, 34: -2, 35: 1, 36: 1}[i])
                if i in (34, 35, 36):
                    key = "0c"+"11"*16
                    eq("channel.status", after[key][:2], "00" if i == 34 else "02")
                    eq("channel.version", int(after[key][2:10], 16), 2 if i == 34 else 1)
                if i == 74:
                    moved("B", -10000, ZHU)
                    closing("A", 0)
                gas = {39: 40, 40: 40, 49: 40, 50: 40, 58: 240, 59: 40, 63: 80, 64: 80}.get(i, 0)
                eq("gas", b["gas"][1:], [[gas, gas]])
    assert checks
    return checks


def main(folder, output, supplement=None):
    primary = source(Path(folder), "semantic_ledger")
    extra = source(Path(supplement or folder), "semantic_ledger_next")
    expected = {f"{t}-{i:03}": pattern.split() for t, groups in SHAPES.items()
                for pattern, ids in groups.items() for i in ids}
    rows = by_id("catalog/cases")
    summaries = {}
    for line, case, raw in journal(primary, set(expected) | {"ERA-045"}):
        key = case["id"]
        if key == "AST-041":
            pos = 0
        else:
            pos, = [int(n[6:]) for n in case["notes"] if n.startswith("FOCAL ")]
        summaries[key] = (line, sha256(raw).hexdigest(), pos, case["blocks"][pos])
    seen, report, stats = set(), [], Counter()
    for line, record, raw in journal(extra):
        key = record["id"].removeprefix("NEXT.")
        assert key in expected and key not in seen and record["status"] == "MATCH"
        seen.add(key)
        t, n = key.split("-")
        i = int(n)
        row = rows[key]
        old_line, old_digest, pos, old = summaries[key]
        anchor, *additional = record["blocks"]
        block(anchor, stats, full=True)
        assert anchor["outcome"] == old["outcome"] and state(anchor) == state(old), key
        assert state(anchor, True) == state(old, True), key
        if t == "AST":
            assert anchor["wire"][178:] == old["wire"][178:]
        else:
            assert anchor["wire"] == old["wire"]
        assert anchor.get("error") == old.get("error")
        for j, (b, constraint) in enumerate(zip(additional, expected[key], strict=True), 1):
            block(b, stats, full=True)
            kind, delay = constraint[0], int(constraint[1:-1])
            assert b["outcome"][0] == constraint[-1] and b["height"] == anchor["height"]+delay, (key, j)
            previous_hash = b["wire"][22:86]
            if kind in ("T", "C"):
                previous = anchor if kind == "T" else additional[j-2]
                assert previous_hash == previous["hash"] and previous["outcome"] == "ACCEPT"
                assert state(b) == state(previous, True)
                reach = "CHILD" if kind == "T" else "AFTER_EMPTY"
            elif kind == "S":
                assert state(b) == state(anchor)
                if delay == 0:
                    assert previous_hash == anchor["wire"][22:86]
                reach = "REBOUND_OPENING" if delay else "SIBLING"
            else:
                assert kind == "V" and key == "ERA-044"
                assert state(b) == state(summaries["ERA-045"][3])
                reach = "SHIFTED_HISTORY"
            details = predicates(t, i, j, anchor, b)
            report.append(dict(id=key, attempt=j, next=row["next"], reach=reach, after=delay,
                               height=b["height"], header_parent=previous_hash,
                               actual=b["outcome"], checks=encode(details),
                               primary=primary.name, primary_line=old_line, primary_position=pos,
                               primary_sha256=old_digest, supplemental=extra.name, line=line,
                               record_sha256=sha256(raw).hexdigest()))
    assert seen == set(expected) and len(report) == 170 and len(seen) == 140
    tsv(output, report)
    print(len(seen), "histories", len(report), "additional blocks")
    print(Counter(r["actual"] for r in report), Counter(r["reach"] for r in report))


if __name__ == "__main__":
    main(*sys.argv[1:])
