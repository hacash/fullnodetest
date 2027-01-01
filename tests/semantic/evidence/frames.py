"""Reconcile full-block HVM execution with the transaction diagnostics.

The recorder delegates to Builtin and the original host functions. Dispatch
observations distinguish reaching the opcode, invoking the handler and
resuming the caller. A successful handler does not imply a committed payment.
"""
import argparse
from collections import Counter
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path

from assurance import unique
from journals import by_id, journal, read, source, tsv
from receipts import Record
from witnesses import MAIN, table

CASES = by_id("catalog/cases")
RULES = by_id("hvm/permissions")
INTERFACE = by_id("catalog/hosts", "kind")
CALLS = by_id("hvm/calls")
SITES = by_id("hvm/sites", "site")
OPS = {int(v["byte"], 16): v["name"] for v in read("catalog/opcodes")}
CALL_ERRORS = {"CallNotExist": 321, "CallInvalid": 323, "CallInAbst": 325,
               "CallOtherInMain": 326, "CallLocInView": 327, "CallInPure": 328,
               "CallOtherInP2sh": 329}
HOST = {0, 6, 7}


def packed(x):
    if x is None:
        return "-"
    return json.dumps(x, ensure_ascii=False, separators=(",", ":"), sort_keys=True)


def original(journals, access):
    for part in ["access"] if access else MAIN:
        path = source(journals, "semantic_"+part)
        for line, r, _ in journal(path):
            k = r["id"]
            if access or k in CASES or k.startswith(("KERNEL.", "PROVISIONAL.", "REBATE.")):
                yield k, path, line, r["blocks"]


def typed(ty, raw):
    value = int.from_bytes(bytes.fromhex(raw), "big")
    if ty.startswith("U"):
        assert len(raw) * 4 == int(ty[1:])
        return f"{ty}({value})"
    if ty == "Bool":
        assert raw in ("01", "00")
        return "Bool(true)" if value else "Bool(false)"
    if ty == "Nil":
        assert raw == ""
        return None
    assert ty == "Bytes" or (ty == "Address" and len(raw) == 42)
    return f"{ty}({raw})"


def check_access(k, candidate, tx, sites):
    if k in RULES:
        r = RULES[k]
        point, = [e for e in sites if e["op"] in HOST]
        assert point["kind"] == int(r["kind"])
        payload = point["handler"]
        after = point["after"]
        stack = list(point["before"])
        operand = None
        if point["op"] != 7:
            operand = stack.pop()
        assert stack[-1] == "U8(119)"
        if r["permission"] == "DENY":
            assert payload is None and after is None
            assert tx["exit"]["code"] == 223 and "ActDisabled" in candidate["error"]
            assert candidate["outcome"] == "REJECT"
            return r["site"], "DENY", 223
        assert r["permission"] == "DISPATCH" and payload is not None
        assert candidate["outcome"] == "ACCEPT" and not tx["exit"]
        assert "error" not in payload and point["handler_got"] == point["kind"]
        data = point["input"]
        if operand is not None:
            assert operand == ("Bytes("+data+")" if data else "Nil")
        else:
            assert data == ""
        result = typed(INTERFACE[r["kind"]]["return"], payload["value"])
        if result is not None:
            stack.append(result)
        assert stack == after, (k, stack, after)
        return r["site"], "DISPATCH", 0
    r = CALLS[k]
    missing = r["target"] == "Super" and SITES[r["site"]]["code"] in {"U", "L"} and (
        r["site"] in {"M2", "M7", "M8", "A1", "A2", "A5", "A7"})
    gate = "CallNotExist" if r["gate"] == "RESOLVE" and missing else r["gate"]
    if gate == "RESOLVE":
        assert candidate["outcome"] == "ACCEPT" and not tx["exit"]
        return r["site"], gate, 0
    assert candidate["outcome"] == "REJECT" and gate in candidate["error"]
    assert tx["exit"]["code"] == CALL_ERRORS[gate] and not sites[-1]["after"]
    return r["site"], gate, CALL_ERRORS[gate]


def transaction(tx, ref, stats, emit):
    active, pending, code = set(), {}, {}
    opening, done, sites = {}, {}, []
    counts = Counter()
    for field in ("cost", "success"):
        assert len(tx[field]) == 3 and all(v >= 0 for v in tx[field])
    assert all(s <= c for s, c in zip(tx["success"], tx["cost"]))
    for i, e in enumerate(tx["events"]):
        kind, frame = e[:2]
        counts[kind] += 1
        if kind == "prepare":
            assert frame == len(code)
            code[frame] = bytes.fromhex(e[2])
        elif kind == "enter":
            assert frame in code and frame not in done and not active
            active.add(frame)
            if frame in opening:
                site = pending.pop(frame)
                site.update(after=e[3], resume=i, next_pc=e[2])
            else:
                assert e[2] == 0
                opening[frame] = e[3]
        elif kind in ("return", "error", "yield"):
            assert active == {frame}
            active.remove(frame)
            if kind == "yield":
                _, _, pc, op, operands = e
                assert code[frame][pc] == op and op in OPS
                point = dict(pc=pc, op=op, name=OPS[op], frame=frame, pos=i, before=operands,
                             handler=None, after=None, resume="-", next_pc="-", input="-")
                if op in HOST:
                    point["kind"] = int.from_bytes(code[frame][pc:pc+2], "big")
                assert frame not in pending
                pending[frame] = point
                sites.append(point)
            else:
                done[frame] = (kind, e[2], e[3])
        else:
            assert kind == "handler" and sites and not active
            point = sites[-1]
            assert point["pos"] == i-1 and point["op"] in HOST and point["handler"] is None
            assert point["kind"] == e[1]
            point.update(handler_got=e[1], input=e[2], handler=e[3])
            counts["handler_error"] += "error" in e[3]
    assert not active and len(code) == tx["frames"]
    assert counts["enter"] == counts["return"] + counts["error"] + counts["yield"]
    assert set(opening) == set(done) | set(pending)
    counts["interrupted"] = len(pending)
    counts["unentered"] = len(code)-len(opening)
    counts["exits"] = int(bool(tx["exit"]))
    counts["resumed"] = len(sites) - len(pending)
    if tx["exit"]:
        counts["exit_"+tx["exit"]["kind"]] += 1
    for n, x in enumerate(sites):
        if x["resume"] != "-":
            assert x["after"] is not None and x["resume"] > x["pos"]
        if x["op"] in HOST:
            if x["handler"] is None:
                assert x["resume"] == "-"
                counts["stopped_host"] += 1
            elif "error" in x["handler"]:
                assert x["resume"] == "-"
        emit["sites"](*ref, n, x["pos"], x["frame"], x["pc"], x["name"], x.get("kind", "-"),
                      packed(x["before"]), x["input"], packed(x["handler"]),
                      x["resume"], x["next_pc"], packed(x["after"]))
    for fid, raw in code.items():
        fallback = ("interrupted", pending[fid]["pc"], "-") if fid in pending else ("unentered", "-", "-")
        emit["frames"](*ref, fid, sha256(raw).hexdigest(), raw.hex(), packed(opening.get(fid)),
                       *done.get(fid, fallback))
    emit["transactions"](*ref, *tx["cost"], *tx["success"], len(code), len(sites),
                         len(pending), counts["handler"], packed(tx["exit"]), packed(tx["error"]))
    stats.update(counts)
    return sites


def meters(k, notes, ct, rx):
    left = []
    name = "-"
    if k in ct and ct[k]["gas_vectors"]:
        r = ct[k]
        pos = [int(r["block"])]
        costs = json.loads(r["gas_vectors"])
        name = "CONTRACT"
    elif k in rx and rx[k]["local_crsj"] != "-":
        r = rx[k]
        pos = [int(x) for x in r["positions"].split(",")]
        costs = [list(map(int, s.split(","))) for s in r["local_crsj"].split("/")]
        name = "RECEIVER"
    else:
        return "-", 0
    for i in pos:
        # Reference meter vectors cover the regular transactions only.
        left.extend(notes[i]["attempts"][1:])
    assert [t["cost"] for t in left] == [c[:3] for c in costs], k
    if name == "CONTRACT":
        assert sum(t["frames"] for t in left) == int(r["frames"])
        assert sum(e[0] == "yield" for t in left for e in t["events"]) == int(r["sites"])
    return name, len(left)


FIELDS = {
    "frames": "frame code_sha256 bytecode argv stop pc result",
    "sites": "yield_index event frame pc opcode kind operands input handler resume next_pc resumed_stack",
    "transactions": "compute resource storage ok_compute ok_resource ok_storage frames yields pending handlers exit failure"
}
STATS = ("blocks admission attempts prepare yield resumed interrupted unentered handler handler_error "
         "stopped_host return error exit_Revert exit_Fault exit_Abort").split()


def cases(j, access, emit, ct, rx, *, supplement=None):
    path = source(j / "access" if access else j, "semantic_frames")
    seen, stats = set(), Counter()
    inputs = original(j, access)
    if supplement is not None:
        assert not access
        inputs = ((r["id"], supplement, line, r["blocks"])
                  for line,r,_ in journal(supplement))
    for orig, obs in zip(inputs, journal(path), strict=True):
        k, src, source_line, blocks = orig
        line, row, raw = obs
        assert k not in seen and row["id"] == "FRAMES."+k, (k, line)
        assert row["level"] == "OBSERVER" and row["status"] == "MATCH" and not row["blocks"]
        seen.add(k)
        counts, log, repeats = Counter(), [], {}
        stage, gate, diagnostic = "-", "-", "-"
        notes = row["notes"].copy()
        if k == "DIA-032":
            notes.remove("DIA-032 requested a local read fault on YWWWWW")
        for i, (b, note) in enumerate(zip(blocks, notes, strict=True)):
            if "stage" in b:
                assert note == "ADMISSION " + json.dumps(b["stage"]) and b["outcome"] == "REJECT"
                counts["admission"] += 1
                log.append(None)
                continue
            assert note.startswith("FRAME ")
            n = json.loads(note[6:])
            log.append(n)
            assert n["hash"] == b["hash"] and n["result"] == b["outcome"]
            count = int(b["wire"][150:158], 16)
            assert len(n["attempts"]) <= count
            recorded = False
            if n["result"] == "ACCEPT":
                key = b["publication"]["before"], b["hash"]
                if key in repeats:
                    assert repeats[key] == n, (k, i, "collection changed trace")
                    counts["identical"] += 1
                repeats[key] = n
                assert count == len(n["attempts"])
                assert ("gas" in b) == ("receipts" in b)
                if "gas" in b:
                    assert count == len(b["gas"])
                    receipt = Record(bytes.fromhex(b["receipts"]))
                    assert receipt.number(1) == 3 and receipt.take(32).hex() == b["hash"]
                    selected = {(receipt.var(16), receipt.var(16)) for _ in range(receipt.var())}
                    recorded = (0, 0) in selected
                    if not recorded:
                        assert all(g == [0, 0] for g in b["gas"])
                        counts["filtered"] += 1
                else:
                    counts["quiet"] += 1
            counts["blocks"] += 1
            for z, tx in enumerate(n["attempts"]):
                counts["attempts"] += 1
                if z == 0:
                    assert not tx["frames"] and not tx["events"] and sum(tx["cost"]) == 0
                if recorded:
                    assert sum(tx["cost"]) <= b["gas"][z][0], (k, i, z, tx["cost"], b["gas"][z])
                try:
                    sites = transaction(tx, (k, i, z), counts, emit)
                except Exception:
                    print("At", k, "candidate", i, "tx", z)
                    raise
            if access and i == len(blocks)-1 and (k in RULES or k in CALLS):
                stage, gate, diagnostic = check_access(k, b, tx, sites)
        meter, vectors = meters(k, log, ct, rx)
        stats.update(counts)
        yield dict(id=k, source=src.name, source_line=source_line, line=line,
                   digest=sha256(raw).hexdigest(), meter=meter, vectors=vectors, site=stage,
                   permission=gate, code=diagnostic, **{field:counts[field] for field in STATS})
    if supplement is not None:
        assert seen and seen.isdisjoint(CASES)
    else:
        assert (seen >= set(RULES) | set(CALLS)) if access else (seen >= CASES.keys())
    print(path.name, "access" if access else "main", len(seen), dict(stats), flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("checks", type=Path)
    args = ap.parse_args()
    q = args.checks
    ct = unique(q / "contract-traces.tsv")
    rx = unique(q / "receiver-cases.tsv")
    d = q / "frames"
    d.mkdir(parents=True, exist_ok=True)
    with ExitStack() as stack:
        emit = {k: stack.enter_context(table(d, k, ("id block tx "+fields).split()))
                for k, fields in FIELDS.items()}
        access = list(cases(args.journals, True, emit, ct, rx))
        assert len(access) == 5500
        policies = Counter(row["permission"] for row in access if row["id"] in RULES)
        assert policies == {"DISPATCH": 508, "DENY": 372}
        print("Permission checks", dict(policies))
        tsv(d / "access.tsv", access)
        items = list(cases(args.journals, False, emit, ct, rx))
        print("Meter checks", Counter(r["meter"] for r in items),
              sum(r["vectors"] for r in items), "transactions")
        tsv(d / "cases.tsv", items)


if __name__ == "__main__":
    main()
