"""Qualification audit for the 1,260 asset and 337 ledger cases.

Use python3 -B tests/semantic/evidence/assets_scope.py JOURNALS OUT.tsv
from fullnodetest. No Rust process or writable node state is required.
"""
from collections import Counter, defaultdict
from hashlib import sha256
from itertools import groupby
from pathlib import Path
import json
import re
import sys

import journals as j
import ledger_cases as ledger
from ledger_next import state
import results
import witnesses

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "assets"))
import expectations as assets

TABLES = {k: lambda *x: None for k in ("transactions", "events", "checkpoints", "writes", "balances")}
SHARED = {"BUD": 4, "DUE": 4, "RBT": 5, "RDM": 7, "RXP": 7, "VST": 4}
PARTIAL = {
    "DIA-001": "No matching zero-predecessor proof for the first birth.",
    "DIA-002": "The signed number 20001 proof requires a different predecessor from the first child.",
    "DIA-003": "Different predecessor and recipients at the fee boundary.",
    "DIA-004": "The successor requires an archived predecessor. The arithmetic control restores that hash.",
    "DIA-006": "Different predecessor and recipients at the gene boundary.",
    "DIA-010": "The singleton transfer lacks an exact signed kind 5 control from the archived recipient.",
    "DIA-019": "The second declaration fails alone. The signed pair proves number precedence only.",
    "DIA-022": "The zero-recipient attempt fails proof validation. Its isolated effects are conditional.",
}
SPECIFIC = {
    **PARTIAL, **results.EXPLANATIONS,
    "ERA-044": "The one-block timing comparison uses the alternate prior history of ERA-045.",
    "TX-052": "Removing the guard reaches the mint-number check only.",
    "DIA-005": "The accepted proof binds the archived predecessor. Later birth linkage is conditional.",
    "DIA-017": "The placement check precedes proof validation. A valid independently split birth is unproved.",
    "DIA-008": "Post-execution LEDGER_RULE rejection. No passive tape covers that private product.",
    "DIA-009": "Post-execution LEDGER_RULE rejection. No passive tape covers that private product.",
    "STORE-041": "The focal observation is StorageModel at a custom opening allowance.",
    "STORE-042": "The publication and recovery are conditional on StorageModel. Ordinary parameters are a sibling.",
    "PAY-048": "One bound point is inspected here. The independent signed sweep is required for the domain.",
    "PAY-049": "One bound point is inspected here. The independent signed sweep is required for the domain.",
}
assert set(PARTIAL) == results.GAPS


def packets(path, keys=None):
    rows = {}
    for line, packet, raw in j.journal(path, keys):
        key = packet["id"]
        assert key not in rows
        rows[key] = (line, sha256(raw).hexdigest(), packet)
    if keys is not None:
        assert rows.keys() == keys, keys - rows.keys()
    return rows


def path_link(before, after):
    """A rejected child leaves the head at its opening."""
    confirmed = before["outcome"] == "ACCEPT"
    head = before["hash"] if confirmed else before["wire"][22:86]
    delta = after["height"] - before["height"] - confirmed
    same = before["publication"]["after"] == after["publication"]["before"]
    linked = after["wire"][22:86] == head
    if same:
        assert state(before, True) == state(after)
        return "jump" if delta > 0 else "tip" if not delta and linked else "rebound"
    if before["publication"]["before"] == after["publication"]["before"]:
        return "sibling"
    if delta >= 0 and (delta or linked):
        return "adjusted"
    return "variant"


def chain(seq):
    for p, q in zip(seq, seq[1:]):
        assert p["outcome"] == "ACCEPT" and path_link(p, q) == "tip"


def tape_order(events):
    # Preserve chronology across all barriers and on each key within a flush.
    for writing, run in groupby(events, lambda e: e[0] == "write"):
        yield from sorted(run, key=lambda e: e[1]) if writing else run


def count(block):
    return int(block["wire"][150:158], 16) - 1


def tail(x):
    """Return the unconfirmed block [lo,hi) and reached boundary from the plan."""
    if x.get("decision") != "REJECT":
        return
    if x["id"].startswith("ROUND-"):
        parts = list(map(int, re.findall(r"\d+", x["parts"])))
        assert sum(parts) == 6
        fault = int(x["fault_leg"])
        if x["layout"] == "BLOCKS":
            assert fault < len(parts)  # Z only belongs to the last deposit block.
            return
        one = x["layout"] == "ONE"
        return 0, 1 if one else fault, 2 if one else len(parts) + 1
    if x["id"].startswith("VINT-"):
        end = len(x["local_routes"].split())
    elif x["id"].startswith("PRICE-"):
        end = x["order"].index(x["stop"][0]) + 1
    else:
        return
    cuts = x["cuts"]
    if end < 3 and cuts[end - 1] == "0":
        lo = cuts.rfind("1", 0, end - 1) + 1
        hi = (cuts + "1").index("1", end - 1) + 1
        return lo, end, hi


TAILS = {k: interval for k, x in assets.MODELS.items() if (interval := tail(x))}
assert Counter(k.split("-")[0] for k in TAILS) == dict(ROUND=140, PRICE=51, VINT=268)


def payload_key(x, pos):
    if x["id"].startswith("ROUND-"):
        return ("Z",)
    step = x["order"][pos]
    if x["id"].startswith("PRICE-"):
        return "BUD", pos, step, {"D": x["bytes_D"], "U": x["offer"], "T": ""}[step]
    signal = x["signal"]
    flag = {"R": signal == "veto", "1": signal.endswith("1"), "2": signal == "late2"}[step]
    return "VST", step, x["requests"][int(step)-1] if step != "R" else "", signal if flag else "ok"


def examples(folder):
    # Reference signatures from independent original histories with one
    # letter per block. No suffix is inferred from a new observation.
    templates = {}
    chosen = {k for k, x in assets.MODELS.items()
              if k.startswith(("VINT-", "PRICE-")) and x["cuts"] == "11"}
    projections = {}
    required = chosen | TAILS.keys() | {f"ROUND-{i:04}" for i in range(1, 16)}
    for _, r, _ in j.journal(j.source(folder, "semantic_assets"), required):
        k = r["id"]
        assert r["status"] == "MATCH" and k in required
        required.remove(k)
        if k in chosen:
            x = assets.MODELS[k]
            end = 3
            if x["decision"] == "REJECT":
                end = (len(x["local_routes"].split()) if k.startswith("VINT-")
                       else x["order"].index(x["stop"][0]) + 1)
            candidates = [b for b in r["blocks"] if b["height"] >= 900000][:end]
            assert len(candidates) == end
            for pos, b in enumerate(candidates):
                assert b["height"] == 900000 + pos and count(b) == 1
                identity = payload_key(x, pos)
                value = b["wire"][262:]
                assert templates.setdefault(identity, value) == value, (k, identity)
        else:
            projections[k] = r
    assert not required
    # Deposit in ONE has one 26-byte transfer, one signer and 159 wire bytes.
    first = projections["ROUND-0001"]["blocks"][0]
    assert count(first) == 2 and first["height"] == 900000
    templates[("Z",)] = first["wire"][262 + 159*2:]
    return projections, templates


def compare_tail(key, old, supplement, templates, traced=None):
    x = assets.MODELS[key]
    lo, end, hi = TAILS[key]
    attempts = end - lo
    seq = [b for b in old["blocks"] if b["height"] >= 900000]
    expanded = [b for b in supplement["blocks"] if b["height"] >= 900000]
    assert len(expanded) == 1 + int(lo > 0)
    chain(expanded)
    if lo:
        assert count(expanded[0]) == lo
        for field in ("wire", "publication", "changes", "gas", "outcome"):
            assert expanded[0][field] == seq[0][field]
    short, full = seq[len(expanded)-1], expanded[-1]
    assert full["height"] == short["height"] == 900000 + int(lo > 0)
    assert full["outcome"] == short["outcome"] == "REJECT"
    assert full["publication"] == short["publication"]
    assert full["error"] == short["error"]
    assert count(full) == hi - lo
    assert count(short) == (hi-lo-1 if key.startswith("ROUND-") else attempts)
    assert full["wire"][:86] == short["wire"][:86]
    assert full["wire"][158:].startswith(short["wire"][158:])
    added = "".join(templates[payload_key(x, pos)] for pos in range(lo+count(short), hi))
    assert full["wire"][158:] == short["wire"][158:] + added
    note, = [json.loads(n[5:]) for n in supplement["notes"] if n.startswith("TAIL ")]
    assert note["attempted"] == attempts
    assert full["wire"][262:] == "".join(note["txs"]) and len(note["txs"]) == hi - lo
    assert note["events"].count(["save", 0]) == attempts + 1
    assert not any(e[0] == "freeze" for e in note["events"])
    if traced is not None:
        assert list(tape_order(note["events"])) == list(tape_order(traced["events"]))
    meters = re.findall(r"meter=(\[[^]]+\]) rebate=(\d+)", "\n".join(old["notes"]))
    assert [[json.loads(raw), int(rebate)] for raw, rebate in meters[lo:end]] == note["work"]
    assert len(note["work"]) == attempts
    return f"{attempts}/{hi-lo}"


def setup_label(t, x):
    if t == "ATM":
        suffix = assets.NODES[x["source"]]["profile"]
    elif t == "CLR":
        suffix = "A" + x["A_limit"] + "B" + x["B_limit"]
    elif t == "NET":
        suffix = x["program"] + "." + x["rounding"]
    elif t == "FRC":
        suffix = ".".join(x[q] for q in ("method", "site", "bill"))
    else:
        suffix = x["mode" if t == "HLD" else "policy"]
    return f"ORIGIN.{t}.{suffix}"


def deployed(t, first, setup):
    old, live = state(first), state(setup, True)
    # Only business fields deliberately paired. Setup fees, identities,
    # recipient of earlier block rewards and system counters differ.
    def sub(data, *prefixes):
        return {k: v for k, v in data.items() if k.startswith(prefixes)}
    roles = assets.ROLES[t]
    live_program = sub(live, "c9", "ca")
    old_program = sub(old, "c9", "ca")
    assert live_program and live_program.keys() == old_program.keys()
    if t in ("ATM", "CLR"):
        assert all(old_program[k] != live_program[k] for k in old_program)
        assert sub(old, "ce") == sub(live, "ce")
        for i in range(1, 3 if t == "ATM" else 2):
            key = f"1124{i:02x}"
            # Serial, supply, decimal, ticket and name stay fixed. Seller is
            # the old issuer. The new issuance names the independent donor.
            assert old[key][:8] == live[key][:8] and old[key][50:] == live[key][50:]
            assert old[key][8:50] == roles["B"] and live[key][8:10] == "00"
            assert live["0b"+live[key][8:50]] == "0000000000"
    else:
        assert old_program == live_program
        if t in ("TTL", "HLD"):
            assert old["0b"+roles["P"]] == live["0b"+roles["P"]]
            return
        assert sub(old, "ce", "11", "0c", "02") == sub(live, "ce", "11", "0c", "02")
    for addr in roles.values():
        key = "0b"+addr
        assert old.get(key, "0000000000") == live.get(key, "0000000000")


def trades(row, old, live, setup):
    group = row["id"].split("-")[0]
    roles = assets.ROLES[group]
    seq = live["blocks"]
    assert path_link(setup, seq[0]) == "tip"
    # Apply the same independent published-state checks to the new program.
    projected = assets.audit(assets.Audit(row, {**live, "id": row["id"]}))
    assert projected["actual"] == row["decision"]
    delta = 0
    changes = []
    for a, b in zip(old["blocks"], seq, strict=True):
        assert a["wire"][178:] == b["wire"][178:] and a["height"] == b["height"]
        assert a["outcome"] == b["outcome"] and a.get("error") == b.get("error")
        for after in (False, True):
            x, y = state(a, after), state(b, after)
            if after:
                old_net = sum(g[1] for g in a.get("gas", []))
                live_net = sum(g[1] for g in b.get("gas", []))
                changes.append(live_net - old_net)
                delta += live_net - old_net
            for name, addr in roles.items():
                if name == "P":
                    assert ledger.holding(x, addr) - ledger.holding(y, addr) == delta * 500 * ledger.ZHU
                else:
                    assert x.get("0b"+addr) == y.get("0b"+addr)
            assert {k:v for k,v in x.items() if k.startswith("ce")} == {k:v for k,v in y.items() if k.startswith("ce")}
    return ",".join(map(str, changes))


def cells(s, *prefixes):
    return {key: v for key, v in s.items() if key.startswith(prefixes)}


def registry(s):
    atoms = {who: tuple((a, q) for a, q in bal.items() if isinstance(a, int))
             for who, bal in assets.balances(s).items()}
    return cells(s, "11", "0c"), {k: v for k, v in atoms.items() if v}


def opening_group(t, x):
    if t == "RBT":
        return t, x["age"], x["cash"]
    field = dict(BUD="mode", DUE="policy", RDM="profile", RXP="profile", VST="plan")
    return t, x[field[t]]


def shared(records, catalog):
    # The Rust suite uses a shared published snapshot for each profile.
    parents = {}
    for k, (_, _, packet) in records.items():
        t = k.split("-")[0]
        if t not in SHARED:
            continue
        ref = assets.MODELS[catalog[k]["observe"].split(",")[0]]
        height = int(ref["x_height"]) if t == "DUE" else 900000
        first = next(i for i, b in enumerate(packet["blocks"]) if b["height"] == height)
        if not first:
            continue
        profile = opening_group(t, ref)
        prior = packet["blocks"][:first]
        assert profile not in parents and len(prior) == {"DUE": 2, "VST": 4}.get(t, 1)
        if t != "DUE":
            chain(prior)
        assert all(b["outcome"] == "ACCEPT" for b in prior)
        parents[profile] = (k, prior[-1])
    assert Counter(key[0] for key in parents) == SHARED
    return parents


def mix_group(i):
    if i in (11, 16, 17, 18, 19, 54):
        return i
    if i in (23, 24):
        return 23
    return next(tag for upper, tag in [(8, 1), (14, 9), (21, 15), (28, 22), (35, 29),
                                       (39, 36), (41, 9), (52, 42), (60, 53)] if i <= upper)


def active_origin(item, first, parents, use, evidence, flags, reasons):
    t, k, x = item.t, item.id, item.x
    begin = state(first)
    if t in SHARED:
        label, previous = parents[opening_group(t, x)]
        evidence.append(label)
        setup = state(previous, True)
        if t == "RDM":
            assert {z for z in begin.keys() | setup.keys() if begin.get(z) != setup.get(z)} == {"0b"+item.roles["P"]}
            reasons.append("The signed vault setup is shared. P is funded separately for this tier.")
        else:
            assert setup == begin
            assert path_link(previous, first) in ("tip", "jump")
        if t in ("RDM", "RBT", "RXP", "DUE"):
            flags.append("DATED_SETUP")
            reasons.append("Signed dated setup with synthetic elapsed heights.")
        else:
            flags.append("SHARED_SETUP")
            reasons.append("Exact signed setup state reused by profile.")
        if t in ("RDM", "RBT"):
            registration = state(use("ORIGIN."+t)[0], True)
            assert registry(state(previous)) == registry(registration)
            reasons.append("Issuance is verified separately from that setup.")
        if t == "DUE":
            born, funded = use("ORIGIN.DUE."+x["policy"])
            assert path_link(born, funded) == "tip"
            assert funded["wire"].endswith(previous["wire"][262:])
            assert funded["gas"][-1] == previous["gas"][-1]
            out = state(funded, True)
            fields = ("c9", "ca", "ce", "cd", "11", "02")
            assert cells(out, *fields) == cells(begin, *fields)
            for addr in item.roles.values():
                assert out.get("0b"+addr) == begin.get("0b"+addr)
            reasons.append("A signed adjustment independently replaces the primary payer reset.")
    elif t == "LSE":
        born, start, resized = use("ORIGIN.LSE")
        assert [b["height"] for b in (born, start, resized)] == [899999, 900000, 900001]
        assert [count(b) for b in (born, start, resized)] == [2, 1, 1]
        assert begin == state(resized, True)
        assert first["height"] == 900001 + int(x["age"])
        key = assets.storage_key(item.roles["A"], b"\x01")
        assert cells(state(born, True), "cd") == {}
        assert state(start, True)[key] == "00000dbba0000009600000096008000441424344"
        assert begin[key] == "00000dbba1000009480000096008000c" + "5a"*12
        assert sorted(int(h, 16) for h in cells(begin, "0a").values()) == [899999, 899999, 900000, 900001]
        flags.append("DATED_SETUP")
        reasons.append("The signed creation and resize reproduce the opening. Elapsed heights are selected by age.")
    elif t == "GAT":
        seed = use("ORIGIN.GAT."+x["b"])[0]
        live = state(seed, True)
        assert registry(live) == registry(begin)
        assert cells(begin, "0a", "02", "12") == cells(live, "0a", "02", "12")
        diff = {key for key in live.keys() | begin.keys() if live.get(key) != begin.get(key)}
        assert diff <= {"0b"+item.roles[v] for v in ("A", "D")}
        flags.append("CASH_VARIANT")
        reasons.append("Issuance and allocation reproduce the registered holdings. A and D use row-specific cash.")
    elif t == "MIX":
        issued = use(f"ORIGIN.MIX.{mix_group(item.i):03}")[-1]
        assert registry(state(issued, True)) == registry(begin)
        assert int(first["wire"][12:22], 16) == 1899999998
        flags.append("REGISTERED")
        reasons.append("A separate signed origin binds each issuer, supply, serial order and initial allocation.")
        if item.i >= 53:
            assert len(cells(begin, "0c")) == 1
            reasons.append("It also recreates both channel bills at the original opening height.")
    elif t in ("FRC", "HLD", "TTL", "NET", "CLR", "ATM"):
        seq = use(setup_label(t, x))
        setup = seq[1] if t == "NET" else seq[-1]
        deployed(t, item.ordinary[0], setup)
        if t in ("CLR", "ATM"):
            flags.append("LIVE_FUNDING")
            reasons.append("Independent donor issuance and signed Payable funding. Setup arms change program bytes and some charges.")
        elif t == "FRC":
            flags.append("BILL_ORIGIN")
            reasons.append("The same deployed program and signed channel bill are verified separately. The aged candidate uses a prepared opening.")
        elif t == "NET":
            flags.append("ISSUANCE_ORIGIN")
            reasons.append("The original deployment and registered business balance are reproduced separately. Setup treasury and markers differ.")
        else:
            flags.append("CODE_ORIGIN")
            reasons.append("Exact deployed code confirmed separately.")
    elif k in ("ASSET-017", "INS-031"):
        origin = state(use("ORIGIN."+k)[-1], True)
        assert cells(begin, "c9", "ca") == cells(origin, "c9", "ca") and cells(origin, "c9")
        flags.append("CODE_ORIGIN")
        reasons.append("Exact standalone program deployment is verified separately.")
    if item.ref in TAILS:
        flags.append("COMPLETED_TAIL")
        reasons.append("Primary omits a same-block suffix. The supplement includes every unentered transaction.")
    if t == "RXP" and item.x["decision"] == "REJECT" and int(item.x["step"]) < 3:
        reasons.append("RXP-R01 defines the reached prefix and ignores gaps after rejection.")


def qualifications(t, key, row, before, links, flags, reasons):
    if key in SPECIFIC:
        reasons.append(SPECIFIC[key])
    if key == "DIA-005":
        flags.append("CONDITIONAL_NEXT")
    if row["reach"] == "HIST":
        flags.append("HISTORICAL_RULE")
        reasons.append("Historical rules selected at a detached height.")
    if t == "DIA":
        if key not in PARTIAL:
            flags.append("PREPARED_MINT" if key != "DIA-032" else "READ_FAULT")
        reasons.append("The earlier mint history is prepared. A first failure cannot establish a later proof.")
    if before and cells(before, "0d") and t != "DIA":
        flags.append("PRIOR_TITLES")
        reasons.append("Earlier diamond ownership and birth data are fixture inputs.")
    if key == "DIA-017":
        flags.append("UNBOUND_SPLIT")
    if key in ("CHN-031", "CHN-032"):
        flags.append("SEEDED_BILLS")
        reasons.append("The nonstandard channel bill or attribution is an explicit opening assumption.")
    if t in ledger.TOPICS and before:
        for prefix, flag, message in [
            ("0a", "PRIOR_MARKERS", "Earlier transaction markers are prepared in the initial state."),
            ("11", "PRIOR_SERIES", "Existing asset metadata and holdings are prepared."),
            ("c9", "PRIOR_PROGRAM", "Contract code and edition are inputs to this history.")]:
            if cells(before, prefix):
                flags.append(flag)
                reasons.append(message)
    if "jump" in links and t not in ("RBT", "RDM", "RXP", "DUE"):
        flags.append("HEIGHT_JUMP")
        reasons.append("Keyspace carried across synthetic height gaps. Intervening blocks are unobserved.")
    if "rebound" in links:
        flags.append("REBOUND")
        reasons.append("State is carried forward with a different predecessor hash.")
    if "sibling" in links:
        flags.append("SEPARATE_BRANCH")
        reasons.append("An earlier candidate in this packet is a separate branch.")
    if "adjusted" in links and t not in ("DUE", "RDM"):
        flags.append("PREPARED_DELTA")
        reasons.append({"ERA": "One account is reset before the historical fee trial.",
                        "INS": "The depth contract is installed after the dated inscriptions.",
                        "MIX": "The registry and two account balances change after the dated inscriptions.",
                        "STORE": "The script balance is seeded after deployment."}[t])


def supplemental(key, old, extra):
    anchor, *others = extra["blocks"]
    assert anchor["wire"][178:] == old["wire"][178:] and others
    for field in ("height", "outcome", "publication", "changes", "gas", "error"):
        assert anchor.get(field) == old.get(field)
    branch = "same-wire" if anchor["wire"] == old["wire"] else "same-body"
    labels = []
    for i, b in enumerate(others):
        kind = path_link(anchor, b)
        if i and path_link(others[i-1], b) == "tip":
            kind = "via-prior"
        labels.append(kind + "/" + b["outcome"][0])
    return branch + "," + ",".join(labels)


def branch_labels(step, rest):
    result = []
    previous = None
    for b in rest:
        kind = path_link(step, b)
        if previous and path_link(previous, b) == "tip" and kind != "tip":
            kind = "via-prior"
        result.append(kind + "/" + b["outcome"][0])
        previous = b
    return ",".join(result) or "-"


def first_fault(key, t, offered, done, model):
    """Entrances counted by the overlay, excluding the prelude."""
    assert 0 < done <= offered
    if done < offered:
        if t == "NET":
            assert model["layout"] == "MANY" and done == int(model["fault_leg"])
        else:
            assert key in {"BLK-032", "TEX-003", "ASSET-026", "CHN-029", "PAY-007", "ERA-042",
                           "CLR-014", "CLR-017", "CLR-063", "CLR-069", "CLR-075", "CLR-079",
                           "TTL-009", "TTL-039", "TTL-064", "TTL-074", "TTL-079", "TTL-094"}
            assert (done, offered) == (1, 2)


def profile(k, row, packet, group, notes, parents, origin, refs, extra, templates):
    t = k.split("-")[0]
    assert packet["id"] == k
    seq = packet["blocks"]
    actual, kind, pos, b = results.position(group, row, packet)
    assert actual == row["decision"] or row["decision"] == "OPEN" or k in PARTIAL
    flags, reasons, cites = [], [], []
    if k in PARTIAL:
        flags.append("INCOMPLETE_PROOF")
    elif row["decision"] == "OPEN":
        flags.append("OPEN_POLICY")
    elif kind == "INJECTED":
        flags.append("INJECTED_MODEL")
    elif row["reach"] == "LOCAL":
        flags.append("LOCAL_ONLY")
    elif kind == "STORAGE_MODEL":
        flags.append("CUSTOM_PARAMETERS")
    elif kind == "ADMISSION":
        flags.append("POSTEXEC_ADMISSION" if k in ("DIA-008", "DIA-009") else "ADMISSION_ONLY")
        if k not in SPECIFIC:
            reasons.append("Refused at " + b["stage"] + ". No transaction-stage inference.")
    elif k in ("PAY-048", "PAY-049", "PAY-050"):
        flags.append("POINT_EVIDENCE")
    a = None
    if group == "assets":
        a = assets.Audit(row, packet)
        report = assets.audit(a)
        assert report["actual"] == actual
        if b is not None:
            assert a.step == b
        start = a.got["origin"]
        cause, future = report["cause"], report["continuation"]
    else:
        case = ledger.Case(row, packet, notes)
        getattr(case, case.t.lower())()
        future = case.continuation()
        assert case.actual == actual and case.checks
        start = pos
        cause = case.cause
    if k == "DIA-032":
        assert notes[0].startswith("DIA-032 requested a local read fault")
        notes = notes[1:]
    assert len(notes) == len(seq)
    counts = Counter()
    attempted = expanded = skipped = trade_gas = follow = paths = prefix = "-"
    trace = None
    links = []
    if isinstance(pos, int):
        assert seq[pos] == b
        links = [path_link(x, y) for x, y in zip(seq[:pos], seq[1:pos+1])]
        prefix = ",".join(f"{name}*{n}" for name, n in Counter(links).items()) or "-"
        if group == "assets":
            assert all(name == "tip" or (t == "MIX" and name == "jump") for name in links[start:])
        follow = branch_labels(b, seq[pos+1:])
        if "stage" in b:
            assert notes[pos] == "ADMISSION " + json.dumps(b["stage"])
        else:
            assert notes[pos].startswith("OBSERVED ")
            trace = json.loads(notes[pos][9:])
            counts = witnesses.observe(k, pos, b, trace, TABLES)
            offered, done = count(b), counts["attempts"] - 1
            attempted = f"{done}/{offered}"
            skipped = offered - done
            if b["outcome"] == "REJECT":
                first_fault(k, t, offered, done, a.x if a else {})
                if skipped:
                    flags.append("EARLY_STOP")
                    reasons.append(f"Only {done} of {offered} submitted transactions reached a root checkpoint.")
            else:
                assert skipped == 0 and counts["frozen"]
        def use(key):
            cites.append(key)
            refs.add(key)
            return origin[key][2]["blocks"]
        if a:
            active_origin(a, seq[start], parents, use, cites, flags, reasons)
            if a.ref in TAILS:
                key = "ORIGIN." + a.ref
                use(key)
                expanded = compare_tail(a.ref, packet, origin[key][2], templates, trace)
            if t in ("ATM", "CLR"):
                label = "ORIGIN." + k
                use(label)
                trade_gas = trades(row, packet, origin[label][2], origin[setup_label(t, a.x)][2]["blocks"][-1])
    elif kind == "STORAGE_MODEL":
        follow = branch_labels(b, a.follow)
    if extra:
        anchor = seq[0] if k == "AST-041" else b
        paths = supplemental(k, anchor, extra[2])
        cites.append(extra[2]["id"])
    qualifications(t, k, row, state(seq[0]) if seq else {}, links, flags, reasons)
    if t in ("FRC", "TTL", "RDM", "RXP", "NET", "RBT"):
        if extra:
            reasons.append("A representative signed extension is linked. See NEXT.md for its exact route.")
        elif not a.follow or t in ("RDM", "RXP", "RBT"):
            flags.append("RETAINED_READ")
            reasons.append("The future-state claim uses retained data or a projection. No representative NEXT run for this row.")
    if follow != "-" and all(not s.startswith("tip/") for s in follow.split(",")) and not extra:
        flags.append("INDIRECT_CONTROL")
        reasons.append("The recorded control has a different opening, height or predecessor from a direct continuation.")
    if follow == "-" and not extra and k not in PARTIAL and t in ("VST", "CLR", "STORE", "DIA"):
        flags.append("TERMINAL_READ")
        reasons.append("The continuation is a retained-state read or a projection, without an additional candidate.")
    if extra and future == "primary history only":
        future = "See linked signed NEXT observation"
    if extra and not reasons:
        reasons.append("The linked supplement exercises a specific control from a bound primary opening.")
    if not reasons:
        reasons.append("The indexed observation binds this concrete request and its recorded controls.")
    return dict(id=k, scope="+".join(flags) or "BOUND_REQUEST", reason=" ".join(reasons),
                rule=row["rule"], reach=row["reach"], basis=row["basis"], expected=row["decision"], actual=actual,
                record_status=packet["status"], row_sha256=sha256("\t".join(row.values()).encode()).hexdigest(),
                wire_sha256=sha256(bytes.fromhex(b["wire"])).hexdigest() if b is not None else "-",
                stage=kind, first_cause=cause, focal=pos, prior_links=prefix, attempted=attempted,
                unentered=skipped, tail_attempted=expanded, reverted=counts.get("reverted", 0) if trace else "-",
                unpublished=counts.get("unpublished", 0) if trace else "-",
                frozen=counts.get("frozen", 0) if trace else "-", trade_net_gas_delta=trade_gas,
                continuation=future, primary_controls=follow, supplemental_controls=paths,
                references=",".join(cites) or "-")


def specialties(folder):
    """Small supplements with different primary and diagnostic roles."""
    def get(name):
        return packets(j.source(folder, "semantic_"+name))
    samples = {}
    for _, packet, _ in j.journal(j.source(folder, "semantic_sweeps"), {"PAY-048", "PAY-049"}):
        samples[packet["id"]] = packet
        if len(samples) == 2:
            break
    assert len(samples) == 2
    extra = {}
    for name in ("mint", "provisional", "rebate", "recovery"):
        for k, (_, _, packet) in get(name).items():
            assert packet["status"] == "MATCH" and k not in extra
            extra[k] = packet
    return samples, extra


def specific_controls(k, packet, samples, extra, out):
    from supplements import PAIRS, compare
    seq = packet["blocks"]
    cites = []
    if k in PAIRS:
        for i, side in enumerate(("left", "right")):
            label = f"PROVISIONAL.{k}.{side}"
            c, = extra[label]["blocks"]
            compare(seq[i], c)
            cites.append(label)
        out["reason"] += " Both sides have a separate provisional-write observation."
    if k in samples:
        for before, after in zip(samples[k]["blocks"], seq, strict=True):
            compare(before, after, compact=True)
    if k == "DIA-019":
        label = "MINT.DIA-019.order"
        trial = extra[label]["blocks"]
        for i in (0, 2, 3):
            compare(seq[i], trial[i])
        assert trial[0]["wire"].endswith(trial[1]["wire"][262:])
        assert "difficulty" in trial[1]["error"]
        cites.append(label)
    if k == "AST-040":
        label = "RECOVERY.AST-040"
        damaged, recovered = extra[label]["blocks"]
        assert damaged["wire"] == recovered["wire"] == seq[0]["wire"]
        assert state(damaged) == state(recovered) == state(damaged, True)
        assert "code: 582," in seq[0]["error"] and "code: 581," in damaged["error"]
        compare(seq[1], recovered)
        cites.append(label)
    if k in ("GAS-030", "GAS-031"):
        label = "REBATE."+k
        trial, later = j.model_blocks(extra[label])
        assert trial["outcome"] == out["actual"] and later["outcome"] == "ACCEPT"
        assert state(trial, True) == state(later)
        if k == "GAS-031":
            assert trial["last"] == 48 and later["last"] == 47
        out["continuation"] = "Signed alternative on derived chain 61002 only"
        out["reason"] += " Only the separate rebate model verifies the precise charge and continuation."
        cites.append(label)
    if cites:
        out["references"] = ",".join(([out["references"]] if out["references"] != "-" else []) + cites)


def main(folder, output):
    folder = Path(folder)
    catalog = {k: row for k, row in j.by_id("catalog/cases").items()
               if k.split("-")[0] in set(assets.TOPICS) | set(ledger.TOPICS)}
    assert len(catalog) == 1597
    origin = packets(j.source(folder / "origin", "semantic_assets"))
    assert len(origin) == 683
    stats = Counter()
    for key, (_, _, packet) in origin.items():
        assert key.startswith("ORIGIN.") and packet["status"] == "MATCH"
        for b in packet["blocks"]:
            j.block(b, stats, full=True)
        if key.count(".") >= 2 or key in ("ORIGIN.LSE", "ORIGIN.INS-031", "ORIGIN.ASSET-017", "ORIGIN.RDM", "ORIGIN.RBT"):
            chain(packet["blocks"])
            assert all(b["outcome"] == "ACCEPT" for b in packet["blocks"])
    examples_, templates = examples(folder)
    refs = set()
    for key in TAILS:
        name = "ORIGIN."+key
        compare_tail(key, examples_[key], origin[name][2], templates)
        refs.add(name)
    for k, packet in examples_.items():
        if k in TAILS:
            continue
        label = setup_label("NET", assets.MODELS[k])
        physical = origin[label][2]["blocks"][-1]
        old = packet["blocks"][0]
        assert physical["wire"][178:] == old["wire"][178:] and physical["gas"] == old["gas"]
        assert physical["outcome"] == old["outcome"] == "ACCEPT"
        refs.add(label)
    del examples_
    notes = packets(j.source(folder, "semantic_witnesses"), {"WITNESS."+k for k in catalog})
    extras = {}
    for group, n in [("assets", 117), ("ledger", 140)]:
        rows = packets(j.source(folder, "semantic_"+group+"_next"))
        assert len(rows) == n
        for key, triple in rows.items():
            assert key.startswith("NEXT.") and triple[2]["status"] == "MATCH"
            extras[key[5:]] = triple
    assert len(extras) == 257
    samples, special = specialties(folder)
    results_ = {}
    for group in ("ledger", "sweeps", "assets"):
        # The two point bindings include the full opening omitted in the
        # compact sweep output. supplements.py checks overlap byte for byte.
        source = j.source(folder, "semantic_"+("bindings" if group == "sweeps" else group))
        keys = {k for k in catalog if (k.split("-")[0] in assets.TOPICS) == (group == "assets")
                and (k in {"PAY-048", "PAY-049"}) == (group == "sweeps")}
        records = packets(source, keys)
        parents = shared(records, catalog) if group == "assets" else {}
        for k, (line, digest, packet) in records.items():
            assert k not in results_ and packet["status"] in ("MATCH", "INCOMPLETE")
            wline, _, obs = notes.pop("WITNESS."+k)
            assert obs["status"] == "MATCH"
            try:
                report = profile(k, catalog[k], packet, group, obs["notes"], parents, origin,
                                 refs, extras.pop(k, None), templates)
                specific_controls(k, packet, samples, special, report)
            except Exception:
                print("qualification failed", k, source.name, line, file=sys.stderr)
                raise
            results_[k] = dict(**report, journal=source.name, line=line, sha256=digest, witness_line=wline)
    assert not notes and not extras and results_.keys() == catalog.keys()
    assert refs == origin.keys(), origin.keys()-refs
    assert {r["id"] for r in results_.values() if r["actual"] == "UNBOUND"} == set(PARTIAL)
    assert {r["id"] for r in results_.values() if r["expected"] == "OPEN"} == {"AST-029", "TX-060", "INS-032"}
    assert sum(r["attempted"] != "-" and bool(r["unentered"]) for r in results_.values()) == 24
    assert sum(r["trade_net_gas_delta"] != "-" for r in results_.values()) == 148
    assert sum(r["tail_attempted"] != "-" for r in results_.values()) == 28
    j.tsv(output, [results_[k] for k in catalog])
    print(len(results_), "rows", Counter(r["stage"] for r in results_.values()))
    print(len(refs), "origin records", stats["blocks"], "blocks", len(TAILS), "complete suffix controls")
    print(Counter(label for r in results_.values() for label in r["scope"].split("+")))


if __name__ == "__main__":
    main(*sys.argv[1:])

