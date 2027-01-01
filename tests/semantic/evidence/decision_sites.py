"""Reconcile every predicted and observed refusal, including open alternatives."""
from collections import Counter
from pathlib import Path
import sys

from assurance import unique
from journals import by_id,tsv

LABELS={"ledger":"ledger","assets":"asset","contracts":"contract","receivers":"receiver"}


def site(k,f,observed,domain,detail,refusal):
    assert detail["observed"]==observed["actual"]
    if "path" in detail:
        assert detail["path"]==f["path"]
    if "prior_comparison" in detail and refusal:
        assert detail["prior_comparison"]==refusal["comparison"]
    if domain=="ledger":
        assert detail["prediction"]==f["decision"] and detail["anchor"] in f["path"]
        assert detail["judgment"]==observed["status"]
        return detail["boundary"],detail["condition"],detail["phase"],"-",detail["detail"]
    if domain=="assets":
        assert detail["primary_status"]==observed["status"] and detail["expected"]==f["decision"]
        return detail["scope"],detail["stop"],detail["role"],"-",detail["qualification"]
    assert domain in ("contracts","receivers")
    assert detail["decision"]==f["decision"] and detail["status"]==observed["status"]
    assert detail["sha256"]==observed["line_sha256"]
    return (detail["comparison"],detail["expected_cause"],detail["expected_site"],
            detail.get("expected_op","-"),detail.get("observed_location",detail["observed_chain"]))


def audit(checks,out):
    f=by_id("catalog/cases")
    primary=unique(checks/"results.tsv")
    scopes=unique(checks/"assurance.tsv")
    signed=unique(checks/"refusals.tsv")
    domains={k:unique(checks/(v+"-stops.tsv")) for k,v in LABELS.items()}
    planned={k for k,r in f.items() if r["decision"] in ("ABORT","REJECT")}
    observed={k for k,r in primary.items() if r["actual"] in ("ABORT","REJECT")}
    assert observed==signed.keys()
    assert planned-observed=={"DIA-019"} and observed-planned=={"INS-032"}
    assert len(observed)==len(planned)==2208
    all_sites=[]
    for k in f:
        if k not in planned and k not in observed:
            continue
        obs=primary[k]
        domain=scopes[k]["domain"]
        r=signed.get(k)
        if r:
            assert r["sha256"]==obs["line_sha256"] and r["status"]==obs["status"]
            assert r["decision"]==obs["actual"] and r["focal"]==obs["focal"]
        else:
            assert obs["actual"]=="UNBOUND" and obs["status"]=="INCOMPLETE"
        try:
            d=domains[domain][k]
            approach,cause,stage,op,detail=site(k,f[k],obs,domain,d,r)
            if k=="IR-015":
                assert approach==r["comparison"]=="DIFFERENT"
            if k in {"INS-032","DIA-019"}:
                assert obs["status"]=="INCOMPLETE"
            if obs["status"]=="BLOCKED":
                assert approach=="SEEDED_MATCH"
            if obs["actual"]=="ABORT":
                assert f[k]["reach"]=="LOCAL"
            assert cause and cause!="-"
        except Exception as exc:
            raise ValueError(k) from exc
        r=r or {}
        all_sites.append(dict(id=k,rule=f[k]["rule"],basis=f[k]["basis"],reach=f[k]["reach"],
             prediction=f[k]["decision"],observed=obs["actual"],status=obs["status"],
             evidence=obs["evidence"],method=approach,condition=cause,site=stage,operation=op,
             path=f[k]["path"],detail=detail,last_tx=r.get("tx","-"),
             unattempted=r.get("unattempted","-"),code=r.get("code","-"),
             returned=r.get("returned","-"),chain=r.get("frames","-"),
             literal=r.get("comparison","-"),review=LABELS[domain]+"-stops.tsv"))
    assert len(all_sites)==2209
    tsv(out,all_sites)
    for field in ("status","method","literal"):
        print(field,dict(Counter(r[field] for r in all_sites)))
    print("Unbound",planned-observed,"observed under open policy",observed-planned)


if __name__=="__main__":
    audit(*map(Path,sys.argv[1:]))

