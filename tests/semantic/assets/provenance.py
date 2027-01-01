"""Check the authenticity and scope of fixed diamond fixtures without replay or mining.

All arguments are existing read-only data. The optional name scan is a cached
subset of a complete local block dump. Negative results apply only to that dump.
"""
import argparse
from collections import Counter
import csv
import hashlib
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("state", type=Path, help="verified-legacy.tsv")
    p.add_argument("--exported", type=Path, help="folder of already exported <height>.block files")
    p.add_argument("--matches", type=Path, help="cached VVSBUV match lines of the old block dump")
    args = p.parse_args()
    proofs = {}
    for path in (HERE / "proofs.tsv", ROOT / "fullnode-tests/tests/fixtures/diamond_windows.tsv"):
        with path.open() as f:
            for row in csv.DictReader(f, delimiter="\t"):
                n = int(row["number"])
                assert n not in proofs
                raw = bytes.fromhex(row["mint_action_hex"])
                smelt = bytes.fromhex(row["smelt_hex"])
                assert len(raw) == (72 if n <= 20000 else 104)
                assert raw[:2] == b"\x00\x04" and raw[2:11] == smelt[:9]
                assert raw[2:8].decode() == row["name"] and int.from_bytes(raw[8:11], "big") == n
                assert int.from_bytes(smelt[9:14], "big") == int(row["height"])
                assert raw[11:43] == smelt[46:78]
                assert raw[51:72] == smelt[78:99]
                assert raw[43:51] == smelt[-42:-34]
                proofs[n] = (row, raw, smelt)
    # This derived copy cannot supply an alternate first predecessor.
    assert bytes.fromhex((ROOT / "tools/derived/diamond-1.hex").read_text()) == proofs[1][1]
    seen = Counter()
    total = zero_address = zero_prev = 0
    with args.state.open("rb") as f:
        for line in f:
            if not line.startswith(b"0f"):
                continue
            key, val = line.rstrip().split(b"\t")
            if len(key) != 14:
                continue
            smelt = bytes.fromhex(val.decode())
            assert bytes.fromhex(key[2:].decode()) == smelt[:6]
            n = int.from_bytes(smelt[6:9], "big")
            total += 1
            zero_address += not any(smelt[78:99])
            zero_prev += not any(smelt[46:78])
            if n in proofs:
                seen[n] += 1
                assert smelt == proofs[n][2], n
    assert seen == Counter({n: 1 for n in proofs}), seen
    print(f"state smelts={total} zero reward={zero_address} zero predecessor={zero_prev}")
    print(f"all {len(proofs)} exact fixtures match unique historical rows")
    print("110001", proofs[110001][0]["name"], "single sealed birth")
    transfer = bytes.fromhex((HERE / "transfer-632120.hex").read_text())
    assert b"\x00\x06" + proofs[107001][1][51:72] in transfer
    assert b"\x0cVVSBUV" in transfer
    if args.exported:
        rows = re.findall(r"^\| (\d+) \| [^|]+ \| ([a-f0-9]{64}) \|$", (HERE / "NOTES.md").read_text(), re.M)
        assert len(rows) == 9
        for height, digest in rows:
            block = (args.exported / (height + ".block")).read_bytes()
            assert hashlib.sha256(block).hexdigest() == digest
            assert int.from_bytes(block[1:6], "big") == int(height)
            payload = transfer if height == "632120" else next(
                a for r, a, _ in proofs.values() if r["height"] == height)
            assert block.count(payload) == 1
        print("9 SHA-256 digests and exact block inclusions verified")
    if args.matches:
        with args.matches.open() as f:
            rows = [bytes.fromhex(line.split("\t")[1]) for line in f if "\t" in line]
        aligned = [b for b in rows if b"VVSBUV" in b]
        assert any(transfer in block for block in aligned)
        kind5 = [int.from_bytes(b[1:6], "big") for b in aligned if b"\x00\x05VVSBUV" in b]
        print(f"cached name hits={len(rows)}, byte-aligned blocks={len(aligned)}, kind-5 candidates={kind5}")


if __name__ == "__main__":
    main()
