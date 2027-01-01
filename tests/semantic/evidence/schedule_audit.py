"""Compare decision evidence and physical readbacks across two capture orders.

Run after reproduction.py has matched the raw journals and after auditing
both capture directories. The first root may be a sharded development run.
Metadata about source lines and links into schedules can move independently.
"""
import argparse
from collections import Counter
from hashlib import sha256
import io
import csv
import json
from pathlib import Path

from assurance import unique, rows
from journals import contents, tsv

SKIP = {
    "results":"line",
    "exceptions":"line",
    "refusals":"line",
    "claims":"trace",
    "assurance":"review_line witness_line frames_line portfolio_line hvm_line revision_lines numeric_line follow_up_lines",
    "supplements":"line",
    "policy-choices":"line",
    "case-files":"line",
    "portfolio":"line probe_line",
    "heads":"line",
    "path-checks":"original_line q_line e_line head_line",
    "controls":"sha256 checked_sha256",
}
REPORTS = ("results exceptions topics dimensions claims assurance policy-choices refusals "
           "tables sources supplements state-effects cost-terms case-files portfolio physical "
           "asset-stops ledger-stops contract-stops receiver-stops decision-sites attempt-costs path-checks").split()


def canonical(row):
    return json.dumps(row,separators=(",",":"),sort_keys=True,ensure_ascii=False)


def raw_digest(value):
    return sha256(value.encode("utf8")).hexdigest()


def summary(rows_):
    digest=sha256()
    for k,v in sorted(rows_.items()):
        digest.update(k.encode())
        digest.update(v.to_bytes(8,"big"))
    return digest.hexdigest()


def heads(root):
    with contents(root/"journals/physical/heads.tsv.zst") as stream:
        yield from csv.DictReader(io.TextIOWrapper(stream,encoding="utf8"),delimiter="\t")


def evidence(root,name):
    if name=="heads":
        yield from heads(root)
    elif name=="controls":
        yield from rows(root/"controls/checks/controls.tsv")
    else:
        yield from rows(root/"checks"/(name+".tsv"))


def projected(root,name,review,links,side):
    counts=Counter()
    adjusted=0
    seen=set()
    if name=="portfolio":
        probes={r["record"]:r for r in evidence(root,"case-files") if r["role"]=="portfolio"}
        assert probes.keys()==links.keys()
    for r in evidence(root,name):
        if name=="portfolio" or (name=="case-files" and r["role"]=="portfolio"):
            record="PORTFOLIO."+r["id"]
            link=links[record]
            assert record not in seen
            seen.add(record)
            packet=r if name=="case-files" else probes[record]
            assert packet["journal"]=="semantic_portfolio.jsonl.zst" and packet["record"]==record
            assert packet["bytes"]==link[side+"_bytes"]
            diff=review.get((packet["journal"],record))
            assert (diff["difference"] if diff else "IDENTICAL")==link["difference"]
            if diff:
                assert packet["line"]==diff[side+"_line"] and packet["sha256"]==diff[side+"_sha256"]
            if name=="portfolio":
                assert r["anchor"]==link["anchor"] and "semantic_"+r["source"]+".jsonl.zst"==link["source"]
                assert r["line"]==link[side+"_line"]
                assert r["probe_sha256"]==packet["sha256"] and r["probe_line"]==packet["line"]
                if diff:
                    r["probe_sha256"]=link[side+"_without_line"]
                    adjusted+=1
        for field in SKIP.get(name,"").split():
            assert field in r, (name,field)
            r.pop(field)
        if name=="case-files":
            key=r["journal"],r["record"]
            if key in review:
                diff=review[key]
                assert r["sha256"]==diff[side+"_sha256"]
                assert diff["difference"] in {"WRITE_ORDER","DELTA_ORDER","ENCODING","PORTFOLIO_LINE"}
                r["sha256"]="checked."+diff["difference"]
                if diff["difference"]=="PORTFOLIO_LINE":
                    assert r["role"]=="portfolio"
                    r["sha256"]=link[side+"_without_line"]
                    r["bytes"]=str(int(r["bytes"])-len(link[side+"_line"]))
                elif diff["difference"]=="ENCODING":
                    r.pop("bytes")
                adjusted+=1
        counts[canonical(r)]+=1
    if name in {"case-files","portfolio"}:
        assert seen==links.keys()
    return counts,adjusted


def verify(first,second,raw,out,controls):
    observed=unique(raw/"repeat.tsv",key="job")
    assert len(observed)==100 and all(int(r["DIFFERENT"])==0 for r in observed.values())
    review={}
    for d in rows(raw/"residuals.tsv"):
        key=d["job"],d["id"]
        assert key not in review and not d["difference"].startswith("DIFFERENT.")
        review[key]=d
    links=unique(raw/"portfolio-links.tsv",key="record")
    assert len(links)==5212
    for link in links.values():
        assert link["difference"] in {"IDENTICAL","PORTFOLIO_LINE"}
        assert (link["first_line"]==link["second_line"])==(link["difference"]=="IDENTICAL")
        assert link["first_anchor_sha256"]==link["second_anchor_sha256"]
        assert link["first_without_line"]==link["second_without_line"]
    tables=REPORTS+["heads"]
    if controls:
        measurements=unique(controls/"repeat.tsv",key="job")
        assert len(measurements)==21 and all(int(r["DIFFERENT"])==0 for r in measurements.values())
        tables.append("controls")
    result=[]
    conflicts=[]
    for name in tables:
        a,left=projected(first,name,review,links,"first")
        b,right=projected(second,name,review,links,"second")
        entry=dict(table=name,first_rows=a.total(),second_rows=b.total(),first_only=(a-b).total(),
                   second_only=(b-a).total(),first_adjusted=left,second_adjusted=right,
                   first_sha256=summary(a),second_sha256=summary(b),
                   schedule_fields=SKIP.get(name,"-"),verdict="SAME" if a==b else "DIFFERENT")
        result.append(entry)
        for item,count in (a-b).items():
            conflicts.append(dict(table=name,side="first",count=count,record=item))
        for item,count in (b-a).items():
            conflicts.append(dict(table=name,side="second",count=count,record=item))
        print(name,entry["verdict"],entry["first_rows"],entry["first_only"],entry["second_only"],flush=True)
    out.mkdir(exist_ok=True,parents=True)
    tsv(out/"reports.tsv",result)
    if conflicts:
        tsv(out/"differences.tsv",conflicts)
        return 1
    first_index=unique(first/"checks/results.tsv")
    second_index=unique(second/"checks/results.tsv")
    assert len(first_index)==5212 and first_index.keys()==second_index.keys()
    records=[]
    moved=Counter()
    for k,x in first_index.items():
        y=second_index[k]
        assert x["line_sha256"]==y["line_sha256"] and x["before"]==y["before"] and x["after"]==y["after"]
        moved[x["line"]!=y["line"]]+=1
        records.append(dict(id=k,journal=x["journal"],first_line=x["line"],second_line=y["line"],
                            focal=x["focal"],record_sha256=x["line_sha256"],
                            observed=x["actual"],status=x["status"],head=x["after"]))
    print("Primary records",len(records),"different source position",moved[True])
    tsv(out/"primary.tsv",records)
    return 0


if __name__=="__main__":
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("first",type=Path)
    ap.add_argument("second",type=Path)
    ap.add_argument("raw",type=Path,help="Output from the full journal comparison")
    ap.add_argument("output",type=Path)
    ap.add_argument("--controls",type=Path,help="Output from the controls comparison")
    args=ap.parse_args()
    raise SystemExit(verify(args.first,args.second,args.raw,args.output,args.controls))

