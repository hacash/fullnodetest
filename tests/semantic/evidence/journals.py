"""Streaming journal reader, raw state reconstruction and receipt verification.

The input directory can be the archived journals directory or an ordinary
SEMANTIC_OUT directory. The evidence has no dependency on a live node.
"""
import csv
from collections import Counter
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

import accounting
import receipts

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "semantics"
HERE = ROOT / "tests/semantic"
sys.path.insert(0, str(HERE))
from assets import focal as asset
from contracts import check_evidence as contracts
from receivers import focal as receiver

if not __debug__:
    raise RuntimeError("Keep Python assertions enabled")


def read(name):
    with (BASE / (name + ".tsv")).open(encoding="utf8") as stream:
        columns = next(stream).rstrip("\r\n").split("\t")
        assert len(columns) == len(set(columns))
        for line in stream:
            yield dict(zip(columns, line.rstrip("\r\n").split("\t"), strict=True))


def by_id(name, key="id"):
    rows = list(read(name))
    out = {r[key]: r for r in rows}
    assert len(rows) == len(out), name
    return out


def tsv(path, records):
    path = Path(path)
    path.parent.mkdir(exist_ok=True, parents=True)
    records = iter(records)
    first = next(records)
    with path.open("w", encoding="utf8", newline="") as stream:
        output = csv.DictWriter(stream, list(first), delimiter="\t", lineterminator="\n")
        output.writeheader()
        output.writerow(first)
        output.writerows(records)


def source(folder, name):
    raw = Path(folder) / (name + ".jsonl")
    zipped = raw.with_suffix(".jsonl.zst")
    if zipped.is_file():
        assert not raw.is_fifo(), f"live writer for {zipped}"
        return zipped
    if not raw.is_file():
        raise FileNotFoundError(raw)
    return raw


@contextmanager
def contents(path):
    if path.suffix == ".zst":
        proc = subprocess.Popen(["zstd", "-dcq", "--", str(path)], stdout=subprocess.PIPE)
        try:
            with proc.stdout as stream:
                yield stream
        finally:
            rc = proc.wait()
        assert rc == 0, f"zstd error in {path}"
    else:
        with path.open("rb") as stream:
            yield stream


def journal(path, only=None):
    with contents(Path(path)) as stream:
        for index, raw in enumerate(stream, 1):
            assert raw.endswith(b"\n"), (path, index, "truncated")
            if only is not None:
                k = raw.rfind(b'"id":"')
                assert k >= 0
                if raw[k+6:raw.index(b'"', k+6)].decode() not in only:
                    continue
            row = json.loads(raw)
            assert row["status"] in {"MATCH", "BLOCKED", "INCOMPLETE", "MISMATCH"}, row["id"]
            assert (row["status"] == "MISMATCH") == (row["failure"] is not None), row["id"]
            yield index, row, raw


def settle(b):
    # A receipt-disabled execution still has a wire transaction count.
    count = int(b["wire"][150:158], 16)
    gas = b.get("gas", [None]*count)
    assert count == len(gas) and count
    return accounting.check(b["height"], b["changes"], gas)


def block(b, stats, *, full=False):
    stats["blocks"] += 1
    result = b["outcome"]
    assert result in ("ACCEPT", "REJECT")
    pub = b["publication"]
    stats[result] += 1
    for name in ("before", "after"):
        assert re.fullmatch("[0-9a-f]{64}", pub[name])
    assert pub["rows_before"] >= 0
    if "stage" in b:
        assert result == "REJECT" and "hash" not in b
        stats["admission"] += 1
    else:
        assert re.fullmatch("[0-9a-f]{64}", b["hash"])
    if result == "ACCEPT":
        assert "error" not in b and b["child"] != b["parent"]
        assert pub["status"] == "COMMIT_REOPEN" and pub["rows_after"] > 0
        assert pub["before"] != pub["after"]
        if "gas" in b:
            assert b["gas"][0] == [0, 0]
            assert all(0 <= net <= gross for gross, net in b["gas"])
            stats["transactions"] += len(b["gas"])-1
        else:
            stats["quiet"] += 1
    else:
        assert pub["status"] == "UNCHANGED" and pub["after"] == pub["before"]
        assert b["error"] and all(k not in b for k in ("child", "gas", "changes", "receipts"))
    if "opening" in pub:
        assert isinstance(b["wire"], str)
        if result == "ACCEPT" and "gas" not in b:
            # Use the raw database preimage/delta check below. An explicitly
            # silent block must never be assigned invented event data.
            assert "receipts" not in b
            opening = dict(pub["opening"])
            assert len(opening) == len(pub["opening"]) == pub["rows_before"]
            assert contracts.state_digest(opening) == pub["before"]
            for key, old, new in b["changes"]:
                assert opening.get(key) == old
                if new is None:
                    opening.pop(key, None)
                else:
                    opening[key] = new
            assert len(opening) == pub["rows_after"]
            assert contracts.state_digest(opening) == pub["after"]
        else:
            contracts.check_block(b)
        stats["reconstructed"] += 1
    else:
        assert not full, "missing opening for primary history"
    if "changes" in b:
        assert result == "ACCEPT"
        stats["tx_markers"] += settle(b)
        stats["balanced"] += 1
        if "receipts" in b:
            stats["events"] += receipts.check(b)
            stats["receipts"] += 1
    elif result == "ACCEPT":
        assert "opening" not in pub


def model_blocks(record):
    if record["id"] == "EDITION.HOOK-037":
        blocks = [json.loads(x.removeprefix("HOST_MODEL ")) for x in record["notes"]
                  if x.startswith("HOST_MODEL ")]
        assert record["level"] == "MODEL_BLOCK"
        assert [b["role"] for b in blocks] == ["focal", "depth_one", "no_permit"]
        assert all(b["configuration"] == "HostPolicyModel" for b in blocks)
        focal, depth, permit = blocks
        assert focal["outcome"] == "REJECT" and "OutOfCallDepth(407)" in focal["error"]
        assert [b["gas"][-1] for b in (depth, permit)] == [[218, 218], [271, 271]]
        assert focal["wire"] == record["blocks"][1]["wire"]
        return blocks
    if not record["id"].startswith("REBATE.GAS-"):
        return asset.model_blocks(record)
    positions = {
        "REBATE.GAS-030": [(0, "focal"), (0, "next_height")],
        "REBATE.GAS-031": [(48, "focal"), (47, "replacement")],
    }
    blocks = [json.loads(x.removeprefix("REBATE_MODEL ")) for x in record["notes"]
              if x.startswith("REBATE_MODEL ")]
    assert not record["blocks"] and record["level"] == "MODEL_BLOCK"
    for b, (last, role) in zip(blocks, positions[record["id"]], strict=True):
        assert b["configuration"] == "RebateModel" and b["chain_id"] == b["kind"] == 61002
        assert b["height"] == 810000 + (role == "next_height")
        assert b["last"] == last and b["role"] == role and b["mainnet_decode_error"]
        ok = last <= 47
        gross = 100 + (last if ok else 0)
        assert b["meter"] == dict(gross=gross, rebate=120, settled=ok,
                                  remaining_before_settlement=147-gross, remaining=0 if ok else 47)
        assert b["outcome"] == ("ACCEPT" if ok else "REJECT")
        if ok:
            assert b["gas"] == [[0, 0], [gross, max(0, gross-120)]]
    before, after = blocks[0]["publication"], blocks[1]["publication"]
    assert before["after"] == after["before"]
    return blocks


def observe(record, stats, full=False):
    stats["rows"] += 1
    stats[record["status"]] += 1
    if record["level"] == "BLOCK" and record["status"] == "MATCH":
        assert record["blocks"]
    for b in record["blocks"]:
        block(b, stats, full=full)
    for b in model_blocks(record):
        block(b, stats, full=True)
        stats["model_blocks"] += 1


def summary(name, stats):
    fields = ("rows MATCH MISMATCH BLOCKED INCOMPLETE blocks admission ACCEPT REJECT "
              "reconstructed balanced tx_markers receipts events model_blocks quiet transactions")
    return dict(name=name, **{k: stats[k] for k in fields.split()})


def inspect(path):
    stats = Counter()
    for n, record, _ in journal(path):
        try:
            observe(record, stats)
        except Exception as e:
            raise ValueError((path, n, record["id"])) from e
    return summary(path.name, stats)


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        print(inspect(Path(arg)), flush=True)

