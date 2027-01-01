"""Check both archived branches of the asset anchors and all signed D02 pairs.

Coordinates are fixed by the Rust scenario construction. No lookup uses an
expected decision. The full suite validates owners, metadata and storage.
"""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re

from blind import BASE, ROOT, inspect
from focal import model_blocks


# (index, decision, height, used gas or None, non-fee HAC burn in u238).
# STORE-042 left refers to the first explicit parameter-model packet.
PAIRS = {
    "ASSET-001": ((0, "R", 765431, None, 0), (1, "A", 765432, 0, 80000000000)),
    "ASSET-010": ((0, "R", 900000, None, 0), (1, "A", 900000, 0, 80000000000)),
    "CHN-009": ((0, "R", 1000000, None, 0), (1, "A", 1000000, 0, 0)),
    "CHN-024": ((1, "A", 1030000, 0, 0), (3, "A", 1030000, 0, 0)),
    "DIA-011": ((0, "R", 900001, None, 0), (1, "A", 900005, 0, 0)),
    "DIA-016": ((0, "R", 900000, None, 0), (3, "A", 900000, 0, 0)),
    "INS-013": ((6, "R", 1000200, None, 0), (7, "A", 1000200, 0, 1000000000)),
    "MIX-004": ((0, "R", 1000000, None, 0), (1, "R", 1000000, None, 0)),
    "MIX-011": ((0, "A", 1000000, 2376, 0), (1, "A", 1000000, 2304, 0)),
    "MIX-015": ((0, "A", 1000000, 2394, 0), (1, "A", 1000000, 2322, 0)),
    "MIX-027": ((0, "R", 1000000, None, 0), (1, "A", 1000000, 2430, 80000000000)),
    "NET-002": ((0, "A", 900000, 3562, 0), (1, "A", 900000, 3942, 0)),
    "STORE-042": (("model", "A", 900000, 114, 32000000), (1, "R", 900000, None, 0)),
}
D02 = {f"FORK-{i:03}" for i in range(13, 34)}


def records(sources):
    wanted = set(PAIRS) | D02
    ids = re.compile(rb'"id":"(' + "|".join(sorted(wanted)).encode() + rb')","level"')
    for source in sources:
        with source.open("rb") as stream:
            for line in stream:
                m = ids.search(line)
                if m:
                    key = m[1].decode()
                    wanted.remove(key)
                    yield key, json.loads(line)
    assert not wanted, sorted(wanted)


def scenario(key, item):
    if key in D02:
        q = [255, 256, 65535, 65536, 65537, 16777215, 16777216][(int(key[-3:]) - 13) // 3]
        width = (q.bit_length() + 7) // 8
        whole = width + 2 <= 4
        raw = (bytes([246, width]) + q.to_bytes(width, "big")).hex()
        assert raw in item["blocks"][0]["wire"]
        return [(0, "A" if whole else "R", 1000000, 0 if whole else None,
                 q * 10**8 if whole else 0)]
    return PAIRS[key]


def run(paths, output):
    with (BASE / "review/controls.tsv").open() as source:
        bound = {r["anchor"] for r in csv.DictReader(source, delimiter="\t")
                 if r["anchor"].split("-")[0] in {k.split("-")[0] for k in PAIRS}}
    assert bound == set(PAIRS)
    with (BASE / "review/alternatives.tsv").open() as source:
        open_rows = {r["id"]: r for r in csv.DictReader(source, delimiter="\t") if r["issue"] == "D02"}
    assert set(open_rows) == D02
    rows = []
    for key, item in records(paths):
        sides = []
        for index, expected, height, usage, destroyed in scenario(key, item):
            packet = model_blocks(item)[0] if index == "model" else item["blocks"][index]
            sides.append(packet)
            h, count, block, decision, gas, error, payments, _ = inspect(packet)
            assert (decision[0], h, payments["other_burn"]) == (expected, height, destroyed), key
            assert len(gas) == (count if expected == "A" else 0)
            if usage is not None:
                assert sum(v[0] for v in gas) == usage
            alternative = "-"
            if key in D02:
                assert decision == open_rows[key]["left_decision"]
                alternative = open_rows[key]["right_decision"]
                assert alternative == "ACCEPT"
                assert payments["fee"] == (10**10 if expected == "A" else 0)
                assert payments["legacy"] == (9 * 10**9 if expected == "A" else 0)
            rows.append((key, "whole" if key in D02 else ("left" if len(sides) == 1 else "right"),
                         index, h, count, decision, alternative, block,
                         hashlib.sha256(bytes.fromhex(packet["wire"])).hexdigest(),
                         payments["fee"], payments["gas_burn"], payments["other_burn"], error))
        if key == "STORE-042":
            assert sides[0]["wire"] == sides[1]["wire"]
            assert sides[0]["publication"]["before"] == sides[1]["publication"]["before"]
        if key == "MIX-004":
            assert "coin settlement" in sides[0]["error"]
            assert "asset <1025> settlement" in sides[1]["error"]
        if key == "NET-002":
            assert sides[1]["gas"][1:] == sides[0]["gas"][1:] + [[380, 380]]
        if key == "INS-013":
            assert sides[0]["parent"] == sides[1]["parent"]
    assert len(rows) == 47
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("w") as f:
        dst = csv.writer(f, delimiter="\t", lineterminator="\n")
        dst.writerow("id side index height txs decision alternative_model block wire_sha256 fee_238 gas_238 burn_238 error".split())
        dst.writerows(sorted(rows))
    print(Counter((r[1], r[5]) for r in rows))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path, nargs="+")
    parser.add_argument("--output", type=Path, default=ROOT / "target/semantic/assets-controls.tsv")
    args = parser.parse_args()
    run(args.logs, args.output)
