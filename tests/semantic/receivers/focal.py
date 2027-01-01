"""Locate the final attempted primary candidate, independent of its outcome.

The receiver test records actual candidates in dispatch order. Setup blocks run
at H-1, outside the business history. A failed candidate remains in the journal.
HVM replays and local probes never add a candidate. This function does not read
decision, status, outcome, commit or error text.
"""

import re

H = 900_000
GRAPH = {"GRT": "GRANT", "PEN": "PENDING", "TRI": "TRIPLE", "ORD": "ORDER", "DRN": "DRAIN"}
SINGLE = {
    "TIL", "PIV", "LIV", "OBS", "LMR", "RLY", "SIG", "DMC", "HOOK", "INT", "BND",
}


def _primary_length(notes, marker):
    """Count head observations in the first schedule before any auxiliary row."""
    count = 0
    started = False
    for line in notes:
        if line.startswith(marker):
            if started:
                break
            started = True
        if started and line.startswith("head="):
            count += 1
    if not count:
        raise ValueError(f"missing {marker} schedule")
    return count


def focal(identifier, row, result):
    """Return zero-based candidate indices for the signed focal history.

    HOOK-037 has a separate strict run. Its stipulated host policy is only
    exercised in the disposable model replay and has no publishable block.
    """
    if identifier == "HOOK-037":
        return []
    if identifier != result["id"]:
        raise ValueError(f"wrong receiver journal for {identifier}")
    topic = identifier.split("-")[0]
    seq = row["sequence"]
    notes = result["notes"]
    candidates = [i for i, b in enumerate(result["blocks"]) if b["height"] >= H]
    if topic in SINGLE:
        # Additional observations are fresh forks or follow-ups. This includes
        # static signature refusals for SIG with no local transaction frame.
        offset = 0
    elif topic in GRAPH:
        # Each graph edge emits its own ID before dispatch. The first occurrence
        # of the named edge is the primary. Earlier edges are setup prefixes.
        # DRN also dispatches one block per marker up to the named DRAIN row.
        prefix = GRAPH[topic] + "-"
        labels = [line for line in notes if line.startswith(prefix)]
        offset = labels.index(row["observe"].split(",")[0])
    elif topic in {"RID", "RSP"}:
        # The binding lists actual attempts before the first comma. The sibling
        # and independent spend probes always follow the first history.
        offset = int("cuts=C" in row["observe"] and ">" in row["observe"].split(",")[0])
    elif topic == "SGX":
        # Sequence lists the exact reached transactions with their heights.
        offset = len(set(re.findall(r"@(\d+)", seq))) - 1
    elif topic == "HFL":
        offset = _primary_length(notes, "CASHX-") - 1
    elif topic == "LCK":
        offset = int(seq.endswith("via CUT"))
    elif topic == "CBK":
        offset = int(identifier == "CBK-009")
    elif topic == "LIF":
        offset = row["cost"].count(" // ")
    elif topic == "SET":
        # The duplicate-issuance probe uses a separate direct block and has
        # no head marker. Count the primary I/U/T/W groups only.
        offset = _primary_length(notes, "SETTLE-") - 1
    elif topic == "TAG":
        offset = int("cut 1" in seq and result["blocks"][candidates[1]]["height"] == H + 1)
    elif topic == "MND":
        # The claim is always last. Views, retries and alternative claims follow.
        offset = seq.split("Cuts ")[1].count("1")
    else:
        raise ValueError(f"unknown receiver topic {topic}")
    if not 0 <= offset < len(candidates):
        raise ValueError(f"missing focal block for {identifier}")
    return [candidates[offset]]
