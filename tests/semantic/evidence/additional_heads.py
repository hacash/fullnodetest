"""Join extended redb reports to their original signed blocks in source order."""

from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path

from journals import by_id, contents, journal, tsv

KEYS = "source line id ordinal hash decision head_height snapshot generation rows receipts".split()


def digest(path):
    v=sha256()
    with path.open("rb") as f:
        for raw in iter(lambda: f.read(1<<20),b""):
            v.update(raw)
    return v.hexdigest()


def expected(name, line, k, index, b):
    assert b["outcome"] in {"ACCEPT","REJECT"}
    accept=b["outcome"]=="ACCEPT"
    publication=b["publication"]
    assert "wire" in b and "opening" in publication
    count=publication["rows_after" if accept else "rows_before"]
    assert publication["rows_before"]==len(publication["opening"])
    if accept:
        assert publication["status"]=="COMMIT_REOPEN"
    else:
        assert publication["status"]=="UNCHANGED"
        assert publication["before"]==publication["after"]
        assert "changes" not in b and "receipts" not in b
    values=[name,line,k,index,b["hash"],b["outcome"],b["height"]-int(not accept),
            b["child" if accept else "parent"],1+int(accept),count,int("receipts" in b)]
    return ("\t".join(map(str,values))+"\n").encode(), count


def verify(item):
    spec,metas,paths=item
    assert digest(spec.path)==spec.digest
    cases=by_id("catalog/cases") if spec.mode=="additional" else {}
    counts=Counter()
    parts=[0]*len(metas)
    h=sha256()
    with ExitStack() as stack:
        heads=[stack.enter_context(contents(path)) for path in paths]
        for f in heads:
            assert next(f)==("\t".join(KEYS)+"\n").encode()
        for line,r,raw in journal(spec.path):
            part=(line-1)%len(metas)
            k=r["id"]
            if k in cases:
                continue
            counts["records"]+=1
            for i,b in enumerate(r["blocks"]):
                if "stage" in b:
                    assert b["outcome"]=="REJECT"
                    counts["admission"]+=1
                    continue
                want,size=expected(spec.path.name,line,k,i,b)
                actual=next(heads[part],None)
                assert actual==want, (spec.name,part,line,k,i,want,actual)
                h.update(actual)
                parts[part]+=1
                counts["candidates"]+=1
                counts[b["outcome"]]+=1
                counts["rows"]+=size
                counts["receipts"]+=int("receipts" in b)
        for part,fd in enumerate(heads):
            assert next(fd,None) is None and parts[part]==metas[part]["attempts"]
    assert counts["candidates"]==spec.attempts
    assert counts["admission"]==spec.admission
    if spec.accepted>=0:
        assert counts["ACCEPT"]==spec.accepted
    if spec.refused>=0:
        assert counts["REJECT"]==spec.refused
    result=dict(source=spec.name,selection=spec.mode,parts=len(metas))
    for field in ("records","admission","candidates","ACCEPT","REJECT","rows","receipts"):
        result[field]=counts[field]
    result.update(source_sha256=spec.digest,ordered_heads_sha256=h.hexdigest())
    print("verified",spec.name,counts["candidates"],flush=True)
    return result


def check(targets,captures,out,parallel,info):
    jobs=[]
    meta=[]
    pins=set()
    for s in targets:
        items,paths=[],[]
        for i in range(s.parts):
            label=s.part(i)
            path=captures/"streams"/(label+".tsv.zst")
            m=json.loads((captures/"streams"/(label+".json")).read_text())
            assert all(m[k]==v for k,v in info(s,i).items())
            assert m["heads_sha256"]==digest(path)
            logfile=captures/"streams"/(label+".log")
            assert "test result: ok. 1 passed" in logfile.read_text()
            pins.add(m["executable_sha256"])
            items.append(m)
            paths.append(path)
            meta.append(m)
        jobs.append((s,items,paths))
    assert len(pins)==1
    assert {f for _,_,paths in jobs for f in paths}==set((captures/"streams").rglob("*.tsv.zst"))
    jobs.sort(key=lambda item:-item[0].attempts)
    with ProcessPoolExecutor(max_workers=parallel) as pool:
        reports=list(pool.map(verify,jobs))
    tsv(out/"additional-parts.tsv",meta)
    tsv(out/"additional-heads.tsv",sorted(reports,key=lambda r:r["source"]))
    print("Additional redb",len(reports),"streams",len(meta),"parts",
          {k:sum(r[k] for r in reports) for k in ("candidates","ACCEPT","REJECT","rows","receipts")})

