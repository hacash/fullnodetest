"""Connect each frozen decision to the corresponding receipt toggle, header and redb head.

Keep admissions, model packets and absent inputs explicit. Select each original
by its recorded coordinate, before looking at the decision or publication.
"""
import argparse
from collections import Counter, defaultdict
import csv
from hashlib import sha256, sha3_256
from pathlib import Path

from assurance import rows, unique
from case_files import select
from explorer import items
from journals import ROOT, contracts, journal, source, tsv
from replay import compare

DISK = {"VALIDATED_HEADER", "STRICT_EXECUTION", "SEEDED_ONLY", "LOCAL_IO"}
COLUMNS = ("original original_line ordinal packet receipt_recording receipt_sha256 "
           "check_journal q_line q_sha256 q_state header e_line e_sha256 e_packet e_state "
           "head_line head_height head_snapshot generation head_rows stored_receipts "
           "delta_sha256 original_parent q_parent parent_relation e_parent "
           "e_delta_sha256 e_birth e_gene").split()

# Fixed digest of each supplied proof, obtained once with the native
# X16RS implementation. Both are checked against the historical smelt
# before use on another header. No search over nonces or beneficiaries.
BIRTHS = {
    "DIA-005": (40001, "fullnode-tests/tests/fixtures/diamond_windows.tsv",
                "009eb53344bbbbb2af44c73311f215aaee66a3cc8db381820f9bbdd6835ce691"),
    "DIA-007": (107000, "tests/semantic/assets/proofs.tsv",
                "5b77b333dd90f0aa78dd63aadd19dddc446a4dee9adb70295a6f5bc8bfe55f72"),
}


def birth_delta(k, b, e):
    number, table, fixed = BIRTHS[k]
    with (ROOT / table).open(encoding="utf8") as stream:
        proof, = [v for v in csv.DictReader(stream, delimiter="\t") if int(v["number"]) == number]
    mint = bytes.fromhex(proof["mint_action_hex"])
    assert len(mint) == 104 and int.from_bytes(mint[8:11], "big") == number
    assert b["wire"].count(mint.hex()) == 1

    def gene(smelt, block_hash):
        assert smelt[:9] == mint[2:11] and smelt[46:78] == mint[11:43]
        assert smelt[78:99] == mint[51:72] and smelt[-42:-34] == mint[43:51]
        fee = smelt[99:-42] if number > 41000 else b""
        return sha3_256(bytes.fromhex(fixed)+block_hash+fee).digest()

    historical = bytes.fromhex(proof["smelt_hex"])
    assert historical[-32:] == gene(historical, historical[14:46])
    named = "0f" + mint[2:8].hex()
    written = {key: value for key, _, value in b["changes"]}
    assert written[named] == written["02"]
    old = bytes.fromhex(written["02"])
    assert old[14:46].hex() == b["hash"] and old[-32:] == gene(old, old[14:46])
    assert bytes.fromhex(b["receipts"]).count(old[-32:]) == 1
    header = bytes.fromhex(e["hash"])
    new = old[:14] + header + old[46:-32] + gene(old, header)
    assert new != old and new[-32:] != old[-32:]
    projected = dict(b["publication"]["opening"])
    changed = []
    for key, previous, val in b["changes"]:
        assert projected.get(key) == previous
        v = new.hex() if key in {"02", named} else val
        changed.append((key, previous, v))
        if v is None:
            projected.pop(key, None)
        else:
            projected[key] = v
    assert len(projected) == e["publication"]["rows_after"]
    assert contracts.state_digest(projected) == e["publication"]["after"]
    return delta_bytes(dict(changes=changed, outcome="ACCEPT")), number, new[-32:].hex()


def ordinary(k, r):
    full = r["evidence"] in DISK
    assert full == (r["stage"] == "execute" and r["focal"].isdigit()), (k, r["focal"])
    return full


def witness_rows(folder, checks, selected):
    for side in ("opening", "primary"):
        # PAY-048 and PAY-049 use the signed full-opening binding. The
        # ordinary sweep journal intentionally omits that state image.
        requests = [(r["id"], side, r["journal"], r["line"], r["record"], r["sha256"])
                    for r in rows(checks / "case-files.tsv")
                    if r["id"] in selected and r["role"] == side and
                    (side == "opening") == (r["id"] in {"PAY-048", "PAY-049"})]
        for k, role, name, n, history, h, _ in select(folder, requests):
            assert history["id"] == k
            r = selected[k]
            if role == "primary":
                assert (name, n, h) == (r["journal"], int(r["line"]), r["line_sha256"])
            else:
                assert name == "semantic_bindings.jsonl.zst" and r["focal"] == "0"
            b = history["blocks"][int(r["focal"])]
            assert "stage" not in b and b["hash"] == r["block_hash"]
            assert b["outcome"] == ("REJECT" if r["actual"] == "ABORT" else r["actual"])
            assert str(b["height"]) == r["height"]
            pub = b["publication"]
            assert "opening" in pub and pub["before"] == r["before"] and pub["after"] == r["after"]
            yield k, name, n, b


def reopen(folder, selected):
    found = {}
    for pos, v in enumerate(items(folder / "physical", "heads"), 2):
        k = v["id"]
        if k not in selected or v["ordinal"] != selected[k]["focal"]:
            continue
        assert k not in found
        found[k] = pos, v
    assert found.keys() == selected.keys()
    return found


def headers(folder, selected):
    by_group = defaultdict(set)
    for k, r in selected.items():
        group = "bindings" if k in {"PAY-048", "PAY-049"} else r["journal"][9:-10]
        assert group in {"bindings", "contracts", "receivers", "assets", "ledger"}, (k, group)
        by_group[group].update(f"{tag}.{k}.{r['focal']}" for tag in ("Q", "E"))
    found = {}
    for group, targets in by_group.items():
        path = source(folder / "recheck" / group, "semantic_envelopes")
        for line, record, raw in journal(path, targets):
            name = record["id"]
            assert name not in found and name in targets and record["status"] == "MATCH"
            assert record["level"] == "BLOCK" and record["failure"] is None
            assert len(record["blocks"]) == 1
            found[name] = (str(path.relative_to(folder)), line, sha256(raw).hexdigest(), record)
    return found


def delta_bytes(b):
    if b["outcome"] != "ACCEPT":
        assert not b.get("changes") and "child" not in b
        return None
    entries = b["changes"]
    assert len({z[0] for z in entries}) == len(entries)
    raw = bytearray()
    for key, _, val in sorted(entries):
        k = bytes.fromhex(key)
        raw.extend(len(k).to_bytes(4, "big"))
        raw.extend(k)
        raw.append(int(val is None))
        if val is not None:
            v = bytes.fromhex(val)
            raw.extend(len(v).to_bytes(4, "big"))
            raw.extend(v)
    return bytes(raw)


def check_version(b, delta):
    if delta is None:
        assert "child" not in b and b["outcome"] == "REJECT"
        return
    assert b["outcome"] == "ACCEPT"
    stamp = bytes.fromhex(b["parent"]+b["hash"])
    assert len(stamp) == 64 and sha3_256(stamp+delta).hexdigest() == b["child"]


def validate_copy(b, record, tag):
    copy, = record["blocks"]
    birth = any(s.startswith("Recomputed birth record") for s in record["notes"])
    compare(b, copy, tag, birth)
    if tag == "Q":
        # Restoration can produce a different local SnapshotId for the same
        # predecessor hash and state. Keep both IDs and verify each child.
        assert "receipts" not in copy
    if copy["outcome"] == "REJECT":
        assert copy["publication"]["before"] == copy["publication"]["after"]
    assert birth == (copy["publication"]["after"] != b["publication"]["after"])
    return copy, birth


def validate_head(b, item, name, pos):
    pub = b["publication"]
    accepted = b["outcome"] == "ACCEPT"
    assert (item["source"], item["line"]) == (name, str(pos))
    assert item["hash"] == b["hash"] and item["decision"] == b["outcome"]
    assert item["head_height"] == str(b["height"]-int(not accepted))
    assert item["snapshot"] == b["child" if accepted else "parent"]
    assert item["generation"] == ("2" if accepted else "1")
    assert item["rows"] == str(pub["rows_after" if accepted else "rows_before"])
    assert item["receipts"] == str(int("receipts" in b))


def negative(fn, *args):
    try:
        fn(*args)
    except AssertionError:
        return 1
    raise AssertionError("A changed cross-reference was accepted")


def verify(folder, checks, target):
    primary = unique(checks / "results.tsv")
    selected = {k:r for k,r in primary.items() if ordinary(k, r)}
    assert len(selected) == 5170 and len(primary) == 5212
    disk = reopen(folder, selected)
    copies = headers(folder, selected)
    output = {}
    for k, r in primary.items():
        output[k] = dict(id=k, status=r["status"], verdict=r["actual"], evidence=r["evidence"],
                         stage=r["stage"], before=r["before"], after=r["after"],
                         **dict.fromkeys(COLUMNS, "-"))
    rejected_changes = 0
    for k, name, n, b in witness_rows(folder, checks, selected):
        r = selected[k]
        row = output[k]
        head_pos, stored = disk.pop(k)
        validate_head(b, stored, name, n)
        rejected_changes += negative(validate_head, b, {**stored, "generation":"0"}, name, n)
        receipt = b.get("receipts")
        digest = sha256(bytes.fromhex(receipt)).hexdigest() if receipt is not None else "-"
        delta = delta_bytes(b)
        check_version(b, delta)
        if delta is not None:
            rejected_changes += negative(check_version, b, delta+b"\x00")
        row.update(original=name, original_line=n, ordinal=r["focal"], packet=b["hash"],
                   receipt_recording="ON" if receipt is not None else "NO_RECEIPT",
                   receipt_sha256=digest, head_line=head_pos, head_height=stored["head_height"],
                   head_snapshot=stored["snapshot"], generation=stored["generation"],
                   delta_sha256=sha256(delta).hexdigest() if delta is not None else "-",
                   head_rows=stored["rows"], stored_receipts=stored["receipts"])
        q_key, e_key = (f"{t}.{k}.{r['focal']}" for t in ("Q", "E"))
        q_file, q_line, q_hash, quiet = copies.pop(q_key)
        q, _ = validate_copy(b, quiet, "Q")
        check_version(q, delta)
        row.update(original_parent=b["parent"], q_parent=q["parent"],
                   parent_relation="IDENTICAL" if b["parent"] == q["parent"] else "REMOUNTED")
        row.update(check_journal=q_file, q_line=q_line, q_sha256=q_hash, q_state=q["publication"]["after"])
        rejected_changes += negative(validate_copy, b, {**quiet, "blocks":[{**q,"hash":"-"}]}, "Q")
        diff = b["wire"][166:174]
        if diff == "ffffffff":
            assert e_key not in copies
            row.update(header="ORIGINAL")
        else:
            assert diff == "00000000"
            e_file, e_line, e_hash, alternate = copies.pop(e_key)
            assert e_file == q_file
            e, birth = validate_copy(b, alternate, "E")
            row.update(e_parent=e["parent"])
            assert birth == (k in BIRTHS)
            other = delta
            if birth:
                other, row["e_birth"], row["e_gene"] = birth_delta(k, b, e)
                rejected_changes += negative(check_version, e, delta)
            check_version(e, other)
            if other is not None:
                row.update(e_delta_sha256=sha256(other).hexdigest())
            row.update(header="BIRTH_RECOMPUTED" if birth else "REWRAPPED", e_line=e_line,
                       e_sha256=e_hash, e_packet=e["hash"], e_state=e["publication"]["after"])
            changed = {**alternate, "blocks":[{**e,"hash":b["hash"]}]}
            rejected_changes += negative(validate_copy, b, changed, "E")
    assert not disk and not copies
    assert {k for k,r in output.items() if r["header"] == "BIRTH_RECOMPUTED"} == BIRTHS.keys()
    tsv(target, output.values())
    print("Header paths", dict(Counter(x["header"] for x in output.values())))
    print("Published receipt sets", dict(Counter(x["receipt_recording"] for x in output.values())))
    print("Physical generations", dict(Counter(x["generation"] for x in output.values())))
    print("Restored snapshot IDs", dict(Counter(x["parent_relation"] for x in output.values())))
    print("Detected", rejected_changes, "modified hashes, deltas and generations")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("checks", type=Path)
    ap.add_argument("output", type=Path)
    opt = ap.parse_args()
    verify(opt.journals, opt.checks, opt.output)

