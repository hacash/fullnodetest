"""Audit both sides of the contract controls and their signed block positions."""
import csv
import json
from pathlib import Path
import re
import sys

from check_evidence import ROOT, check_block, decisions, focal, require, revised_deployment

TOPICS = "CODE CALL ENV IR LNK XIT CAP".split()
ANCHORS = {
    "CODE-R04": "CODE-022", "CODE-R10": "CODE-052",
    "CALL-R08": "CALL-049", "ENV-R02": "ENV-005", "ENV-R06": "ENV-023",
    "IR-R03": "IR-014", "IR-R06": "IR-024", "IR-R08": "IR-033", "IR-R09": "IR-034",
    "LNK-R06": "LNK-030", "XIT-R03": "XIT-047", "CAP-R04": "CAP-026",
}
# A is an accepted block and R is a rejected candidate. This alphabet also
# records fixture deployments and follow-ups. The primary is selected apart.
ORDERS = {
    "CODE-022": "ARAAAR", "CODE-052": "A", "CALL-049": "ARAAARAAAR",
    "ENV-005": "AAAAAA", "ENV-023": "AAAA", "IR-014": "AR", "IR-015": "ARR",
    "IR-023": "AA", "IR-024": "AR", "IR-033": "AAAR", "IR-034": "AA",
    "LNK-030": "ARAAAAARA", "XIT-047": "AR", "XIT-039": "AA",
    "EXIT-317": "AR", "EXIT-301": "AA", "CAP-026": "ARA", "CAP-024": "AAA",
}


def check(folder):
    with (ROOT / "semantics/review/controls.tsv").open() as stream:
        rows = csv.DictReader(stream, delimiter="\t")
        controls = {r["rule"]: r["anchor"] for r in rows
                    if r["anchor"].partition("-")[0] in TOPICS}
    require(controls == ANCHORS, "frozen anchors")
    predicates = {key: decision for name in TOPICS
                  for key, decision in decisions("topics", name).items()}
    cases = {}
    with (folder / "semantic_contracts.jsonl").open() as source:
        for line in source:
            row = json.loads(line)
            key = row["id"]
            if key not in ORDERS and key not in predicates:
                continue
            require(key not in cases, f"duplicate {key}")
            cases[key] = row
            for block in row["blocks"]:
                check_block(block)
            if key in ORDERS:
                order = "".join(b["outcome"][0] for b in row["blocks"])
                require(order == ORDERS[key], f"{key} block roles {order}")
            if key in predicates:
                primary = focal(key, row["blocks"])
                expected = int(key not in {"IR-034", "IR-035", "CODE-052"})
                require(len(primary) == expected, f"{key} primary count")
                if primary and predicates[key] in ("ACCEPT", "REJECT"):
                    decision = revised_deployment(row) or predicates[key]
                    require(primary[0]["outcome"] == decision, f"{key} decision")
    require(not ((set(ORDERS) | set(predicates)) - cases.keys()), "missing primary or control")
    for key in ORDERS:
        require(cases[key]["status"] == "MATCH", f"{key} branch checks")
    _, terminal, overflow = cases["IR-015"]["blocks"]
    require("code: 205," in terminal["error"] and "CodeNotWithEnd" in terminal["error"],
            "IR-015 terminal control")
    require("code: 206," in overflow["error"] and "JumpOverflow" in overflow["error"]
            and "jump outside function at 0" in overflow["error"], "IR-015 exit destination")

    def block(key, index):
        return cases[key]["blocks"][index]

    # The setup record may differ. Exclude only the block's parent ID and
    # require the exact same complete signed requests, coinbase and header.
    def same_request(k1, i1, k2, i2):
        x, y = [bytes.fromhex(block(k, i)["wire"]) for k, i in ((k1, i1), (k2, i2))]
        require(x[:11] == y[:11] and x[43:] == y[43:], f"{k1}, {k2} request")

    for left, right in (("IR-024", "IR-023"), ("XIT-047", "XIT-039"),
                        ("EXIT-317", "EXIT-301"), ("CAP-026", "CAP-024")):
        same_request(left, 1, right, 1)
    same_request("CALL-049", 1, "CALL-049", 3)
    same_request("CALL-049", 5, "CALL-049", 7)
    same_request("IR-033", 1, "IR-033", 3)
    for key, left, right in (("CODE-022", 1, 2), ("ENV-005", 0, 2),
                             ("ENV-023", 0, 2), ("IR-014", 0, 1), ("LNK-030", 1, 4)):
        require(block(key, left)["parent"] == block(key, right)["parent"], f"{key} opening")
        require(block(key, left)["wire"] != block(key, right)["wire"], f"{key} variant")
    for key, first, next_index in (("CODE-022", 2, 3), ("ENV-005", 0, 1),
                                   ("ENV-005", 2, 3), ("ENV-023", 0, 1),
                                   ("ENV-023", 2, 3), ("LNK-030", 4, 5),
                                   ("CAP-024", 1, 2)):
        require(block(key, first)["child"] == block(key, next_index)["parent"], f"{key} successor")
    for key, attempt, sibling in (("LNK-030", 1, 2), ("LNK-030", 7, 8), ("CAP-026", 1, 2)):
        require(block(key, attempt)["parent"] == block(key, sibling)["parent"], f"{key} retry")
    ledger = [s for s in cases["CODE-052"]["notes"] if s.startswith("draft main ")]
    editions = [s.split("ledger edition ")[1] for s in ledger]
    gas = [json.loads(s.split("gas=")[1].split(", ledger")[0]) for s in ledger]
    require(len(editions) == 5 and editions[0] == editions[1] != editions[2]
            and editions[2] == editions[3] == editions[4], "warm editions")
    size = int(re.search(r"raw_size: Uint4\((\d+)\)", editions[0])[1])
    require(gas[1] == gas[3] and gas[2][1] - gas[1][1] == 32 + (size + 63) // 64,
            "digest refresh debit")
    notes = cases["IR-034"]["notes"]
    require(any("call r=19" in n and "cycles_used: 0" in n for n in notes), "r=19")
    require(any("call r=20" in n and "cycles_used: 196" in n for n in notes), "r=20")
    print(f"{len(ANCHORS)} paired controls, {len(predicates)} primary positions")
    print("Other primary observations", {k: r["status"] for k, r in sorted(cases.items())
                                        if r["status"] != "MATCH"})


if __name__ == "__main__":
    check(Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/semantic/results")
