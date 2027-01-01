#!/usr/bin/env python3
"""Check the 420 reentry bindings and test both quota results in signed siblings."""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
from itertools import product
from pathlib import Path
import csv
import json
import re
import runpy
import subprocess
import sys

RUN = runpy.run_path(str(Path(__file__).with_name("verify-semantic.py")))
sys.path.insert(0, str(RUN["ROOT"]/"tests/semantic/evidence"))
from accounting import Reader, MEI, issuance
from contract_traces import C, close, status, editions
from contracts_scope import image
from journals import by_id, contents, journal, tsv
from portfolio import balance, ZHU

RULES = by_id("hvm/reentrance")
B,L,U,A = C[1:5]
TEST = "auxiliary_guards"
ID = "CONTROL.AUX."
ROLES = {"THIS":("A","A","L",1),"SELF":("A","L","B",2),
         "USE":("A","B","-",3),"SPLICE":("A","B","-",3),"EXT":("B","B","-",3)}


def selected(j, file, label):
    result = {}
    keys = {label+ID+k for k in RULES}
    for line,r,raw in journal(j/(file+".jsonl.zst"),keys):
        k = r["id"].removeprefix(label+ID)
        assert k not in result and r["status"] == "MATCH" and not r["failure"]
        result[k] = r, line, sha256(raw).hexdigest()
    assert result.keys() == RULES.keys()
    return result


def table(checks, name):
    result = defaultdict(list)
    with contents(checks/"frames"/(name+".tsv.zst")) as stream:
        for r in csv.DictReader((s.decode() for s in stream),delimiter="\t",quoting=csv.QUOTE_NONE):
            k = r["id"].removeprefix(ID)
            if k in RULES and r["block"] == "1" and r["tx"] == "1":
                result[k].append(r)
    assert result.keys() == RULES.keys()
    return result


def programs(r):
    # Compare each getter against a Boolean literal on chain, including
    # the other contract's condition in every negative sibling.
    def call(index, field, flip):
        assert field in ("0","1")
        expected = bool(int(field)) ^ flip
        return bytes([0x28,0x15,index,0,0,0,4,0x2a if expected else 0x2b,0xa2,0xeb])
    return [(call(1,r["A_ge7"],i==1)+call(2,r["B_ge7"],i==2)+b"\xef").hex()
            for i in range(3)]


def plan(r, b):
    assert b["outcome"] == r["decision"]
    proof = dict(id=r["id"],base=b["publication"]["after"],A=r["A_ge7"],B=r["B_ge7"])
    return dict(proof=proof,programs=[programs(r)],block=b,targets=[A,B])


def execute(records, dest):
    dest.mkdir(parents=True)
    path = dest/"plan.jsonl.zst"
    with path.open("xb") as out:
        with subprocess.Popen(["zstd","-qc","-3","-T1"],stdin=subprocess.PIPE,stdout=out) as proc:
            for k,r in RULES.items():
                item = plan(r,records[k][0]["blocks"][1])
                proc.stdin.write(json.dumps(item,separators=(",",":")).encode()+b"\n")
            proc.stdin.close()
            assert proc.wait() == 0
    binary = RUN["build"]([TEST],dest,2)[TEST]
    rc = RUN["capture"](dest,TEST,binary,1,(),{"SEMANTIC_AUXILIARY_PLAN":str(path)})
    assert rc == 0


def read_code(b):
    stream = Reader(bytes.fromhex(b["wire"]))
    assert stream.number(1) == 1 and stream.number(5) == b["height"]
    ts = stream.number(5)
    stream.take(64)
    assert stream.number(4) == 2
    stream.take(4)
    assert stream.number(4) == 0xffffffff
    stream.take(2)
    assert stream.number(1) == 0
    author = stream.take(21)
    assert stream.amount() == issuance(b["height"])*MEI and stream.number(17) == 0
    assert stream.number(1) == 3 and stream.number(5) == ts-1
    assert stream.number(1) == 23 and stream.take(21) == author
    assert stream.take(21).hex() == A and stream.take(21).hex() == B
    assert stream.amount() == 100000*ZHU
    assert stream.number(2) == 1 and stream.number(2) == 44 and stream.number(4) == 0
    program = stream.take(stream.number(2))
    assert stream.number(2) == 1 and stream.number(1) in (2,3)
    stream.take(96)
    assert stream.number(1) == 99 and stream.number(1) == 0
    stream.finished()
    return author.hex(),program


def signed(r, b, request, captured):
    assert request == plan(r,b)
    assert captured["id"] == "PORTFOLIO."+r["id"] and captured["status"] == "MATCH"
    assert len(captured["blocks"]) == 3 and len(captured["notes"]) == 4
    assert json.loads(captured["notes"][0].removeprefix("GUARD ")) == request["proof"]
    author = None
    for i,(g,program) in enumerate(zip(captured["blocks"],programs(r),strict=True)):
        assert g["height"] == b["height"]+int(r["decision"] == "ACCEPT")
        assert dict(g["publication"]["opening"]) == close(b)
        assert g["publication"]["before"] == request["proof"]["base"]
        payer, raw = read_code(g)
        assert payer not in C and raw.hex() == program
        if i == 0:
            assert g["outcome"] == "ACCEPT" and g["gas"][1][0] > 0
            for key,_,_ in g["changes"]:
                assert not key.startswith(("c9","ca","ce"))
                if key.startswith("0b"):
                    assert key[2:] == payer
            author = payer
        else:
            assert payer == author and g["outcome"] == "REJECT"
            assert "ThrowAbort(652)" in g["error"] and "code: 652," in g["error"]
            assert g["publication"]["after"] == request["proof"]["base"]


def check_images(r, opening, end):
    # Each terminal is a separate provider. A keeps the instance roles on
    # inherited, self, library and code-splice routes. An external call uses B.
    assert editions(opening) == editions(end) == {a:0 for a in (A,B,L,U)}
    for a in (A,B,L,U):
        assert opening["c9"+a] == end["c9"+a]
    assert image(opening["c9"+A])[:2] == ((U,),(L,))
    assert image(opening["c9"+L])[:2] == ((),(B,))
    for who,k in ((B,7),(U,8),(L,6)):
        assert status(opening["ce"+who]) == {"6b":f"U8({k})"}
    for who,k in ((B,r["B_k"]),(U,8),(L,6)):
        assert status(end["ce"+who]) == {"6b":f"U8({k})"}
    assert status(opening["ce"+A]) == {"6b":"U8(9)","72":"U8(0)","64":"U8(0)"}
    assert status(end["ce"+A]) == {key:f"U8({r[field]})"
                                  for key,field in (("6b","A_k"),("72","A_r"),("64","A_d"))}
    for label,who in (("A",A),("B",B)):
        assert balance(end.get("0b"+who))[1] == int(r[label+"_HAC"])*MEI
        assert int(r[label+"_ge7"]) == int(int(r[label+"_k"]) >= 7)


def resumed(site):
    return json.loads(site["resumed_stack"])[-1]


def accesses(r, sites):
    calls = [s for s in sites if s["opcode"].startswith(("CALL","CODE_CALL"))]
    assert len(calls) == 3+int(r["stage"] == "AFTER")
    if r["route"] == "EXT" and r["stage"] != "AFTER":
        assert r["first_stop"] == "CallInAbst" and r["inner_depth"] == "-"
    else:
        who,provider,library,parameter = ROLES[r["route"]]
        assert r["this"] == r["context"] == who and r["code"] == provider
        assert r["library"] == library and int(r["p"]) == parameter and r["inner_depth"] == "4"
    if r["to_outer"] != "-":
        assert resumed(calls[-2]) == "U8("+r["to_outer"]+")"
        if r["route"] == "SPLICE":
            assert calls[-1]["opcode"] == "CODE_CALL" and calls[-1]["resume"] == "-"
            assert r["inner_return"] == r["to_outer"]
        else:
            assert resumed(calls[-1]) == "U8("+r["inner_return"]+")"
            assert int(r["to_outer"]) == 100+int(r["inner_return"])
    reads, changes, quantities = [], [], []
    counts = Counter()
    for s in sites:
        op = s["opcode"]
        args = json.loads(s["operands"])
        if op == "ACTION":
            counts["transfers"] += 1
        if s["resume"] == "-":
            if op in ("SGET","SPUT"):
                assert r["first_stop"] == "InstDisabled."+op
            if op == "NTCTL":
                assert r["first_stop"] == "DeferredError.auth"
            continue
        if op == "SGET":
            reads.append((args[-1],resumed(s)))
            counts["SGET"] += 1
        if op == "SPUT":
            key = bytes.fromhex(re.fullmatch(r"Bytes\(([0-9a-f]+)\)",args[-2])[1]).decode()
            value = re.fullmatch(r"U8\((\d+)\)",args[-1])[1]
            changes.append(key+"="+value)
            counts["SPUT"] += 1
        if op == "ACTVIEW":
            quantities.append((args[-1],resumed(s)))
            counts["balances"] += 1
        if op == "NTCTL":
            counts["defer_ok"] += 1
    for field in ("SGET","SPUT","balances","defer_ok","transfers"):
        assert counts[field] == int(r[field]), (field,counts[field],r[field])
    wanted = [("6b","9")]
    for f in ("inner_k","reread"):
        if r[f] != "-":
            wanted.append(("6b",r[f]))
    if r["tries"] == "2":
        wanted += [("6b","9"),("72","0"),("64","0")]
    assert reads == [(f"Bytes({key})",f"U8({v})") for key,v in wanted], (reads,wanted)
    assert changes == [s[2:] for s in re.split("[/>]",r["writes"]) if s!="-"]
    expected = []
    if r["stage"] == "FINAL":
        expected.append((A,6))
    if r["inner_HAC"] != "-":
        expected.append((B if r["route"] == "EXT" else A,int(r["inner_HAC"])))
    if r["tries"] == "2":
        expected.append((A,4))
    if r["stage"] != "FINAL" and r["D_HAC"] != "-":
        expected.append((A,int(r["D_HAC"])))
    assert quantities == [(f"Bytes({a}01)",f"U64({h*100000000})") for a,h in expected]
    return len(reads),len(changes),len(quantities)


def binding(r, opening, tx, sites):
    live = {k:image(opening["c9"+n]) for k,n in zip("BLUA",C[1:5],strict=True)}
    events = tx["events"]
    codes = {e[1]:e[2] for e in events if e[0] == "prepare"}
    assert len(codes) == tx["frames"]
    calls = [s for s in sites if s["opcode"].startswith(("CALL","CODE_CALL"))][-3:]
    first = (live["U"][3][3][2] if r["stage"] == "AFTER"
             else live["U"][2][50 if r["stage"] == "FINAL" else 65])
    # The three callers are the suspended entry, A's outer method and
    # L's bridge. On SPLICE the terminal in B replaces the bridge.
    assert [codes[int(s["frame"])] for s in calls] == [
        first.hex(),live["A"][3][1][2].hex(),live["L"][3][2][2].hex()]
    for site in sites:
        e = events[int(site["event"])]
        assert e[:3] == ["yield",int(site["frame"]),int(site["pc"])]
        assert e[-1] == json.loads(site["operands"])
        if site["resume"] != "-":
            after = events[int(site["resume"])]
            assert after == ["enter",e[1],int(site["next_pc"]),json.loads(site["resumed_stack"])]
    assert sum(q == live["U"][2][50].hex() for q in codes.values()) == int(r["D_count"])
    next_event = int(calls[-1]["event"])+1
    if r["code"] == "-":
        assert next_event == len(events) and r["first_stop"] == "CallInAbst"
        return "-"
    target = events[next_event]
    assert target[0] == "prepare" and codes[target[1]] == live[r["code"]][3][1][2].hex()
    if r["inner_return"] != "-":
        result, = [e[-1] for e in events if e[:2] == ["return",target[1]]]
        assert result == "U8("+r["inner_return"]+")"
    return sha256(bytes.fromhex(target[2])).hexdigest()


def review(r, original, frames, sites):
    before,b,follow = original["blocks"]
    assert before["outcome"] == follow["outcome"] == "ACCEPT" and b["outcome"] == r["decision"]
    start, end = dict(b["publication"]["opening"]), close(b)
    assert dict(follow["publication"]["opening"]) == end
    for c in (A,B,L,U):
        assert close(before)["c9"+c] == start["c9"+c]
    check_images(r,start,end)
    focal, after = (json.loads(n.removeprefix("FRAME ")) for n in frames["notes"][1:])
    assert focal["hash"] == b["hash"] and after["hash"] == follow["hash"]
    _, tx = focal["attempts"]
    claims = [n for n in original["notes"] if n.startswith("h900000 tx1 ")]
    # The last independent probe can also have height 900000 on refusal.
    charges = json.loads(re.search(r"gas=(\[.*?\]) error=",claims[0])[1])
    assert charges[:3] == tx["cost"]
    assert charges[0] >= int(r["partial_C"]) and charges[1] >= int(r["partial_R"])
    assert charges[2:] == [int(r["S"]),int(r["AST"])]
    assert int(r["AST"]) == 40*int(r["tries"])
    expected = ["Bool("+str(bool(int(r[s]))).lower()+")" for s in ("A_ge7","B_ge7")]
    done = [e[-1] for e in after["attempts"][1]["events"] if e[0] == "return"]
    assert done == expected+["Nil"]
    outcome = tx["exit"]
    if r["decision"] == "REJECT":
        assert outcome and end == start
    else:
        assert not outcome and r["first_stop"] in ("-","Payable.true","Main.true")
    method = binding(r,start,tx,sites)
    reads, changes, balances = accesses(r,sites)
    return dict(id=r["id"],stage=r["stage"],route=r["route"],profile=r["profile"],policy=r["policy"],
                decision=r["decision"],reason=r["first_stop"],settlement=r["settlement"],
                terminal_sha256=method,frames=tx["frames"],gets=reads,puts=changes,balances=balances,
                writes=r["writes"],D_count=r["D_count"],compute=charges[0],resource=charges[1],
                storage=charges[2],ast=charges[3],A_ge7=r["A_ge7"],B_ge7=r["B_ge7"],
                source=b["hash"],base=b["publication"]["after"])


def sensitivity(records,frames,sites):
    import copy
    key = "REENTER-001"
    rule = RULES[key]
    packet = records[key][0]
    trace = frames[key][0]
    def changed(op, field, value):
        data = copy.deepcopy(sites[key])
        next(s for s in data if s["opcode"] == op)[field] = value
        return data
    for op,field,value in [
        ("SGET","resumed_stack",'["U8(0)","U8(8)"]'),
        ("SPUT","operands",'["Bytes(6b)","U8(0)"]'),
        ("ACTVIEW","resumed_stack",'["U64(300000000)"]'),
        ("CALL","frame","0"),
    ]:
        try:
            review(rule,packet,trace,changed(op,field,value))
        except AssertionError:
            continue
        raise AssertionError((op,field))
    for field,value in [("A_k","5"),("B_k","6"),("to_outer","120"),
                        ("S","281"),("AST","80"),("D_count","0"),("code","L"),("A_ge7","1")]:
        try:
            review(dict(rule,**{field:value}),packet,trace,sites[key])
        except AssertionError:
            continue
        raise AssertionError((field,value))
    return 12


def audit(aux, source, raw, out):
    wanted = set(product(("HOOK","AFTER","FINAL"),ROLES,("EW","EQ","ER","VW","VR","PR","PC"),
                         ("FRESH","CACHE","VETO","NUMBER")))
    assert len(wanted) == len(RULES) == 420
    assert wanted == {(r["stage"],r["route"],r["profile"],r["policy"]) for r in RULES.values()}
    frames = selected(aux/"journals/contracts","semantic_frames","FRAMES.")
    sites = table(aux/"checks/contracts","sites")
    status_ = json.loads((raw/(TEST+".json")).read_text())
    assert status_["exit"] == status_["zstd_exit"] == 0 and status_["frozen_sha256"] == RUN["MANIFEST_HASH"]
    guards = raw/(TEST+".jsonl.zst")
    assert RUN["digest"](guards) == status_["journal_sha256"]
    results = []
    with contents(raw/"plan.jsonl.zst") as requests:
        for (k,r), req, (n,row,data) in zip(RULES.items(),requests,journal(guards),strict=True):
            original,line,sha = source[k]
            observed,m,frame_sha = frames[k]
            assert m == line
            try:
                result = review(r,original,observed,sites[k])
                signed(r,original["blocks"][1],json.loads(req),row)
            except Exception as err:
                raise ValueError(k) from err
            results.append(dict(**result,source_line=line,input_sha256=sha,frame_sha256=frame_sha,
                                guard_line=n,guard_sha256=sha256(data).hexdigest(),positive=1,negative=2))
    tsv(out/"reentry.tsv",results)
    print("Reentry cells",len(results),dict(Counter(r["decision"] for r in results)))
    print("Stops",dict(Counter(r["reason"] for r in results)))
    print("Detected altered evidence",sensitivity(source,frames,sites))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--auxiliary",type=Path,required=True,help="Complete auxiliary capture and audit")
    ap.add_argument("--out",type=Path,required=True,help="New output directory")
    ap.add_argument("--audit",type=Path,help="Existing reentry journals directory")
    opt = ap.parse_args()
    RUN["assert_frozen"]()
    folder = opt.auxiliary.resolve(strict=True)
    output = opt.out.resolve()
    output.mkdir(parents=True)
    inputs = selected(folder/"journals/contracts","input","")
    capture = opt.audit or output/"journals"
    if not opt.audit:
        execute(inputs,capture)
    audit(folder,inputs,capture,output)
    RUN["assert_frozen"]()
