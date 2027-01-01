"""Index primary and auxiliary identifiers from semantic_receivers evidence."""

import argparse
from collections import defaultdict
from contextlib import contextmanager
import json
from pathlib import Path
import re
import subprocess

from focal import focal


ROOT = Path(__file__).resolve().parents[3] / "semantics"
TOPICS = """
TIL RID LIV PIV RSP OBS LMR SGX DRN HFL LCK CBK RLY SIG LIF SET GRT PEN TRI
ORD TAG DMC HOOK INT BND MND
""".split()
TABLES = """
message-reads ticket-reuse live-reads script-reads grant-reuse lock-meter
grant-sequence drain drain-bounds float-sequence stamps relay consent
settlement grant-edges pending-edges triple-edges order-edges tickets
drain-meter bindings mandates chains abst
""".split()
TOKEN = re.compile(r"\b[A-Z]+-\d+(?:\.checkpoint\.\d+)?\b")


@contextmanager
def evidence(path):
    """Accept a raw journal or the compressed journal from verify-semantic.py."""
    if path.suffix != ".zst":
        with path.open("rb") as stream:
            yield stream
        return
    with subprocess.Popen(["zstd", "-qdc", "--", path], stdout=subprocess.PIPE) as proc:
        with proc.stdout as stream:
            yield stream
        if proc.wait() != 0:
            raise ValueError(f"failed to decompress {path}")


def load(folder, name):
    path = ROOT / folder / f"{name}.tsv"
    with path.open(encoding="utf8") as stream:
        next(stream)
        rows = [row.rstrip("\n").split("\t") for row in stream]
    result = {}
    for row in rows:
        key = row[0]
        if name == "checkpoints":
            key += ".checkpoint." + row[1]
        if key in result:
            raise ValueError(f"Duplicate {key} in {path}")
        result[key] = row
    return result


def audit(path, output, controls_output=None, focal_output=None):
    tables = {f"topics/{t}": load("topics", t) for t in TOPICS}
    tables.update({f"hvm/{t}": load("hvm", t) for t in TABLES})
    tables["hvm/checkpoints"] = load("hvm", "checkpoints")
    tables["review/settlements-11"] = load("review", "settlements-11")
    ids = set().union(*(set(table) for table in tables.values()))
    references = defaultdict(set)
    controls = {
        key: row for key, row in load("review", "controls").items()
        if row[1].split("-")[0] in {"HOOK", "INT", "CBK", "SET"}
    }
    sides = {}
    seen = set()
    problems = []
    blocks = 0
    if focal_output:
        focal_output.write("id\tindex\theight\thash\toutcome\n")
    with evidence(path) as stream:
        for lineno, line in enumerate(stream, 1):
            result = json.loads(line)
            key = result["id"]
            if key.startswith(("L8.", "SAMPLE.L8.", "W8.", "SAMPLE.W8.", "R10.", "R11.", "R12.", "SAMPLE.R12.")):
                # Separate campaigns can also be linked into this test binary.
                if result["status"] != "MATCH" or result["failure"] or not result["blocks"]:
                    problems.append(f"{key} {result['status']} {result['failure']}")
                continue
            if key in seen or key not in ids:
                problems.append(f"unrecognized or duplicate row {key} on line {lineno}")
            seen.add(key)
            if result["status"] != "MATCH" or result["failure"] or not result["blocks"]:
                problems.append(f"{key} {result['status']} {result['failure']}")
                continue
            blocks += len(result["blocks"])
            references[key].add(key)
            topic = key.split("-")[0]
            if topic in TOPICS:
                row = tables[f"topics/{topic}"][key]
                record = {"sequence": row[7], "cost": row[12], "observe": row[15]}
                indices = focal(key, record, result)
                if key == "HOOK-037":
                    if indices:
                        problems.append("unexpected publishable HOOK-037 model block")
                    if focal_output:
                        focal_output.write("HOOK-037\t-\t-\t-\tMODEL\n")
                elif not indices:
                    problems.append(f"missing focal candidate for {key}")
                for idx in indices:
                    block = result["blocks"][idx]
                    if block["outcome"] != row[8]:
                        problems.append(f"focal candidate {key} index {idx} differs from {row[8]}")
                    if focal_output:
                        fields = (key, idx, block["height"], block["hash"], block["outcome"])
                        focal_output.write("\t".join(map(str, fields)) + "\n")
            for note in result["notes"]:
                if note.startswith("CONTROL "):
                    _, rule, anchor, side, reading = note.split(maxsplit=4)
                    side = side.removesuffix(":")
                    index = {"LEFT": 4, "RIGHT": 5}[side]
                    if (controls[rule][1], controls[rule][index]) != (anchor, reading):
                        problems.append(f"wrong side binding {key} {rule} {side}")
                    if (rule, side) in sides:
                        problems.append(f"duplicate control {rule} {side}")
                    sides[rule, side] = key
                    continue
                for item in TOKEN.findall(note):
                    if item in ids:
                        references[item].add(key)
    for table in TABLES:
        if table.endswith("-edges"):
            nodes = table.removesuffix("-edges") + "-nodes"
            tables[f"hvm/{nodes}"] = load("hvm", nodes)
            for row in tables[f"hvm/{table}"].values():
                for node in (row[1], row[3]):
                    references[node].update(references[row[0]])
    required = {
        "hvm/" + name for name in """
        message-reads live-reads script-reads ticket-reuse grant-reuse
        lock-meter drain-bounds chains abst
        """.split()
    }
    if output:
        output.write("table\tid\tverified_in\n")
    for name, table in tables.items():
        for item in table:
            direct = name in required or name.startswith(("topics/", "review/"))
            if not references[item] or (direct and item not in seen):
                problems.append(f"missing successful evidence for {name} {item}")
            if output:
                output.write(f"{name}\t{item}\t{','.join(sorted(references[item]))}\n")
    primary = sum(len(table) for k, table in tables.items() if k.startswith("topics/"))
    aux = sum(len(table) for k, table in tables.items() if k.startswith("hvm/"))
    ledgers = len(tables["review/settlements-11"])
    if controls_output:
        controls_output.write("rule\tanchor\tleft_group\tright_group\n")
    if sides or controls_output:
        for rule, row in controls.items():
            left = sides.get((rule, "LEFT"))
            right = sides.get((rule, "RIGHT"))
            if not left or not right:
                problems.append(f"missing side of {rule}")
            elif controls_output:
                controls_output.write(f"{rule}\t{row[1]}\t{left}\t{right}\n")
        print(f"{len(sides)} sides of {len(controls)} controls")
    print(f"{ledgers} Round 11 settlement histories")
    print(f"{len(seen)} result groups and {blocks} strict block observations")
    print(f"Expected {primary} primary IDs and {aux} auxiliary IDs including graph nodes")
    if problems:
        raise SystemExit("\n".join(problems[:20]) + f"\n{len(problems)} audit issues")
    print("All referenced groups matched and every expected ID is accounted for.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--index", type=argparse.FileType("w", encoding="utf8"))
    parser.add_argument("--controls-index", type=argparse.FileType("w", encoding="utf8"))
    parser.add_argument("--focal-index", type=argparse.FileType("w", encoding="utf8"))
    args = parser.parse_args()
    audit(args.evidence, args.index, args.controls_index, args.focal_index)
