"""Locate a primary request by its declared start and extent.

Indices exclude continuation probes. For a multi-block request only its last
attempted block is returned, even when a successful prefix has been committed.
The prerequisites of eight historical DIA scenarios are incomplete. The
STORE models publish their focal results in raw configuration-specific notes.
Neither has an exact conventional block index. INS-032 remains a policy
question, although its current implementation does have a signed observation.
"""
import csv
from pathlib import Path
import re


DIA_GAPS = {1, 2, 3, 4, 6, 10, 19, 22}
with (Path(__file__).resolve().parents[3] / "semantics/hvm/atomic-nodes.tsv").open() as source:
    NODES = {r["id"]: r for r in csv.DictReader(source, delimiter="\t")}


def coordinates(topic, i, pre, sequence):
    """Setup and requested extent, determined only by fixture inputs."""
    offset, blocks, txs = 0, 1, None
    height = 900000
    if topic == "ASSET":
        height = {1: 765431, 2: 765432, 7: 1599999, 8: 1600000, 9: 1600000}.get(i, height)
    if topic == "ATM":
        source = re.search(r"AN-\d+", pre)[0]
        witness = NODES[source]["witness"]
        offset = 0 if witness == "-" else len(witness.split(","))
    if topic in ("CHN", "STORE"):
        age = re.match(r"H\+(\d+)", sequence)
        height = (1000000 if topic == "CHN" else 900000) + (int(age[1]) if age else 0)
    if topic == "DIA":
        height = int(re.match(r"h=(\d+)", sequence)[1])
        if i in (2, 3, 4, 6):
            blocks = 2
    if topic == "DUE":
        height = int(re.search(r" at (\d+)", sequence)[1])
    if topic in ("HLD", "INS", "MIX"):
        height = 1000000
    if topic in ("FRC", "LSE"):
        height = None
    if topic in ("BUD", "RXP", "VST"):
        txs = 3
    if topic in ("DUE", "FRC", "TTL"):
        txs = 2
    if topic == "NET":
        layout, parts = sequence.split()[:2]
        txs = 2 if layout == "ONE" else parts.count("+") + 2
    if ((topic == "CLR" and " // " in sequence) or (topic == "GAT" and i in (54, 55))
            or (topic == "HLD" and "NEXT" in sequence) or (topic == "LSE" and "SPLIT" in sequence)
            or (topic == "MIX" and "↑" in sequence)):
        blocks = 2
    return height, offset, blocks, txs



def focal(identifier, row, result):
    topic, suffix = identifier.split("-")
    number = int(suffix)
    if (topic == "DIA" and number in DIA_GAPS) or identifier in ("STORE-041", "STORE-042"):
        return []
    start, skip, block_count, tx_count = coordinates(topic, number, row["pre"], row["sequence"])
    stream = result["blocks"]
    first = 0 if start is None else next(i for i, b in enumerate(stream) if b["height"] == start)
    first += skip
    consumed = 0
    for i in range(first, len(stream)):
        block = stream[i]
        if block["publication"]["status"] == "UNCHANGED":
            # A failed request ends the history, even before its planned length.
            return [i]
        if tx_count is None:
            if i + 1 - first == block_count:
                return [i]
        else:
            consumed += len(block["gas"]) - 1
            if consumed >= tx_count:
                assert consumed == tx_count
                return [i]
    raise ValueError(f"{identifier} lacks a complete request")


def model_blocks(result):
    """The first model block is focal. A second one is the allowance recovery probe."""
    import json
    if result["id"] not in ("STORE-041", "STORE-042"):
        return []
    packets = [json.loads(n.removeprefix("STORE_MODEL ")) for n in result["notes"]
               if n.startswith("STORE_MODEL ")]
    for block in packets:
        assert block["configuration"] == "StorageModel"
        assert block["model"] == int(result["id"].split("-")[1])
        assert len(block["params_digest"]) == 64
    return packets
