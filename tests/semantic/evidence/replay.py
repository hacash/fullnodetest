"""Link full executions to receipt-free and freshly admitted controls by ordinal."""
from collections import Counter
from pathlib import Path
import argparse
import re

from journals import block, journal, observe, source, summary, tsv

BASES = ["access", "accounts", "ledger", "contract_examples", "contracts",
         "receivers", "assets", "kernel", "provisional", "rebate",
         "bindings", "mint", "editions", "recovery", "births"]
GRID = {"redemption": "assets", "receivers_grid": "receivers", "receivers_drn_grid": "receivers"}
GRID.update({"stability/"+x: x for x in ("contracts", "assets", "receivers")})
GRID.update({"origin/"+x: x for x in ("contracts", "assets", "receivers")})
PRIMARY = BASES + list(GRID) + ["portfolio", "hvm_probes", "ledger_next", "revision",
                                "assets_next", "revision_numeric", "joined", "receivers_next"]


def compare(full, copy, tag, special):
    assert full["outcome"] == copy["outcome"] and full["height"] == copy["height"]
    a, b = full["publication"], copy["publication"]
    assert a["before"] == b["before"] and a["rows_before"] == b["rows_before"]
    assert a["status"] == b["status"]
    if tag == "Q":
        assert "gas" not in copy and copy["hash"] == full["hash"]
    else:
        assert full["hash"] != copy["hash"] and full.get("gas") == copy.get("gas")
    if full["outcome"] == "REJECT":
        assert full["error"] == copy["error"], (full["error"], copy["error"])
    else:
        assert a["rows_after"] == b["rows_after"]
        if special:
            assert tag == "E" and a["after"] != b["after"]
            assert any(k == "02" for k, _, _ in full["changes"])
        else:
            assert a["after"] == b["after"]


def verify(folder, group, *, supplement=None):
    if supplement is not None:
        assert group not in PRIMARY
        original = supplement
    elif group in GRID:
        original = source(folder / group.split("/")[0], "semantic_"+GRID[group])
    else:
        original = source(folder, "semantic_"+group)
    companion = source(folder / "recheck" / group, "semantic_envelopes")
    observed = iter(journal(companion))
    primary, copies, stats = Counter(), Counter(), Counter()
    for pos, row, _ in journal(original):
        k = row["id"]
        try:
            observe(row, primary, full=True)
            for ordinal, b in enumerate(row["blocks"]):
                if "stage" in b:
                    assert b["outcome"] == "REJECT"
                    continue
                diff = b["wire"][166:174]
                archived = k.startswith("BIRTHS.") and diff != "00000000"
                assert archived or diff in ("ffffffff", "00000000")
                for tag in ("Q", "E"):
                    if tag == "E" and (archived or diff == "ffffffff"):
                        stats["original_headers"] += 1
                        continue
                    n, other, _ = next(observed)
                    name = f"{tag}.{k}.{ordinal}"
                    assert name == other["id"] and other["level"] == "BLOCK", (name, n, other["id"])
                    assert other["status"] == "MATCH", (name, str(other["failure"])[:200])
                    copy, = other["blocks"]
                    observe(other, copies)
                    notes = other["notes"]
                    birth = any(x.startswith("Recomputed birth record") for x in notes)
                    compare(b, copy, tag, birth)
                    stats["birth"] += birth
                    stats["time"] += int(any(x.startswith("enclosing timestamp") for x in notes))
                    stats[tag] += 1
                    for x in notes:
                        m = re.fullmatch(r"repriced (\d+)", x)
                        if m:
                            assert tag == "Q"
                            stats["repriced"] += int(m[1])
        except Exception as exc:
            raise ValueError((group, pos, k)) from exc
    assert next(observed, None) is None
    assert primary["blocks"] == stats["Q"]+primary["admission"]+primary["model_blocks"]
    assert stats["original_headers"]+stats["E"] == stats["Q"]
    print(summary(group, primary), flush=True)
    print(summary("recheck/"+group, copies), flush=True)
    return dict(**summary(group, primary), **{k:stats[k] for k in
                ("Q","E","original_headers","birth","time","repriced")})


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument("groups", nargs="*", default=PRIMARY)
    args = ap.parse_args()
    tsv(args.output, (verify(args.journals, group) for group in args.groups))

