#!/usr/bin/env python3
"""Extract a primary case, its signed probes and its measured state into a new folder."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"tests/semantic/evidence"))
from assurance import groups, reviews, rows, unique
from case_files import select
from journals import by_id, tsv
from focal_state import FIELDS, effect, focal, states
from policy_choices import OPEN

RUN=runpy.run_path(str(ROOT/"scripts/verify-semantic.py"))


def write_focal(dest,result,history,binding,summary):
    role,packet=focal(result,history,binding)
    assert role==summary["source"] and result["focal"]==summary["ordinal"]
    if packet is None:
        assert summary["rows_before"]==summary["rows_after"]==summary["effects_sha256"]=="-"
        return {"source":role}
    coordinate=result["focal"]
    meta={"source":role,"ordinal":coordinate}
    for name,key in (("block.bin","wire"),("receipts.bin","receipts")):
        if key in packet:
            raw=bytes.fromhex(packet[key])
            (dest/name).write_bytes(raw)
            meta[name]={"bytes":len(raw),"sha256":sha256(raw).hexdigest()}
    data=states(packet)
    assert (data is None)==(summary["effects_sha256"]=="-")
    if data:
        assert result["before"]==summary["before"] and result["after"]==summary["after"]
        counts=Counter(map(effect,data))
        for name in ("create","replace","remove","equal_put","absent_delete","keep"):
            assert counts[name]==int(summary[name])
        stamp=sha256()
        for item in data:
            stamp.update(("\t".join(str(item[f]) for f in FIELDS)+"\n").encode())
        assert stamp.hexdigest()==summary["effects_sha256"]
        tsv(dest/"state.tsv",data)
        meta["keys"]=dict(Counter(v["operation"] for v in data))
        meta["state.tsv"]={"sha256":sha256((dest/"state.tsv").read_bytes()).hexdigest()}
    return meta


def extract(root,requested,out):
    checks=root/"checks"
    journals=root/"journals"
    frozen=by_id("catalog/cases")
    results=unique(checks/"results.tsv")
    scopes=unique(checks/"assurance.tsv")
    refusals=unique(checks/"refusals.tsv")
    sites=unique(checks/"decision-sites.tsv")
    domain={k:v for k,v in reviews(checks) if k in requested}
    claims=unique(checks/"claims.tsv")
    costs=unique(checks/"cost-terms.tsv")
    attempts=unique(checks/"attempt-costs.tsv")
    paths=unique(checks/"path-checks.tsv")
    state=unique(checks/"state-effects.tsv")
    extras=groups(checks/"supplements.tsv","case_id")
    policies=groups(checks/"policy-choices.tsv","issue")
    if not requested<=frozen.keys():
        raise SystemExit("Unknown primary ID "+str(sorted(requested-frozen.keys())))
    queries=[]
    for r in rows(checks/"case-files.tsv"):
        if r["id"] in requested:
            queries.append(tuple(r[k] for k in ("id","role","journal","line","record","sha256")))
    assert {t[0] for t in queries}==requested
    out.mkdir(parents=True,exist_ok=False)
    evidence={}
    for k in sorted(requested):
        (out/k).mkdir()
        assert sha256("\t".join(frozen[k].values()).encode()).hexdigest()==scopes[k]["row_sha256"]
        owner,table,line,reading=domain[k]
        assert owner==scopes[k]["domain"] and table==scopes[k]["review"]
        assert line==int(scopes[k]["review_line"])
        assert frozen[k]["cost"]==costs[k]["cost"]
        assert results[k]["status"]==claims[k]["status"]==scopes[k]["status"]==costs[k]["status"]
        assert all(paths[k][a]==results[k][a] for a in ("status","before","after","evidence","stage"))
        assert paths[k]["verdict"]==results[k]["actual"]
        if paths[k]["header"]!="-":
            assert paths[k]["q_state"]==results[k]["after"]
            assert paths[k]["packet"]==results[k]["block_hash"]
        if k in sites:
            assert sites[k]["status"]==results[k]["status"]
        if k in refusals:
            assert refusals[k]["sha256"]==results[k]["line_sha256"]
        evidence[k]=dict(frozen=frozen[k],result=results[k],assurance=scopes[k],
                         domain_review=reading,claim=claims[k],refusal=refusals.get(k),
                         decision_site=sites.get(k),cost=costs[k],attempt=attempts.get(k),
                         state=state[k],execution_path=paths[k],supplements=extras[k],
                         alternatives=policies[OPEN[k][0]] if k in OPEN else [],histories=[])
    records={}
    for k,role,source,n,item,h,raw in select(journals,queries):
        histories=evidence[k]["histories"]
        name=f"{len(histories)+1:02d}-{role}.jsonl"
        (out/k/name).write_bytes(raw)
        histories.append(dict(role=role,path=name,journal=source,line=n,
                              id=item["id"],sha256=h,bytes=len(raw)))
        if role in {"primary","opening"}:
            assert (k,role) not in records
            records[k,role]=out/k/name
        if role=="primary":
            assert results[k]["line_sha256"]==h and int(results[k]["line"])==n
    for k in sorted(requested):
        obs=evidence[k]
        roles=Counter(v["role"] for v in obs["histories"])
        assert all(roles[a]==1 for a in ("primary","portfolio","frames","overlay"))
        # Load only one history at a time, even with --all.
        binding=records.get((k,"opening"))
        obs["focal"]=write_focal(out/k,results[k],json.loads(records[k,"primary"].read_bytes()),
                                 json.loads(binding.read_bytes()) if binding else None,obs["state"])
        if paths[k]["header"]!="-":
            assert paths[k]["receipt_sha256"]==obs["focal"].get("receipts.bin",{}).get("sha256","-")
        (out/k/"review.json").write_text(json.dumps(obs,indent=2,ensure_ascii=False)+"\n")
        print(k,results[k]["status"],results[k]["actual"],len(obs["histories"]),"histories",out/k)


if __name__=="__main__":
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root",required=True,type=Path,help="Campaign folder containing journals and checks")
    ap.add_argument("--out",required=True,type=Path,help="New local review directory")
    ap.add_argument("--all",action="store_true",help="Extract all frozen primary cases")
    ap.add_argument("ids",nargs="*",help="One or more frozen primary IDs")
    args=ap.parse_args()
    if not __debug__:
        ap.error("Python assertions must be enabled")
    if args.all==bool(args.ids):
        ap.error("Select one or more primary IDs or use --all")
    RUN["assert_frozen"]()
    chosen=set(by_id("catalog/cases")) if args.all else set(args.ids)
    extract(args.root.resolve(strict=True),chosen,args.out)

