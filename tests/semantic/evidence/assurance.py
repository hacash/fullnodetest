"""Bind each primary prediction to domain review and independent controls.

A probe on a substitute opening retains its original role even if both
decisions agree. Only a complete join in catalog order is accepted.
"""
import argparse
from collections import Counter, defaultdict
import csv
import hashlib
from pathlib import Path

from journals import by_id, tsv


def rows(path):
    with path.open(encoding="utf8", newline="") as f:
        yield from csv.DictReader(f, delimiter="\t")


def unique(path, key="id"):
    result = {}
    for item in rows(path):
        k = item[key]
        assert k not in result, (path, k)
        result[k] = item
    return result


def groups(path, key="id"):
    result = defaultdict(list)
    for r in rows(path):
        result[r[key]].append(r)
    return result


def digest(r):
    return hashlib.sha256("\t".join(r.values()).encode()).hexdigest()


def reviews(checks):
    for domain, path in [("assets", "assets/expectations"), ("ledger", "ledger-cases"),
                         ("receivers", "receiver-cases"), ("contracts", "contract-traces")]:
        for n, r in enumerate(rows(checks / (path + ".tsv")), 2):
            yield r["id"], (domain, path + ".tsv", n, r)


def assess(k, f, r, a, plan):
    domain, report, row, v = plan
    assert [f[t] for t in ("basis", "reach", "rule", "decision")] == [
        r[t] for t in ("basis", "reach", "rule", "expected")]
    assert [a[t] for t in ("status", "basis", "reach", "initial")] == [
        r[t] for t in ("status", "basis", "reach", "evidence")]
    for name in ("basis", "reach", "rule"):
        if name in v:
            assert v[name] == f[name], (k, name)
    if "row_sha256" in v:
        assert v["row_sha256"] == digest(f), k
    assert v.get("line", v.get("original_line")) == r["line"], k
    if domain == "contracts":
        assert v["record_status"] == r["status"] and v["original_sha256"] == r["line_sha256"]
        assert v["witness_line"] == a["trace"]
        if v["outcome"]:
            assert v["outcome"] == r["actual"] and v["block"] == r["focal"], k
        else:
            assert k in {"CODE-052", "IR-034", "IR-035"} and r["evidence"] == "VM_DRAFT"
        return v["fields"], v["next_candidate"] or "-", v["limits"] or "-"
    if domain == "receivers":
        assert v["decision"] == r["actual"]
        if k != "HOOK-037":
            assert v["positions"].split(",")[-1] == r["focal"]
        return v["checks"], v["next_evidence"], v["failure"]
    assert v["actual"] == r["actual"] and v["record_sha256"] == r["line_sha256"], k
    if domain == "ledger":
        assert v["witness_line"] == a["trace"]
        return v["scope"], v["controls"], v["cause"]
    return v["scope"], v["continuation"], v["cause"]


def audit(indices, checks):
    cases = by_id("catalog/cases")
    main, claims = (unique(indices / (p + ".tsv")) for p in ("results", "claims"))
    portfolio = unique(checks / "portfolio.tsv")
    traces = unique(checks / "frames/cases.tsv")
    limits = {name: unique(checks / (name+"-scope.tsv"))
              for name in ("assets", "contracts", "receivers")}
    item_list = list(reviews(checks))
    reports = dict(item_list)
    assert len(item_list) == len(reports) == 5212
    assert list(main) == list(claims) == list(cases)
    assert reports.keys() == cases.keys() == portfolio.keys()
    assert cases.keys() <= traces.keys()
    assert sum(map(len, limits.values())) == len(cases)
    hvm = unique(checks / "hvm-probes.tsv")
    revisions = groups(checks / "revision.tsv", "primary")
    numeric = unique(checks / "revision-numeric.tsv", "primary")
    later = {t: groups(checks / (t+"-next.tsv")) for t in ("ledger", "assets", "receivers")}
    for index in [hvm, numeric, revisions, *later.values()]:
        assert index.keys() <= cases.keys()
    for n, (k, frozen) in enumerate(cases.items(), 2):
        r, a, p = main[k], claims[k], portfolio[k]
        domain, report, line, _ = reports[k]
        qualification = "assets" if domain == "ledger" else domain
        window = limits[qualification][k]
        assert window["reach"] == r["reach"] and window["scope"] and window["reason"]
        if qualification == "contracts":
            assert window["source_sha256"] == r["line_sha256"] and window["status"] == r["status"]
        elif qualification == "assets":
            assert window["row_sha256"] == digest(frozen) and window["record_status"] == r["status"]
        else:
            assert window["line"] == r["line"]
        trace = traces[k]
        if k in {"PAY-048", "PAY-049"}:
            assert trace["source"] == "semantic_bindings.jsonl.zst"
            assert trace["source_line"] == p["line"]
        else:
            assert trace["source"] == r["journal"] and trace["source_line"] == r["line"]
        assert n == int(a["catalog_line"])
        fields, continuation, note = assess(k, frozen, r, a, reports[k])
        assert p["positive"] == p["negative"] and int(p["positive"]) >= 1
        if p["role"] == "focal":
            assert p["ordinal"] == r["focal"]
            if k == "DIA-032":
                assert p["decision"] == "REJECT" and r["actual"] == "ABORT"
            else:
                assert p["decision"] == r["actual"]
            if p["source"] == "bindings":
                assert k in {"PAY-048", "PAY-049"}
            else:
                assert p["line"] == r["line"] and p["source"] == domain
        else:
            assert p["role"] in {"healthy_control", "signed_control"}
        probes, edits, numbers = hvm.get(k), revisions[k], numeric.get(k)
        for e in edits + [x for x in (probes, numbers) if x]:
            assert e["source_line"] == r["line"] and e["source_sha256"] == r["line_sha256"], k
        follow = later[domain][k] if domain in later else []
        for e in follow:
            if domain == "receivers":
                assert e["source_line"] == r["line"] and e["decision"] == r["actual"], k
            else:
                assert e["primary_line"] == r["line"] and e["primary_sha256"] == r["line_sha256"], k
        yield dict(id=k, catalog_line=n, row_sha256=digest(frozen), status=r["status"],
                   basis=frozen["basis"], reach=frozen["reach"], interpretation=a["interpretation"],
                   observed=r["actual"], domain=domain, review=report, review_line=line,
                   scope=fields, initial=r["evidence"], supplements=a["supplements"],
                   witness_line=a["trace"], frames_line=trace["line"], frames=trace["prepare"],
                   yields=trace["yield"], resumed=trace["resumed"], interrupted=trace["interrupted"],
                   host_calls=trace["handler"], stopped_hosts=trace["stopped_host"],
                   meter=trace["meter"], meter_vectors=trace["vectors"],
                   portfolio_source=p["source"], portfolio_anchor=p["anchor"],
                   portfolio_role=p["role"], portfolio_line=p["probe_line"], accounts=p["accounts"],
                   quantities=p["quantities"], sibling_pairs=p["positive"],
                   hvm_line=probes["probe_line"] if probes else "-",
                   hvm_predicates=probes["predicates"] if probes else 0,
                   revision_lines=",".join(e["revision_line"] for e in edits) or "-",
                   numeric_line=numbers["numeric_line"] if numbers else "-",
                   follow_up_blocks=sum(int(e.get("blocks", 1)) for e in follow),
                   follow_up_lines=",".join(dict.fromkeys(
                       e["line"] for e in follow)) or "-", continuation=continuation or "-",
                   diagnostic=note or "-", qualification=r["qualification"],
                   scope_source=qualification+"-scope.tsv", condition=window["scope"],
                   details=window["reason"])


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("checks", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument("--indices", type=Path)
    args = ap.parse_args()
    items = list(audit(args.indices or args.checks, args.checks))
    print("Primary rows", len(items))
    for field in ("domain", "portfolio_role", "interpretation"):
        print(field, dict(Counter(item[field] for item in items)))
    for field in ("accounts", "quantities", "sibling_pairs", "hvm_predicates", "follow_up_blocks"):
        print(field, sum(int(item[field]) for item in items))
    tsv(args.output, items)


if __name__ == "__main__":
    main()
