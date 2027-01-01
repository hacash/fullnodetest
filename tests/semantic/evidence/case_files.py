"""Bind the review indexes to the raw, signed histories by exact source line.

Keep the original bytes of an entire history. Siblings can share a header or
transaction identity while differing in authorization or attempted execution.
"""
from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
import sys

from assurance import groups, unique
from journals import by_id, contents, model_blocks, tsv
from policy_choices import OPEN


def requests(checks):
    base=unique(checks/"results.tsv")
    scopes=unique(checks/"assurance.tsv")
    portfolio=unique(checks/"portfolio.tsv")
    probes=unique(checks/"hvm-probes.tsv")
    revisions=groups(checks/"revision.tsv","primary")
    numeric=unique(checks/"revision-numeric.tsv","primary")
    additional=groups(checks/"supplements.tsv","case_id")
    controls=groups(checks/"policy-choices.tsv","issue")
    calls=unique(checks/"frames/cases.tsv")
    assert base.keys()==by_id("catalog/cases").keys()==scopes.keys()==portfolio.keys()
    assert base.keys()<=calls.keys()
    for k,result in base.items():
        scope=scopes[k]
        yield k,"primary",result["journal"],result["line"],k,result["line_sha256"]
        # Two PAY sweep samples also have a full opening in a separate file.
        if scope["portfolio_source"]=="bindings":
            assert k in ("PAY-048","PAY-049")
            yield k,"opening","semantic_bindings.jsonl.zst",portfolio[k]["line"],k,None
        yield k,"overlay","semantic_witnesses.jsonl.zst",scope["witness_line"],"WITNESS."+k,None
        assert calls[k]["line"]==scope["frames_line"]
        yield k,"frames","semantic_frames.jsonl.zst",scope["frames_line"],"FRAMES."+k,calls[k]["digest"]
        assert scope["portfolio_line"]==portfolio[k]["probe_line"]
        yield k,"portfolio","semantic_portfolio.jsonl.zst",scope["portfolio_line"],"PORTFOLIO."+k,portfolio[k]["probe_sha256"]
        if scope["hvm_line"]!="-":
            assert probes[k]["probe_line"]==scope["hvm_line"]
            yield k,"probe","semantic_hvm_probes.jsonl.zst",scope["hvm_line"],"PROBE."+k,probes[k]["probe_sha256"]
        for a in revisions.get(k,()):
            assert a["revision_line"] in scope["revision_lines"].split(",")
            yield k,"revision","semantic_revision.jsonl.zst",a["revision_line"],a["id"],a["revision_sha256"]
        if k in numeric:
            a=numeric[k]
            assert scope["numeric_line"]==a["numeric_line"]
            yield k,"numeric","semantic_revision_numeric.jsonl.zst",a["numeric_line"],a["id"],a["numeric_sha256"]
        if scope["follow_up_lines"]!="-":
            domain=scope["domain"]
            assert domain in ("ledger","assets","receivers")
            prefix="RNEXT." if domain=="receivers" else "NEXT."
            for n in scope["follow_up_lines"].split(","):
                yield k,"next","semantic_"+domain+"_next.jsonl.zst",n,prefix+k,None
        for a in additional.get(k,()):
            yield k,"supplement",a["journal"],a["line"],a["observation"],a["line_sha256"]
        if k in OPEN:
            for a in controls[OPEN[k][0]]:
                yield k,"policy",a["source"],a["line"],a["id"],a["line_sha256"]


def select(journals, queries):
    """Read once per source, even when many cases share a record."""
    import json
    wanted=defaultdict(lambda:defaultdict(set))
    for k,role,name,n,record,digest in queries:
        assert Path(name).name==name and name.endswith(".jsonl.zst")
        wanted[name][int(n)].add((k,role,record,digest))
    for name in sorted(wanted):
        pending=wanted[name]
        path=journals/name
        assert path.is_file() and not path.with_suffix("").is_fifo()
        with contents(path) as stream:
            for i,raw in enumerate(stream,1):
                if i not in pending:
                    continue
                assert raw.endswith(b"\n")
                h=sha256(raw).hexdigest()
                item=json.loads(raw)
                for k,role,record,pin in sorted(pending.pop(i)):
                    assert record==item["id"], (k,role,name,i,record,item["id"])
                    assert not pin or pin==h, (k,role,record,i)
                    yield k,role,name,i,item,h,raw
        assert not pending, (name,list(pending)[:3])


def audit(journals,checks,out):
    index=[]
    families=defaultdict(Counter)
    primary=unique(checks/"results.tsv")
    for k,role,file,n,item,h,raw in select(journals,requests(checks)):
        if role=="primary":
            result=primary[k]
            assert result["line_sha256"]==h
            if result["focal"]!="-" and result["stage"]=="execute":
                pos=result["focal"]
                packet=(model_blocks(item)[int(pos[5:])] if pos.startswith("model")
                        else item["blocks"][int(pos)])
                assert packet["hash"]==result["block_hash"]
                assert packet["publication"]["before"]==result["before"]
                assert packet["publication"]["after"]==result["after"]
        families[k][role]+=1
        index.append(dict(id=k,role=role,journal=file,line=n,record=item["id"],bytes=len(raw),
                          sha256=h,blocks=len(item["blocks"]),record_status=item["status"]))
    assert families.keys()==primary.keys()
    for k,counts in families.items():
        assert all(counts[role]==1 for role in ("primary","overlay","frames","portfolio")), k
    tsv(out,sorted(index,key=lambda a:(a["id"],a["role"],a["record"],a["line"])))
    print("Indexed cases",len(primary),"history links",len(index))
    print(dict(Counter(r["role"] for r in index)))


if __name__=="__main__":
    audit(*map(Path,sys.argv[1:]))

