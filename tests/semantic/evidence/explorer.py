"""Build a standalone offline explorer of the frozen and observed records."""
import argparse
from base64 import b64encode
from collections import Counter
import csv
import gzip
from hashlib import sha256
import io
import json
from pathlib import Path

from assurance import unique, groups
from journals import by_id, contents, journal, source, model_blocks
from policy_choices import OPEN


def items(q, name):
    with contents(q / (name+".tsv.zst")) as stream:
        yield from csv.DictReader(io.TextIOWrapper(stream, encoding="utf8"), delimiter="\t")


def amount(v):
    if v in ("", "-"):
        return "–"
    num = int(v)
    a = str(abs(num)).rjust(249, "0")
    return ("-" if num < 0 else "") + (a[:-248]+"."+a[-248:]).rstrip("0").rstrip(".")


def cell(v):
    if v == "-":
        return "absent"
    if not v:
        return "empty"
    if len(v) <= 160:
        return v
    data = bytes.fromhex(v)
    return f"{len(data)} bytes · SHA-256 {sha256(data).hexdigest()}"


def packets(j, evidence):
    for part in ["ledger", "receivers", "contracts", "assets", "bindings"]:
        for n, raw, _ in journal(source(j, "semantic_"+part), evidence.keys()):
            k = raw["id"]
            r = evidence[k]["result"]
            if part != "bindings":
                assert int(r["line"]) == n
            if r["focal"] == "-":
                continue
            b = (model_blocks(raw)[0] if r["focal"] == "model0"
                 else raw["blocks"][int(r["focal"])])
            assert b.get("hash", "-") == r["block_hash"], k
            evidence[k]["error"] = b.get("error", "")
            evidence[k]["receipt"] = "receipts" in b


def enrich(q, evidence):
    track = q / "witnesses"
    def lookup(item):
        entry = evidence.get(item["id"])
        if not entry:
            return None
        r = entry["result"]
        if item["block"] != r["focal"]:
            return None
        if "hash" in item:
            assert r["block_hash"] == item["hash"], item["id"]
        return entry
    for a in items(track, "checkpoints"):
        if v := lookup(a):
            v["operations"] = [a[x] for x in ("read", "write", "delete", "reverted", "unpublished")]
    for a in items(track, "transactions"):
        if (v := lookup(a)) and a["tx"] != "0":
            v["tx"].append([a[x] for x in ("tx", "kind", "action_kinds", "gross", "net")]
                           + [amount(a["paid_atom"]), amount(a["charge_atom"]), a["tx_id"]])
    for a in items(q / "frames", "transactions"):
        if (v := lookup(a)) and a["tx"] != "0":
            v["calls"].append([a[x] for x in ("tx", "compute", "resource", "storage", "frames",
                                                "yields", "pending", "handlers")])
    for a in items(track, "balances"):
        if v := lookup(a):
            convert = amount if a["symbol"] == "HAC" else str
            v["balances"].append([a["tx"], a["account"], a["symbol"], convert(a["before"]),
                                  convert(a["delta"]), convert(a["after"]), a["disposition"]])
    for a in items(track, "writes"):
        if a["key"][:2] in {"c9", "ca", "cd", "ce"} and (v := lookup(a)):
            v["cells"].append([a["tx"], a["key"], cell(a["old"]), cell(a["new"]), a["disposition"]])


def closing(j, q, evidence):
    costs = unique(q / "cost-terms.tsv")
    paths = unique(q / "path-checks.tsv")
    assert paths.keys() == evidence.keys()
    attempts = unique(q / "attempt-costs.tsv")
    assert len(attempts) == 124 and attempts.keys() <= evidence.keys()
    assert list(costs) == list(evidence)
    for k, entry in evidence.items():
        c = costs[k]
        assert c["status"] == entry["result"]["status"]
        assert c["cost"] == entry["frozen"]["cost"]
        path = paths[k]
        if path["header"] != "-":
            assert path["packet"] == entry["result"]["block_hash"]
            assert path["q_state"] == entry["result"]["after"]
            entry["checks"] = {name:path[name] for name in (
                "check_journal","q_line","e_line","header","e_birth","e_gene","e_state",
                "head_line","generation","stored_receipts")}
        if k in attempts:
            a = attempts[k]
            assert a["status"] == c["status"] and a["verdict"] == entry["result"]["actual"]
            assert a["block"] == entry["result"]["focal"]
            assert a["predicted"] == a["observed"] and a["wrong_price"] == "detected"
            entry["attempt"] = {**a, "details": json.loads(a["derivation"])}
        if c["span"] != "-":
            entry["cost"] = {a:c[a] for a in ("span","fee_zhu","charge_zhu","refund_zhu")}
            terms = json.loads(c["comparisons"])
            assert len(terms) == int(c["exact"])+int(c["floors"])
            entry["terms"] = [[key,op,predicted,observed] for key,(op,predicted,observed) in terms.items()]
    count = 0
    for head in items(j / "physical", "heads"):
        entry = evidence.get(head["id"])
        if not entry or entry["result"]["focal"] != head["ordinal"]:
            continue
        result = entry["result"]
        assert head["hash"] == result["block_hash"]
        assert head["decision"] == ("REJECT" if result["actual"]=="ABORT" else result["actual"])
        assert "disk" not in entry
        entry["disk"] = {a:head[a] for a in ("head_height","snapshot","rows","receipts")}
        count += 1
    print("Reopened focal candidates", count)
    for k, entry in evidence.items():
        assert ("cost" in entry) == ("disk" in entry), k
        assert ("disk" in entry) == ("checks" in entry), k


def decisions(indices, cases):
    refusals = unique(indices / "refusals.tsv")
    sites = unique(indices / "decision-sites.tsv")
    effects = unique(indices / "state-effects.tsv")
    assert sites.keys() == refusals.keys() | {"DIA-019"}
    assert effects.keys() == cases.keys()
    for k,e in effects.items():
        result = cases[k]["result"]
        assert (e["before"], e["after"]) == (result["before"], result["after"])
        if e["rows_before"] != "-":
            cases[k]["state"] = {a:e[a] for a in ("rows_before","rows_after","create","replace",
                                              "remove","equal_put","absent_delete","keep","effects_sha256")}
    for k,s in sites.items():
        assert s["observed"] == cases[k]["result"]["actual"]
        cases[k]["site"] = {a:s[a] for a in ("condition","site","operation","detail","review","method")}
    assert refusals.keys() == {k for k,v in cases.items()
                               if v["result"]["actual"] in ("ABORT","REJECT")}
    for k, denial in refusals.items():
        r = cases[k]["result"]
        assert denial["sha256"] == r["line_sha256"] and denial["focal"] == r["focal"]
        assert denial["status"] == r["status"] and denial["decision"] == r["actual"]
        cases[k]["stop"] = {a:denial[a] for a in (
            "tx","unattempted","frozen_terms","control","boundary","kind",
            "returned","frames","wrap","comparison","code")}
    alternatives = groups(indices / "policy-choices.tsv", "issue")
    assert {k for k,v in cases.items() if v["result"]["basis"] == "OPEN"} == OPEN.keys()
    for k,(issue,ordinary) in OPEN.items():
        assert cases[k]["result"]["actual"] == ordinary
        cases[k]["policy"] = alternatives[issue]
        assert alternatives[issue] and all(x["policy"]=="OPEN" for x in alternatives[issue])


def build(j, q, out, indices):
    frozen = by_id("catalog/cases")
    results = unique(indices / "results.tsv")
    scopes = unique(indices / "assurance.tsv")
    extra = groups(indices / "supplements.tsv", "case_id")
    assert list(frozen) == list(results) == list(scopes)
    cases = {k:dict(frozen=v, result=results[k], scope=scopes[k], extra=extra[k],
                    tx=[], calls=[], balances=[], cells=[]) for k, v in frozen.items()}
    packets(j, cases)
    enrich(q, cases)
    closing(j, q, cases)
    decisions(indices, cases)
    for k, v in cases.items():
        assert (v["result"]["focal"] != "-") == ("receipt" in v), k
    counts = Counter(x["status"] for x in results.values())
    print("Decisions", counts, flush=True)
    print("Details", {key:sum(len(c[key]) for c in cases.values())
                       for key in ("tx", "calls", "balances", "cells")})
    raw = json.dumps(list(cases.values()), separators=(",", ":"), ensure_ascii=False).encode()
    data = b64encode(gzip.compress(raw, compresslevel=4, mtime=0)).decode()
    page = Path(__file__).with_suffix(".html").read_text(encoding="utf8")
    assert page.count("__PAYLOAD__") == 1
    out.write_text(page.replace("__PAYLOAD__", data), encoding="utf8")
    print("Bytes", len(raw), out.stat().st_size)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("checks", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument("--indices", type=Path)
    args = ap.parse_args()
    build(args.journals, args.checks, args.output, args.indices or args.checks)
