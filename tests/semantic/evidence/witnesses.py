"""Reconstruct each signed primary history from the passive overlay journal.

Rows in the output are keyed by scenario and candidate ordinal. Local
controls use their own identifiers. A skipped wire admission has no
transaction checkpoint. All numbers are unsigned decimal unless they are
an explicit signed difference. Amounts ending in _atom use 10^-248 HAC.
"""
import argparse
from collections import Counter
from contextlib import contextmanager, ExitStack
from hashlib import sha256
import json
from pathlib import Path
import subprocess

import accounting
from journals import by_id, journal, source
from receipts import Record

MAIN = "ledger contracts receivers assets bindings kernel provisional rebate".split()
EXTRA = "accounts ledger contracts assets receivers editions mint".split()
START = b"_contract_storage_budget_start".hex()
SPENT = b"_contract_storage_budget_used".hex()
CAPACITY = 1_000_000
U238 = 10**238
KEYS = ("read", "fault", "save", "commit", "undo", "write", "delete",
        "frozen", "reverted", "unpublished", "max_depth", "attempts")


def amount(raw):
    v = accounting.Reader(bytes.fromhex(raw))
    result = v.amount()
    v.finished()
    return result


@contextmanager
def table(folder, name, fields):
    path = folder / (name + ".tsv.zst")
    with path.open("wb") as f:
        process = subprocess.Popen(["zstd", "-T1", "-3", "-qc"], stdin=subprocess.PIPE, stdout=f)
        def record(*values):
            assert len(values) == len(fields), (fields, values)
            text = "\t".join(str(v) if v is not None else "-" for v in values)
            assert text.count("\t") == len(fields)-1 and "\n" not in text
            process.stdin.write((text + "\n").encode())
        try:
            record(*fields)
            yield record
        finally:
            process.stdin.close()
            assert process.wait() == 0


def decode_events(raw, output, ref):
    events = {}
    r = Record(bytes.fromhex(raw))
    assert r.number(1) == 3 and r.take(32).hex() == ref[-1]
    selected = {(r.var(16), r.var(16)) for _ in range(r.var())}
    n = r.var()
    for idx in range(n+1):
        gas = r.gas() if idx < n and (0, 0) in selected else None
        entries = {}
        for seq, (path, selector, version, payload) in enumerate(r.paths(selected)):
            target, event = selector
            output(*ref, idx, seq, ".".join(map(str, path)) or "-", target,
                   event, version, payload.b.hex())
            if selector in ((1, 1), (1, 3)):
                assert event not in entries
                entries[event] = payload
        events[idx] = (gas, entries)
    r.finished()
    return selected, events


def validate_inputs(ref, raw, input_, block, tables):
    txs = input_["txs"]
    assert len(txs) == int.from_bytes(raw[75:79], "big")
    assert input_["height"] == block["height"] == int.from_bytes(raw[1:6], "big")
    assert input_["time"] == int.from_bytes(raw[6:11], "big")
    assert input_["parent_hash"] == raw[11:43].hex()
    assert input_["hash"] == block["hash"]
    selected, logged = set(), {}
    if "receipts" in block:
        selected, logged = decode_events(block["receipts"], tables["events"], ref)
    cursor = 89
    for i, tx in enumerate(txs):
        assert tx["start"] == cursor and tx["tx"] == i
        end = cursor + tx["length"]
        part = raw[cursor:end]
        assert tx["kind"] == part[0]
        assert len(bytes.fromhex(tx["main"])) == 21
        assert len(bytes.fromhex(tx["id"])) == 32
        if i == 0:
            assert tx["main"] == raw[90:111].hex()
            assert tx["kind"] == 0
        actions = [bytes.fromhex(action) for action in tx["actions"]]
        assert b"".join(actions) in part
        fee, tier = tx["fee"], tx["gas_tier"] or 0
        cap = 138*107**min(tier, 99)//100**min(tier, 99) if tier and tx["kind"] == 3 else 0
        gross = net = paid = got = escrow = charge = refund = None
        if i in logged:
            gas, entries = logged[i]
            if gas is not None:
                gross, net = gas
                assert 0 <= net <= gross <= cap
            if i == 0:
                assert amount(tx["reward"]) == accounting.issuance(input_["height"])*accounting.MEI
            else:
                paid = amount(fee)
                if (1, 1) in selected:
                    f = entries[1]
                    assert f.take(21).hex() == tx["main"]
                    assert f.amount() == paid
                    got = f.amount() if f.number(1) else paid
                    f.finished()
                    assert paid == got or (tx["kind"] < 3 and paid == 10*got)
                if (1, 3) in selected and gas is not None:
                    assert (3 in entries) == bool(cap)
                    if cap:
                        size = tx["length"] + 97*(len(tx["required"]) - len(tx["supplied"]))
                        price = max(paid // 10**232, size*50_000_000_000)
                        def price_of(units):
                            d = size * 1_000_000
                            return (price*units+d-1)//d * U238
                        escrow, charge = price_of(cap), price_of(net)
                        refund = escrow-charge
                        f = entries[3]
                        assert f.take(21).hex() == tx["main"]
                        assert (f.amount(), f.amount()) == (escrow, charge)
                        # V3 omits the refund amount when the exact subtraction
                        # of the two preceding fields already encodes it.
                        explicit = f.number(1)
                        assert explicit in (0, 1)
                        if explicit:
                            assert f.amount() == refund
                        f.finished()
        def addrs(seq):
            return "-" if seq is None else ",".join(a or "invalid" for a in seq) or "empty"
        tables["transactions"](*ref, i, cursor, len(part), sha256(part).hexdigest(),
                               tx["kind"], tx["id"], tx["main"], addrs(tx["addresses"]),
                               addrs(tx["required"]), addrs(tx["supplied"]),
                               ",".join(a[:2].hex() for a in actions) or "-",
                               tx["reward"], fee, tier, cap, gross, net, paid, got, escrow, refund, charge)
        cursor = end
    assert cursor == len(raw)
    return txs


def price_record(opening, row, closed):
    prior = opening.get("12")
    start = CAPACITY
    if prior is not None:
        raw = bytes.fromhex(prior)
        assert raw[0] == 1 and len(raw) == 25
        remaining, applied = int.from_bytes(raw[1:13], "big"), int.from_bytes(raw[13:], "big")
        assert 0 <= remaining <= applied <= CAPACITY
        start = remaining + CAPACITY - applied
    used = int(row[SPENT], 16)
    assert int(row[START], 16) == start and 0 <= used <= min(start, 16384)
    final = min(start + 1000 - used, CAPACITY)
    expected = b"\x01" + final.to_bytes(12, "big") + CAPACITY.to_bytes(12, "big")
    assert closed["12"] == expected.hex() and closed[START] is None and closed[SPENT] is None
    return start, used, final


def positions(before, after):
    def get(raw):
        if raw is None:
            return {}
        r = accounting.Reader(bytes.fromhex(raw))
        a = r.balance()
        r.finished()
        return a
    old, new = get(before), get(after)
    for k in sorted(old.keys() | new.keys(), key=str):
        if old.get(k, 0) != new.get(k, 0):
            yield str(k), old.get(k, 0), new.get(k, 0)


def observe(k, index, b, row, tables):
    ref = (k, index, b["hash"])
    assert row["outcome"] == b["outcome"]
    txs = validate_inputs(ref, bytes.fromhex(b["wire"]), row["input"], b, tables)
    opening = dict(b["publication"]["opening"])
    changes = {}
    snapshots = []
    marks = []
    writes = []
    transient = {}
    counts = Counter()
    tx = -1
    successful = row["outcome"] == "ACCEPT"
    prices = (None,)*3
    for seq, item in enumerate(row["events"]):
        op, *params = item
        counts[op] += 1
        if op == "fork":
            assert seq == 0
        elif op == "save":
            token, = params
            assert len(snapshots) == token
            if token == 0:
                tx += 1
            snapshots.append((changes.copy(), len(writes)))
            marks.append(seq)
            counts["max_depth"] = max(counts["max_depth"], token + 1)
        elif op in ("undo", "commit"):
            token, ok = params
            assert ok and 0 <= token < len(snapshots)
            if op == "undo":
                changes, pos = snapshots[token]
                for i in range(pos, len(writes)):
                    if writes[i][-1] is None:
                        writes[i][-1] = seq
            del snapshots[token:]
            del marks[token:]
        elif op == "freeze":
            assert params == [True] and not snapshots and successful
        elif op == "fault":
            assert k == "DIA-032" and index == 0 and params[0] == b"\rYWWWWW".hex()
            assert not successful
        else:
            assert op in ("read", "write", "delete"), op
            key = params[0]
            before = changes.get(key, opening.get(key))
            if op == "read":
                assert before == params[1], ("read", seq, key, before, params[1])
                continue
            after = params[1] if op == "write" else None
            if key.startswith("0a") and len(key) == 66:
                assert 0 < tx < len(txs)
                assert key[2:] == txs[tx]["id"] and int(after, 16) == b["height"]
            if key in (START, SPENT) and op == "delete":
                transient[key] = before
            writes.append([seq, tx if marks else ("pre" if tx < 0 else "post"),
                           ".".join(map(str, marks)) or "-", op, key, before, after, None])
            changes[key] = after
    assert counts["freeze"] == int(successful)
    counts["attempts"] = tx + 1
    if successful:
        assert counts["attempts"] == len(txs)
        assert changes == {key: v for key, _, v in b["changes"]}
        prices = price_record(opening, transient, changes)
    else:
        assert b["publication"]["before"] == b["publication"]["after"]
        assert "changes" not in b
    for seq, slot, path, op, key, old, new, reverted in writes:
        fate = "reverted" if reverted is not None else ("frozen" if successful else "unpublished")
        counts[fate] += 1
        tables["writes"](*ref, slot, seq, path, op, key, old is not None, old,
                         new is not None, new, fate, reverted)
        if key.startswith("0b") and len(key) == 44:
            for symbol, before, after in positions(old, new):
                tables["balances"](*ref, slot, seq, key[2:], symbol, before, after-before, after, fate)
    assert counts["write"]+counts["delete"] == sum(counts[k] for k in ("frozen", "reverted", "unpublished"))
    tables["checkpoints"](*ref, b["height"], b["outcome"], len(txs),
                          *(counts[c] for c in KEYS), *prices)
    return counts


def candidates(folder, series, catalog):
    if series == "controls":
        targets = EXTRA
        prefix = ("CONTROL.", "EDITION.", "MINT.")
    else:
        targets = MAIN
        prefix = ("KERNEL.", "PROVISIONAL.", "REBATE.")
    for target in targets:
        for line, row, _ in journal(source(folder, "semantic_" + target)):
            k = row["id"]
            if k.startswith(prefix) or series != "controls" and k in catalog:
                yield target, line, row


def verify(folder, output):
    catalog = by_id("catalog/cases")
    seen = set()
    counts = Counter()
    output.mkdir(exist_ok=True, parents=True)
    columns = {
        "checkpoints": "height decision tx_count " + " ".join(KEYS) + " budget_start discount budget_after",
        "writes": "tx seq checkpoints op key before_present old after_present new disposition undone_by",
        "balances": "tx seq account symbol before delta after disposition",
        "events": "tx seq path namespace code version raw",
        "transactions": "tx offset bytes sha256 kind tx_id principal addresses required supplied action_kinds reward fee tier limit gross net paid_atom earned_atom escrow_atom refund_atom charge_atom",
    }
    with ExitStack() as stack:
        tables = {name: stack.enter_context(table(output, name, ("id block hash " + rest).split()))
                  for name, rest in columns.items()}
        tables["cases"] = stack.enter_context(table(output, "cases",
                ("id original original_line observer observer_line status blocks admission " + " ".join(KEYS)).split()))
        for series in ("", "controls"):
            evidence = source(folder / series, "semantic_witnesses")
            rows = iter(journal(evidence))
            for target, pos, original in candidates(folder, series, catalog):
                k = original["id"]
                n, row, _ = next(rows)
                assert row["id"] == "WITNESS." + k and k not in seen, (k, row["id"], n)
                assert row["status"] == "MATCH", (k, row["failure"])
                seen.add(k)
                stats = Counter()
                blocks = original["blocks"]
                notes = row["notes"]
                if k == "DIA-032":
                    assert notes[0] == "DIA-032 requested a local read fault on YWWWWW"
                    notes = notes[1:]
                for i, (b, note) in enumerate(zip(blocks, notes, strict=True)):
                    try:
                        if "stage" in b:
                            assert note == "ADMISSION " + json.dumps(b["stage"])
                            stats["admission"] += 1
                        else:
                            assert note.startswith("OBSERVED ")
                            result = observe(k, i, b, json.loads(note[9:]), tables)
                            depth = max(stats["max_depth"], result["max_depth"])
                            stats.update(result)
                            stats["max_depth"] = depth
                    except Exception as exc:
                        raise AssertionError((k, i, target, pos, series, n)) from exc
                tables["cases"](k, target, pos, str(evidence.relative_to(folder)), n, original["status"],
                                len(blocks), stats["admission"], *(stats[c] for c in KEYS))
                counts.update(stats)
            assert next(rows, None) is None
    assert not (catalog.keys()-seen), sorted(catalog.keys()-seen)
    print(len(catalog), "primary histories and", len(seen)-len(catalog), "supplements")
    counts.pop("max_depth", None)
    print(dict(counts))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journals", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    verify(args.journals, args.output)
