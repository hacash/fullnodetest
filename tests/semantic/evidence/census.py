"""Count observations and block attempts. Re-executions are their own class.
A repeated opening, transaction or block is not a new semantic prediction.
"""
import argparse
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
from pathlib import Path

from journals import journal, model_blocks, tsv


def category(path):
    if path.parts[0] == "samples":
        return "smoke"
    if path.parts[0] == "recheck":
        return "recheck"
    if path.name in ("semantic_witnesses.jsonl.zst", "semantic_frames.jsonl.zst"):
        return "observer"
    if path.name == "semantic_derivations.jsonl.zst":
        return "calculation"
    if len(path.parts) == 1:
        return "base"
    return "expanded"


def inventory(folder, path):
    relative = path.relative_to(folder)
    mode = category(relative)
    stats = Counter()
    signatures = set()
    digest = sha256()
    for line, row, raw in journal(path):
        digest.update(raw)
        stats["rows"] += 1
        stats["bytes"] += len(raw)
        stats[row["status"]] += 1
        k = row["id"]
        assert k not in signatures, (relative, line, k)
        signatures.add(k)
        if row["level"] == "RECALC":
            assert mode == "calculation"
            continue
        if row["level"] == "OBSERVER":
            assert mode == "observer"
            stats["observed"] += sum(v.startswith(("OBSERVED ", "FRAME ")) for v in row["notes"])
            continue
        extra = model_blocks(row)
        stats["model"] += len(extra)
        for b in row["blocks"] + extra:
            stats["blocks"] += 1
            result = b["outcome"]
            stats[result] += 1
            pub = b["publication"]
            stats["openings"] += "opening" in pub
            stats["receipt_sets"] += "receipts" in b
            stats["admission"] += "stage" in b
            if result == "ACCEPT":
                assert pub["status"] == "COMMIT_REOPEN" and pub["before"] != pub["after"]
                assert "error" not in b
            else:
                assert result == "REJECT" and b["error"]
                assert pub["status"] == "UNCHANGED" and pub["before"] == pub["after"]
                assert "child" not in b and "changes" not in b and "receipts" not in b
    assert stats["rows"] > 0
    fields = ("rows MATCH MISMATCH BLOCKED INCOMPLETE blocks ACCEPT REJECT admission "
              "model openings receipt_sets observed bytes").split()
    result = dict(journal=str(relative), category=mode,
                  **{k: stats[k] for k in fields}, raw_sha256=digest.hexdigest())
    print(relative, stats["rows"], "records", stats["blocks"], "attempts", flush=True)
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("journals", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("paths", nargs="*")
    p.add_argument("--workers", type=int, default=1, help="Parallel independent journal readers")
    args = p.parse_args()
    if args.workers < 1:
        p.error("Use at least one worker")
    root = args.journals
    if args.paths:
        inputs = [root / p for p in args.paths]
    else:
        inputs = [f for f in root.rglob("semantic_*.jsonl.zst")
                  if f.relative_to(root).parts[0] != "diagnostic"]
    assert len(set(inputs)) == len(inputs) and inputs
    assert all(not path.with_suffix("").is_fifo() for path in inputs)
    if args.workers == 1:
        tsv(args.output, (inventory(root, path) for path in sorted(inputs)))
    else:
        # Start large streams first, preserving the serial output order.
        with ProcessPoolExecutor(max_workers=args.workers) as pool:
            work = {path:pool.submit(inventory, root, path)
                    for path in sorted(inputs, key=lambda f: -f.stat().st_size)}
            tsv(args.output, (work[path].result() for path in sorted(inputs)))


if __name__ == "__main__":
    main()
