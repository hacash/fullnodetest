"""Audit signed compositions from review/HVM-MAP.md and review/BASELINE.md.

    python3 -B tests/semantic/evidence/hvm_history.py ORIGINAL_JOURNALS EXTRA_JOURNALS OUT.tsv
"""
from collections import Counter
from hashlib import new, sha256, sha3_256
import json
from pathlib import Path
import sys

from accounting import Reader
from contracts_scope import bind, image, load, opening
from contract_traces import F as EXTRA, M as MINER, P as MAIN, ZHU, amount, close, editions, status
from identity import observed
from journals import BASE, block, by_id, source, tsv

HAC = 10**8
# Contract addresses for the independent HVM pair deployer at nonces 1..4.
ADDR = ("01a6ed09c762a69e118901b4214e54197095d7e81a", "011ecfcd0338e40cf8b218b1e8d4aba75ffa85399f",
        "01308c8a34b2500251543fd280fb2864f4e2947409", "01c435a8d644a626dd5e9a0ea18abde3a8e049a97b")
NAMES = {26: "A", 27: "LPB", 29: "BLUA"}
VARIANTS = ("omitted", "signed", "missing")


def signed_body(b, addresses, delay, variant="omitted"):
    """Decode this fixture's sole type 3 candidate with its fixed-width signature records."""
    wire = bytes.fromhex(b["wire"])
    assert int.from_bytes(wire[75:79], "big") == 2 and wire[90:111].hex() == MINER
    tx = wire[131:]  # header and the single 42-byte prelude
    r = Reader(tx)
    assert r.number(1) == 3 and r.number(5) == 1_700_000_000 - delay
    if addresses:
        assert [r.take(21).hex() for _ in range(r.number(1)-20)] == addresses
    else:
        assert r.take(21).hex() == EXTRA  # Direct account for a separate probe.
    prefix = tx[:r.p]
    assert r.amount() == 10_000*ZHU
    start = r.p
    assert r.number(2) == (1 if variant == "omitted" else 2)
    if variant != "omitted":
        assert r.number(2) == 1044 and r.number(2) == 1 and r.take(21).hex() == EXTRA
    count = 2 if variant == "signed" else 1
    end = len(tx) - 4 - count*97
    business = r.take(end-r.p)
    assert r.number(2) == count
    signers = []
    for _ in range(count):
        signers.append("00" + new("ripemd160", sha256(r.take(33)).digest()).hexdigest())
        r.take(64)
    assert signers == ([MAIN, EXTRA][:count] if addresses else [EXTRA])
    assert r.take(2) == bytes([99, 0])
    r.finished()
    tid = sha3_256(prefix + tx[start:end] + tx[-2:]).hexdigest()
    return tid, business


def typed_bool(x):
    return "Bool(true)" if x else "Bool(false)"


def payment_args(sender, n):
    return ["Tuple(TupleItem { items: [Address(Address(Fixed<21>(0x)" +
            sender + ")), Bytes([248, 1, " + str(n) + "])] })"]


def cells(state, who, **predicted):
    actual = status(state.get("ce" + who))
    assert actual == {k.encode().hex(): f"U8({v})" for k, v in predicted.items()}, actual


def cash(state, addr, zhu):
    assert amount(state, addr) == zhu * ZHU, (addr, zhu)


def observed_inputs(record, observer, index=1):
    assert record.data["level"] == "BLOCK" and observer.data["level"] == "OBSERVER"
    assert record.data["status"] == observer.data["status"] == "MATCH"
    assert [n for n in record.data["notes"] if n.startswith("FOCAL ")] == [f"FOCAL {index}"]
    data = []
    for b, raw in zip(record.seq, observer.data["notes"], strict=True):
        block(b, Counter(), full=True)
        assert raw.startswith("FRAME ")
        item = json.loads(raw[6:])
        assert (item["hash"], item["result"]) == (b["hash"], b["outcome"])
        assert len(item["attempts"]) == int(b["wire"][150:158], 16)
        assert item["attempts"][0] == dict(cost=[0, 0, 0], error=None, events=[], exit=None,
                                           frames=0, success=[0, 0, 0])
        data.append(item["attempts"])
    return data


def check_calls(number, variant, who, old, retained, tx, body):
    signed = variant == "signed"
    skipped = variant == "missing"
    programs = {role: image(old["c9" + address]) for role, address in who.items()}
    fb, sites = observed(tx)
    codes = [bytes.fromhex(f[2]) for f in fb]
    returns = [f[-1] for f in fb]
    if skipped:
        assert not sites and not fb and tx["cost"] == [0, 0, 0]
        return "STATIC", []
    queries = [s for s in sites if s.get("kind") == 1545]
    if number == 27 and not signed:
        assert not queries
        signer = "UNREACHED"
    else:
        query, = queries
        assert query["frame"] == {26: 0, 27: 1, 29: 4}[number]
        assert query["input"] == EXTRA and query["before"][-1] == f"Bytes({EXTRA})"
        assert query["handler"]["value"] == ("01" if signed else "00")
        signer = typed_bool(signed)
        assert query["after"][-1] == signer

    writes = [(s["frame"], *s["before"][-2:]) for s in sites if s["name"] == "SPUT"]
    if number == 26:
        assert codes == [programs["A"][2][1]] and returns == [typed_bool(not signed)]
        assert writes == [(0, "U8(107)", "U8(1)")]
        assert [s["name"] for s in sites] == ["SPUT", "ACTVIEW"]
        assert programs["A"][3][1][2] == bytes.fromhex("2002ee")
        if signed:
            changed = image(retained["c9" + who["A"]])
            assert changed[2] == {1: bytes.fromhex("2aee")}
            assert changed[3][1][2] == bytes.fromhex("2003ee")
    elif number == 27:
        assert programs["B"][:2] == ((who["P"], who["L"]), ()) and 65 not in programs["B"][2]
        assert programs["P"][:2] == ((), (who["L"],)) and programs["L"][:2] == ((), ())
        assert body[8:] == codes[0]
        action = sites[0]
        assert action["kind"] == 14 and action["input"] == EXTRA + who["B"] + "f80103"
        if signed:
            assert codes[1:] == [programs["P"][2][65], programs["L"][3][1][2]]
            assert json.loads(fb[1][3]) == payment_args(EXTRA, 3)
            assert returns == ["Nil"] * 3
            assert [s["name"] for s in sites] == ["ACTION", "ACTENV", "ACTVIEW", "CALL", "NTENV", "SPUT"]
            assert sites[1]["after"][-1] == f"Address({MAIN})"
            pc = sites[3]["pc"]
            assert codes[1][pc:pc+7] == bytes.fromhex("13050000000001")
            assert sites[4]["after"][-1] == f'Address({who["B"]})'
            assert writes == [(2, "U8(107)", "U8(7)")]
        else:
            assert "signature verification failed" in action["handler"]["error"]
            assert len(sites) == len(fb) == 1 and fb[0][4] == "interrupted"
    else:
        assert programs["A"][:2] == ((who["U"],), (who["L"],))
        assert programs["L"][:2] == ((), (who["B"],))
        assert body[:5] == bytes.fromhex("0019010102") and body[13:13+len(codes[0])] == codes[0]
        visit = programs["A"][3][1][2]
        receiver = programs["U"][2][65]
        assert codes[1:] == [receiver, visit, programs["L"][3][2][2], visit, receiver,
                             receiver, programs["U"][2][50]]
        for index, n in ((1, 2), (5, 1), (6, 3)):
            assert json.loads(fb[index][3]) == payment_args(MAIN, n)
        assert json.loads(fb[7][3]) == ["Nil"]
        assert [json.loads(f[3]) for f in fb[2:5]] == [["U8(0)"], ["U8(1)"], ["U8(1)"]]
        assert returns == ["Nil", "Bool(false)", "U8(0)", "U8(121)", "U8(21)", "Nil", "Nil", "Nil"]
        assert [(s["frame"], s["name"], s["after"][-1]) for s in sites if s["name"].startswith("CALL")] == [
            (1, "CALLTHIS", "U8(0)"), (2, "CALL", "U8(121)"), (3, "CALLTHIS", "U8(21)")]
        assert [(s["frame"], s["input"]) for s in sites if s["name"] == "ACTION"] == [
            (0, who["A"] + f"f8010{n}") for n in (2, 1, 3)]
        assert [(s["frame"], s["input"], s["after"][-1]) for s in sites if s.get("kind") == 1539] == [
            (4, who["A"] + "01", "U64(200000000)"), (7, who["A"] + "01", "U64(600000000)")]
        assert [(s["frame"], s["before"][-1]) for s in sites if s["name"] == "NTCTL"] == [(1, "Nil")]
        # Include the signature test in the chronology. Comparing just the
        # final allowance would miss a cached read and compensating write.
        order = []
        for s in sites:
            if s["name"] == "SGET":
                assert s["before"][-1] == "Bytes(6b)"
                order.append((s["frame"], "read", s["after"][-1]))
            elif s.get("kind") in (1539, 1545):
                order.append((s["frame"], s["kind"], s["after"][-1]))
            elif s["name"] == "SPUT":
                order.append((s["frame"], *s["before"][-2:]))
        assert order == [
            (2, "read", "U8(9)"), (4, "read", "U8(9)"), (4, 1539, "U64(200000000)"), (4, 1545, signer),
            *([(4, "Bytes(6b)", "U8(8)")] if signed else []),
            (2, "Bytes(72)", "U8(121)"), (2, "read", f"U8({9-signed})"),
            (2, "Bytes(6b)", f"U8({7-signed})"), (7, 1539, "U64(600000000)"), (7, "Bytes(64)", "U8(6)")]
    return signer, writes


def check_history(number, variant, record, observer):
    signed = variant == "signed"
    missing = variant == "missing"
    accepted = signed or number == 29 and not missing
    who = dict(zip(NAMES[number], ADDR))
    attempts = observed_inputs(record, observer)
    setup, b, probe, false_probe = record.seq
    assert b["height"] == 900000 and not editions(opening(setup))
    bind(setup, b)
    for reader in (probe, false_probe):
        bind(b if accepted else setup, reader)
    assert (probe["outcome"], false_probe["outcome"]) == ("ACCEPT", "REJECT")
    assert "ThrowAbort(652)" in false_probe["error"]
    before, after = opening(b), close(b)
    assert editions(before) == dict.fromkeys(who.values(), 0)
    assert editions(after) == {a: int(number == 26 and signed) for a in who.values()}
    assert b["outcome"] == ("ACCEPT" if accepted else "REJECT")
    if not accepted:
        reason = ("SignW2 length 1 != deterministic signer count 2" if missing else
                  ".Change return error code 1" if number == 26 else "ActCallError(604)")
        assert reason in b["error"] and before == after
    tid, body = signed_body(b, [MAIN] if number == 27 else [MAIN, who["A"]], 99, variant)
    assert int.from_bytes(body[:2], "big") == {26: 41, 27: 44, 29: 25}[number]
    assert record.data["notes"][0] == f"M={MAIN} V={EXTRA} tx={tid}"
    assert "0a"+tid not in before
    assert after.get("0a"+tid) == ((900000).to_bytes(5, "big").hex() if accepted else None)
    _, focal = attempts[1]
    signer, writes = check_calls(number, variant, who, before, after, focal, body)
    work = focal["cost"] + [40 if number == 29 and accepted else 0]
    if not missing:
        diagnosis = record.data["notes"][1]
        assert diagnosis.startswith(f"h900000 tx1 {tid} gas={work} error=")
    charged = sum(work) if accepted else 0
    if accepted:
        assert b["gas"] == [[0, 0], [charged, charged]]
    price = 0
    if number == 26:
        proposal = Reader(body[2:])
        price, remainder = divmod(proposal.amount(), ZHU)
        assert not remainder
        assert proposal.take(21).hex() == who["A"] and proposal.number(2) == 0
        assert price == 5_000_000 * (len(proposal.b) - proposal.p)
        cells(before, who["A"])
        cells(after, who["A"], **({"k": 1} if signed else {}))
        reads = ["U8(3)" if signed else "U8(2)"]
        values = []
    elif number == 27:
        for state in (before, after):
            for role in "LP":
                cells(state, who[role])
                cash(state, who[role], 0)
        cash(before, EXTRA, 9*HAC)
        cash(after, EXTRA, (6 if signed else 9)*HAC)
        cash(before, who["B"], 0)
        cash(after, who["B"], (3 if signed else 0)*HAC)
        cells(before, who["B"])
        cells(after, who["B"], **({"k": 7} if signed else {}))
        reads = [typed_bool(not signed)]  # k is absent
        values = ["U8(7)" if signed else "Nil"]
    else:
        for state in (before, after):
            for role, k in zip("BLU", (7, 6, 8)):
                cells(state, who[role], k=k)
                cash(state, who[role], 8*HAC if role == "B" else 0)
        cash(before, who["A"], 0)
        cash(after, who["A"], 6*HAC if accepted else 0)
        cells(before, who["A"], k=9, r=0, d=0)
        k, r, d = (7-signed, 121, 6) if accepted else (9, 0, 0)
        cells(after, who["A"], k=k, r=r, d=d)
        reads = ["Bool(true)", f"U8({r})", f"U8({d})", typed_bool(k >= 7)]
        values = ["U8(7)", *reads[1:3], f"U8({k})"]

    cash(before, MAIN, 100 * HAC)
    cash(before, MINER, 0)
    debit = price + 10_000 + charged*500 + (6 * HAC if number == 29 else 0)
    cash(after, MAIN, 100*HAC - (debit if accepted else 0))
    cash(after, MINER, 8*HAC + 10_000 if accepted else 0)
    addresses = [MAIN] + [who[s] for s in {26: "A", 27: "B", 29: "AB"}[number]]
    for reader, attempt in zip(record.seq[2:], attempts[2:], strict=True):
        ref, action = signed_body(reader, addresses, 30)
        assert "0a" + ref not in after
        assert ("0a" + ref in close(reader)) == (reader["outcome"] == "ACCEPT")
        fb, sites = observed(attempt[1])
        assert action[:6] == bytes.fromhex("002c00000000")
        assert int.from_bytes(action[6:8], "big") == len(action)-8 and action[8:].hex() == fb[0][2]
        assert [f[-1] for f in fb[1:]] == reads
        assert [s["after"][-1] for s in sites if s["name"] == "CALLEXTVIEW"] == reads
        assert [s["after"][-1] for s in sites if s["name"] == "SGET"] == values
    return dict(id=record.key, scope="ASSUMED/MODEL", status="MATCH",
                line=record.line, line_sha256=record.sha, frame_line=observer.line,
                frame_sha256=observer.sha, focal=1, candidate=b["hash"], tx=tid,
                wire_sha256=sha256(bytes.fromhex(b["wire"])).hexdigest(),
                business_sha256=sha256(body).hexdigest(), opening=b["publication"]["before"],
                declared=int(variant != "omitted"), signers=1+signed, verdict=b["outcome"],
                check_signature=signer, frames=focal["frames"], attempted_puts=len(writes),
                compute=work[0], resource=work[1], storage=work[2], ast=work[3], gas_debit_zhu=500*charged,
                edit_price_zhu=price, published_edit_zhu=price if accepted else 0,
                surviving_height=900000 if accepted else 899999, reads=",".join(reads),
                status_reads=",".join(values) or "-",
                positive_probe=probe["hash"], negative_probe=false_probe["hash"])


def list_rules():
    """Bind the normal fallthrough predictions and leave rule to the frozen text."""
    path = BASE / "review/BASELINE.md"
    found = {}
    for n, raw in enumerate(path.read_bytes().splitlines(keepends=True), start=1):
        line = raw.decode().strip()
        reference = f"review/BASELINE.md:{n} {sha256(raw).hexdigest()}"
        if line.startswith("| V"):
            label, _, statement, expression, _ = map(str.strip, line[1:-1].split("|"))
            assert statement in ("legal statement", "reject") and expression in ("legal expression", "reject")
            assert label not in found
            found[label] = (statement != "reject", expression != "reject", reference)
        if line.startswith("Neither list adds a target for IRLEAVE."):
            assert "enclosing target at depth 0. Depth 1 still lacks a target." in line
            for depth in (0, 1):
                found[f"LEAVE.{depth}"] = (depth == 0, depth == 0, reference)
    assert found.keys() == {"V1", "V2", "V3", "V4", "LEAVE.0", "LEAVE.1"}
    return found


def list_program(label, result):
    # Serialized node count includes the POP bytecode fragment as one node.
    tails = {"V1": "0001fe", "V2": "000125", "V3": "00022525",
             "V4.0": "0002f000014226", "V4.1": "0003f00001422625"}
    prefix, suffix = "f0000126", "f0000326a2ebef"
    if label in tails:
        tree = ("f1" if result else "fa") + tails[label]
        emitted = "2542" if result else "fe"
    else:
        leave = "f90" + label[-1]
        tree = "f20002" + (("f10002" + leave + "25") if result else ("fa0002" + leave + "fe")) + "fe"
        emitted = "e200032542fe" if result else "e20002fefe"
    return bytes.fromhex(prefix + tree + suffix), "26" + emitted + "26a2ebef"


def check_list(label, form, rule, record, observer):
    result = form == "IRLISTR"
    accept = rule[int(result)]
    program, lowered = list_program(label, result)
    attempts = observed_inputs(record, observer, 0)
    b, probe, negative = record.seq
    assert b["height"] == 900000 and b["outcome"] == ("ACCEPT" if accept else "REJECT")
    tid, body = signed_body(b, [MAIN], 96)
    assert body == bytes.fromhex("002c00000001") + len(program).to_bytes(2, "big") + program
    before, retained = opening(b), close(b)
    cash(before, MAIN, 100*HAC)
    cash(before, MINER, 0)
    cash(before, EXTRA, HAC)
    cash(retained, EXTRA, HAC)
    assert "0a" + tid not in before
    _, focal = attempts[0]
    fb, calls = observed(focal)
    assert not calls
    if accept:
        assert len(fb) == 1 and fb[0][2] == lowered and fb[0][-1] == "Nil"
        assert retained["0a" + tid] == (900000).to_bytes(5, "big").hex()
        # Main, IR length, outer operations, then the list instructions
        # actually visited. The implicit POP is skipped on the leave path.
        compute = 48 + (len(program) + 19)//20 + 6 + (2 if label == "V2" else 1)
        work = [compute, 1, 0]
        assert b["gas"] == [[0, 0], [sum(work)]*2]
    else:
        assert not fb and before == retained
        if label.startswith("LEAVE"):
            assert "InstInvalid" in b["error"] and "IRLEAVE depth 1 has no enclosing block" in b["error"]
        else:
            explanation = "POP requires 1 stack values but only 0 available" if label.startswith("V4") else "unbalanced IR region"
            assert "StackError" in b["error"] and explanation in b["error"]
        work = [0, 0, 0]
    assert focal["cost"] == work
    assert record.data["notes"][0].startswith(f"h900000 tx1 {tid} gas={work + [0]} error=")
    balance = 100*HAC - (10_000 + 500*sum(work) if accept else 0)
    cash(retained, MAIN, balance)
    cash(retained, MINER, 8*HAC + 10_000 if accept else 0)
    assert (probe["outcome"], negative["outcome"]) == ("ACCEPT", "REJECT")
    assert "ThrowAbort(652)" in negative["error"]
    for offset, reader in enumerate((probe, negative)):
        if accept:
            bind(b, reader)
        else:
            assert reader["height"] == b["height"] and b["parent"] == reader["parent"]
            assert opening(reader) == before and reader["wire"][22:86] == b["wire"][22:86]
        ref, action = signed_body(reader, [], 7)
        code = f"2216{MAIN}0106032208{balance+offset:016x}33a2ebef"
        assert action.hex() == "002c000000000028" + code
        assert "0a" + ref not in retained
        assert ("0a" + ref in close(reader)) == (offset == 0)
        fb, sites = observed(attempts[1+offset][1])
        assert len(fb) == 1 and fb[0][2] == code
        view, = sites
        assert view["kind"] == 1539 and view["input"] == MAIN + "01"
        assert view["after"] == [f"U64({balance})"]
    return dict(id=record.key, scope="ASSUMED/MODEL", status="MATCH",
                line=record.line, line_sha256=record.sha, frame_line=observer.line, frame_sha256=observer.sha,
                focal=0, candidate=b["hash"], tx=tid, wire_sha256=sha256(bytes.fromhex(b["wire"])).hexdigest(),
                business_sha256=sha256(body).hexdigest(), opening=b["publication"]["before"],
                declared=0, signers=1, verdict=b["outcome"], check_signature="-", frames=focal["frames"],
                attempted_puts=0, compute=work[0], resource=work[1], storage=0, ast=0,
                gas_debit_zhu=500*sum(work), edit_price_zhu=0, published_edit_zhu=0,
                surviving_height=900000 if accept else 899999, reads=f"U64({balance})", status_reads="-",
                positive_probe=probe["hash"], negative_probe=negative["hash"], anchors=rule[2])


def main(original, extra, out):
    pairs = {key: row for key, row in by_id("review/hvm-map").items() if row["scope"] == "CONDITIONAL"}
    assert pairs.keys() == {f"PAIRH-{i:03}" for i in NAMES}
    keys = {k for row in pairs.values() for k in row["cases"].split("+")}
    anchors = {}
    for name in ("semantic_receivers", "semantic_contracts"):
        requested = {k for k in keys if k.startswith("HOOK-") == (name == "semantic_receivers")}
        path = source(original, name)
        for key, rec in load(path, requested).items():
            assert rec.data["status"] == "MATCH" and rec.seq
            anchors[key] = f"{key}@{path.name}:{rec.line} {rec.sha}"
    signed = load(source(extra, "hvm_history"))
    frames = load(source(extra / "frames/hvm_history", "semantic_frames"))
    rows = []
    for number in NAMES:
        key = f"PAIRH-{number:03}"
        sources = " | ".join(anchors[k] for k in pairs[key]["cases"].split("+"))
        group = []
        for variant in VARIANTS:
            k = key + "." + variant
            item = check_history(number, variant, signed.pop(k), frames.pop("FRAMES." + k))
            group.append(dict(**item, anchors=sources))
        for field in ("opening", "business_sha256", "edit_price_zhu"):
            assert len({r[field] for r in group}) == 1
        # An omitted signature alone changes neither the signed payload nor
        # the header commitment. Identify the complete packet separately.
        assert len({r["wire_sha256"] for r in group}) == 3
        assert group[1]["candidate"] == group[2]["candidate"] != group[0]["candidate"]
        assert group[1]["tx"] == group[2]["tx"] != group[0]["tx"]
        rows.extend(group)
    rules = list_rules()
    for label in ("V1", "V2", "V3", "V4.0", "V4.1", "LEAVE.0", "LEAVE.1"):
        for form in ("IRLIST", "IRLISTR"):
            k = f"BASELINE.{label}.{form}"
            rule = rules["V4" if label.startswith("V4.") else label]
            rows.append(check_list(label, form, rule, signed.pop(k), frames.pop("FRAMES." + k)))
    assert len(rows) == 23 and len({row["opening"] for row in rows[9:]}) == 1
    assert not signed and not frames
    tsv(out, rows)
    print(len(pairs), "conditional HVM comparisons,", len(keys), "component IDs, 14 IR controls,", len(rows), "signed histories")
    print(Counter(r["verdict"] for r in rows), Counter(r["check_signature"] for r in rows))


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
