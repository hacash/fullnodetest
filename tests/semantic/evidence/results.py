"""Bind frozen primary rows to attempted operations independently of verdict.

Never choose the first block whose result happens to agree. Controls often
produce the opposite outcome. A table MATCH describes the selected concrete
fixture, without deciding an assumed or open rule.
"""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import argparse
import re

from journals import asset, contracts, receiver, by_id, journal, source, tsv

PRIMARY = ("ledger", "sweeps", "contracts", "receivers", "assets")
GAPS = {f"DIA-{i:03}" for i in asset.DIA_GAPS}
LOCAL = {"GAS-030", "GAS-031", "AST-041"}
DRAFT = {"IR-034", "IR-035", "CODE-052", "HOOK-037"}
COLUMNS = ("id", "family", "rule", "basis", "reach")
EXPLANATIONS = {
    "IR-015": "Refusing both. Expected CodeNotWithEnd 205. Actual JumpOverflow 206.",
    "AST-029": "D01 is open. Signed empty selector observed under the current policy.",
    "TX-060": "The current decision is descriptive. The empty-tree policy remains open.",
    "INS-032": "Open inscription policy. See the paired rule observations.",
    "IR-036": "D09 is open. Second reservation succeeded with actual output length.",
    "PAY-050": "K plus signed carry and width partitions. Algebra covers the domain, execution is sampled.",
    "AST-040": "Primary damaged record gives 582. RECOVERY.AST-040 verifies the specified 581 and byte-identical retry.",
    "DIA-032": "Local fatal read injected. The restored state gives an ordinary refusal.",
    "AST-041": "Forced restoration failure in an isolated execution. Healthy sibling is signed.",
    "GAS-030": "Custom charge action in an isolated standard transaction. No Mainnet charge operation.",
    "GAS-031": "Custom charge action in an isolated standard transaction. No Mainnet charge operation.",
    "HOOK-037": "The model reaches depth refusal. Signed Mainnet also recorded, but stops at ActDisabled.",
    "CODE-052": "Same revision and size, different digest in a disposable ledger between calls.",
    "IR-034": "Exact resource budget in an isolated Main draft.",
    "IR-035": "Exact compute budget in an isolated Main draft.",
}


def diagnostic(record):
    k = record["id"]
    notes = record["notes"]
    text = "\n".join(notes)
    if k in LOCAL:
        result, = [x.split()[1] for x in notes if x.startswith("LOCAL-VERDICT ")]
        return result, "INJECTED"
    if k == "HOOK-037":
        assert "OutOfCallDepth(407)" in text and "ActDisabled" in text
        return "REJECT", "HOST_MODEL"
    if k in {"IR-034", "IR-035"}:
        assert "draft c=" in text and "OutOfGas(401)" in text
        return "REJECT", "VM_DRAFT"
    if k == "CODE-052":
        assert "draft main 3" in text and "ledger edition" in text
        return "ACCEPT", "VM_DRAFT"
    if k in GAPS:
        assert record["status"] == "INCOMPLETE"
        return "UNBOUND", "PROOF_CONTROL"
    raise AssertionError(k)


def position(name, prediction, record):
    k = record["id"]
    seq = record["blocks"]
    if k in LOCAL | DRAFT | GAPS:
        outcome, kind = diagnostic(record)
        return outcome, kind, "-", None
    if k in {"STORE-041", "STORE-042"}:
        focal = asset.model_blocks(record)[0]
        return focal["outcome"], "STORAGE_MODEL", "model0", focal
    if name == "receivers":
        indices = receiver.focal(k, prediction, record)
    elif name == "assets":
        indices = asset.focal(k, prediction, record)
    elif name == "contracts":
        targets = contracts.focal(k, seq)
        indices = [i for i, item in enumerate(seq) if any(item is b for b in targets)]
    elif name == "sweeps":
        assert k in ("PAY-048", "PAY-049")
        indices = [0]
    else:
        assert name == "ledger"
        indices = [int(x[6:]) for x in record["notes"] if x.startswith("FOCAL ")]
    assert len(indices) == 1, (k, indices)
    index = indices[0]
    b = seq[index]
    actual = b["outcome"]
    if prediction["reach"] == "LOCAL":
        assert actual == "REJECT" and f"code: {582 if k == 'AST-040' else 581}," in b["error"]
        if k == "AST-040":
            assert "LOCAL-VERDICT ABORT" in record["notes"]
        return "ABORT", "LOCAL_IO", index, b
    if "stage" in b:
        kind = "ADMISSION"
    elif record["status"] == "BLOCKED":
        kind = "SEEDED_ONLY"
    elif b["wire"][166:174] == "ffffffff":
        kind = "VALIDATED_HEADER"
    else:
        kind = "STRICT_EXECUTION"
    return actual, kind, index, b


def interpret(prediction, record, name, path, line, raw):
    k = record["id"]
    expected = prediction["decision"]
    status = record["status"]
    actual, kind, index, b = position(name, prediction, record)
    reason = EXPLANATIONS.get(k, "-")
    if status == "BLOCKED":
        assert k.startswith("RCL-") and actual == expected
        assert any("inherit" in x for x in record["notes"])
        reason = ("Seeded decision observed. U links L, which declares Change."
                  if any("D/E parents [U]," in n for n in record["notes"]) else
                  "Seeded decision observed. Signed deployment of D/E omits L required by U.")
    elif k in GAPS:
        reason = "Archived proof control only. Complete matching birth history unavailable."
    elif expected == "OPEN":
        assert status == "INCOMPLETE" and actual in {"ACCEPT", "REJECT"}
    elif actual != expected:
        # A divergence is retained even if the in-test assertion missed it.
        status = "MISMATCH"
        reason = f"Decision differs. {reason}"
    if k == "HOOK-046" and status == "MATCH" and any(
        n.startswith("HOOK-046 revised control") for n in record["notes"]
    ):
        status = "BLOCKED"
        kind = "SINGLE_PROVIDER_CONTROLS"
        reason = "Two PayableHAC providers cannot be deployed. Separate P and Q controls only."
    if k == "IR-015" and status == "MATCH":
        assert "JumpOverflow" in b["error"] and "code: 206," in b["error"]
        reason = "Corrected precedence. JumpOverflow 206 precedes the frozen terminal check 205."
    elif k == "IR-015" and status == "MISMATCH" and "CodeNotWithEnd (CodeNotWithEnd)" in (record["failure"] or ""):
        assert "JumpOverflow" in b["error"] and "code: 206," in b["error"]
        assert "CodeNotWithEnd" in record["failure"]
    elif status == "MISMATCH" and record["failure"]:
        reason = " ".join(record["failure"].split())[:300]
    if b:
        err = re.search(r"code: (\d+),", b.get("error", ""))
        pub = b["publication"]
        before, after = pub["before"], pub["after"]
        code = err[1] if err else "-"
        stage = b.get("stage", "execute")
    else:
        before = after = code = stage = "-"
    seq = record["blocks"]
    counts = Counter(x["outcome"] for x in seq)
    return dict(**{c: prediction[c] for c in COLUMNS}, expected=expected, actual=actual,
                status=status, evidence=kind, stage=stage, code=code, journal=path.name, line=line,
                focal=index, height=b["height"] if b else "-", block_hash=b.get("hash", "-") if b else "-",
                before=before, after=after, accepts=counts["ACCEPT"], refusals=counts["REJECT"],
                line_sha256=sha256(raw).hexdigest(), qualification=reason)


def produce(folder, output):
    cases = by_id("catalog/cases")
    primary = {}
    for name in PRIMARY:
        path = source(folder, "semantic_"+name)
        found = 0
        for line, r, raw in journal(path, cases):
            k = r["id"]
            if k not in cases:
                continue
            assert k not in primary, (k, path, line)
            try:
                primary[k] = interpret(cases[k], r, name, path, line, raw)
            except Exception as e:
                raise ValueError(f"{path.name} line {line} {k}") from e
            found += 1
        print(name, found, flush=True)
    assert len(primary) == len(cases) == 5212, sorted(cases.keys() - primary.keys())[:25]
    ordered = [primary[k] for k in cases]
    tsv(output / "results.tsv", ordered)
    tsv(output / "exceptions.tsv", (r for r in ordered if r["status"] != "MATCH"))
    groups = by_id("catalog/summary", "topic")
    summary = []
    for family, stats in groups.items():
        selected = [r for r in ordered if r["id"].split("-")[0] == family]
        counts = Counter(r["status"] for r in selected)
        assert len(selected) == int(stats["cases"])
        for field in ("basis", "reach", "expected"):
            for key, n in Counter(r[field] for r in selected).items():
                assert n == int(stats[key]), (family, field, key)
        columns = ("MATCH", "MISMATCH", "INCOMPLETE", "BLOCKED")
        row = dict(topic=family, subject=stats["subject"], cases=len(selected),
                   **{k: counts[k] for k in columns})
        for kind in ("MAIN", "HIST", "MODEL", "LOCAL"):
            row[kind] = int(stats[kind])
        row["focal_blocks"] = sum(r["focal"] != "-" for r in selected)
        summary.append(row)
    tsv(output / "topics.tsv", summary)
    for col in ("status", "evidence", "actual", "reach", "basis"):
        print(col, dict(Counter(r[col] for r in ordered)))
    return ordered


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("output", type=Path)
    args = ap.parse_args()
    results = produce(args.journals, args.output)
    if any(r["status"] == "MISMATCH" for r in results):
        raise SystemExit(1)

