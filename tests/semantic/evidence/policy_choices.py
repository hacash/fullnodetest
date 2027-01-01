"""Match all D01, D02 and D09 alternatives to both their hypotheses and packets.

Only the ordinary candidate describes production behavior. A control with
extra explicit charges approximates a different rule on the same parent.
The observations cannot select the normative policy.
"""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
import re
import sys

from assurance import rows
from journals import by_id, journal, source, tsv
from ledger_cases import ROLES

SERIES = {"D01":"ledger", "D02":"assets", "D09":"contracts"}
OPEN = {"AST-029":("D01","ACCEPT"), "TX-060":("D01","ACCEPT"),
        "INS-032":("D02","REJECT"), "IR-036":("D09","ACCEPT")}
ISSUE = {"D01":"RIGHT","D02":"LEFT","D09":"LEFT"}
A = "00b1086eaba22fd2e9483863dee0df936aa1b117fb"
B = "001f34315ab72dbe492285cd3f7fb2fd3e724934b2"
TITLE = "0d"+"TWWWWW".encode().hex()


def decision(yes):
    return "ACCEPT" if yes else "REJECT"


def verdict(block, expected, gas=None):
    assert block["outcome"]==expected
    pub=block["publication"]
    if expected=="REJECT":
        assert pub["status"]=="UNCHANGED" and pub["before"]==pub["after"]
        assert block["error"] and all(k not in block for k in ("receipts","changes","gas"))
    else:
        assert pub["status"]=="COMMIT_REOPEN" and pub["before"]!=pub["after"]
        assert block["changes"] and block["receipts"]
        if gas is not None:
            assert block["gas"]==[[0,0],[gas,gas]]
        markers=[v for k,old,v in block["changes"] if k.startswith("0a") and len(k)==66]
        assert markers==[block["height"].to_bytes(5,"big").hex()]
    return pub["after"]


def actions(block,kind,count,sigs,tier):
    # Fixed 89-byte block header and 42-byte prelude for these fixtures.
    raw=bytes.fromhex(block["wire"])
    assert int.from_bytes(raw[75:79],"big")==2
    tx=raw[131:]
    assert tx[0]==kind and tx[-2:]==bytes([tier,0])
    n=180-131 if tx[6]==22 else 158-131
    assert tx[n+3:n+5]==count.to_bytes(2,"big")
    end=len(tx)-97*sigs-4
    assert tx[end:end+2]==sigs.to_bytes(2,"big")
    return tx[n+5:end].hex()


def empty(row,record):
    idx=int(row["id"][-3:])-1
    leaf=["","T","P1","T,P1"][idx%4]
    guard,transfer="T" in leaf,"P1" in leaf
    shape=idx//4
    value="S00["+leaf+"]"
    assert row["input"]==[value,"S11["+value+"]","S00["+value+"]"][shape]
    left=decision(transfer)
    right=decision(transfer or not guard)
    x,*child=record["blocks"]
    h=900000
    assert x["height"]==h
    window="0412"+h.to_bytes(5,"big").hex()*2
    one="0001"+ROLES["B"]+"f80101"
    inner="00190000"+bytes([guard+transfer]).hex()+window*guard+one*transfer
    assert actions(x,3,1,1,72)==["","0019010101","0019000001"][shape]+inner
    gas=40*int(shape==1 and right=="ACCEPT")
    head=verdict(x,right,gas)
    if right=="ACCEPT":
        follow,=child
        assert follow["height"]==h+1 and follow["publication"]["before"]==head
        verdict(follow,"ACCEPT",240)
        assert not any(k=="0b"+ROLES["B"] for k,_,_ in x["changes"])
    else:
        assert not child and "all GUARD" in x["error"]
    return left,right,left!=right,False,0,None,f"topology {shape}, paid {gas}"


def title(owner,height,data):
    return "01"+owner+height.to_bytes(5,"big").hex()+"010102"+data.encode().hex()


def edit_state(block,old,new):
    assert [(a,b) for key,a,b in block["changes"] if key==TITLE]==[(old,new)]


def inscription(row,record):
    order,q,width = re.fullmatch(r"(E|E T|T E) with q=(\d+), bytes (\d+)\+2",row["input"]).groups()
    q,width=int(q),int(width)
    assert width==(q.bit_length()+7)//8
    left,right=decision(width+2<=4),decision(width<=4)
    x,*others=record["blocks"]
    h=1000000
    assert x["height"]==h
    amount=bytes([246,width]).hex()+q.to_bytes(width,"big").hex()
    edit="0022"+TITLE[2:]+"00"+amount+"01026f6b"
    move="0005"+TITLE[2:]+B
    seq={"E":edit,"T":move}
    assert actions(x,2,len(order.split()),1+(order=="T E"),0)=="".join(seq[a] for a in order.split())
    origin=title(A,h-200,"x0")
    head=verdict(x,left,0)
    final=others.pop()
    if left=="ACCEPT":
        holder=A if order=="E" else B
        retained=title(holder,h,"ok")
        edit_state(x,origin,retained)
        assert [b["height"] for b in others]==[h+1,h+199]
        for b in others:
            assert b["publication"]["before"]==head
            verdict(b,"REJECT")
            assert "cooldown" in b["error"]
        ready=h+200
    else:
        assert "amount size" in x["error"]
        assert len(others)=={"E":0,"E T":1,"T E":2}[order]
        assert all(b["publication"]["before"]==head and b["height"]==h for b in others)
        if order!="E":
            verdict(others[0],"REJECT")
            failure="amount size" if order=="E T" else "diamond"
            assert failure in others[0]["error"].lower()
        if order=="T E":
            verdict(others[1],"ACCEPT",0)
            edit_state(others[1],origin,title(B,h-200,"x0"))
        holder,retained,ready=A,origin,h+1
    assert final["publication"]["before"]==head and final["height"]==ready
    verdict(final,"ACCEPT",0)
    edit_state(final,retained,title(holder,ready,"nx"))
    return left,right,left!=right,False,0,None,f"{width+2} bytes, next edit {ready}"



def reservation_side(row,record,caps,resource,declared):
    side="right" if declared else "left"
    block=record["blocks"][1+int(declared)]
    pad=6100-(36+3*8)-resource
    def burn(n):
        return "002c000000000004fd"+n.to_bytes(2,"big").hex()+"ef"
    calls=[burn(pad)]
    left=resource
    work=0
    count=0
    extra=0
    for i,cap in enumerate(caps):
        calls.append("002c00000001001aee1401"+(cap-13).to_bytes(4,"big").hex()+"2211"+"00"*17)
        if declared and cap==17:
            calls.append(burn(1))
        reserve=19+(cap==17)
        completed=left>=reserve
        if i==2:
            third=left
        else:
            assert completed
        debit=(reserve if declared else 19) if completed else 0
        label="MODEL declared" if declared else "actual"
        prefix=f"{label} call={i+1} cap={cap} available={left} reserve={reserve} result="
        detail=record["notes"][i+3*int(declared)]
        if completed:
            assert detail==prefix+f"Ok({[0]*16}) cycles=196 actual=19 debit={debit}"
            count+=1
            work+=(196+55)//56
            extra+=int(declared and cap==17)
            left-=debit
        else:
            assert detail==prefix+"Err(OutOfResource) cycles=0 actual=0 debit=0"
    paid=resource-left
    assert row[side+"_detail"]==f"Third has {third}r. Completed {count}, local {work}c and {paid}r"
    # Compute overhead for initial padding, entry and prefix for all three
    # calls, tails for completed calls, and only reached extra instructions.
    c=50*(1+extra)+3*(48+42)+3*count+work
    r=pad+36+3*8+paid
    assert actions(block,3,len(calls),1,99)=="".join(calls)
    assert block["height"]==900000
    report=[line for line in record["notes"] if line.startswith("h900000 tx1 ")][int(declared)]
    assert f" gas=[{c}, {r}, 0, 0] " in report
    expected=decision(count==3)
    verdict(block,expected,c+r)
    if expected=="REJECT":
        assert "OutOfGas(401): calc resource budget exhausted" in block["error"]
    else:
        assert report.endswith("error=None")
    return expected,paid,f"third {third}, work {work}/{paid}, extra {extra}"


def reservations(row,record):
    data=re.fullmatch(r"caps \((1[67]), (1[67]), (1[67])\), R=(\d+), third needs (\d+)r",
                      row["input"])
    values=list(map(int,data.groups()))
    caps,resource=values[:3],values[3]
    assert values[-1]==19+(caps[2]==17)
    base,x,y=record["blocks"]
    start=verdict(base,"ACCEPT")
    assert x["publication"]["before"]==start==y["publication"]["before"]
    assert x["parent"]==y["parent"]
    actual,one,description=reservation_side(row,record,caps,resource,False)
    control,two,alternate=reservation_side(row,record,caps,resource,True)
    return actual,control,actual!=control,one!=two,1,2,description+" / "+alternate


def evaluate(row,record):
    assert record["id"]==row["id"]
    handler={"D01":empty,"D02":inscription,"D09":reservations}[row["issue"]]
    a,b,split,cost,i,j,note=handler(row,record)
    assert (a,b)==(row["left_decision"],row["right_decision"])
    assert row["distinction"]==("admission" if split else "charge" if cost else "control")
    candidate=record["blocks"][i]
    other=record["blocks"][j] if j is not None else None
    side=ISSUE[row["issue"]]
    assert candidate["outcome"]==(a if side=="LEFT" else b)
    if other:
        assert other["outcome"]==b
    return dict(id=row["id"],issue=row["issue"],reach=row["reach"],input=row["input"],
                distinction=row["distinction"],left=row["left"],right=row["right"],
                left_decision=a,right_decision=b,observed=candidate["outcome"],
                consistent_side=side if split or cost else "BOTH",ordinal=i,
                block=candidate["hash"],before=candidate["publication"]["before"],
                after=candidate["publication"]["after"],
                control=other["outcome"] if other else "-",
                instrumented_hash=other["hash"] if other else "-",
                detail=note,policy="OPEN")


def audit(journals,checks,out):
    table=by_id("review/alternatives")
    assert len(table)==len(set((r["issue"],r["input"]) for r in table.values()))==73
    primary={r["id"]:r for r in rows(checks/"results.tsv") if r["basis"]=="OPEN"}
    assert primary.keys()==OPEN.keys()
    for k,(_,decision_) in OPEN.items():
        assert primary[k]["status"]=="INCOMPLETE" and primary[k]["actual"]==decision_
    evidence={}
    changed=Counter()
    for issue,name in SERIES.items():
        path=source(journals,"semantic_"+name)
        only={k for k,row in table.items() if row["issue"]==issue}
        for n,record,raw in journal(path,only):
            k=record["id"]
            assert k in only and k not in evidence
            try:
                item=evaluate(table[k],record)
                evidence[k]=dict(**item,source=path.name,line=n,
                                 line_sha256=sha256(raw).hexdigest(),candidates=len(record["blocks"]))
                for alteration in ("wire","decision","publish","side"):
                    trial=deepcopy(record)
                    block=trial["blocks"][item["ordinal"]]
                    if alteration=="wire":
                        offset={"D01":163,"D02":163,"D09":185}[issue]*2
                        packet=block["wire"]
                        block["wire"]=packet[:offset]+"ff"+packet[offset+2:]
                    elif alteration=="decision":
                        block["outcome"]=decision(block["outcome"]!="ACCEPT")
                    elif alteration=="publish":
                        p=block["publication"]
                        p["after"]=("0"*64 if block["outcome"]=="REJECT" else p["before"])
                    elif issue=="D09":
                        trial["notes"][3]+=" changed"
                    elif issue=="D01":
                        if item["observed"]=="REJECT":
                            block["error"]="other failure"
                        else:
                            trial["blocks"][-1]["height"]+=1
                    else:
                        trial["blocks"][-1]["height"]+=1
                    try:
                        evaluate(table[k],trial)
                    except AssertionError:
                        changed[alteration]+=1
                    else:
                        raise ValueError(f"{k} insensitive to {alteration}")
            except Exception as exc:
                raise ValueError(k) from exc
    assert evidence.keys()==table.keys()
    tsv(out,[evidence[k] for k in table])
    print("Alternatives",len(evidence),"signed attempts",sum(x["candidates"] for x in evidence.values()))
    for issue in SERIES:
        records=[r for r in evidence.values() if r["issue"]==issue]
        print(issue,"distinctions",dict(Counter(r["distinction"] for r in records)),
              "production",dict(Counter(r["observed"] for r in records)))
    print("Rejected alterations",sum(changed.values()),dict(changed))


if __name__=="__main__":
    audit(*map(Path,sys.argv[1:]))

