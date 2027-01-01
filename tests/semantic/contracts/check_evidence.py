"""Check the two contract result files independently, using the frozen IDs.

No execution or expected outcome is synthesized here. This checks evidence
completeness, duplicate IDs and byte-level publication consistency. Rust
assertions compare the observations to their semantic predictions.
"""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parents[3]
TOPICS = "DBL RDR HND EDT RCL EVO PRV RQA LNK CODE CALL ALS RNT UPR FUS MAP CLM ENT XIT IR CAP NUM ENV"
AUXILIARY = """aliases claims double-reuse edit-sequence entry-stack
evolution-edges evolution-nodes exits owner-reuse provider-switch quota-edges
quota-nodes recall-meter reentrance resume-reads status-space upgrade-edges
upgrade-nodes weave"""


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def decisions(directory, name):
    path = ROOT / "semantics" / directory / f"{name}.tsv"
    lines = path.read_text().splitlines()
    header = lines[0].split("\t")
    # Node witnesses and local EDITX steps do not describe the final
    # publication of the complete containing history.
    if "decision" not in header or name == "edit-sequence":
        return {}
    at = header.index("decision")
    return {parts[0]: parts[at] for parts in (r.split("\t") for r in lines[1:])}


def revised_deployment(row):
    revisions = {
        "CODE-014": ("Revised admission rejects duplicate parent constructors", "REJECT"),
        "CODE-017": ("Revised admission accepts a locked library", "ACCEPT"),
    }
    if row["id"] in revisions:
        marker, outcome = revisions[row["id"]]
        if any(n.startswith(marker) for n in row["notes"]):
            return outcome
    return None


def focal(identifier, blocks):
    family = identifier.split("-", 1)[0]
    if identifier in {"IR-034", "IR-035", "CODE-052"}:
        return []  # explicit VM premises in disposable drafts
    if family == "NUM":
        # Setup deployment, main signed transfer and an optional state read.
        return [blocks[1]]
    if family == "LNK":
        # The paired LNK-030 histories precede the frozen sequence.
        # These two cases exercise multiple continuations from one parent.
        number = int(identifier[4:])
        if number in (33, 38):
            return [blocks[-3]]
        if number not in (6, 25, 56, 60, 62, 64):
            return [blocks[-2]]
    if family == "IR":
        # IR-014/015 have prior controls, so the last block remains focal.
        # IR-030/032/033 also put their successful controls first.
        if int(identifier[3:]) in {*range(1, 14), *range(16, 22), 25, 31}:
            return [blocks[-2]]
    if family == "CODE":
        if identifier == "CODE-015":
            return [blocks[-3]]  # independent dependencies and deployment
        if int(identifier[5:]) not in (4, 10, 16, 22, 36, 38, 45, 47, 48, 51, 52):
            return [blocks[-2]]
    if family == "CALL":
        if identifier in {"CALL-034", "CALL-035"}:
            return [blocks[-3]]  # independent deployment and Main
        if int(identifier[5:]) not in (10, 24, 47, 49, 50, 51, 52):
            return [blocks[-2]]
    if family == "CAP":
        number = int(identifier[4:])
        if number in (1, 2, 4, 8, 15, 16, 17, 19, 23, 34, 41):
            return [blocks[-3]]
        if number in (24, 25, 26, 29, 32, 35, 39, 40, 45, 46, 52):
            return [blocks[-2]]
    if identifier == "ENV-041":
        return [blocks[-3]]  # independent deployment and Use.View call
    if family == "ENV":
        return [blocks[-2]]
    if family in {"UPR", "RQA", "EDT", "RDR", "HND", "RNT", "REENTER", "FIN"} or re.fullmatch(r"L\d+", identifier):
        # Independent post-state probes, or the chosen next graph edge.
        return [blocks[-2]]
    if family in {"BACKR", "RECALL", "TALLY", "HANDY"}:
        return blocks  # both endpoints and all selected meter variations
    return [blocks[-1]]


def identifiers(directory, name):
    path = ROOT / "semantics" / directory / f"{name}.tsv"
    return [r.partition("\t")[0] for r in path.read_text().splitlines()[1:]]


def state_digest(rows):
    value = sha256()
    for key, data in sorted(rows.items()):
        for part in (key, data):
            raw = bytes.fromhex(part)
            value.update(len(raw).to_bytes(8, "big"))
            value.update(raw)
    return value.hexdigest()


def check_block(block):
    evidence = block["publication"]
    opening = dict(evidence["opening"])
    require(len(opening) == len(evidence["opening"]) == evidence["rows_before"],
            "opening key count")
    require(state_digest(opening) == evidence["before"], "opening digest")
    if block["outcome"] == "REJECT":
        require(evidence["status"] == "UNCHANGED", "rejected publication")
        require(evidence["after"] == evidence["before"], "rejected digest")
        require("changes" not in block and "child" not in block and "error" in block,
                "rejected delta or missing diagnostic")
        return
    require(block["outcome"] == "ACCEPT", "unknown block decision")
    require(evidence["status"] == "COMMIT_REOPEN", "accepted publication")
    require(block["child"] != block["parent"], "accepted child ID")
    require(block["receipts"] and block["gas"][0] == [0, 0], "receipts or coinbase cost")
    touched = set()
    for key, old, new in block["changes"]:
        require(key not in touched, "duplicate change")
        touched.add(key)
        require(opening.get(key) == old, "delta preimage")
        if new is None:
            opening.pop(key, None)
        else:
            opening[key] = new
    require(len(opening) == evidence["rows_after"], "closing key count")
    require(state_digest(opening) == evidence["after"], "closing digest")


def alternative_decisions():
    path = ROOT / "semantics/review/alternatives.tsv"
    items = [r.split("\t") for r in path.read_text().splitlines()[1:]]
    return {r[0]: r[6:8] for r in items if r[1] == "D09"}


def check_file(folder, binary, groups, frozen):
    alternatives = alternative_decisions()
    expected = {}
    for group, items in groups.items():
        for identifier in items:
            require(identifier not in expected, f"duplicate frozen ID {identifier}")
            expected[identifier] = group
    observed = set()
    decisions = Counter()
    statuses = Counter()
    failures = []
    comparisons = Counter()
    with (folder / f"{binary}.jsonl").open() as stream:
        for line in stream:
            row = json.loads(line)
            identifier = row["id"]
            # Layout and shared-funding campaigns have their own index.
            if re.match(r"^(?:SAMPLE\.)?(?:L8|W8|R12)\.", identifier):
                require(row["level"] == "BLOCK" and row["blocks"], identifier)
                require(row["status"] == "MATCH" and not row["failure"], identifier)
                continue
            if identifier in alternatives:
                require(row["level"] == "MODEL", identifier)
                require([b["outcome"] for b in row["blocks"]] == ["ACCEPT", *alternatives[identifier]],
                        f"deployment and paired controls {identifier}")
                require(row["blocks"][1]["parent"] == row["blocks"][2]["parent"], identifier)
            if identifier == "IR-036":
                require(row["status"] == "INCOMPLETE", "OPEN D09 status")
            require(identifier in expected, f"unknown observation {identifier}")
            require(identifier not in observed, f"duplicate observation {identifier}")
            observed.add(identifier)
            statuses[expected[identifier], row["status"]] += 1
            if row["failure"]:
                failures.append(identifier)
            if any(note.startswith("CONTROL signed immutable L") for note in row["notes"]):
                blocks = row["blocks"]
                require(len(blocks) == 7, f"control block count {identifier}")
                control_note, = [n for n in row["notes"] if n.startswith("CONTROL signed immutable L")]
                revised = "D/E parents [U]," in control_note
                require(revised or "D/E parents [U,L]," in control_note, identifier)
                for i, block in enumerate(blocks[:4]):
                    message = "must be update-locked" if revised or i >= 2 else "not an instance inherit member"
                    if revised and i < 2:
                        require("inherited dependency " in block["error"], identifier)
                    require(block["outcome"] == "REJECT" and message in block["error"],
                            f"dependency admission {identifier}")
                require(blocks[4]["outcome"] == "ACCEPT", f"locked deployment {identifier}")
                require(blocks[5]["outcome"] == blocks[6]["outcome"], f"paired outcome {identifier}")
                # Header bytes 11..43 bind each distinct setup block.
                control, model = (bytes.fromhex(b["wire"]) for b in blocks[5:])
                require(control[:11] == model[:11] and control[43:] == model[43:],
                        f"paired transaction bytes {identifier}")
                attempts = [n for n in row["notes"] if n.startswith("h900000 tx1 ")]
                require(len(attempts) == 2 and attempts[0] == attempts[1],
                        f"paired diagnostic and gas {identifier}")
            if row["level"] == "BLOCK":
                require(row["blocks"], f"{identifier} lacks a block")
            if frozen.get(identifier) in {"ACCEPT", "REJECT"}:
                for current in focal(identifier, row["blocks"]):
                    if revised := revised_deployment(row):
                        require(frozen[identifier] != revised and current["outcome"] == revised,
                                f"revised {identifier} deployment")
                        print(f"{identifier} changed by design. Frozen {frozen[identifier]}, current {revised}.")
                        continue
                    require(current["outcome"] == frozen[identifier], f"focal decision {identifier}")
                    comparisons[expected[identifier]] += 1
            for i, block in enumerate(row["blocks"]):
                try:
                    check_block(block)
                except Exception as error:
                    raise ValueError(f"{identifier} block {i}") from error
                decisions[block["outcome"]] += 1
    missing = sorted(expected.keys() - observed)
    require(not missing, f"missing {len(missing)} observations, first ten {missing[:10]}")
    print(binary, len(observed), "IDs")
    for key, n in sorted(statuses.items()):
        print(*key, n)
    print("All blocks including setups, siblings and probes", dict(decisions))
    print("Frozen block decisions checked", dict(comparisons))
    print("Recorded semantic failures", failures)


def main():
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/semantic/results"
    frozen = {}
    for section, files in (("topics", TOPICS), ("hvm", AUXILIARY),
                           ("review", "continuity"), ("catalog", "finance")):
        for name in files.split():
            frozen.update(decisions(section, name))
    check_file(folder, "semantic_contracts", {
        "topic": [i for t in TOPICS.split() for i in identifiers("topics", t)],
        "hvm": [i for t in AUXILIARY.split() for i in identifiers("hvm", t)],
        "review": identifiers("review", "continuity"),
        "D09": list(alternative_decisions()),
    }, frozen)
    library = (ROOT / "semantics/hvm/LIBRARY.md").read_text()
    for line in library.splitlines():
        cells = [cell.strip() for cell in line.split("|")]
        if len(cells) >= 6 and re.fullmatch(r"L\d+", cells[1]):
            frozen[cells[1]] = "REJECT" if cells[4].startswith("N") else "ACCEPT"
    check_file(folder, "semantic_contract_examples", {
        "finance": identifiers("catalog", "finance"),
        "library": re.findall(r"^\| (L\d+) \|", library, re.MULTILINE),
    }, frozen)


if __name__ == "__main__":
    main()
