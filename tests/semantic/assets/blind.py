"""Reconstruct primary results from block publications before comparing predictions.

Use the non-compact semantic_assets journal. This check never reads a Rust
assertion outcome, a verdict label, or a frozen prediction to select a tip.
The only configuration-specific notes it parses are the raw STORE model records.
"""
import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import re

from focal import DIA_GAPS, coordinates, focal, model_blocks

ROOT = Path(__file__).resolve().parents[3]
BASE = ROOT / "semantics"
TOPICS = "ASSET ATM BUD CHN CLR DIA DUE FRC GAT HLD INS LSE MIX NET RBT RDM RXP STORE TTL VST".split()
PRIMARY = re.compile(rb'"id":"((?:' + "|".join(TOPICS).encode() + rb')-[0-9]{3})","level"')


def digest(rows):
    """Reconstruct the persisted keyspace commitment in ascending binary key order."""
    sha = hashlib.sha256()
    for key, value in sorted(rows.items()):
        for part in (key, value):
            if isinstance(part, dict):
                # Support deliberately keeps only a digest above 64 KiB.
                assert part["bytes"] > 65536 and len(part["sha256"]) == 64
                return None
            data = bytes.fromhex(part)
            sha.update(len(data).to_bytes(8, "big"))
            sha.update(data)
    return sha.hexdigest()


def header(blob, height):
    assert isinstance(blob, str)
    prefix = bytes.fromhex(blob[:158])
    assert prefix[0] == 1 and int.from_bytes(prefix[1:6], "big") == height
    n = int.from_bytes(prefix[75:79], "big") - 1
    assert n >= 0
    return n


def model(notes):
    """Decode explicit parameter variants, kept outside the normal chain log."""
    stream = []
    for text in notes:
        if text.startswith("model publication "):
            a, b = text.removeprefix("model publication ").split(" receipts=")
            published = json.loads(a)
            assert published["status"] == "COMMIT_REOPEN"
            rows = dict(published["opening"])
            assert digest(rows) == published["before"]
            head = b[2:66]
        elif text.startswith("strict model "):
            prefix, changes = text.split(" changes=")
            _, _, _, params, h, wire = prefix.split()
            assert len(params.removeprefix("params=")) == 64
            height = int(h[2:])
            n = header(wire[5:], height)
            ids = 0
            for key, value in re.findall(r"(\[[0-9, ]+\]): (None|Some\(\[[0-9, ]*\]\))", changes):
                k = bytes(json.loads(key)).hex()
                if value == "None":
                    rows.pop(k, None)
                else:
                    rows[k] = bytes(json.loads(value[5:-1])).hex()
                    if k.startswith("0a") and len(k) == 66:
                        ids += 1
                        assert int(rows[k], 16) == height
            assert digest(rows) == published["after"] and n == ids
            gas, billed = receipt_data(b, head)
            assert len(gas) == n + 1
            stream.append((height, n, head, "ACCEPT", gas[1:], "", billed, 2))
    return stream


def receipt_data(encoded, block):
    """Independent receipt framing and native-amount decoder, in u238."""
    data = bytes.fromhex(encoded)
    assert data[0] == 3 and data[1:33].hex() == block
    reader = iter(data[33:])

    def var(it):
        n = 0
        for shift in range(0, 64, 7):
            byte = next(it)
            n |= (byte & 127) << shift
            if byte < 128:
                return n
        raise ValueError("overlong integer")

    def take(it, n):
        return bytes(next(it) for _ in range(n))

    def hac(it):
        unit, width = next(it), next(it)
        assert width < 128
        raw = int.from_bytes(take(it, width), "big")
        if not raw:
            return 0
        if unit >= 238:
            return raw * 10 ** (unit - 238)
        result, rest = divmod(raw, 10 ** (238 - unit))
        assert rest == 0
        return result

    features = [(var(reader), var(reader)) for _ in range(var(reader))]
    assert (0, 0) in features and sorted(set(features)) == features

    def events():
        for _ in range(var(reader)):
            mode = next(reader)
            if mode <= 7:
                take(reader, mode)
            elif mode == 15:
                for _ in range(var(reader)):
                    var(reader)
            else:
                assert mode in (8, 9, 10, 11)
            namespace, code, version = var(reader), var(reader), next(reader)
            assert (namespace, code) in features
            payload = take(reader, var(reader))
            if namespace == 1 and code in (1, 2, 3, 4, 5):
                assert version == 1
                yield code, iter(payload)

    gas = []
    totals = Counter()
    miner = None
    for txn in range(var(reader)):
        word = var(reader)
        used, charged = ((var(reader), var(reader)) if word == 1 else
                         (word >> 1, word >> 1 if word & 1 else 0))
        gas.append([used, charged])
        local = Counter()
        for code, payload in events():
            account = take(payload, 21)
            if code == 1:
                local["fee"] += hac(payload)
                local["income"] += hac(payload) if next(payload) else local["fee"]
            elif code == 3:
                escrow, charged_fee = hac(payload), hac(payload)
                refund = hac(payload) if next(payload) else escrow - charged_fee
                assert 0 <= refund <= escrow and escrow - refund == charged_fee
                local["escrow"] += escrow
                local["refund"] += refund
                local["gas_burn"] += charged_fee
            elif code == 4:
                assert txn == 0 and miner is None
                miner = account
                local["reward"] += hac(payload)
            elif code == 5:
                if next(payload) != 1:
                    continue
                value = hac(payload)
                reason = var(payload)
                key = {0xfffc: "paid_gas", 0xfffd: "legacy"}.get(reason, "other_burn")
                local[key] += value
            else:
                raise ValueError(code)
            assert next(payload, None) is None
        assert local["fee"] - local["income"] == local["legacy"]
        assert local["gas_burn"] == local["paid_gas"]
        assert bool(charged) == bool(local["gas_burn"])
        totals.update(local)
    for code, payload in events():
        assert code == 2 and take(payload, 21) == miner
        totals["credit"] += hac(payload)
        assert next(payload, None) is None
    assert totals["income"] == totals["credit"]
    assert next(reader, None) is None
    return gas, totals


def inspect(b):
    """Decide by publication. Rebuild the final digest from the opening and delta."""
    h = b["height"]
    block = b.get("hash")
    if block is None:
        assert b["stage"] in ("block decoding", "post-execution LEDGER_RULE")
        block = "-"
    count = header(b["wire"], h)
    publication = b["publication"]
    rows = dict(publication["opening"])
    assert len(rows) == publication["rows_before"]
    assert len(b["parent"]) == 64 and (block == "-" or len(block) == 64)
    start = digest(rows)
    assert start is None or start == publication["before"]
    if publication["status"] == "UNCHANGED":
        assert publication["before"] == publication["after"]
        assert "changes" not in b and "child" not in b and "receipts" not in b
        error = b["error"]
        verdict = "ABORT" if "code: 581, origin: 20" in error and "read failed" in error else "REJECT"
        return h, count, block, verdict, [], error, Counter(), int(start is not None)
    assert publication["status"] == "COMMIT_REOPEN"
    assert len(b["child"]) == 64 and b["child"] != b["parent"]
    assert len(b["gas"]) == count + 1 and b["gas"][0] == [0, 0]
    assert all(0 <= charged <= used for used, charged in b["gas"])
    serialized = b["receipts"]
    if isinstance(serialized, str):
        gas, billed = receipt_data(serialized, block)
        assert gas == b["gas"]
    else:
        assert serialized["bytes"] > 65536 and len(serialized["sha256"]) == 64
        billed = Counter(compact=1)
    ids = 0
    keys = set()
    for key, old, new in b["changes"]:
        assert key not in keys and old == rows.get(key)
        keys.add(key)
        if new is None:
            rows.pop(key, None)
        else:
            rows[key] = new
        if key.startswith("0a") and len(key) == 66:
            ids += 1
            assert old is None and new == h.to_bytes(5, "big").hex()
    assert ids == count
    assert len(rows) == publication["rows_after"]
    end = digest(rows)
    assert end is None or end == publication["after"]
    return h, count, block, "ACCEPT", b["gas"][1:], "", billed, int(start is not None) + int(end is not None)


def observe(record, pre, sequence):
    topic, s = record["id"].split("-")
    number = int(s)
    first, skip, blocks, txs = coordinates(topic, number, pre, sequence)
    stream = [inspect(b) for b in record["blocks"]]
    mode = "SIGNED"
    if topic == "STORE" and number in (41, 42):
        packets = model_blocks(record)
        stream = [inspect(b) for b in packets] if packets else model(record["notes"])
        mode = "SIGNED_MODEL_PARAMETERS"
    if topic == "DIA" and number in DIA_GAPS:
        mode = "PARTIAL"
    if topic == "INS" and number == 32:
        mode = "OPEN"
    index = 0 if first is None else next(j for j, b in enumerate(stream) if b[0] == first)
    path = []
    work = []
    for block in stream[index + skip:]:
        path.append(block)
        work.extend(block[4])
        if block[3] != "ACCEPT":
            break
        if (len(work) >= txs if txs is not None else len(path) == blocks):
            break
    final = path[-1][3]
    retained = sum(b[1] for b in path if b[3] == "ACCEPT")
    confirmed = sum(b[3] == "ACCEPT" for b in path)
    if final == "ACCEPT":
        assert (retained == txs if txs is not None else confirmed == blocks)
    payments = Counter()
    for block in path:
        payments.update(block[6])
    amounts = {k + "_238": payments[k] for k in
               ("fee", "income", "legacy", "reward", "escrow", "refund", "gas_burn", "other_burn")}
    return dict(scope=mode, observed=final, origin=index + skip,
                path=",".join(f"{h}/{n}/{out}" for h, n, _, out, *_ in path),
                blocks=confirmed, txs=retained, gas=sum(x[0] for x in work),
                charged=sum(x[1] for x in work), bills=",".join(f"{u}/{c}" for u, c in work),
                last_hash=path[-1][2], reason=path[-1][5], checked=len(stream),
                digests=sum(z[-1] for z in stream), compact=payments["compact"], **amounts)


def table(name):
    with (BASE / (name + ".tsv")).open(encoding="utf-8") as f:
        return {r["id"]: r for r in csv.DictReader(f, delimiter="\t")}


def capture(logs):
    # Drop all prediction columns and never pass status or any Rust notes
    # into the detector, except raw STORE model publication packets.
    inputs = {}
    lines = (BASE / "catalog/cases.tsv").read_text().splitlines()[1:]
    for line in lines:
        k, _, _, _, _, _, start, sequence, *_ = line.split("\t")
        if k.split("-")[0] in TOPICS:
            inputs[k] = (start, sequence)
    seen = {}
    for log in logs:
        with log.open("rb") as f:
            for line in f:
                m = PRIMARY.search(line)
                if not m:
                    continue
                key = m[1].decode()
                assert key not in seen, key
                packet = json.loads(line)
                raw = {"id": key, "blocks": packet["blocks"]}
                if key in ("STORE-041", "STORE-042"):
                    raw["notes"] = [x for x in packet["notes"]
                                    if x.startswith(("strict model ", "model publication ", "STORE_MODEL "))]
                try:
                    seen[key] = observe(raw, *inputs[key])
                    focus = focal(key, dict(pre=inputs[key][0], sequence=inputs[key][1]), raw)
                    if focus:
                        assert focus == [seen[key]["origin"] + seen[key]["path"].count(",")]
                    else:
                        assert seen[key]["scope"] in ("PARTIAL", "SIGNED_MODEL_PARAMETERS")
                except Exception:
                    print("observation failed", key)
                    raise
    assert len(seen) == len(inputs) == 1260, set(inputs).difference(seen)
    return seen


def quantities(row, got, references):
    """Join quantitative expectations only once the observation has been sealed."""
    key, cost = row["id"], row["cost"]
    topic, number = key.split("-")
    idx = int(number)
    accepted = got["observed"] == "ACCEPT"
    model = references.get(row["observe"].split(",")[0].split()[0])
    checks = []

    def check(field, expected):
        assert got[field] == int(expected), (field, got[field], expected)
        checks.append(field)

    # One accepted block creates the height-dependent reward, including
    # intentionally empty intervening blocks in the DUE histories.
    rewards = [1, 1, 2, 3, 5] + [8] * 11 + [5] * 10
    reward = sum(rewards[int(it.split("/")[0]) // 100000]
                 for it in got["path"].split(",") if it.endswith("ACCEPT"))
    check("reward_238", reward * 10**10)
    check("compact", 0)
    if got["scope"] in ("PARTIAL", "OPEN"):
        return checks
    if topic not in ("ASSET", "CHN", "DIA", "INS", "MIX"):
        check("fee_238", got["txs"] * 10**6)
        check("gas_burn_238", got["charged"] * 50_000)
    if not got["blocks"]:
        for f in ("txs", "gas", "charged", "fee_238", "escrow_238", "other_burn_238"):
            check(f, 0)
    if topic in ("ATM", "BUD", "CLR", "DUE", "FRC", "HLD", "LSE",
                 "NET", "RBT", "RDM", "RXP", "TTL", "VST"):
        assert model, key
        if "blocks" in model:
            check("blocks", model["blocks"])
        if topic in ("CLR", "NET"):
            check("txs", model["txs"])
        if topic == "LSE":
            check("txs", model["confirmed_txs"])
        if topic in ("VST", "BUD", "HLD", "TTL", "DUE"):
            letters = model.get("ids", model.get("kept", model.get("retained")))
            check("txs", len(letters.strip("∅-")))
        if topic == "FRC":
            check("txs", int(model["C"]) + int(model["T"]))
        if topic in ("ATM", "RBT", "RDM"):
            check("txs", int(accepted))
        if topic in ("BUD", "HLD"):
            check("other_burn_238", model.get("edit_burn_u238", model.get("burn_u238")))
        if topic == "NET":
            check("fee_238", int(model["ordinary_fees_zhu"]) * 100)
        if topic == "BUD":
            check("income_238", int(model["miner_zhu"]) * 100 - got["reward_238"])
        if topic == "RBT" and accepted:
            check("gas", model["U_paid"])
            check("charged", model["N_at_settle"])
            check("gas_burn_238", int(model["gas_burn_zhu"]) * 100)
        if topic == "RDM" and accepted:
            check("gas", re.search(r"U=(\d+)", cost)[1])
            check("charged", re.search(r"N=(\d+)", cost)[1])
            check("gas_burn_238", got["charged"] * 50000)
        if topic == "RXP":
            bills = re.findall(r"[ABC]\((\d+),(\d+),(\d+|-)\)", cost)
            retained = re.search(r"Retain fees (\d+), gas (\d+)", cost)
            check("fee_238", int(retained[1]) * 100)
            check("gas_burn_238", int(retained[2]) * 100)
            check("txs", int(retained[1]) // 10000)
            check("gas", sum(int(b[0]) for b in bills[:got["txs"]]))
            check("charged", sum(int(b[2]) for b in bills[:got["txs"]]))
    if topic == "MIX":
        amount = sum(map(int, re.findall(r"B\((\d+)\)", cost)))
        check("gas", amount * (2 if "twice" in cost else 1))
    if topic == "GAT" and got["blocks"]:
        usage = re.search(r"U=(\d+)", cost)
        refund = re.search(r"refund (\d+)", cost)
        if usage:
            check("gas", usage[1])
        if refund:
            check("refund_238", int(refund[1]) * 100)
        check("gas_burn_238", got["gas"] * 50000)
    if topic == "INS" and accepted:
        check("other_burn_238", int(re.search(r"B\((\d+)\)", cost)[1]) * 10**8)
    if topic == "ASSET" and accepted:
        check("other_burn_238", int(re.search(r"pays (\d+)", cost)[1]) * 10**10)
        check("fee_238", got["txs"] * 10**10)
        discounted = sum(int(n or 1) for n in re.findall(r"(\d*)V", cost))
        check("legacy_238", discounted * 9 * 10**9)
    if topic == "CHN" and accepted:
        count = 2 if "×2" in cost else cost.count("BASE")
        check("txs", count)
        check("fee_238", count * 10**8)
    if topic == "DIA" and accepted:
        check("fee_238", {5: 9, 7: 8}.get(idx, 1) * 10**10)
        check("legacy_238", {5: 81, 7: 63}.get(idx, 0) * 10**9)
    if topic == "STORE" and accepted:
        burn = re.search(r"burns (\d+) u238", cost)
        if burn:
            check("other_burn_238", burn[1])
    return checks


def compare(seen, output):
    frozen = table("catalog/cases")
    hashes = {line.split("\t")[0]: hashlib.sha256(line.encode()).hexdigest()
              for line in (BASE / "catalog/cases.tsv").read_text().splitlines()[1:]}
    references = {}
    for name in ("catalog/gates", "catalog/leases", "hvm/atomic-edges", "hvm/budget",
                 "hvm/clearing", "hvm/custody", "hvm/due", "hvm/fractions",
                 "hvm/rebates", "hvm/redemption", "hvm/rent-sequence", "hvm/rounding",
                 "hvm/titles", "hvm/vintage"):
        references.update(table(name))
    counts, errors = Counter(), []
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("w") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(["id", "row_sha256", "prediction", *next(iter(seen.values())), "checked_quantities"])
        for key, actual in sorted(seen.items()):
            row = frozen[key]
            predicted = row["decision"]
            if actual["scope"] not in ("OPEN", "PARTIAL") and predicted != actual["observed"]:
                errors.append((key, predicted, actual["observed"], actual["path"]))
            try:
                checked = quantities(row, actual, references)
            except AssertionError as err:
                errors.append((key, str(err)))
                checked = ["FAILED"]
            writer.writerow([key, hashes[key], predicted, *actual.values(), ",".join(sorted(set(checked)))])
            counts[actual["scope"], actual["observed"]] += 1
    print(counts)
    print(len(errors), errors[:20])
    assert not errors


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("logs", type=Path, nargs="+")
    p.add_argument("--output", type=Path, default=ROOT / "target/semantic/assets-blind.tsv")
    args = p.parse_args()
    compare(capture(args.logs), args.output)
