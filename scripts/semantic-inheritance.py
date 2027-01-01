#!/usr/bin/env python3
"""Verify the signed inheritance controls separately from the frozen membership rule."""
import argparse
from collections import Counter
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests/semantic/evidence"))

from contracts_scope import (C, close, editions, image, load, opening, recall_origin,
                             shared_id, validate_origin)
from journals import by_id, contracts, tsv


def refused(block, role):
    assert block["outcome"] == "REJECT"
    assert role in block["error"] and "must be update-locked" in block["error"]
    assert block["publication"]["before"] == block["publication"]["after"]


def audit(path):
    predictions = by_id("catalog/cases")
    keys = {k for k in predictions if k.startswith("RCL-")}
    assert len(keys) == 84
    origins = {"ORIGIN.RCL." + shared_id("RCL", predictions[k]) for k in keys}
    assert len(origins) == 4
    keys.update(["CODE-014", "CODE-015", "CODE-017", "LNK-001", "LNK-002"])
    records = load(path, keys | origins)
    for name in origins:
        origin = records[name]
        validate_origin(origin)
        for denial in origin.seq[1:]:
            refused(denial, "inherited dependency ")
    for key in sorted(keys):
        record = records[key]
        assert not record.data["failure"], key
        for packet in record.seq:
            contracts.check_block(packet)
        source = predictions[key]
        status = "DIRECT"
        if key.startswith("RCL-"):
            origin = records["ORIGIN.RCL." + shared_id("RCL", source)]
            focal = record.seq[-1]
            recall_origin(origin, record, [focal], editions(opening(focal)))
            pair = source["pre"].split(",")[0].split("-")[-1]
            if set(pair) & set("DE"):
                assert record.data["status"] == "BLOCKED" and len(record.seq) == 7
                for i, denial in enumerate(record.seq[:4]):
                    refused(denial, "inherited dependency " if i < 2 else "inherit parent ")
                setup, locked, seeded = record.seq[4:]
                legal = close(setup)
                for addr in C[7:9]:
                    assert image(legal["c9" + addr])[:2] == ((C[3],), (C[2],))
                assert locked["outcome"] == seeded["outcome"]
                assert locked["wire"][178:] == seeded["wire"][178:]
                assert locked.get("gas") == seeded.get("gas")
                assert locked.get("error") == seeded.get("error")
                status = "LOCKED_CONTROL"
                focal = locked
            else:
                assert len(record.seq) == 1 and record.data["status"] == "MATCH"
        else:
            assert record.data["status"] == "MATCH"
            focal, = contracts.focal(key, record.seq)
            if key in {"CODE-014", "CODE-015"}:
                for attempt in ([focal, record.seq[-1]] if key == "CODE-014" else [focal]):
                    assert attempt["outcome"] == "REJECT"
                    assert "hook 0 is declared by inherit parents at indexes 0 and 1" in attempt["error"]
                    assert attempt["publication"]["before"] == attempt["publication"]["after"]
                if key == "CODE-014":
                    assert source["decision"] == "ACCEPT" and focal["hash"] != record.seq[-1]["hash"]
                    status = "REVISED_DECISION"
                else:
                    assert record.seq[-1]["outcome"] == "ACCEPT"
            elif key == "CODE-017":
                assert source["decision"] == "REJECT"
                assert focal["outcome"] == record.seq[-1]["outcome"] == "ACCEPT"
                installed = close(focal)
                assert image(installed["c9" + C[1]])[:2] == ((C[2],), (C[3],))
                assert image(installed["c9" + C[2]])[1] == (C[3],)
                status = "REVISED_DECISION"
            elif key == "LNK-002":
                refused(focal, "inherited dependency ")
                refused(record.seq[-1], "inherit parent ")
                status = "REVISED_REASON"
            else:
                refused(focal, "inherit parent ")
        if status != "REVISED_DECISION":
            assert source["decision"] == focal["outcome"]
        yield dict(id=key, scope=status, frozen_decision=source["decision"],
                   observed=focal["outcome"], candidate=focal["hash"],
                   before=focal["publication"]["before"], after=focal["publication"]["after"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    rows = list(audit(args.journal))
    counts = Counter((r["scope"], r["observed"]) for r in rows)
    assert counts["LOCKED_CONTROL", "ACCEPT"] == 21
    assert counts["LOCKED_CONTROL", "REJECT"] == 37
    assert len(rows) == 89
    tsv(args.output, rows)
    print(dict(counts))
