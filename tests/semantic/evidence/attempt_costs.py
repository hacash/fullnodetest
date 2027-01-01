"""Match frozen local work against signed attempts and passive frame evidence.

The numbers here describe attempted work, including work that never posts.
For NUM, subtract surrounding operations from the measured compute bucket
and independently add up the reached arithmetic instruction prices.
"""
import argparse
from collections import Counter, defaultdict
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re

from assurance import unique
from explorer import items
from journals import by_id, contents, tsv
from opcode_identity import boundaries


def raw_cases(folder, selected, results):
    by_file = defaultdict(dict)
    for k in selected:
        r = results[k]
        by_file[r["journal"]][int(r["line"])] = k
    for journal, group in by_file.items():
        with contents(folder / journal) as stream:
            for i, raw in enumerate(stream, 1):
                if i not in group:
                    continue
                k = group.pop(i)
                assert sha256(raw).hexdigest() == results[k]["line_sha256"]
                rec = json.loads(raw)
                assert rec["id"] == k
                yield k, rec
        assert not group


def calc(expr):
    parts = expr.split("=")
    assert len(parts) in (1, 2)
    v = 0
    for term in parts[0].split("+"):
        q = 1
        for operand in term.split("×"):
            assert operand.isdecimal()
            q *= int(operand)
        v += q
    assert v == int(parts[-1])
    return v


def num_price(names):
    return {name: price for price, ops in names.items() for name in ops.split()}


ARITHMETIC = num_price({
    2: "MIN ADD EQ", 3: "BSHL BSHR BOR", 6: "FIN2 ADDMOD POW", 8: "MULSUB",
    10: "FIN3 FINP3 FINP4 MULMOD", 18: "FIN4", 32: "FINPOW3",
})
SURROUND = num_price({
    1: "PU8 P0 P1 P2 P3 PNIL PTRUE PFALSE RET ALLOC PUT ITEMGET GET0 BYTE "
       "PBUF CU8 CU16 CU32 CU64 CU128",
    10: "CALLSELFPURE", 64: "SGET", 128: "SPUT",
})
SIZE = {"U8": 1, "U16": 2, "U32": 4, "U64": 8, "U128": 16, "Bool": 1}


def exponent(code, program, at):
    # NUM FINPOW3 has independent literal x, exponent, scale operands.
    before = [(pos, op, p) for pos, (op, p) in program.items() if pos < at]
    assert before[2][1] == before[-1][1] == "PU8"
    pos, op, data = before[3]
    if op == "PU8":
        assert len(before) == 5
        return data[0]
    assert op == "PBUF" and data == b"\x08" and before[4][1] == "CU64"
    assert len(before) == 6
    return int.from_bytes(code[pos+2:pos+10], "big")


def price_num(frozen, work, programs, sites, tx, loaded):
    expected = calc(frozen["cost"].split("G=")[1])
    assert [int(f["frame"]) for f in programs] == list(range(len(programs)))
    assert int(tx["frames"]) == len(programs) > 1
    c, r, s, j = work
    assert [int(tx[z]) for z in ("compute", "resource", "storage")] == [c, r, s]
    by_pc = {(int(e["frame"]), int(e["pc"])): e for e in sites}
    assert int(tx["yields"]) == len(sites) == len(by_pc)
    overhead = 80  # PayableHAC entry
    resource = 32 + (loaded+63)//64
    storage = 0
    terms = []
    for f in programs:
        code = bytes.fromhex(f["bytecode"])
        assert sha256(code).hexdigest() == f["code_sha256"]
        frame, stop = int(f["frame"]), int(f["pc"])
        ops = boundaries(code)
        # Hook failure can leave the parent suspended at a call. In a
        # straight-line callee a direct fault points just past the opcode.
        if f["stop"] == "interrupted":
            assert frame == 0 and ops[stop][0] == "CALLSELFPURE"
            end = stop+5
        elif f["stop"] == "error":
            assert frame == len(programs)-1 and ops[stop][0] == "RET"
            end = stop
        else:
            assert f["stop"] == "return" and stop == len(code)
            end = stop
        for pc, (op, param) in ops.items():
            if pc >= end:
                break
            if op == "RET":
                assert pc+1 == end
            if op in ARITHMETIC:
                price = ARITHMETIC[op]
                if op == "FINPOW3":
                    n = exponent(code, ops, pc)
                    if n:
                        price += 1 + 8*n.bit_length()
                terms.append((frame, pc, op, price))
            else:
                overhead += SURROUND[op]
            if op in {"EQ", "GET0", "PUT", "BYTE"}:
                resource += 1
            if op == "ITEMGET":
                resource += 2
            if op == "ALLOC":
                resource += 5*param[0]
            if op == "PBUF":
                resource += (param[0]+31)//32
            if op in {"CALLSELFPURE", "SPUT", "SGET"}:
                site = by_pc.pop((frame, pc))
                assert site["opcode"] == op
                if op == "CALLSELFPURE":
                    assert (site["resume"] == "-") == (f["stop"] == "interrupted" and pc == stop)
                else:
                    assert site["resume"] != "-"
                    if op == "SPUT":
                        key, value = json.loads(site["operands"])[-2:]
                        assert key.startswith("U8(")
                        storage += 32*(1+SIZE[value.split("(")[0]])
                    else:
                        value = json.loads(site["resumed_stack"])[-1]
                        storage += 8*SIZE[value.split("(")[0]]
    assert not by_pc
    assert (resource, storage, 80 if frozen["id"] == "NUM-028" else 40) == (r, s, j), (
        frozen["id"], resource, storage, work)
    assert sum(t[3] for t in terms) == expected == c-overhead, (
        frozen["id"], expected, terms, overhead, work)
    return "arithmetic", expected, c-overhead, work, dict(
        steps=terms, surrounding_compute=overhead, deployed_bytes=loaded,
        resource=resource, storage=storage)



def ledger(frozen, notes, work):
    k = frozen["id"]
    text = "\n".join(notes)
    if k.startswith("ERA-"):
        amount = re.search(r"U=([0-9+=]+)", frozen["cost"])[1]
        pred = calc(amount)
        crsj = json.loads(re.search(r"observed C/R/S/J=(\[[\d, ]+\])", text)[1])
        term, measured = "local_total", sum(crsj)
    else:
        num = int(k.split("-")[1])
        pred = 40*int(re.search(r"G([0-9]+)", frozen["cost"])[1])
        if num in (38, 39):
            crsj = json.loads(re.search(r"at S11, paid (\[[\d, ]+\])", text)[1])
            assert int(re.search(r"budget \d+ spent (\d+)", text)[1]) == crsj[-1]
        elif num in (40, 41):
            a, b = map(int, re.search(r"spent (\d+) including (\d+) VM", text).groups())
            # Isolated fault exercises report a VM total, without C/R/S detail.
            assert a-b == pred
            return "draft_selector", pred, a-b, None, dict(spent=a, vm=b)
        else:
            raw = re.search(r"attempts=(\d+) C/R/S/J=(\[[\d, ]+\])", text)
            crsj = json.loads(raw[2])
            assert int(raw[1])*40 == crsj[-1]
        term, measured = "selector", crsj[-1]
    assert pred == measured, (k, pred, measured)
    assert len(crsj) == 4 and work[:3] == crsj[:3] and work[-1] in (None, crsj[-1]), (k, work, crsj)
    return term, pred, measured, crsj, {}


def mixed(frozen, notes, stop):
    k = frozen["id"]
    pred = int(re.search(r"work (\d+)", frozen["cost"])[1])
    seq = [re.match(r"mix index=(\d+) attempted=(\d+) error=(None|Some)", v)
           for v in notes if v.startswith("mix index=")]
    skip = 1 if k == "MIX-060" else 0
    assert int(stop["block"]) == skip
    if skip:
        assert seq[0].groups() == ("1", "2340", "None")
    count = int(stop["attempted"])
    parts = seq[skip:skip+count]
    assert len(parts) == count == int(stop["expected_ordinal"]) and count
    costs = []
    for i, part in enumerate(parts, 1):
        assert i == int(part[1]) and (part[3] == "Some") == (i == count)
        costs.append(int(part[2]))
    assert sum(costs) == pred and stop["local_work"] == f"block work {pred}"
    return "clearing_total", pred, sum(costs), None, dict(transactions=costs, skip=skip)


def first_block(f):
    return f["id"].startswith("NUM-") and f["block"] == f["tx"] == "1"


def num_inputs(q):
    tx, programs, sites, lengths = {}, defaultdict(list), defaultdict(list), {}
    for row in items(q/"witnesses", "writes"):
        if row["id"].startswith("NUM-") and row["block"] == "0" and row["key"].startswith("c9"):
            assert row["id"] not in lengths and row["after_present"] == "True"
            assert row["op"] == "write" and row["disposition"] == "frozen"
            lengths[row["id"]] = len(bytes.fromhex(row["new"]))
    for name, collection in [("frames", programs), ("sites", sites), ("transactions", tx)]:
        for row in items(q/"frames", name):
            if first_block(row):
                k = row["id"]
                if name == "transactions":
                    assert k not in tx
                    tx[k] = row
                else:
                    collection[k].append(row)
    assert tx.keys() == programs.keys() == sites.keys() == lengths.keys() and len(tx) == 32
    return {k: (programs[k], sites[k], tx[k], lengths[k]) for k in tx}


def compact(x):
    return json.dumps(x, separators=(",", ":")) if x is not None else "-"


def altered_rejected(check, k, row, *args):
    # Alter only the final numeral of the frozen quantity. For a quoted
    # calculation substitute a different, internally consistent result.
    topic = k.split("-")[0]
    pattern = {"AST": r"G(\d+)", "ERA": r"U=([\d+=]+)", "NUM": r"G=([\d×+=]+)",
               "MIX": r"work (\d+)"}[topic]
    def raise_cost(m):
        literal = m[1]
        return m[0][:-len(literal)] + str(calc(literal)+1)
    different = deepcopy(row)
    different["cost"], n = re.subn(pattern, raise_cost, different["cost"])
    assert n == 1 and different["cost"] != row["cost"]
    try:
        check(different, *args)
    except AssertionError:
        return
    raise AssertionError(f"{k} accepted an incorrect local price")


def altered_vectors_rejected(frozen, args):
    # Keep both measurements mutually consistent. The third, bytecode-
    # based derivation must reject a coordinated one-unit alteration.
    for i, column in enumerate(("compute", "resource", "storage", "selector")):
        work, frames, sites, tx, loaded = deepcopy(args)
        work[i] += 1
        if column != "selector":
            tx[column] = str(work[i])
        try:
            price_num(frozen, work, frames, sites, tx, loaded)
        except AssertionError:
            continue
        raise AssertionError(f"{frozen['id']} accepted a modified {column} measurement")


def verify(folder, checks, dest):
    proposals = by_id("catalog/cases")
    results = unique(checks/"results.tsv")
    costs = unique(checks/"cost-terms.tsv")
    stops = unique(checks/"asset-stops.tsv")
    selected = {k for k,v in proposals.items() if
                k.startswith("AST-") and re.search(r"G\d", v["cost"]) or
                k.startswith("ERA-") and "U=" in v["cost"] or
                k.startswith("MIX-") and "work " in v["cost"]}
    records = dict(raw_cases(folder, selected, results))
    assert selected == records.keys()
    num = num_inputs(checks)
    assert num.keys() == {k for k in proposals if k.startswith("NUM-")}
    derived = []
    for k, frozen in proposals.items():
        if k not in selected and k not in num:
            continue
        r = results[k]
        outer = costs[k]
        assert outer["cost"] == frozen["cost"]
        vectors = json.loads(outer["work"]) if outer["work"] != "-" else []
        if k in num:
            assert r["focal"] == "1" and len(vectors) == 1
            check, args = price_num, (vectors[0], *num[k])
        elif k.startswith("MIX-"):
            check, args = mixed, (records[k]["notes"], stops[k])
        else:
            check = ledger
            args = (records[k]["notes"], vectors[-1] if vectors else None)
        label, expected, found, observed, detail = check(frozen, *args)
        altered_rejected(check, k, frozen, *args)
        if k in num:
            altered_vectors_rejected(frozen, args)
        if r["actual"] in ("REJECT", "ABORT") and r["focal"].isdigit():
            assert json.loads(outer["comparisons"])["final_posted"] == ["eq", [0]*5, [0]*5]
        derived.append(dict(id=k, status=r["status"], verdict=r["actual"], block=r["focal"],
                            term=label, predicted=expected, observed=found, local_crsj=compact(observed),
                            derivation=compact(detail), wrong_price="detected",
                            altered_meters=4 if k in num else 0))
    counts = Counter(x["term"] for x in derived)
    assert counts == dict(arithmetic=32, selector=41, draft_selector=2, clearing_total=28, local_total=21), counts
    tsv(dest, derived)
    print(len(derived), "individual local costs,", dict(counts), "and", len(derived), "false predictions detected")
    print("By decision", dict(Counter(x["verdict"] for x in derived)))
    print(sum(x["altered_meters"] for x in derived), "coordinated meter alterations detected")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("checks", type=Path)
    ap.add_argument("out", type=Path)
    options = ap.parse_args()
    verify(options.journals, options.checks, options.out)

