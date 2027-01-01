"""Audit every signed integer point of the redemption journal, independently of Rust status."""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re

from blind import inspect, table


def verify(log, output):
    schedule = table("hvm/redemption")
    points = {}
    for key, row in schedule.items():
        for filler in range(int(row["lo"]), int(row["hi"]) + 1):
            point = f"{key}.{filler:04}"
            assert point not in points
            points[point] = row, filler
    assert len(points) == 128121
    states, result = set(), Counter()
    output.parent.mkdir(parents=True, exist_ok=True)
    with log.open("rb") as stream, output.open("w") as report:
        dst = csv.writer(report, delimiter="\t", lineterminator="\n")
        dst.writerow("id profile gas_byte decision C R S J rebate_retained charged gas_burn_238 journal_sha256".split())
        for line in stream:
            packet = json.loads(line)
            key = packet["id"]
            expected, filler = points.pop(key)
            raw = [b for b in packet["blocks"] if b["height"] == 900000]
            assert len(raw) == 1, key
            _, count, _, decision, gas, error, fee, digests = inspect(raw[0])
            accepted = decision == "ACCEPT"
            assert count == 1 and digests == 1 + int(accepted)
            assert decision == expected["decision"], key
            expected_cost = tuple(int(expected[c]) for c in ("C", "R0", "S", "J"))
            c, r, s, j = expected_cost
            expected_cost = c, r + filler, s, j
            notes = packet["notes"]
            assert notes[0] == f"filler={filler}", key
            meter = [x for x in notes if x.startswith("meter=")][-1]
            fields = re.match(r"meter=\[(\d+), (\d+), (\d+), (\d+)\] rebate=(\d+) error=(None|Some)", meter)
            assert fields and tuple(map(int, fields.groups()[:4])) == expected_cost, key
            assert (fields[6] == "None") == accepted, key
            rebate = int(fields[5]) if accepted else 0
            assert rebate == int(expected["rebate"]), key
            billed = 0
            if accepted:
                used = sum(expected_cost)
                billed = max(0, used - rebate)
                assert billed == int(expected["N_lo"]) + filler - int(expected["lo"]), key
                assert billed == int(expected["N_hi"]) + filler - int(expected["hi"]), key
                assert gas == [[used, billed]] and fee["gas_burn"] == billed * 50000
                assert fee["escrow"] == int(expected["budget"]) * 50000 and fee["fee"] == 1000000
            else:
                assert error and not gas and not fee, key
            physical = [x.split(" = ", 1)[1] for x in notes[-2:] if x.startswith("physical ")]
            assert len(physical) == 2, key
            age = 100 if expected["profile"] in ("LAPSE", "REUSE") else 99
            for slot, value in zip(("slot01", "slot02"), physical):
                kind = expected[slot]
                if kind == "-":
                    assert value == "None", key
                    continue
                stamp, number = (900000 - age, 3) if kind == "OLD" else (900000, 2)
                assert f"charge: Uint5({stamp}), live_credit: Uint4(2100)" in value, key
                assert f"recover_credit: Uint4(0), data: U8({number})" in value, key
            assert packet["status"] == "MATCH" and packet["failure"] is None
            states.add((expected["profile"], expected["m"]))
            result[decision] += 1
            dst.writerow((key, expected["profile"], expected["m"], decision, *expected_cost,
                          rebate, billed, fee["gas_burn"], hashlib.sha256(line).hexdigest()))
    assert not points and len(states) == 21
    print(f"{sum(result.values())} distinct points across {len(schedule)} intervals and {len(states)} profile and gas pairs", dict(result))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    verify(args.journal, args.output)
