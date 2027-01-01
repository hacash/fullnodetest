"""Independent cause and order checks for contract decisions.

    python3 -B tests/semantic/evidence/contract_stops.py JOURNALS CHECKS OUTPUT.tsv

Only prediction() and its helpers assign expected stops. They see the frozen
case and its topic fixtures, before any execution records are opened.
"""
from collections import Counter
import csv
from dataclasses import dataclass
from functools import lru_cache
from hashlib import sha256, sha3_256
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "semantics"
TRUE, ONE, HEX = "Bool(true)", "U8(1)", "Bytes(01)"
if not __debug__:
    raise RuntimeError("Keep Python assertions enabled")


def table(path):
    with path.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    out = {r["id"]: r for r in rows}
    assert len(out) == len(rows)
    return out


@lru_cache(None)
def frozen(name):
    return table(BASE / (name + ".tsv"))


def fixture(x, name):
    row = frozen("hvm/" + name)[x["observe"].split(",")[0]]
    assert row["decision"] == x["decision"] == "REJECT"
    return row


@dataclass(frozen=True)
class Stop:
    cause: str
    at: str
    value: str = "-"
    # Positive values denote the action whose refusal returns to Main.
    host: int = 0


def status(entry, value=TRUE, host=0):
    return Stop("entry status", entry, value, host)


def vote(site, value, host):
    entry = {"LOCK": "P2SH", "PAY": "PayableHAC", "PARENT": "PayableHAC",
             "PERMIT": "PermitHAC", "FINAL": "Deferred"}.get(site, "Main")
    return status(entry, value, host if site in ("LOCK", "PAY", "PERMIT", "PARENT") else 0)


def layout(x):
    """Return failing regular transaction slot and count of regular slots on that block."""
    t, n = x["id"].split("-")
    n, path, seq = int(n), x["path"], x["sequence"]

    def run(cuts, stop):
        # 'cuts[i]' describes the boundary *after* operation i.
        assert 0 <= stop <= len(cuts) and set(cuts) <= set("CJ01")
        a = 1 + max((i for i in range(stop) if cuts[i] in "1C"), default=-1)
        b = next((i+1 for i in range(stop, len(cuts)) if cuts[i] in "1C"), len(cuts)+1)
        return stop+1-a, b-a

    if t == "CLM":
        i = re.search(r"Stop (\d)", path)[1]
        return run(seq.split(", ")[1], "I1J23".index(i))
    if t == "PRV":
        order, cuts = seq.split(", cuts ")
        return run(cuts, order.index(path.split("Stop ")[1][0]))
    if t == "FUS":
        m = fixture(x, "weave")
        return run(m["cut"], m["order"].index("T"))
    if t == "MAP":
        return run("C" if seq.endswith(", cut") else "J", 1)
    if t == "ENT":
        if seq.split()[0] in ("PAY", "FINAL", "DATA", "TAIL"):
            return (1 if "deployment refuses" in path else 2), 2
    if t == "EVO":
        edge = fixture(x, "evolution-edges")
        assert edge["attempted"] + edge["skipped"].replace("-", "") == edge["op"]
        assert edge["op"] == seq.replace(" / ", "")
        return len(edge["attempted"]), len(edge["op"])
    if t == "LNK":
        # Only slashes in the cold-load word correspond to *attempted*
        # transactions. Double slashes in the program close prior blocks.
        assert re.fullmatch(r"!\([A-Z/\-]+\)", x["cost"])
        return 1+x["cost"].count("/"), 1+seq.split(" // ")[-1].count(" / ")
    if t == "EDT":
        order, cuts = seq.split()
        return run(cuts, order.index("B" if "VETO" in path else "C"))
    if t == "DBL":
        return run(seq[-2:], 1 if path.count(" / ") == 1 else 2)
    if t == "HND":
        return run(seq[-2:], 1 if path.endswith(("Reserve2", "Edit.funds", "Change.short")) else 2)
    if t == "CODE" and n == 43:
        return 2, 2
    return 1, 1


# Static image errors are kept separate from a dynamic resolution failure
# for the same selector. The site names specify which stage or instruction.
CODE = {
    2: ("address exists", "second deployment"), 5: ("absent dependency", "deployment"),
    6: ("non-guard sibling", "tree"), 7: ("nested edit", "tree"),
    9: ("missing constructor", "constructor input"), 11: ("constructor size", "constructor input"),
    13: ("CallInAbst", "Construct.Ext"), 15: ("duplicate inherited hook", "parent admission"),
    17: ("missing parent member", "parent admission"), 18: ("mutable parent", "parent admission"),
    19: ("parent of parent", "parent admission"), 20: ("static visibility", "Ext.Edit"),
    22: ("static miss", "Use.View"), 23: ("static miss", "IR Self"),
    25: ("pure kernel required", "Use.View"), 26: ("kernel ABI", "input"),
    28: ("CallArgvTypeFail", "input"), 29: ("CallArgvTypeFail", "splice output"),
    30: ("inheritance edit", "edit"), 31: ("LibraryError", "old slot"),
    32: ("ContractUpgradeErr", "construct edit"), 33: ("empty edit", "edit"),
    37: ("CallNotExist", "Change"), 43: ("revision", "edit"),
    45: ("CallNotExternal", "Ext.Edit"), 46: ("CallArgvTypeFail", "input"),
    47: ("static visibility", "merged image"), 51: ("OutOfLoadContract", "address 21"),
}
CALL = {
    10: ("static miss", "Self"), 11: ("CallNotExist", "Use.View"),
    12: ("CallNotExternal", "Ext.Edit"), 14: ("CallOtherInMain", "Use.Edit"),
    15: ("StorageError", "SGET"), 16: ("CallLocInView", "Self.Edit"),
    17: ("CallInPure", "Use.View"), 20: ("CallArgvTypeFail", "splice output"),
    22: ("CallArgvTypeFail", "splice input"), 23: ("InstDisabled", "LOG1"),
    24: ("static miss", "CODE_CALL"), 26: ("CallArgvTypeFail", "callee input"),
    27: ("CallArgvTypeFail", "list input"), 29: ("CallArgvTypeFail", "bytes input"),
    31: ("CastBeFnArgvFail", "argument shape"), 32: ("CallArgvTypeFail", "caller output"),
    34: ("HeapError", "HREADU"), 35: ("OutOfStack", "ALLOC"),
    40: ("OutOfCallDepth", "CODE_CALL"), 44: ("CastBeFnRetvFail", "Main tuple"),
    46: ("OutOfLogSize", "LOG1"), 52: ("CallOtherInP2sh", "script Ext"),
}
LNK = {
    1: ("mutable parent", "parent admission"), 2: ("missing parent member", "parent admission"),
    3: ("CallNotExist", "Append"), 4: ("CallNotExist", "Change"),
    5: ("inheritance edit", "edit"), 13: ("CallLibIdxOverflow", "static slot"),
    18: ("LibraryError", "duplicate library"), 23: ("revision", "edit"),
    27: ("CallInAbst", "inherited Ext"), 28: ("CallInAbst", "local Ext"),
    29: ("CallArgvTypeFail", "input"), 30: ("CallArgvTypeFail", "input"),
    31: ("CallNotExternal", "Ext.Edit"), 32: ("CallArgvTypeFail", "input"),
    35: ("CallNotExternal", "Ext.Edit"), 36: ("CallArgvTypeFail", "input"),
    37: ("static visibility", "merged image"), 38: ("CallNotExist", "Change"),
    41: ("CallArgvTypeFail", "input"), 44: ("CallNotExist", "Use.View"),
    46: ("OutOfCallDepth", "relay"), 50: ("CallArgvTypeFail", "splice output"),
    52: ("CallArgvTypeFail", "splice input"), 53: ("InstDisabled", "SPUT"),
    58: ("CallNotExist", "script Use.View"), 61: ("CallInAbst", "Payable Ext"),
    63: ("CallInAbst", "Payable Ext"), 64: ("CallInAbst", "Payable Ext"),
}
IR = {
    4: ("IRNodeOverDepth", "IR depth"), 5: ("InstInvalid", "IR target"),
    6: ("CodeOverflow", "IR operand"), 7: ("InstInvalid", "IR position"),
    8: ("InstInvalid", "IR fragment"), 11: ("StackError", "IR POP"),
    12: ("StackError", "IR height"), 13: ("JumpInDataSeg", "IR jump"),
    14: ("StackError", "IR block boundary"), 15: ("CodeNotWithEnd", "IR terminal"),
    17: ("CodeTooLong", "IR expanded length"), 28: ("CallInAbst", "Payable Ext"),
    30: ("pure kernel required", "static suffix"), 32: ("CalcTrap", "input limit"),
    33: ("CalcTrap", "guest exit"), 34: ("OutOfGas", "kernel resource"),
    35: ("OutOfGas", "kernel startup"),
}
# ACTVIEW numbers are decimal action kinds, not subcodes. Repeated requests
# bind the failure to the last named lookup, including earlier successful ones.
ENV_LOOKUPS = {
    4: [1570], 6: [1570], 8: [1571], 10: [1572, 1571], 12: [1547], 13: [1545, 1546],
    17: [1537, 1539], 19: [1538, 1540], 21: [1541], 22: [1542, 1542],
    24: [1555, 1556], 25: [1556, 1556], 28: [1557], 29: [1558], 30: [1559], 31: [1560],
}
XIT = {
    2: ("InstInvalid", "empty expression"), 4: ("StackError", "list result"),
    6: ("StackError", "missing result"), 8: ("StackError", "POP"),
    10: ("StackError", "POP"), 12: ("StackError", "nested list result"),
    14: ("InstInvalid", "PACKLIST count"), 16: ("InstInvalid", "PACKTUPLE literal"),
    18: ("InstInvalid", "PACKLIST zero"), 20: ("InstInvalid", "PACKMAP odd"),
    22: ("StackError", "packed result"), 24: ("InstInvalid", "leave position"),
    26: ("InstInvalid", "leave depth"), 28: ("InstInvalid", "leave depth"),
    30: ("StackError", "exit residue"), 32: ("StackError", "exit residue"),
    34: ("InstInvalid", "operand"),
}


def prediction(x):
    t, n = x["id"].split("-")
    n, path = int(n), x["path"]
    if t == "CODE":
        if n in (12, 38, 39):
            return status({12: "Construct", 38: "Append", 39: "Change"}[n])
        return Stop(*CODE[n])
    if t == "CALL":
        if n == 43:
            return status("Main", ONE)
        if n in (49, 50):
            return Stop("CallInAbst" if n == 49 else "ActDisabled", "PayableSAT", host=10)
        return Stop(*CALL[n])
    if t == "LNK":
        if n == 25:
            return status("Change")
        return Stop(*LNK[n])
    if t == "IR":
        if n == 24:
            return status("Main", ONE)
        if n == 29:
            return status("Construct")
        return Stop(*IR[n])
    if t == "CAP":
        # CAP orders the handler, step settlement and later base check.
        # A successfully settled handler fault takes priority over the base.
        if n in (7, 9, 38, 42):
            return Stop("transaction charge", "selection edge" if n == 9 else "asset surcharge")
        if n in (49, 50):
            return Stop("OutOfLogSize", "LOG1")
        if n in (53, 55):
            return Stop("OutOfGlobal", "GPUT")
        if n == 33:
            return Stop("OutOfLoadContract", "address 21")
        limit = ("R" if n in (3, 5, 13, 15, 22, 31, 54) else
                 "C" if n in (18, 20, 21) else "S" if n == 37 else "TX")
        site = ("ACTION" if n in (3, 5, 6, 11, 12, 13, 15) else
                "BURN" if n in (21, 22) else "load" if n == 31 else
                "SNEW" if n in (36, 37) else "LOG1" if n in (48, 51) else
                "GPUT" if n == 54 else "base")
        return Stop("gas " + limit, site)
    if t == "RCL":
        m = fixture(x, "recall-meter")
        assert m["stop"] + "." + m["limit"] == m["misses"].split(">")[0]
        assert path.endswith("unpaid " + m["misses"])
        return Stop("gas " + m["limit"], m["stop"])
    if t == "ENV":
        if n in ENV_LOOKUPS:
            return Stop("OutOfValueSize" if n in (10, 28, 29, 30, 31) else "ActCallError",
                        "ACTVIEW." + str(ENV_LOOKUPS[n][-1]))
        if n == 40:
            return status("PayableAsset", ONE, 19)
        return Stop(*{1: ("CALL_ONLY", "Top"), 2: ("CALL_ONLY", "Ast"),
                      33: ("InstDisabled", "NTENV"), 34: ("ActDisabled", "ACTENV"),
                      35: ("InstDisabled", "memory_init"), 37: ("CallOtherInP2sh", "script Ext"),
                      41: ("CallInAbst", "Payable Ext")}[n])
    if t == "NUM":
        if n == 29:
            return status("PayableHAC", ONE)
        return Stop({4: "CallArgvTypeFail", 8: "CastFail"}.get(n, "Arithmetic"),
                    "output" if n == 4 else x["sequence"].rsplit(". ", 1)[-1])
    if t == "ENT":
        m = fixture(x, "entry-stack")
        assert m["wire"] == x["sequence"].split()[-1]
        if m["entered"] == "0":
            return Stop("StackError", m["first_gate"] + (".residue" if m["form"] == "carry" else ".POP"))
        return vote(m["site"], ONE if m["value"] == "U1" else TRUE, 0)
    if t == "XIT":
        if n <= 34:
            return Stop(*XIT[n])
        m = fixture(x, "exits")
        site = m["site"]
        return vote(site, m["result"], 14 if site in ("LOCK", "PERMIT") else 1)
    if t == "ALS":
        m = fixture(x, "aliases")
        if m["outcome"] == "cleanup miss":
            return status("Deferred")
        assert m["outcome"] == "call denied"
        return Stop("CallInAbst", m["site"] + " Ext", host=int(m["site"] == "NOW"))
    if t == "MAP":
        m = fixture(x, "status-space")
        assert path.endswith("Overflow at " + m["stop"])
        return Stop("StorageValSizeErr", "SPUT." + m["stop"], host=14 if m["stop"] == "q" else 0)
    if t == "FUS":
        m = fixture(x, "weave")
        assert path.endswith("stop " + m["stop"])
        return {"a absent": status("Deferred"), "audit": status("Deferred"),
                "status type": status("PayableHAC", ONE, 14),
                "pop": Stop("IntentEmptyStack", "intent pop", host=14),
                "unbound": Stop("DeferredError", "defer_current", host=14)}[m["stop"]]
    if t == "CLM":
        m = fixture(x, "claims")
        assert path.endswith("Stop " + m["stop"])
        return status("PayableHAC", ONE, 1) if path.endswith("hard") else status("Deferred")
    if t == "RQA":
        m = fixture(x, "quota-edges")
        if m["path"] == "deferred":
            return status("Deferred")
        if m["path"] == "minimum":
            return Stop("minimum", "two Payables")
        return status("Main") if m["reason"] == "noFree" else status("PayableHAC", TRUE, 1)
    if t == "PRV":
        m = fixture(x, "provider-switch")
        assert path.endswith("Stop " + m["first_stop"])
        return {"U miss": Stop("CallNotExist", "Append.rate"),
                "T miss": Stop("CallNotExist", "Payable.rate", host=14),
                "T Deferred": status("Deferred")}[m["first_stop"]]
    if t == "EVO":
        op, why = fixture(x, "evolution-edges")["first_stop"].split()
        assert "Stop " + op + " " + why in path
        return {"miss": Stop("CallNotExist", op + ".unit"), "revision": Stop("revision", op),
                "veto": status("Change"), "mismatch": status("Main")}[why]
    if t == "UPR":
        m = fixture(x, "upgrade-edges")
        why = m["first_stop"]
        assert path.endswith("stop " + why)
        if why in ("CallNotExist", "revision"):
            return Stop(why, "Ext.clamp" if why == "CallNotExist" else "edit")
        return status(m["entry"])
    if t == "RNT":
        m = fixture(x, "reentrance")
        why, action = m["first_stop"], int(m["stage"] == "HOOK")
        assert why in path
        if why.startswith("InstDisabled"):
            return Stop("InstDisabled", why.split(".")[1], host=action)
        if why == "CallInAbst":
            return Stop(why, "L.Ext", host=action)
        if why == "DeferredError.auth":
            return Stop("DeferredError", "registration")
        return status({"Main": "Main", "Payable": "PayableHAC", "Deferred": "Deferred"}[why.split(".")[0]],
                      TRUE if why.endswith("true") else ONE, action)
    if t == "RDR":
        m = fixture(x, "resume-reads")
        assert path.endswith(m["stop"])
        return Stop("minimum", "two Main") if m["stop"] == "Select.min1" else status("Main", ONE)
    if t == "HND":
        site = path.rsplit(" at ", 1)[1]
        if site.startswith("Reserve") or site == "Edit.funds":
            return Stop("insufficient funds", site)
        if site == "Select.min1":
            return Stop("minimum", "two Main")
        return status("Change" if site == "Change.short" else "Main")
    if t == "EDT":
        return status("Change" if "VETO" in path else "Main")
    if t == "DBL":
        return Stop("insufficient funds", "reserve") if path.endswith("RESERVE") else status("Main")
    raise AssertionError(x["id"])


def plans():
    # Read only domain membership from assurance. No actual, qualification,
    # stop, frame count or verdict field supplies a prediction.
    keys = sorted(k for k, v in table(ROOT / "verification/assurance.tsv").items() if v["domain"] == "contracts")
    rows = frozen("catalog/cases")
    out = {}
    for k in keys:
        x = rows[k]
        assert x == frozen("topics/" + k.split("-")[0])[k]
        expected = x["decision"]
        out[k] = (x, prediction(x), *layout(x)) if expected == "REJECT" else (x, None, None, None)
    assert Counter(x[0]["decision"] for x in out.values()) == {"ACCEPT": 878, "REJECT": 676, "OPEN": 1}
    return out


# Transport bindings. The VM code names and numbers come from the same pinned
# enum as refusals.py. Deployment can attach a selector and convey an inner
# symbolic error as text, independently of the outer transport code.
@lru_cache(None)
def vm_codes():
    src = (ROOT.parent / "hvm/wire/src/rt/error.rs").read_bytes()
    assert sha256(src).hexdigest() == "17470b0e1affc6855ce477d10ac907816cc20c2ee81e1674a4263c5d82eac99c"
    return {s: int(n) for s, n in re.findall(r"^ +([A-Z]\w+) = (\d+),", src.decode(), re.M)}


STATIC = {
    "address exists": r"contract \w+ already exists",
    "absent dependency": r"library contract \w+ does not exist",
    "non-guard sibling": r"action 41 can only combine with guard",
    "nested edit": r"action 41 .* not allowed from AST",
    "missing constructor": r"argv provided but Construct hook not found",
    "constructor size": r"construct argv size overflow",
    "duplicate inherited hook": r"hook 0 is declared by inherit parents",
    "missing parent member": r"not an instance inherit member",
    "mutable parent": r"must be update-locked",
    "parent of parent": r"cannot have parent inherit",
    "static visibility": r"target function .* is not external",
    "static miss": r"call target function .* not found",
    "pure kernel required": r"requires pure call",
    "kernel ABI": r"params must be empty or one bytes",
    "inheritance edit": r"inherit cannot be changed",
    "empty edit": r"contract edit is empty",
    "revision": r"contract revision mismatch",
    "insufficient funds": r"balance .* is insufficient",
}
PREPARATION = {
    "StackError", "InstInvalid", "IRNodeOverDepth", "CodeOverflow", "CodeNotWithEnd",
    "JumpInDataSeg", "CodeTooLong", "ContractUpgradeErr", "LibraryError", "CallLibIdxOverflow",
}
NO_OBSERVER_ERROR = {"non-guard sibling", "nested edit", "CALL_ONLY", "minimum", "transaction charge"}
DETAIL = {
    "empty expression": "empty IRLISTR expression", "IR target": "IRLEAVE depth 1",
    "IR fragment": "IR bytecode IRLEAVE", "leave depth": "IRLEAVE depth 2",
    "IR position": "IRLEAVE requires statement position", "leave position": "IRLEAVE requires statement position",
    "IR block boundary": "bypasses an IR boundary", "operand": "return value check failed",
    "PACKLIST count": "PACKLIST item count mismatch", "PACKTUPLE literal": "must be a literal",
    "PACKLIST zero": "count cannot be zero", "PACKMAP odd": "count must be even",
    "defer_current": "requires bound intent", "registration": "defer_auth mismatch",
    "intent pop": "intent stack is empty", "old slot": "replace index overflow",
}
GAS = {"TX": "gas has run out", "C": "compute gas limit exceeded",
       "S": "storage gas limit exceeded", "R": "resource gas limit exceeded"}


def entry(k, s):
    if s.at == "P2SH" or s.at.startswith("script "):
        return "P2sh"
    if s.value != "-":
        return "Main" if s.at == "Main" else "Abst"
    if s.host or k.startswith(("ALS-", "MAP-", "NUM-", "PRV-")) or s.cause == "CallInAbst":
        return "Abst"
    if k.startswith("RNT-"):
        return "Abst" if fixture(frozen("catalog/cases")[k], "reentrance")["stage"] == "FINAL" else "Main"
    if s.at in ("Change", "Append", "U.unit") or k == "LNK-029":
        return "Abst"
    return "Main"


def check_cause(k, s, primary, code):
    """Match the first error only. A matching subphrase in a secondary error cannot pass."""
    assert primary and " | secondary:" not in primary
    if s.value != "-":
        name = {"Main": "main call", "P2SH": r"p2sh transfer authorize \w+"}.get(s.at, r"call \w+\." + s.at)
        detail = "bytes 0x01" if s.value == HEX else "code 1"
        assert re.search(name + " return error " + detail + "$", primary), (k, primary)
        inner = 0
    elif s.cause in STATIC:
        assert re.search(STATIC[s.cause], primary), (k, primary)
        if s.cause == "insufficient funds":
            # Exact thresholds in zhu, expressed as Hacash amounts.
            assert primary.endswith("at least " + ("55:247" if s.at == "Edit.funds" else "32635:242"))
        inner = {"inheritance edit": 105, "kernel ABI": 101, "empty edit": 101, "revision": 101}.get(s.cause, 0)
    elif s.cause == "CALL_ONLY":
        target = 1793 if s.at == "Top" else 1537
        assert f"action {target} " in primary and "kind: Call," in primary
        assert primary.endswith("not allowed from " + s.at.upper())
        inner = 0
    elif s.cause == "minimum":
        assert "ast select must succeed at least 1 but only 0" in primary
        inner = 0
    elif s.cause == "transaction charge":
        assert primary == GAS["TX"]
        inner = 0
    elif s.cause.startswith("gas "):
        assert primary.startswith("OutOfGas(401): " + GAS[s.cause.split()[1]])
        inner = 401
    else:
        inner = vm_codes()[s.cause]
        if s.cause == "CallLibIdxOverflow":
            assert "userfn " in primary and "ItrErr(CallLibIdxOverflow," in primary
            inner = 0
        else:
            assert re.search(r"\b" + s.cause + rf"(?:\({inner}\)|,)", primary), (k, primary)
        if s.at in DETAIL:
            assert DETAIL[s.at] in primary
        if s.cause == "StackError":
            if s.at.endswith("POP"):
                assert "POP requires 1 stack values but only 0 available" in primary
            elif s.at.endswith("residue"):
                assert "pending operands across structured exit" in primary
            elif s.at != "IR block boundary":
                assert "unbalanced IR region" in primary
        if s.cause == "CallArgvTypeFail":
            assert ("check output failed" in primary) == ("output" in s.at)
        if s.cause == "CallNotExist" and s.at in ("Append", "Change"):
            assert f"abst call {s.at} not found" in primary
    outer = (1 if s.value == TRUE else 604) if s.host else inner
    assert code == outer, (k, code, outer)
    return inner


def verify_stop(k, s, text, tx, report):
    # IR-015 is an observed difference. Both the frozen expectation and
    # the actual conflicting stage are checked. A changed outcome needs review.
    m = re.fullmatch(r'Error \{ kind: Fault, code: (\d+), origin: (\d+), msg: "(.*)", extra_class: .*', text)
    assert m
    code, origin, message = int(m[1]), int(m[2]), m[3]
    assert (str(code), str(origin), message) == (report["code"], report["origin"], report["cause"])
    if code:
        assert origin == 5
    primary = message.split(" | secondary:", 1)[0]
    if k == "IR-015":
        assert s.cause == "CodeNotWithEnd" and code == 206
        assert "ItrErr(JumpOverflow," in primary and "jump outside function at 0" in primary
        assert "CodeNotWithEnd" not in primary and report["comparison"] == "DIFFERENT"
    else:
        inner = check_cause(k, s, primary, code)
    stopped_early = s.cause in STATIC or s.cause in PREPARATION or s.cause == "CALL_ONLY"
    if stopped_early:
        assert tx["frames"] == 0 and not tx["events"] and tx["cost"] == [0, 0, 0]
    if tx["error"]:
        assert tx["error"].replace("kind: Revert", "kind: Fault", 1) == text
    no_vm_failure = s.cause in NO_OBSERVER_ERROR or (s.cause == "insufficient funds" and s.at != "Edit.funds")
    assert (tx["error"] is None) == no_vm_failure
    if stopped_early or no_vm_failure:
        assert tx["exit"] is None and report["frames"] == report["wrap"] == report["returned"] == "-"
        assert report["boundary"] == ("NO_VM_FAILURE" if no_vm_failure else "NO_EXIT")
        return primary

    ex = tx["exit"]
    who = entry(k, s)
    catchable = s.value == TRUE and s.at in ("Main", "PayableHAC")
    kind = "Revert" if catchable else "Fault"
    assert ex["kind"] == report["kind"] == kind and ex["code"] == code
    assert report["boundary"] == ("REVERT_TO_FAULT" if catchable else "FAULT")
    assert (tx["error"].startswith("Error { kind: Revert,")) == catchable
    stack = [(who, int(bool(s.host)), inner)]
    if s.host:
        stack.append(("Main", 0, code))
        assert f"kind: {s.host}, code: {inner}," in ex["host"]
        assert f"revert: {str(catchable).lower()}" in ex["host"]
        assert report["wrap"] == f"{s.host}:{inner}>{code}"
    else:
        assert report["wrap"] == "-"
    assert [(z["entry"], z["depth"], z["code"]) for z in ex["chain"]] == stack
    assert all(z["kind"] == kind for z in ex["chain"])
    assert report["frames"] == ">".join(f"{e}.{d}.{n}" for e, d, n in stack)
    assert (ex["returned"] or "-") == report["returned"] == ("-" if s.host else s.value)
    if s.value != "-":
        last = tx["events"][-1]
        assert last[0] == "return" and last[3] == s.value
    return primary


@lru_cache(None)
def ops():
    with (BASE / "catalog/opcodes.tsv").open() as f:
        return {int(x["byte"], 16): x["name"] for x in csv.DictReader(f, delimiter="\t")}


def label(key):
    if key.startswith("U8("):
        return chr(int(key[3:-1]))
    assert key.startswith("Bytes(")
    return bytes.fromhex(key[6:-1]).decode("ascii")


def changes(events):
    # Only a resume proves a completed read or write. For a failed SPUT
    # the input is still visible at the yield and may be checked separately.
    for event, nxt in zip(events, events[1:]):
        if event[0] != "yield" or nxt[:2] != ["enter", event[1]]:
            continue
        op, args = ops()[event[3]], event[4]
        if op == "SPUT":
            yield label(args[-2]), "=", args[-1]
        if op == "SGET":
            yield label(args[-1]), "?", nxt[3][-1]


def simple(items):
    for name, sep, value in items:
        if value == "Nil":
            yield name + sep + "-"
        else:
            assert value.startswith("U8(")
            yield name + sep + value[3:-1]


def roots(events):
    main = {e[1] for e in events if e[0] == "enter" and e[2] == 0 and e[3] == []}
    return [e[3] for e in events if e[0] == "return" and e[1] in main]


def code_fault(tx, name, sub=None):
    where, frame, pc, _ = tx["events"][-1]
    assert where == "error"
    program, = [bytes.fromhex(e[2]) for e in tx["events"] if e[:2] == ["prepare", frame]]
    start = pc - 1 - int(sub is not None)
    assert 0 <= start < pc <= len(program) and ops()[program[start]] == name
    if sub is not None:
        assert program[pc-1] == sub


def cap_path(x, s, tx, gas, diagnostic):
    n = int(x["id"][-3:])
    cost = re.search(r"\((\d+),(\d+),(\d+)\)\+(\d+)", x["cost"])
    assert list(map(int, cost.groups())) == gas
    events = tx["events"]
    last = events[-1]
    sites = [ops()[e[3]] for e in events if e[0] == "yield"]
    if x["id"].startswith("RCL-"):
        m = fixture(x, "recall-meter")
        expected = [(op, int(v)) for op, v in re.findall(r"\d([rw])(\d)", m["records"])]
        completed = [("r" if op == "?" else "w", int(v[3:-1])) for _, op, v in changes(events)]
        assert completed == expected
        site = m["stop"].split(".")[-1]
        if site in ("put", "iput"):
            assert last[0] == "yield" and sites[-1] == "SPUT"
        elif site in ("add", "exit"):
            code_fault(tx, "ADD" if site == "add" else "RET")
        elif site.startswith("load"):
            assert last[0] == "yield" and sites[-1].startswith("CALL")
        else:
            assert site == "base" and last[0] == "return" and last[3] == "Bool(false)"
        if n == 84:
            assert "secondary: OutOfGas(401): gas has run out" in diagnostic
        return
    if s.at in ("ACTION", "selection edge") or n == 10:
        assert last[:2] == ["handler", 17]
        assert ("error" in last[3]) == (9 <= n <= 13)
    elif s.at == "BURN":
        code = bytes.fromhex([e for e in events if e[0] == "prepare"][-1][2])
        assert last[0] == "error" and ops()[code[last[2]-3]] == "BURN"
        assert int.from_bytes(code[last[2]-2:last[2]], "big") == 6101
    elif s.at in ("base", "asset surcharge"):
        assert last[0] == "return"
        if n in (18, 26, 27, 47):
            assert last[3] == (TRUE if n == 18 else "Bool(false)")
    else:
        assert last[0] == "yield"
        assert sites[-1] == ("CALLEXT" if s.at in ("address 21", "load") else s.at)
    if n in (53, 54, 55):
        assert sites.count("GPUT") == 41 and last[-1][-2:] == ["U8(41)", "U8(2)"]
    if n in (48, 49, 50, 51):
        assert sites.count("LOG1") == 8
        # The one-byte topic is included in d.
        assert last[-1][-2:] == ["U8(1)", "Bytes(" + "5a"*(1199 if n == 48 else 1200) + ")"]
    if n in (22, 50):
        assert "secondary: OutOfGas(401): " + GAS["C" if n == 22 else "TX"] in diagnostic
    if n == 51:
        assert "OutOfLogSize" not in diagnostic


# Opcode and immediate correspond to the arithmetic expression that is
# expected to fail. NUM-004 instead fails while returning a wider result.
NUM = {2: ("ADD",), 6: ("BSHR",), 8: ("FIN3", 1), 9: ("EQ",), 11: ("POW",),
       13: ("FIN2", 0), 15: ("FIN2", 8), 21: ("FIN3", 20), 22: ("FIN3", 22),
       26: ("FIN4", 19), 32: ("FINPOW3", 0)}


def lookup(n, handlers):
    # Use the rejected request and the preceding reply where the host
    # question is a contrast. The host code alone cannot distinguish them.
    assert [h[1] for h in handlers] == ENV_LOOKUPS[n]
    assert not any("error" in h[-1] for h in handlers[:-1])
    args, answer = bytes.fromhex(handlers[-1][2]), handlers[-1][-1]
    if n in (10, 28, 29, 30, 31):
        assert len(bytes.fromhex(answer["value"])) == {10: 1281, 28: 1300, 29: 1288, 30: 1290, 31: 1312}[n]
        return
    assert "error" in answer
    prior = bytes.fromhex(handlers[0][2])
    if n in (4, 6, 24):
        assert args == (b"" if n == 6 else b"\0")
        if n == 24:
            assert handlers[0][-1]["value"] == ""
    elif n == 8:
        assert args.hex() == "0000010004"
    elif n == 12:
        assert args[0] == 3 and len(args) == 65 and args[22:43] == args[43:64] and args[-1] == 1
    elif n == 13:
        assert args[0] == 2 and args[22:] == prior and prior[0] == 1 and handlers[0][-1]["value"] == "00"
    elif n == 17:
        assert args == prior + b"\1" and "precision below unit 240" in answer["error"]
    elif n == 19:
        assert prior[21:] == args and args.hex() == "2402" and int(handlers[0][-1]["value"], 16) == 0
    elif n == 21:
        assert args[21:].hex() == "022401060400"
    elif n == 22:
        for size, raw in ((32, prior), (33, args)):
            assert raw[21] == size and raw[22:].hex() == "2401"*size
    else:
        assert n == 25 and prior[0] == 50 and args[0] == 51 and len(args) == 307
        assert len(bytes.fromhex(handlers[0][-1]["value"])) == 1050


def check_path(x, s, tx, gas, diagnostic):
    k = x["id"]
    t, n = k.split("-")
    n = int(n)
    assert gas[:3] == tx["cost"]
    events = tx["events"]
    sites = [ops()[e[3]] for e in events if e[0] == "yield"]
    handlers = [e for e in events if e[0] == "handler"]
    puts = [e[4][-2:] for e in events if e[0] == "yield" and ops()[e[3]] == "SPUT"]
    returns = [e[3] for e in events if e[0] == "return"]
    if s.host:
        assert any(h[1] == s.host for h in handlers)
    if s.cause == "minimum":
        if t == "RQA":
            assert [h[1] for h in handlers if h[1] < 256] == [1, 1]
            assert returns[-2:] == [TRUE, TRUE]
        else:
            assert roots(events) == [TRUE, TRUE]
    if t in ("CAP", "RCL"):
        cap_path(x, s, tx, gas, diagnostic)
    elif t in ("RQA", "UPR"):
        m = fixture(x, "quota-edges" if t == "RQA" else "upgrade-edges")
        expected = re.findall(r"(?:^|[/>])([a-z][?=](?:\d+|-))", m["trace"])
        assert list(simple(changes(events))) == expected
    elif t == "RNT":
        m = fixture(x, "reentrance")
        assert sites.count("SGET") == int(m["SGET"]) + (s.at == "SGET")
        complete = [v for v in changes(events) if v[1] == "="]
        assert len(complete) == int(m["SPUT"])
        assert list(simple(complete)) == re.findall(r"[AB]\.([a-z]=\d+)", m["writes"])
        assert sum(h[1] == 1 for h in handlers) == int(m["transfers"])
        if s.cause == "InstDisabled":
            assert sites[-1] == s.at and events[-1][0] == "yield"
        if s.cause == "DeferredError":
            assert sites[-1] == "NTCTL"
    elif t == "RDR":
        m = fixture(x, "resume-reads")
        assert gas == [int(m[c]) for c in "CRSJ"]
        assert roots(events) == [{"T": TRUE, "U1": ONE}[v] for v in m["votes"].split("/")]
    elif t == "DBL" and s.value != "-":
        if x["path"].endswith("floor"):
            assert not puts and tx["frames"] == 1
        else:
            assert puts == [["U8(1)", "U8(3)"], ["U8(2)", "U8(0)"], ["U8(3)", "U8(0)"]]
            assert tx["frames"] == 2
    elif t in ("EDT", "HND") and s.cause != "insufficient funds":
        assert len(puts) == (2 if s.cause == "minimum" else 1)
        assert all(z[0] == ("U8(3)" if s.at == "Change" else "U8(2)") for z in puts)
    elif t == "CLM":
        m = fixture(x, "claims")
        amount = m["claim_path"][-1]
        assert returns[0] == f"U64({amount})"
        assert sum(h[1] == 1 for h in handlers) == 1 and "NTCTL" in sites
        assert [label(z[0]) for z in puts if z[0] != "Bytes(67)"] == (["s"] if s.host else ["s", "d"])
    elif t == "PRV":
        m = fixture(x, "provider-switch")
        if s.cause == "CallNotExist":
            assert not puts
        else:
            tag, quote = (2 if m["parents"] == "RQ" else 3), int(m["receive_rate"])
            assert [(label(z[0]), z[1]) for z in puts] == [
                ("v", f"U8({quote})"), ("t", f"U8({tag})"), ("d", f"U8({10*tag+quote})")]
    elif t == "FUS":
        m = fixture(x, "weave")
        expected = [("k", m["inner_k"]), ("t", m["quote"])] if m["inner_k"] != "-" else []
        if m["outer_k"] != "-":
            expected.append(("k", m["outer_k"]))
        if m["observed_ab"] != "-":
            expected.extend(zip("ab", m["observed_ab"], strict=True))
        assert [(label(z[0]), z[1]) for z in puts] == [(a, f"U8({b})") for a, b in expected]
        if m["stop"] == "a absent":
            assert list(simple(changes(events)))[-1] == "a?-"
        if s.cause in ("IntentEmptyStack", "DeferredError"):
            assert sites[-1] == "NTCTL"
    elif t == "MAP":
        m = fixture(x, "status-space")
        size = int(m[s.at[-1] + "_candidate"])
        assert size > 128 and f"max 128 bytes but got {size}" in diagnostic
        assert sites[-1] == "SPUT" and events[-1][0] == "yield" and label(puts[-1][0]) == m["stop"]
        assert sum(label(z[0]) == "q" for z in puts) == int(m["x_attempts"])
        assert sum(label(z[0]) == "d" for z in puts) == int(m["deferred"])
    elif t == "EVO":
        m = fixture(x, "evolution-edges")
        assert [(label(z[0]), z[1]) for z in puts] == [
            (a, f"U8({b})") for a, b in re.findall(r"([am])=(\d+)", m["local_writes"].split("/")[-1])]
    elif t == "ALS":
        m = fixture(x, "aliases")
        assert (not puts) if s.cause == "CallInAbst" else (puts[-1][1] == f'Bytes({m["h"]})')
    elif t == "ENT":
        m = fixture(x, "entry-stack")
        assert gas[3] == int(m["attempts"])*40
        assert (tx["frames"] > 0) == (m["entered"] == "1")
    elif t == "XIT" and s.value != "-":
        assert len(puts) == int(fixture(x, "exits")["attempted_writes"])
    elif t == "ENV" and n in ENV_LOOKUPS:
        lookup(n, handlers)
    elif t == "NUM":
        if n in NUM:
            code_fault(tx, *NUM[n])
        elif n == 4:
            assert returns[-1] == "U32(256)"
        assert len(puts) == 1 + {9: 1, 13: 1, 15: 2, 29: 1}.get(n, 0)
    elif t == "IR" and n in (32, 33):
        assert sites[-1] == "CALLSELFPURE"
        assert events[-1][4][-1] == "Bytes(" + "00"*(18 if n == 32 else 17) + ")"
        assert gas[:2] == ([90, 42] if n == 32 else [94, 60])
    if t in ("CALL", "LNK", "CODE", "ENV", "IR", "RNT", "ALS"):
        if s.cause == "CallInAbst":
            assert sites[-1] in ("CALL", "CALLEXT", "CALLEXTVIEW")
        if s.cause == "CallArgvTypeFail":
            if "output" in s.at:
                assert events[-1][0] == "return" and returns[-1] == ("U16(258)" if k == "LNK-050" else "U16(256)")
            else:
                assert events[-1][0] == "yield" and "CALL" in sites[-1]
                arg = events[-1][-1][-1]
                if k in ("CALL-026", "CODE-028"):
                    tail = 1 if k == "CALL-026" else 7
                    assert arg.startswith("Tuple(") and f"[U16(256), U8({tail})]" in arg
                elif k == "CALL-027":
                    assert arg.startswith("Compo(") and "list: Some([U8(1), U8(2)])" in arg
                else:
                    assert arg == {"LNK-029": "Nil", "CALL-029": "Bytes(01)", "CODE-046": "U8(7)"}.get(k, "U16(256)")
        if s.at in ("Use.View", "script Use.View", "Ext.Edit") and s.cause not in STATIC:
            assert sites[-1] == ("CALLEXT" if s.at == "Ext.Edit" else "CALLUSEVIEW")
        if s.cause == "CallNotExternal" and t == "LNK":
            assert events[-1][-1][-1] == "U16(256)"
        if k == "CALL-031":
            assert events[-1][-1][-1].count("U8(") == 16
        if s.cause == "OutOfCallDepth":
            assert tx["frames"] == 32
        if s.cause != "static miss" and s.at in ("LOG1", "NTENV", "ACTENV", "SPUT", "SGET", "CODE_CALL"):
            assert sites[-1] == s.at
        if s.at == "memory_init":
            assert sites[-2:] == ["NTCTL", "NTCTL"]
        if s.at in ("ALLOC", "HREADU"):
            code_fault(tx, s.at, 2 if s.at == "ALLOC" else 0)
        if k == "CALL-044":
            assert returns[-1].count("U8(0)") == 16
        if k == "CALL-046":
            assert sites.count("LOG1") == 11 and TRUE in returns
        if k == "LNK-053":
            assert len(puts) == 2 and len([v for v in changes(events) if v[1] == "="]) == 1


def compressed(path):
    # Closed archives only. Never open an uncompressed capture or FIFO.
    assert path.suffix == ".zst" and path.is_file()
    with subprocess.Popen(["zstd", "-dcq", "--", str(path)], stdout=subprocess.PIPE) as proc:
        for data in proc.stdout:
            assert data.endswith(b"\n")
            yield data
    assert proc.returncode == 0


def records(folder, name, keys):
    keys = set(keys)
    seen = set()
    for line, raw in enumerate(compressed(folder / (name + ".jsonl.zst")), 1):
        offset = raw.rfind(b'"id":"')
        assert offset >= 0
        key = raw[offset+6:raw.index(b'"', offset+6)].decode()
        if key in keys:
            assert key not in seen
            seen.add(key)
            row = json.loads(raw)
            assert row["id"] == key
            yield key, str(line), sha256(raw).hexdigest(), row
    assert seen == keys, keys - seen


def read_frames(journals, checks, plan, results):
    index = table(checks / "frames/cases.tsv")
    out = {}
    for key, line, digest, raw in records(journals, "semantic_frames", ("FRAMES."+k for k in plan)):
        k = key[7:]
        stamp = index[k]
        assert stamp["source"] == results[k]["journal"] and stamp["source_line"] == results[k]["line"]
        assert stamp["line"] == line and stamp["digest"] == digest and raw["status"] == "MATCH"
        assert raw["level"] == "OBSERVER" and not raw["blocks"]
        focal = results[k]["focal"]
        if focal == "-":
            continue
        packet = raw["notes"][int(focal)]
        assert packet.startswith("FRAME ")
        out[k] = json.loads(packet[6:])
    return out


def read_packets(checks, plan, results):
    out = {k: {} for k, (_, s, _, _) in plan.items() if s and results[k]["focal"] != "-"}
    data = compressed(checks / "witnesses/transactions.tsv.zst")
    fields = next(data).decode().rstrip("\n").split("\t")
    for raw in data:
        first = raw.split(b"\t", 2)
        k = first[0].decode()
        if k in out and first[1].decode() == results[k]["focal"]:
            rec = dict(zip(fields, raw.decode().rstrip("\n").split("\t"), strict=True))
            tx = int(rec["tx"])
            assert tx not in out[k]
            out[k][tx] = rec
    return out


def top_actions(x, s, slot):
    t, n = x["id"].split("-")
    n = int(n)
    if t in ("ALS", "NUM", "RDR", "RNT"):
        return [25]
    if t == "CALL":
        if n in (10, 24):
            return [40]
        if n == 52:
            return [46, 11]
        return [25] if n in (43, 46) else [44]
    if t == "CAP":
        if n in (7, 38):
            return [1, 44, 17]
        if n in (42, 43):
            return [44, 25] + ([44, 17] if n == 42 else [17, 44])
        if n in (20, 21, 22):
            return [25, 44]
        if n == 31:
            return [44, 25]
        return [1, 44] if x["sequence"].startswith("P,") else [25]
    if t == "CLM":
        return [1025, 25]
    if t == "CODE":
        if n in (2, 5):
            return [40, 40]
        if n in (28, 29):
            return [40, 44]
        if n in (6, 7):
            return [41, 44] if n == 6 else [25]
        return [40] if n < 30 else ([44] if n in (45, 46, 51) else [41])
    if t == "DBL":
        return [25] if x["path"].count(" / ") == 1 else [44]
    if t == "EDT":
        return [41] if s.at == "Change" else [44]
    if t == "ENT":
        if s.at.startswith("deployment."):
            return [40]
        return [46, 25] if x["sequence"].startswith("LOCK") else [25]
    if t == "ENV":
        return {1: [1793, 44], 2: [25], 4: [1025, 44], 6: [1025, 1025, 25], 8: [1026, 19, 44],
                10: [1026, 44], 21: [25], 33: [1025, 44], 34: [1025, 44], 37: [46, 19],
                40: [1025, 25], 41: [19]}.get(n, [44])
    if t == "EVO":
        op = x["sequence"].split(" / ")[slot-1]
        return [41] if op in "DFU" else [44]
    if t in ("FUS", "MAP"):
        return [46, 25]
    if t == "HND":
        if s.at in ("Reserve2", "Edit.funds", "Change"):
            return [41]
        return [25] if "TE+SE" in x["sequence"] else [44]
    if t == "IR":
        if n in (29, 30):
            return [40]
        return [25] if n in (24, 28, 32, 33) else [44]
    if t == "LNK":
        op = x["sequence"].split(" // ")[-1].split(" / ")[slot-1]
        if op.startswith(("U(", "D(")):
            return [41] if op.startswith("U(") else [40]
        if op == "T":
            return [46, 25]
        return [25] if op.startswith("AstSelect") else [44]
    if t == "PRV":
        return [41] if "Stop U" in x["path"] else [46, 25]
    if t == "RCL":
        return [44]*(1 + int("W(" in x["sequence"])) + [25]
    if t == "RQA":
        return [25] if x["sequence"].startswith("S11") else [44]
    if t == "UPR":
        return [41] if s.at == "Change" or s.cause == "revision" else [44]
    if t == "XIT":
        return [44] if n <= 34 else ([46, 25] if s.at == "P2SH" else [25])
    raise AssertionError(x["id"])


def bind_packet(x, s, block, txs, slot, count):
    wire = bytes.fromhex(block["wire"])
    assert len(txs) == count+1 == int.from_bytes(wire[75:79], "big")
    pos = 89
    for i in range(count+1):
        rec = txs[i]
        assert rec["hash"] == block["hash"] and int(rec["offset"]) == pos
        end = pos + int(rec["bytes"])
        packet = wire[pos:end]
        pos = end
        assert rec["sha256"] == sha256(packet).hexdigest()
        if i == 0:
            assert rec["kind"] == "0"
            continue
        assert packet[0] == 3 and rec["kind"] == "3"
        # Standard type-3 main/list, native fee, W2 action count, actions,
        # W2 fixed 97-byte signatures and the two trailing gas/extension bytes.
        off = 6 + (1 + (packet[6]-20)*21 if packet[6] > 20 else 21)
        fee = bytes.fromhex(rec["fee"])
        assert packet[off:off+len(fee)] == fee
        a = off + len(fee)
        kinds = [int(v, 16) for v in rec["action_kinds"].split(",")]
        assert int.from_bytes(packet[a:a+2], "big") == len(kinds)
        assert int.from_bytes(packet[a+2:a+4], "big") == kinds[0]
        signers = len(rec["supplied"].split(","))
        z = len(packet) - 4 - 97*signers
        assert z > a+2 and int.from_bytes(packet[z:z+2], "big") == signers
        assert rec["tx_id"] == sha3_256(packet[:off]+packet[a:z]+packet[-2:]).hexdigest()
        if i == slot:
            assert kinds == top_actions(x, s, slot), (x["id"], kinds, top_actions(x, s, slot))
            if x["id"] == "IR-015":
                assert packet[a+10:z].hex() == "f20002f900fe"
        if i == 1 and x["id"].startswith("ENT-"):
            # The stored cases put the IR in the preceding deployment.
            stored = x["sequence"].split()[0] in ("PAY", "FINAL", "DATA", "TAIL")
            assert (kinds == [40]) == stored
            assert bytes.fromhex(x["sequence"].split()[-1]) in packet[a:z]
    assert pos == len(wire)
    return txs[slot]["tx_id"]


def check_order(slot, count, attempts, report):
    assert 1 <= slot <= count and slot + 1 == len(attempts)
    assert report["tx"] == str(slot) and report["attempted"] == str(slot+1)
    assert report["unattempted"] == str(count-slot)
    assert all(not z["error"] and not z["exit"] for z in attempts[:-1])


def must_detect(fn, *args):
    try:
        fn(*args)
    except AssertionError:
        return 1
    raise AssertionError("Mutated evidence was accepted")


def challenge(k, s, text, tx, report, slot, count, attempts):
    # Mutate the three copies of the diagnostic together. A different first
    # cause with the original confined to secondary context must be rejected.
    old = report["cause"]
    if s.cause.startswith("gas "):
        alternate = "OutOfGas(401): " + GAS["R" if s.cause != "gas R" else "C"]
    elif s.cause == "entry status":
        alternate = "main call return error code 1" if s.at != "Main" else "call A.Deferred return error code 1"
    elif k == "IR-015":
        alternate = "ItrErr(CodeNotWithEnd, missing terminator)"
    else:
        alternate = "CallNotExternal(331)" if s.cause == "CallNotExist" else "CallNotExist(321)"
    wrong = alternate + " | secondary: " + old
    assert old in text and wrong != old
    fault = tx["error"]
    modified = dict(tx, error=fault.replace(old, wrong) if fault else None)
    total = must_detect(verify_stop, k, s, text.replace(old, wrong), modified, dict(report, cause=wrong))
    total += must_detect(check_order, slot, count, attempts + [tx], report)
    if s.value != "-":
        tail = tx["events"][-1]
        alt = dict(tx, events=tx["events"][:-1] + [tail[:3] + [ONE if s.value == TRUE else TRUE]])
        total += must_detect(verify_stop, k, s, text, alt, report)
    if s.host:
        alt = dict(tx, exit=dict(tx["exit"], host="None"))
        total += must_detect(verify_stop, k, s, text, alt, report)
    return total


def unchanged(b):
    assert b["outcome"] == "REJECT" and b["error"]
    pub = b["publication"]
    assert pub["status"] == "UNCHANGED" and pub["before"] == pub["after"]
    assert all(k not in b for k in ("child", "gas", "changes", "receipts"))


def kernels(journals, checks):
    # The KERNEL packets supply reachable headroom. Their isolated guest
    # counters are local replay data, not a signed transaction receipt.
    with (checks / "supplements.tsv").open() as f:
        rows = {r["observation"]: r for r in csv.DictReader(f, delimiter="\t")
                if r["case_id"] in ("IR-034", "IR-035") and r["evidence"] == "SIGNED_LIMIT"}
    assert rows.keys() == {"KERNEL.IR-034", "KERNEL.IR-035"}
    out = {}
    for key, line, digest, raw in records(journals, "semantic_kernel", rows):
        i = rows[key]
        assert (i["journal"], i["line"], i["line_sha256"]) == ("semantic_kernel.jsonl.zst", line, digest)
        assert i["ordinal"] == "2" and i["observed"] == "REJECT" and raw["status"] == "MATCH"
        opening, prefix, b = raw["blocks"]
        assert opening["outcome"] == prefix["outcome"] == "ACCEPT"
        assert b["hash"] == i["block_hash"] and b["parent"] == prefix["parent"] == opening["child"]
        unchanged(b)
        _, calibration, call, guest, mark = raw["notes"][:5]
        assert mark == "FOCAL 2"
        first = json.loads(re.search(r"gas=(\[.*?\]) rebate=0", calibration)[1])
        used = json.loads(re.search(r"call cost=(\[.*?\])", call)[1])
        assert [v-u for u, v in zip(first, used, strict=True)] == [42, 42, 0, 0]
        resource = key.endswith("034")
        assert (25259-sum(used), 18009-used[0], 6100-used[1]) == (500, 200 if resource else 3, 19)
        if resource:
            assert "reserve=20" in guest and "Err(OutOfResource), cycles_used: 0, resource: 0" in guest
        else:
            assert "reserve=19 cycle_limit=168" in guest and "Err(OutOfGas), cycles_used: 192" in guest
        out[i["case_id"]] = b
    return out


def draft_limit(k, text):
    primary = text.split(" | secondary:", 1)[0]
    if k == "IR-034":
        assert "OutOfGas(401): calc resource budget exhausted" in primary
    else:
        assert "OutOfGas(401): compute gas limit exceeded" in primary
        assert "secondary: OutOfGas(401): compute gas limit exceeded" in text


def check_draft(k, raw, report, signed):
    if k == "CODE-052":
        notes = [n for n in raw["notes"] if n.startswith("draft main ")]
        fingerprints = [re.search(r"revision: Uint2\(1\), raw_size: Uint4\((\d+)\), hash: .*?\(0x\)(\w+)", n)
                        for n in notes]
        assert len(fingerprints) == 5 and len({p[1] for p in fingerprints}) == 1
        a, b, c, d, e = [p[2] for p in fingerprints]
        assert a == b != c == d == e
        assert [json.loads(re.search(r"gas=(\[.*?\])", n)[1])[1] for n in notes] == [670, 1, 43, 1, 1]
        return 0
    draft, = [n for n in raw["notes"] if n.startswith("MODEL signed Main wire=")]
    control = signed[k]["error"]
    draft_limit(k, draft)
    draft_limit(k, control)
    assert report["control"] == "KERNEL."+k and report["cause"] in control
    assert report["tx"] == report["focal"] == "-" and report["code"] == "401"
    other = "IR-034" if k == "IR-035" else "IR-035"
    return must_detect(draft_limit, k, signed[other]["error"])


def case_bound(x, rec, raw, traces, domain):
    k = x["id"]
    assert rec["expected"] == x["decision"] == traces["decision"]
    assert rec["rule"] == x["rule"] == traces["rule"]
    assert rec["basis"] == x["basis"] and rec["reach"] == x["reach"]
    assert rec["status"] == raw["status"] == traces["record_status"] == domain["status"]
    assert domain["row_sha256"] == sha256("\t".join(x.values()).encode()).hexdigest()
    assert domain["domain"] == "contracts" and rec["actual"] == domain["observed"]
    assert rec["journal"] == "semantic_contracts.jsonl.zst"
    assert (rec["line"], rec["line_sha256"]) == (traces["original_line"], traces["original_sha256"])
    counts = Counter(b["outcome"] for b in raw["blocks"])
    assert int(rec["accepts"]) == counts["ACCEPT"] and int(rec["refusals"]) == counts["REJECT"]
    draft = k in ("CODE-052", "IR-034", "IR-035")
    seeded = k.startswith("RCL-") and any(i in x["pre"].split(",")[0].split("-")[-1] for i in "DE")
    assert rec["evidence"] == ("VM_DRAFT" if draft else "SEEDED_ONLY" if seeded else "STRICT_EXECUTION")
    assert rec["status"] == ("BLOCKED" if seeded else "INCOMPLETE" if k == "IR-036" else
                             "MISMATCH" if k == "IR-015" else "MATCH")
    assert (raw["failure"] is not None) == (k == "IR-015")
    assert (rec["focal"] == "-") == draft
    if x["decision"] != "OPEN":
        assert rec["actual"] == x["decision"]
    else:
        assert k == "IR-036" and rec["actual"] == "ACCEPT"


def check_case(plan, raw, rec, traces, domain, report, frame, packets, signed):
    x, s, slot, count = plan
    k = x["id"]
    case_bound(x, rec, raw, traces, domain)
    if s:
        assert report["sha256"] == rec["line_sha256"] and report["line"] == rec["line"]
        for field in ("status", "evidence", "journal", "focal"):
            assert report[field] == rec[field]
        assert report["decision"] == "REJECT"
    else:
        assert not report
    txid, touched, controls, diagnosis = "-", "-", 0, "-"
    if rec["focal"] == "-":
        controls = check_draft(k, raw, report, signed)
        if s:
            diagnosis = report["cause"]
    else:
        assert traces["block"] == rec["focal"]
        b = raw["blocks"][int(rec["focal"])]
        assert b["hash"] == rec["block_hash"] == frame["hash"]
        assert b["outcome"] == frame["result"] == rec["actual"] == traces["outcome"]
        assert str(b["height"]) == rec["height"]
        assert all(b["publication"][f] == rec[f] for f in ("before", "after"))
        attempts = frame["attempts"]
        assert int(traces["attempts"]) == len(attempts)-1
        assert attempts[0]["cost"] == [0, 0, 0] and not attempts[0]["events"]
        if not s:
            assert b["publication"]["status"] == "COMMIT_REOPEN" and rec["before"] != rec["after"]
            assert len(attempts) == int(b["wire"][150:158], 16)
            assert all(not z["error"] and not z["exit"] for z in attempts)
            if k == "IR-036":
                assert sum(e[0] == "yield" and ops()[e[3]] == "CALLSELFPURE"
                           for e in attempts[-1]["events"]) == 2
        else:
            unchanged(b)
            check_order(slot, count, attempts, report)
            txid = bind_packet(x, s, b, packets, slot, count)
            assert rec["code"] == report["code"]
            tx = attempts[-1]
            if traces["gas_vectors"]:
                costs = json.loads(traces["gas_vectors"])
                assert [v[:3] for v in costs] == [z["cost"] for z in attempts[1:]]
                gas = costs[-1]
            else:
                assert traces["marker"] == "STATIC" and s.cause in ("CALL_ONLY", "non-guard sibling", "nested edit")
                gas = [0, 0, 0, 0]
            diagnosis = verify_stop(k, s, b["error"], tx, report)
            check_path(x, s, tx, gas, report["cause"])
            if k == "IR-015":
                legal, no_exit, focal = raw["blocks"]
                assert legal["outcome"] == "ACCEPT" and no_exit["outcome"] == "REJECT"
                assert "CodeNotWithEnd" in no_exit["error"] and legal["parent"] == no_exit["parent"] == focal["parent"]
            touched = tx["frames"]
            controls = challenge(k, s, b["error"], tx, report, slot, count, attempts)
    if not s:
        verdict = "OPEN" if x["decision"] == "OPEN" else "ACCEPT_CHECKED"
    elif k == "IR-015":
        verdict = "DIFFERENT"
    else:
        verdict = {"VM_DRAFT": "DRAFT_AND_CONTROL", "SEEDED_ONLY": "SEEDED_MATCH",
                   "STRICT_EXECUTION": "STOP_MATCH"}[rec["evidence"]]
    return dict(id=k, rule=x["rule"], row_sha256=domain["row_sha256"], decision=x["decision"],
                observed=rec["actual"], status=rec["status"], evidence=rec["evidence"],
                expected_cause=s.cause if s else "-", expected_site=s.at if s else "-",
                expected_value=s.value if s else "-", via_action=s.host if s and s.host else "-",
                expected_slot=slot if txid != "-" else "-", expected_skipped=count-slot if txid != "-" else "-",
                signed_id=txid, observed_frames=touched, observed_chain=report["frames"] if s else "-",
                comparison=verdict, prior_comparison=report["comparison"] if s else "-",
                control=report["control"] if s else "-", code=report["code"] if s else "-",
                observed_primary=diagnosis, path=x["path"], focal=rec["focal"], sha256=rec["line_sha256"],
                altered_rejected=controls)


def main(journals, checks, out):
    plan = plans()
    results = table(checks / "results.tsv")
    refusals = table(checks / "refusals.tsv")
    domain = table(checks / "assurance.tsv")
    traces = table(checks / "contract-traces.tsv")
    assert plan.keys() == traces.keys() == {k for k, x in domain.items() if x["domain"] == "contracts"}
    frames = read_frames(journals, checks, plan, results)
    packets = read_packets(checks, plan, results)
    signed = kernels(journals, checks)
    rows = {}
    for k, line, digest, raw in records(journals, "semantic_contracts", plan):
        rec = results[k]
        assert rec["line"] == line and rec["line_sha256"] == digest
        try:
            rows[k] = check_case(plan[k], raw, rec, traces[k], domain[k], refusals.get(k), frames.pop(k, None),
                                 packets.pop(k, None), signed)
        except Exception as exc:
            raise ValueError(k) from exc
    assert not frames and not packets and rows.keys() == plan.keys()
    output = [rows[k] for k in sorted(rows)]
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(output[0]), delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(output)
    for field in ("decision", "comparison", "status"):
        print(field, dict(Counter(x[field] for x in output)))
    altered = sum(x["altered_rejected"] for x in output)
    assert altered == 1640
    print("Altered inputs rejected", altered)
    print("IR-015 expected CodeNotWithEnd (205), observed JumpOverflow (206). Both reject.")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
