#!/usr/bin/env python3
"""Bind frozen abstract entries to signed programs, dispatch, writes and guards."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy
import sys

RUN = runpy.run_path(str(Path(__file__).with_name("verify-semantic.py")))
sys.path.insert(0, str(RUN["ROOT"]/"tests/semantic/evidence"))
from accounting import Reader, MEI
from assurance import unique
from contract_traces import close, editions, status
from contracts_scope import image
from hook_timeline import abi, byte_string, hac, tup
from journals import by_id, journal, tsv
from portfolio import balance, ZHU

U = "011f5181c15de1753a5cab3d4f0d6e1dbda9513c08"
A = "016f1e0fc87803a8ea6850444ef0e75782e246eb7c"
X = "006c1ff3119340a1b99bff4dab83854b03529d0c82"
F = "004f28cf670b47b2b9f3fa7d0a2a263c7a8f184815"
NAMES = b"WTYUWWWTYUWT"
FLASH = {"Nil":"28", "Bool(false)":"2b", "Bool(true)":"2a",
         "U8(0)":"24", "U8(1)":"25", "Bytes(0000)":"22020000", "Bytes(01)":"220101",
         "Tuple(0,0)":"2424266a"}
SYMBOLS = {5:1, 6:2, 7:3, 8:1025}
ARGUMENTS = {5:[hac(3)], 6:["U64(3)"], 7:["U32(2)",byte_string(NAMES)],
             8:["U64(1025)","U64(3)"]}
PAYLOADS = {5:"f80103",6:"0000000000000003",7:"02"+NAMES.hex(),8:"240103"}
ACTIONS = {5:"000e",6:"000c",7:"0006",8:"0013"}


def traces(dest, file, prefix, ids):
    start = prefix+"CONTROL.AUX."
    records = {}
    for i,r,raw in journal(dest/(file+".jsonl.zst"), {start+k for k in ids}):
        k = r["id"].removeprefix(start)
        assert k not in records and r["status"] == "MATCH" and not r["failure"]
        records[k] = i, r, sha256(raw).hexdigest()
    assert records.keys() == ids
    return records


def entry(action, start, selector):
    if selector == 0:
        assert A not in editions(start)
        packet = Reader(bytes.fromhex(action))
        assert packet.number(2) == 40
        cost = packet.amount()
        assert packet.number(4) == 2 and packet.take(packet.number(2)) == b"\xaa"
        assert packet.number(4) == 0
        raw = packet.b[packet.p:]
        assert cost == (len(raw)+64)*5000000*ZHU
        return raw.hex(), ["Bytes(aa)"]
    raw = start["c9"+A]
    assert editions(start)[A] == 0
    if selector in (1,2):
        packet = Reader(bytes.fromhex(action))
        assert packet.number(2) == 41
        packet.amount()
        assert packet.take(21).hex() == A
        assert (2 in image(raw)[3]) == (selector == 1)
        assert action.endswith("0000000200000080000000022aee0000")
        return raw, ["Nil"]
    if selector == 50:
        assert action == "000e"+X+A+"f80103"
        return raw, ["Nil"]
    digit = selector % 10
    parties = A+X if selector < 65 else X+A
    assert action == ("0019010102"+ACTIONS[digit]+parties+PAYLOADS[digit]+"0001"+F+"f0010b")
    return raw, abi(selector,X,ARGUMENTS[digit])


def disposition(kind, selector):
    if kind == "Tuple(0,0)":
        return "CastBeFnRetvFail", "REJECT"
    if kind == "Bool(true)" and selector >= 55:
        return "Revert", "ACCEPT"
    if kind in ("U8(1)","Bytes(01)","Bool(true)"):
        return "CallExitInvalid", "REJECT"
    return "OK", "ACCEPT"


def check(rule, original, observed, storage, typed):
    k = rule["id"]
    selector = int(rule["selector"])
    value = rule["return_type_value"]
    direct = rule["provider"] == "A"
    sign, predicted = disposition(value, selector)
    assert (sign,predicted) == (rule["entry_status"],rule["decision"])
    assert rule["this"] == "A" and rule["code"] == rule["provider"]
    assert rule["defer_auth"] == ("A" if selector >= 55 else "∅")
    assert int(rule["tries"]) == int(selector >= 55) + int(sign == "Revert")
    before, focal, follow = original["blocks"]
    assert before["outcome"] == follow["outcome"] == "ACCEPT"
    assert focal["outcome"] == predicted
    assert focal["height"] == 900000 and follow["height"] == 900000 + int(predicted == "ACCEPT")
    start = dict(focal["publication"]["opening"])
    result = close(focal)
    assert dict(follow["publication"]["opening"]) == result
    assert editions(start)[U] == editions(result)[U] == 0
    assert start["c9"+U] == result["c9"+U] == close(before)["c9"+U]
    assert status(start.get("ce"+U)) == status(result.get("ce"+U)) == {"6b":"U8(9)"}
    assert not status(start.get("ce"+A))
    assert status(result.get("ce"+A)) == ({"6b":"U8(7)"} if sign == "OK" else {})
    if selector == 0 and sign != "OK":
        assert A not in editions(result) and "ce"+A not in result
    else:
        assert editions(result)[A] == int(selector in (1,2) and sign == "OK")
    instrument = json.loads(observed["notes"][1].removeprefix("FRAME "))
    witness = json.loads(storage["notes"][1].removeprefix("OBSERVED "))
    assert instrument["hash"] == witness["input"]["hash"] == focal["hash"]
    assert instrument["result"] == witness["outcome"] == predicted
    action, = witness["input"]["txs"][1]["actions"]
    raw, argv = entry(action,start,selector)
    if selector:
        assert close(before)["c9"+A] == raw
    if selector == 0 and sign == "OK":
        assert raw == result["c9"+A]
    parents, _, own, _ = image(raw)
    assert parents == (U,)
    inherited = image(start["c9"+U])[2]
    assert (selector in own) == direct
    body = (own if direct else inherited)[selector].hex()
    seed = "08012215"+U+"3709a2e6000722016b200996ef" if selector == 0 and not direct else ""
    assert body == seed+"22016b200796"+FLASH[value]+"ee"
    _, tx = instrument["attempts"]
    events = tx["events"]
    prepared = [e[2] for e in events if e[0] == "prepare"]
    assert prepared == (["28090142ef"] if selector == 50 else []) + [body]
    fid = len(prepared)-1
    entries = [e for e in events if e[0] == "enter" and e[1] == fid]
    assert entries[0] == ["enter",fid,0,argv]
    puts = [e for e in events if e[0] == "yield" and e[3] == 0x96]
    assert len(puts) == 1 and puts[0][1] == fid
    assert puts[0][-1] == argv+["Bytes(6b)","U8(7)"]
    if seed:
        assert entries[1][-1] == argv+[f"Address({A})"]
    returned = tup("U8(0)","U8(0)") if value == "Tuple(0,0)" else value
    assert events[-1] == ["return",fid,len(body)//2,returned]
    if predicted == "REJECT":
        failed = tx["exit"]
        site, = failed["chain"]
        code = 509 if sign == "CastBeFnRetvFail" else 0
        assert failed["code"] == site["code"] == code and site["entry"] == "Abst"
        assert site["kind"] == "Fault" and site["contract"] == A
        assert failed["returned"] == (None if code else value)
        assert result == start
    else:
        assert tx["exit"] is None
    if selector >= 50:
        symbol = SYMBOLS[selector%10] if selector != 50 else 1
        debit, credit = (A,X) if 55 <= selector < 65 else (X,A)
        amount = {1:3*MEI,2:3,3:2,1025:3}[symbol] if sign == "OK" else 0
        def movement(who, serial):
            key = "0b"+who
            return balance(result.get(key))[serial] - balance(start.get(key))[serial]
        assert movement(debit,symbol) == -amount and movement(credit,symbol) == amount
        assert movement(F,1) == (11*ZHU if sign == "Revert" else 0)
    assert typed["selector"] == rule["selector"] and typed["code"] == rule["provider"]
    assert typed["expected"] == predicted and typed["base"] == focal["publication"]["after"]
    assert typed["instance_value"] == ("none" if A not in editions(result) else
                                        "7" if sign == "OK" else "nil")
    assert typed["positive"] == "1" and int(typed["negative"]) == 1 + int(A in editions(result))
    return dict(id=k, selector=selector, entry=rule["name"], provider=rule["provider"],
                this="A", returned=returned, status=sign, block=predicted, tries=rule["tries"],
                code_sha256=sha256(bytes.fromhex(body)).hexdigest(), instance=typed["instance_value"],
                provider_value=9, frame=fid, hash=focal["hash"], guard_sha256=typed["sha256"],
                positive=1,negative=typed["negative"])


def audit(dest, typed, output):
    rules = by_id("hvm/abst")
    matrix = set(product([0,1,2,50,55,56,57,58,65,66,67,68],["A","U"],FLASH))
    matrix -= set(product([1,2],["U"],FLASH))
    assert len(rules) == len(matrix) == 176
    assert {(int(r["selector"]),r["provider"],r["return_type_value"]) for r in rules.values()} == matrix
    orig = traces(dest,"input","",rules.keys())
    fr = traces(dest,"semantic_frames","FRAMES.",rules.keys())
    w = traces(dest,"semantic_witnesses","WITNESS.",rules.keys())
    guards = unique(typed,key="anchor")
    assert guards.keys() == rules.keys()
    results = []
    for k, rule in rules.items():
        try:
            assert fr[k][0] == w[k][0] == orig[k][0]
            row = check(rule,orig[k][1],fr[k][1],w[k][1],guards[k])
            row.update(line=orig[k][0],source_sha256=orig[k][2],frame_sha256=fr[k][2],
                       witness_sha256=w[k][2])
            results.append(row)
        except Exception as err:
            raise ValueError(k) from err
    tsv(output,results)
    print("ABST",len(results),"entries",dict(Counter(r["status"] for r in results)))
    print("Positive",sum(r["positive"] for r in results),"negative",sum(int(r["negative"]) for r in results))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("receivers",type=Path,help="Auxiliary receiver capture directory")
    ap.add_argument("abst",type=Path,help="abst.tsv from the guard audit")
    ap.add_argument("output",type=Path)
    args = ap.parse_args()
    RUN["assert_frozen"]()
    audit(args.receivers,args.abst,args.output)
