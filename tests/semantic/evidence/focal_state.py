"""Reconstruct published state images with explicit operations and presence bits."""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import sys

from assurance import rows, unique
from case_files import select
from journals import contracts, model_blocks, tsv
from witnesses import table

FIELDS="key operation before_present before after_present after".split()


def states(packet):
    pub=packet["publication"]
    if "opening" not in pub:
        return None
    original=dict(pub["opening"])
    assert len(original)==len(pub["opening"])==pub["rows_before"]
    assert contracts.state_digest(original)==pub["before"]
    final=original.copy()
    seen=set()
    for key,old,new in packet.get("changes",()):
        assert packet["outcome"]=="ACCEPT" and key not in seen
        assert old==original.get(key)
        seen.add(key)
        if new is None:
            # The executor can explicitly remove a key that is absent
            # in both images. Keep that operation in the review table.
            final.pop(key,None)
        else:
            final[key]=new
    if packet["outcome"]=="ACCEPT":
        assert len(final)==pub["rows_after"]
    else:
        assert original==final and "receipts" not in packet
    assert contracts.state_digest(final)==pub["after"]
    return [dict(key=key,operation=("KEEP" if key not in seen else "PUT" if key in final else "DELETE"),
                 before_present=int(key in original),before=original.get(key,""),
                 after_present=int(key in final),after=final.get(key,""))
            for key in sorted(original.keys()|final.keys()|seen)]


def focal(result,history,binding):
    coordinate=result["focal"]
    if coordinate=="-":
        return "no focal block",None
    if coordinate.startswith("model"):
        packet=model_blocks(history)[int(coordinate[5:])]
        role="separate parameter or host model"
    else:
        packet=history["blocks"][int(coordinate)]
        role="primary"
    assert packet.get("hash","-")==result["block_hash"]
    assert packet["outcome"]==("REJECT" if result["actual"]=="ABORT" else result["actual"])
    assert packet["publication"]["before"]==result["before"]
    assert packet["publication"]["after"]==result["after"]
    if binding:
        assert result["id"] in {"PAY-048","PAY-049"}
        other=binding["blocks"][0]
        for field in ("parent","hash","outcome","height"):
            assert packet[field]==other[field]
        for field in ("before","after"):
            assert other["publication"][field]==packet["publication"][field]
        packet=other
        role="full opening for the sampled payment"
    return role,packet


def effect(v):
    if v["operation"]=="KEEP":
        assert v["before_present"]==v["after_present"]==1
        assert v["before"]==v["after"]
        return "keep"
    if v["operation"]=="DELETE":
        assert v["after_present"]==0
        return "remove" if v["before_present"] else "absent_delete"
    assert v["operation"]=="PUT" and v["after_present"]==1
    if not v["before_present"]:
        return "create"
    return "replace" if v["before"]!=v["after"] else "equal_put"


def check_altered(packet):
    n=0
    for end in ("before","after"):
        altered=dict(packet)
        altered["publication"]=dict(packet["publication"])
        old=altered["publication"][end]
        altered["publication"][end]=("1" if old.startswith("0") else "0")+old[1:]
        try:
            states(altered)
        except AssertionError:
            n+=1
        else:
            raise AssertionError(f"missed changed {end} digest")
    return n


def summarize(k,result,role,packet,emit):
    summary=dict(id=k,observed=result["actual"],status=result["status"],
                 evidence=result["evidence"],source=role,ordinal=result["focal"])
    image=states(packet) if packet else None
    counts=Counter()
    if image is not None:
        stamp=sha256()
        for item in image:
            row=[item[f] for f in FIELDS]
            emit(k,*row)
            stamp.update(("\t".join(map(str,row))+"\n").encode())
            counts[effect(item)]+=1
        pub=packet["publication"]
        delta=counts["create"]-counts["remove"]
        assert pub["rows_before"]+delta == pub.get("rows_after",pub["rows_before"])
        assert sum(counts.values())-counts["keep"]==len(packet.get("changes",()))
        if packet["outcome"]=="REJECT":
            assert counts["keep"]==len(image)
        summary["rows_before"]=pub["rows_before"]
        summary["rows_after"]=pub.get("rows_after",pub["rows_before"])
        summary["effects_sha256"]=stamp.hexdigest()
    else:
        assert packet is None or "stage" in packet
        summary.update(rows_before="-",rows_after="-",effects_sha256="-")
    for field in ("create","replace","remove","equal_put","absent_delete","keep"):
        summary[field]=counts[field] if image is not None else "-"
    summary.update(before=result["before"],after=result["after"])
    return summary


def audit(journals,checks,out):
    primary=unique(checks/"results.tsv")
    pending=[]
    for r in rows(checks/"case-files.tsv"):
        if r["role"] in ("primary","opening"):
            pending.append(tuple(r[field] for field in ("id","role","journal","line","record","sha256")))
    bindings={}
    summary={}
    changed=0
    with table(checks,"focal-state",["id",*FIELDS]) as emit:
        for k,role,_,_,item,_,_ in select(journals,pending):
            if role=="opening":
                assert k not in bindings
                bindings[k]=item
                continue
            try:
                assert k not in summary
                origin,packet=focal(primary[k],item,bindings.pop(k,None))
                summary[k]=summarize(k,primary[k],origin,packet,emit)
                if summary[k]["rows_before"]!="-":
                    changed+=check_altered(packet)
            except Exception as exc:
                raise ValueError(k) from exc
    assert summary.keys()==primary.keys() and not bindings
    tsv(out,[summary[k] for k in primary])
    images=[r for r in summary.values() if r["rows_before"]!="-"]
    assert len(images)==5197 and changed==2*len(images)
    print("Focal images",len(images),"alternates",len(primary)-len(images),
          "changed digests rejected",changed)
    for field in ("create","replace","remove","equal_put","absent_delete","keep"):
        print(field,sum(r[field] for r in images),"in",sum(r[field]>0 for r in images),"cases")
    print("Before",sum(r["rows_before"] for r in images),"after",sum(r["rows_after"] for r in images))


if __name__=="__main__":
    audit(*map(Path,sys.argv[1:]))

