"""Export seven compact contiguous windows of genuine block bodies.

Read-only inputs are the legacy state dump and raw, height-indexed blocks.
The interval endpoints come from the fixed action fixtures. No mining or
legacy execution is involved.
"""
import argparse
import csv
from pathlib import Path

HERE = Path(__file__).resolve().parent
WINDOWS = [(1, 2), (20000, 20001), (30000, 30002), (40000, 40002),
           (41000, 41001), (107000, 107001), (110001, 110002)]
UNIT = 10**238


def sources():
    rows = {}
    for file in (HERE / "proofs.tsv", HERE.parents[2] / "fullnode-tests/tests/fixtures/diamond_windows.tsv"):
        with file.open() as fp:
            for r in csv.DictReader(fp, delimiter="\t"):
                n = int(r["number"])
                assert n not in rows
                rows[n] = r
    assert sorted(rows) == [n for first, last in WINDOWS for n in range(first, last+1)]
    return rows


def opening_counters(state, rows):
    # One state record per numbered diamond. Truncate an individual 90%
    # burn to accounting units before contributing to the running total.
    fees = {}
    with state.open("rb") as fp:
        for line in fp:
            if not line.startswith(b"0f") or line[14:15] != b"\t":
                continue
            sm = bytes.fromhex(line[15:].decode())
            assert bytes.fromhex(line[2:14].decode()) == sm[:6]
            n = int.from_bytes(sm[6:9], "big")
            if n > max(rows):
                continue
            assert n not in fees
            if n in rows:
                assert sm.hex() == rows[n]["smelt_hex"]
            if n+1 in rows:
                assert sm.hex() == rows[n+1]["previous_smelt_hex"]
            unit, size = sm[99:101]
            assert len(sm[101:-42]) == size < 128 and unit >= 2
            fees[n] = int.from_bytes(sm[101:-42], "big") * 10**unit
    assert sorted(fees) == list(range(1, max(rows)+1))
    burn, counters = 0, {}
    for n in sorted(fees):
        before = burn
        if n > 30000:
            burn += (9 * fees[n]) // (10 * UNIT)
        if n in rows:
            average = 10 if n <= 40000 else 1 + burn // (10**10 * (n-30000))
            assert average == int.from_bytes(bytes.fromhex(rows[n]["smelt_hex"])[-34:-32], "big")
            counters[n] = before, burn
    return counters


def export(state, blocks, output):
    rows = sources()
    counters = opening_counters(state, rows)
    by_height = {int(r["height"]): n for n, r in rows.items()}
    with output.open("w") as fp:
        print("window", "height", "mint", "open_burn", "close_burn", "body", sep="\t", file=fp)
        for a, b in WINDOWS:
            current = counters[a][0]
            for h in range(int(rows[a]["height"]), int(rows[b]["height"])+1):
                data = (blocks / f"{h}.block").read_bytes()
                assert int.from_bytes(data[1:6], "big") == h
                n = by_height.get(h, 0)
                before = current
                if n:
                    assert a <= n <= b and before == counters[n][0]
                    assert data.count(bytes.fromhex(rows[n]["mint_action_hex"])) == 1
                    current = counters[n][1]
                print(a, h, n, before, current, data.hex(), sep="\t", file=fp)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("state", type=Path)
    p.add_argument("blocks", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    export(args.state, args.blocks, args.output)
