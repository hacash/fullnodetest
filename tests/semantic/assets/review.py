"""Cross-check the complete assets journal against the frozen primary and projection tables."""

import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SEMANTICS = ROOT / "semantics"
TOPICS = "ASSET ATM BUD CHN CLR DIA DUE FRC GAT HLD INS LSE MIX NET RBT RDM RXP STORE TTL VST"
TABLES = """
catalog/gates catalog/leases hvm/atomic-edges hvm/atomic-nodes hvm/budget hvm/clearing
hvm/custody hvm/due hvm/fractions hvm/rebates hvm/redemption hvm/rent-sequence
hvm/rounding hvm/titles hvm/vintage
"""
OPEN = {
    "DIA-001", "DIA-002", "DIA-003", "DIA-004", "DIA-006",
    "DIA-010", "DIA-019", "DIA-022", "INS-032",
}


def rows(path):
    text = (SEMANTICS / (path + ".tsv")).read_text(encoding="utf-8")
    fields, *lines = text.splitlines()
    for line in lines:
        row = dict(zip(fields.split("\t"), line.split("\t"), strict=True))
        yield row, hashlib.sha256(line.encode("utf-8")).hexdigest()


def index(points):
    wanted = {}
    catalog = {r["id"]: digest for r, digest in rows("catalog/cases")}
    for topic in TOPICS.split():
        path = "topics/" + topic
        for row, digest in rows(path):
            key = row["id"]
            assert len(row) == 17 and digest == catalog[key] and key not in wanted
            wanted[key] = (path, digest, row["reach"], row["basis"], row["decision"])
    assert len(wanted) == 1260
    for table in TABLES.split():
        for row, digest in rows(table):
            key = row["id"]
            assert key not in wanted
            decision = row.get("decision", "WITNESS")
            wanted[key] = (table, digest, "projection", "-", decision)
    assert len(wanted) == 10278
    if points:
        for row, digest in rows("hvm/redemption"):
            for filler in range(int(row["lo"]), int(row["hi"]) + 1):
                key = f'{row["id"]}.{filler:04}'
                assert key not in wanted
                wanted[key] = ("hvm/redemption", digest, "point", "MODEL", row["decision"])
        assert len(wanted) == 138399
    return wanted


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", nargs="*", type=Path)
    parser.add_argument("--rows-only", action="store_true")
    parser.add_argument("--output", type=Path, default=ROOT / "target/semantic/assets-review.tsv")
    opts = parser.parse_args()
    wanted = index(not opts.rows_only)
    total = len(wanted)
    counts = Counter()
    opts.output.parent.mkdir(parents=True, exist_ok=True)
    with opts.output.open("w", encoding="utf-8") as dst:
        print("id", "table", "row_sha256", "reach", "basis", "prediction", "status",
              "commit_reopen", "unchanged", "journal_sha256", sep="\t", file=dst)
        for part in opts.journal or [ROOT / "target/semantic/results/semantic_assets.jsonl"]:
            with part.open("rb") as log:
                for line in log:
                    record = json.loads(line)
                    key = record["id"]
                    # Extension journals have their own coordinate sets and
                    # compact publication format. Reconcile RXP separately.
                    if key.startswith(("R10.", "L8.", "W8.", "FORK-")):
                        continue
                    source = wanted.pop(key)
                    status = record["status"]
                    assert status == ("INCOMPLETE" if key in OPEN else "MATCH"), (key, record["failure"])
                    assert record["failure"] is None
                    assert record["blocks"], key
                    commit = rollback = 0
                    for block in record["blocks"]:
                        publication = block["publication"]
                        assert block["wire"] and block["parent"]
                        if block["outcome"] == "ACCEPT":
                            assert publication["status"] == "COMMIT_REOPEN", key
                            assert block["receipts"] and block["child"] and block["gas"], key
                            commit += 1
                        else:
                            assert block["outcome"] == "REJECT" and block["error"], key
                            assert publication["status"] == "UNCHANGED", key
                            assert publication["before"] == publication["after"], key
                            rollback += 1
                    if key in {"STORE-041", "STORE-042"}:
                        assert any("model publication" in note and "COMMIT_REOPEN" in note
                                   for note in record["notes"]), key
                    if key == "DIA-032":
                        assert any("fatal local read error" in note for note in record["notes"])
                    counts[status] += 1
                    counts["commit_reopen"] += commit
                    counts["unchanged"] += rollback
                    print(key, *source, status, commit, rollback, hashlib.sha256(line).hexdigest(),
                          sep="\t", file=dst)
    assert not wanted, list(wanted)[:10]
    print(f"{total} unique observations", dict(counts))


if __name__ == "__main__":
    main()
