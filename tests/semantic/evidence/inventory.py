"""Index every physical table and verify the columns compared by the
independent derivations. Count repeated views separately from unique cases.
"""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import runpy

from journals import BASE, ROOT, by_id, contracts, journal, read, source, tsv
from assets import review as assets
from review import NAMES

RECEIVERS = """
message-reads ticket-reuse live-reads script-reads grant-reuse lock-meter
grant-sequence drain drain-bounds float-sequence stamps relay consent
settlement grant-edges pending-edges triple-edges order-edges tickets
drain-meter bindings mandates chains abst checkpoints
""".split()
DERIVED = {"round" + str(n) for n in range(2, 12)} | {"shared"}


def sha(raw):
    return sha256(raw).hexdigest()


def scan():
    runpy.run_path(str(ROOT / "scripts/verify-semantic.py"))["assert_frozen"]()
    flat = {}
    for path in sorted(BASE.rglob("*.tsv")):
        k = str(path.relative_to(BASE).with_suffix(""))
        raw = path.read_bytes()
        lines = raw.decode("utf8").splitlines()
        cols = lines[0].split("\t")
        assert len(set(cols)) == len(cols) and len(lines) > 1
        assert all(l.count("\t") + 1 == len(cols) for l in lines[1:]), path
        flat[k] = dict(table=k+".tsv", rows=len(lines)-1, columns=len(cols), sha256=sha(raw))
    assert len(flat) == 233
    return flat


def projections(journals, index):
    counts, columns = defaultdict(Counter), {}
    for n, item, _ in journal(source(journals, "semantic_derivations")):
        name = "review/" + item["table"]
        assert item["level"] == "RECALC" and item["status"] == "MATCH", (name, n)
        cols = item["columns"]
        assert cols == sorted(set(cols)) and columns.setdefault(name, cols) == cols
        counts[name][item["digest"]] += 1
    print(len(columns), "recalculated tables", sum(sum(v.values()) for v in counts.values()))
    assert len(columns) == 49
    for name, cols in columns.items():
        expected = Counter()
        for row in read(name):
            assert not set(row)-set(cols)-{"id"}
            part = {k: row[k] for k in cols}
            expected[sha(json.dumps(part, sort_keys=True, separators=(",", ":"),
                                    ensure_ascii=False).encode())] += 1
        assert counts[name] == expected, name
        assert sum(expected.values()) == index[name]["rows"]
    return set(counts)


def profile(output):
    paths = {r["file"]: (r["sha256_worktree"], int(r["bytes"])) for r in read("review/worktree")}
    assert len(paths) == 787
    counts = Counter(path.split("/", 1)[0] for path in paths)
    assert counts.pop("docs") == 5
    assert counts == {r["repo"]: int(r["indexed_files"]) for r in read("review/versions")}
    stages = (("source-delta", "sha256_original", "sha256_review", "review_bytes"),
              ("profile-04", "sha256_03", "sha256_04", "bytes_04"))
    for name, old, new, size in stages:
        for entry in read("review/" + name):
            file = entry["file"]
            assert paths[file][0] == entry[old], file
            paths[file] = entry[new], int(entry[size])
    result = []
    for file, (ref, size) in sorted(paths.items()):
        data = (ROOT.parent / file).read_bytes()
        result.append(dict(file=file, profile04=ref, profile_bytes=size, runtime=sha(data),
                           bytes=len(data), changed=int((sha(data), len(data)) != (ref, size))))
    tsv(output / "sources.tsv", result)
    print("Source profile differences", [r["file"] for r in result if r["changed"]])


def aliases(index):
    cases = by_id("catalog/cases")
    fields = [r["column"] for r in read("catalog/fields")]
    assert len(fields) == 17 and list(next(iter(cases.values()))) == fields
    assert len(cases) == 5212
    topics = [k for k in index if k.startswith("topics/")]
    observed = Counter()
    for topic in topics:
        for row in read(topic):
            k = row["id"]
            assert k.startswith(topic[7:]+"-") and cases[k] == row, (topic, k)
            observed[k] += 1
    assert observed == Counter(cases.keys())
    subsets = Counter()
    for subset in DERIVED:
        for row in read("catalog/" + subset):
            k = row["id"]
            assert cases[k] == row, (subset, k)
            subsets[k] += 1
    assert max(subsets.values()) == 1
    changes = {}
    for table, edition in (("revisions", "edition_03"), ("changes-04", "edition_04")):
        for row in read("review/" + table):
            pair = row["id"], row["field"]
            if pair in changes:
                assert changes[pair] == row["edition_03"]
            changes[pair] = row[edition]
    for (k, field), val in changes.items():
        assert cases[k][field] == val, (k, field)
    keys = ("byte", "name", "topic")
    def stable(table):
        return {tuple(r[k] for k in keys) for r in read(table)}
    previous, current = stable("review/opcodes-original"), stable("catalog/opcodes")
    assert previous-current == {("0xf1", "IRLIST", "IR")}
    assert current-previous == {("0xf1", "IRLISTR", "IR"), ("0xfa", "IRLIST", "IR")}
    print(len(cases), "unique primary IDs", len(subsets), "additional edition references")
    return set(topics)


def inventory(folder, output):
    index = scan()
    profile(output)
    links = defaultdict(dict)
    def assign(keys, mode, program):
        for k in keys:
            assert k in index and mode not in links[k], (k, mode)
            links[k][mode] = program

    assign(aliases(index), "PRIMARY", "evidence/results.py + evidence/witnesses.py")
    assign(["catalog/" + n for n in DERIVED] + ["catalog/cases", "catalog/summary"],
           "PRIMARY_VIEW", "evidence/inventory.py + evidence/results.py")
    assign(["review/" + s for s in ("worktree", "versions", "profile-04", "source-delta")],
           "PROFILE", "evidence/inventory.py")
    assign(["review/" + s for s in ("changes-04", "revisions", "opcodes-original")],
           "HISTORY", "evidence/inventory.py")
    assign(["catalog/fields", "catalog/records", "hvm/evidence"], "SCHEMA", "verification/evidence.md")
    assign(["review/controls"], "PAIRED", "evidence/controls.py")
    assign(["hvm/links"], "CROSS_TOPIC", "evidence/links.py")
    assign(["review/" + s for s in NAMES], "REFERENCES", "evidence/review.py")
    assign(projections(folder, index), "RECALC", "semantic_derivations")
    assign(["review/" + k + "-final" for k in ("positions", "admission", "profiles")],
           "CONTINUATIONS", "evidence/stability.py + semantic_joined + evidence/joined.py")
    assign(["catalog/flow", "catalog/order", "catalog/tex-cells"], "LEDGER", "evidence/catalog.py")
    assign(["hvm/permissions", "hvm/calls", "hvm/sites", "catalog/actions",
            "catalog/top-pairs", "catalog/hosts", "catalog/opcodes"],
           "DISPATCH", "semantic_access + evidence/catalog.py")
    assign(["review/alternatives", "review/policies"], "POLICY", "evidence/catalog.py")
    assign(assets.TABLES.split(), "ASSETS", "semantic_assets + assets/review.py")
    assign(["hvm/" + n for n in contracts.AUXILIARY.split()] + ["catalog/finance", "review/continuity"],
           "CONTRACTS", "contracts/check_evidence.py")
    assign(["hvm/" + n for n in RECEIVERS] + ["review/settlements-11"], "RECEIVERS", "receivers/audit.py")
    assign(["hvm/" + n + "-nodes" for n in ("pending", "order", "grant", "triple")],
           "VERTICES", "receivers/audit.py + evidence/review.py")
    assign(["hvm/redemption"], "INTEGERS", "assets/review_redemption.py")
    assign(["hvm/recall-meter", "review/boundaries-09", "review/charges-09"],
           "METER", "evidence/recall.py")
    assign(["hvm/drain-meter", "hvm/drain-bounds", "hvm/lock-meter", "hvm/float-sequence"],
           "GRIDS", "receivers/grid.py")
    assign(["review/" + n + "-08" for n in ("cuts", "orders", "sets", "triples", "width")],
           "LAYOUTS", "evidence/layouts.py")
    assign(["review/" + n + "-12" for n in ("paths", "plans", "cuts", "reach")],
           "SHARED_PAYER", "evidence/funding.py")
    assign(["review/cash-10"], "CASH", "assets/review_cash.py + receivers/review.py + contracts/check_histories.py")
    assign(["review/" + n + "-11" for n in ("pairs", "funding", "loss", "reserves")],
           "CREDIT", "receivers/review.py + receivers/pair_ledger.py + contracts/check_histories.py")
    assert index.keys() == links.keys(), index.keys()-links.keys()
    tsv(output / "tables.tsv", (dict(**info, treatment=" + ".join(links[name]),
        verification=" | ".join(links[name].values())) for name, info in index.items()))
    print(len(index), "tables", sum(d["rows"] for d in index.values()), "physical rows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journals", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    inventory(args.journals, args.output)
