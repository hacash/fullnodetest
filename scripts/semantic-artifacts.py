#!/usr/bin/env python3
"""Compare two complete case exports and reconstruct both images from each state table.

Accept directories or ZIP archives. Use the raw and ordered comparisons of
the same pair of schedules for the coordinates of the non-primary records.
This checks the exported files, independently of the campaign's state reader.
"""
import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager, ExitStack
import csv
from hashlib import sha256
import json
from pathlib import Path
import runpy
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
COORDINATES = {
    "result": "line",
    "claim": "trace",
    "domain_review": "line original_line witness_line",
    "assurance": "review_line witness_line frames_line portfolio_line hvm_line revision_lines numeric_line follow_up_lines",
    "refusal": "line",
    "execution_path": "original_line q_line e_line head_line",
    "alternatives": "line",
    "supplements": "line",
}
HEADER = b"key\toperation\tbefore_present\tbefore\tafter_present\tafter"


def digest(data):
    return sha256(data).hexdigest()


def index(path, *fields):
    records = {}
    with path.open(encoding="utf8", newline="") as source:
        for row in csv.DictReader(source, delimiter="\t", quoting=csv.QUOTE_NONE):
            key = tuple(row[f] for f in fields)
            assert key not in records and None not in row and None not in row.values()
            records[key] = row
    return records


@contextmanager
def collection(path, ids):
    with ExitStack() as stack:
        files = defaultdict(list)
        if path.is_dir():
            def read(name):
                return (path / name).read_bytes()
            names = [p.relative_to(path).as_posix() for p in path.rglob("*") if p.is_file()]
        else:
            archive = stack.enter_context(ZipFile(path))
            read = archive.read
            names = archive.namelist()
        assert len(names) == len(set(names))
        for name in names:
            case, member = name.split("/")
            assert member not in {"", ".", ".."}
            files[case].append(member)
        assert set(files) == ids

        def load(case):
            return {name: read(case + "/" + name) for name in files[case]}

        yield load


def publication(data, record, packet):
    """Read key bytes in file order. Rebuild the two hash streams without applying a patch."""
    header, body = data.split(b"\n", 1)
    assert header == HEADER and body.endswith(b"\n")
    assert digest(body) == record["effects_sha256"]
    sums = [sha256(), sha256()]
    sizes = [0, 0]
    last = None
    operations = Counter()
    opening, actions = {}, {}
    for line in body.splitlines():
        key, operation, left, old, right, new = line.split(b"\t")
        binary = bytes.fromhex(key.decode())
        assert last is None or binary > last
        last = binary
        for i, (flag, value) in enumerate(((left, old), (right, new))):
            if flag == b"0":
                assert value == b""
                continue
            assert flag == b"1"
            value = bytes.fromhex(value.decode())
            for item in (binary, value):
                sums[i].update(len(item).to_bytes(8, "big") + item)
            sizes[i] += 1
        name = key.decode()
        if left == b"1":
            opening[name] = old.decode()
        if operation == b"KEEP":
            assert left == right == b"1" and old == new
        else:
            assert (operation, right) in {(b"PUT", b"1"), (b"DELETE", b"0")}
            actions[name] = (opening.get(name), new.decode() if right == b"1" else None)
        operations[operation.decode()] += 1
    pub = packet["publication"]
    assert len(opening) == len(pub["opening"]) and opening == dict(pub["opening"])
    changes = packet.get("changes", [])
    assert len(actions) == len(changes) and actions == {k: (v, w) for k, v, w in changes}
    for i, label in enumerate(("before", "after")):
        assert sizes[i] == int(record["rows_" + label])
        assert sums[i].hexdigest() == record[label] == pub[label]
    if packet["outcome"] != "ACCEPT":
        assert not actions and sums[0].digest() == sums[1].digest()
    return operations


def histories(files, review):
    result = {}
    for h in review["histories"]:
        key = (h["role"], h["journal"], h["id"])
        assert key not in result
        raw = files[h["path"]]
        assert h["path"].endswith(".jsonl") and h["bytes"] == len(raw) and h["sha256"] == digest(raw)
        assert raw.endswith(b"\n") and raw.count(b"\n") == 1
        assert json.loads(raw)["id"] == h["id"]
        result[key] = h
    assert len({h["path"] for h in result.values()}) == len(result)
    return result


def packet_for(case, review, files):
    def history(role):
        h, = (h for h in review["histories"] if h["role"] == role)
        return json.loads(files[h["path"]])

    original = history("primary")
    n = review["result"]["focal"]
    if n == "-":
        return None
    if n == "model0":
        assert case in {"STORE-041", "STORE-042"}
        return next(json.loads(s[12:]) for s in original["notes"] if s.startswith("STORE_MODEL "))
    packet = original["blocks"][int(n)]
    if case in {"PAY-048", "PAY-049"}:
        binding = history("opening")["blocks"][0]
        for field in ("parent", "hash", "height", "outcome"):
            assert packet[field] == binding[field]
        return binding
    return packet


def business_fields(review):
    normalized = {k: v for k, v in review.items() if k != "histories"}
    for field, positions in COORDINATES.items():
        group = normalized[field]
        if group is None:
            continue
        for item in (group if isinstance(group, list) else [group]):
            for pos in positions.split():
                item.pop(pos, None)
    witness = normalized["domain_review"].get("witness_sha256")
    if witness:
        h, = (h for h in review["histories"] if h["role"] == "overlay")
        assert h["sha256"] == witness
        normalized["domain_review"].pop("witness_sha256")
    return normalized


def compare(case, left, right, catalog, primary, residuals, extras):
    a, b = [json.loads(items["review.json"]) for items in (left, right)]
    record = a["result"]
    assert record["id"] == case and a["frozen"] == catalog
    assert primary["record_sha256"] == record["line_sha256"]
    assert primary["observed"] == record["actual"] and primary["status"] == record["status"]
    assert primary["head"] == record["after"]
    p, q = histories(left, a), histories(right, b)
    assert p.keys() == q.keys()
    reviewed = 0
    for key in p:
        role, journal, name = key
        x, y = p[key], q[key]
        if role == "primary":
            assert x["sha256"] == record["line_sha256"] and name == case
            assert x["line"] == int(primary["first_line"]) and y["line"] == int(primary["second_line"])
            assert record["line"] == primary["first_line"] and b["result"]["line"] == primary["second_line"]
        if left[x["path"]] != right[y["path"]]:
            assert role in {"overlay", "numeric", "portfolio"}
            diff = residuals[journal, name]
            assert diff["difference"] == ("PORTFOLIO_LINE" if role == "portfolio" else "WRITE_ORDER")
            for side, item in (("first", x), ("second", y)):
                assert diff[side + "_sha256"] == item["sha256"]
                assert int(diff[side + "_line"]) == item["line"]
            reviewed += 1

    packet = packet_for(case, a, left)
    binaries = {}
    ops = Counter()
    if packet is not None:
        if "hash" in packet:
            assert packet["hash"] == record["block_hash"] != "-"
        else:
            assert record["block_hash"] == "-" and record["evidence"] == "ADMISSION"
            assert record["actual"] == "REJECT" and packet["stage"] == record["stage"]
        assert packet["outcome"] == ("REJECT" if record["actual"] == "ABORT" else record["actual"])
        for field in ("before", "after"):
            assert packet["publication"][field] == record[field] == a["state"][field]
        for member, key in (("block.bin", "wire"), ("receipts.bin", "receipts")):
            if key in packet:
                assert left[member] == right[member] == bytes.fromhex(packet[key])
                binaries[member] = digest(left[member])
                assert a["focal"][member] == dict(bytes=len(left[member]), sha256=binaries[member])
        assert left["state.tsv"] == right["state.tsv"]
        binaries["state.tsv"] = digest(left["state.tsv"])
        assert a["focal"]["state.tsv"]["sha256"] == binaries["state.tsv"]
        ops = publication(left["state.tsv"], a["state"], packet)
        assert dict(ops) == a["focal"]["keys"]
    else:
        assert a["state"]["effects_sha256"] == "-"
    for files, links in ((left, p), (right, q)):
        assert set(files) == {"review.json", *binaries, *(h["path"] for h in links.values())}
    assert business_fields(a) == business_fields(b)
    if extras is not None:
        assert record["status"] != "MATCH"
        assert left == extras
    return dict(id=case, status=record["status"], observed=record["actual"],
                histories=len(p), reviewed_histories=reviewed, keys=ops.total(),
                put=ops["PUT"], delete=ops["DELETE"], keep=ops["KEEP"],
                block_sha256=binaries.get("block.bin", "-"),
                receipts_sha256=binaries.get("receipts.bin", "-"),
                state_file_sha256=binaries.get("state.tsv", "-"),
                before=record["before"], after=record["after"])


def run(args):
    runpy.run_path(str(ROOT / "scripts/verify-semantic.py"))["assert_frozen"]()
    catalog = index(ROOT / "semantics/catalog/cases.tsv", "id")
    primary = index(args.comparison / "schedules/primary.tsv", "id")
    changes = index(args.comparison / "core/residuals.tsv", "job", "id")
    assert primary.keys() == catalog.keys() and len(catalog) == 5212
    assert all(not r["difference"].startswith("DIFFERENT") for r in changes.values())
    keys = {k for k, in catalog}
    issues = {k for (k,), v in primary.items() if v["status"] != "MATCH"}
    records = []
    with ExitStack() as stack:
        left = stack.enter_context(collection(args.first, keys))
        right = stack.enter_context(collection(args.second, keys))
        if args.exceptions:
            extra = stack.enter_context(collection(args.exceptions, issues))
        for k in sorted(keys):
            try:
                subset = extra(k) if args.exceptions and k in issues else None
                records.append(compare(k, left(k), right(k), catalog[k,], primary[k,], changes, subset))
            except Exception:
                print("Failed on", k)
                raise
    with args.output.open("x", encoding="utf8", newline="") as out:
        writer = csv.DictWriter(out, records[0].keys(), delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(records)
    print("Reviewed", len(records), "cases including", len(issues), "exceptions")
    for field in ("histories", "reviewed_histories", "keys", "put", "delete", "keep"):
        print(field, sum(row[field] for row in records))
    for field in ("block_sha256", "receipts_sha256", "state_file_sha256"):
        print(field, sum(row[field] != "-" for row in records))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("first", "second", "comparison", "output"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--exceptions", type=Path, help="Subset archive from the first schedule")
    if not __debug__:
        parser.error("Python assertions must be enabled")
    run(parser.parse_args())

