"""Reconcile every committed transaction checkpoint including discarded prefixes.

A block is not a single unit of conservation here. Model the author as a
creditor until the postlude. Before each next transaction the ledger must
already balance, including both sides of channel locks and named ownership.
"""
from argparse import ArgumentParser
from collections import Counter, defaultdict
import csv
from functools import lru_cache
import json
from pathlib import Path
from itertools import groupby

import accounting as a
from journals import contents, journal, source
from witnesses import amount, table, U238


def entries(folder, name):
    with contents(folder / (name+".tsv.zst")) as data:
        yield from csv.DictReader((line.decode() for line in data), delimiter="\t")


def identity(row):
    return row["id"], int(row["block"]), row["hash"]


def group(records):
    for key, rows in groupby(records, identity):
        yield key, list(rows)


def observations(folder):
    for part in ("", "controls"):
        for _, record, _ in journal(source(folder / part, "semantic_witnesses")):
            case = record["id"].removeprefix("WITNESS.")
            i = 0
            for entry in record["notes"]:
                if entry.startswith("OBSERVED "):
                    packet = json.loads(entry[9:])
                    yield (case, i, packet["input"]["hash"]), packet
                    i += 1
                elif entry.startswith("ADMISSION "):
                    i += 1
                else:
                    assert case == "DIA-032"


def income(tx, fee):
    if tx["kind"] == 3 or int(tx["fee"][:2], 16) <= 1:
        return fee
    for action in tx["actions"]:
        raw = bytes.fromhex(action)
        kind = int.from_bytes(raw[:2], "big")
        if kind in {17, 18, 19, 32, 33, 34, 35, 36} or (
                kind == 4 and int.from_bytes(raw[8:11], "big") > 30000):
            assert fee % 10 == 0
            return fee // 10
    return fee


def bill(tx, units):
    if not units:
        return 0
    size = tx["length"] + 97*(len(tx["required"]) - len(tx["supplied"]))
    assert size > 0
    purity = max(amount(tx["fee"])//10**232, 50_000_000_000*size)
    return (purity*units + size*1_000_000 - 1)//(size*1_000_000)*U238


def raw_changes(writes):
    net = {}
    for row in writes:
        key, before, after = row["key"], row["old"], row["new"]
        if before == "-":
            before = None
        if after == "-":
            after = None
        if key in net:
            assert net[key][1] == before
            before = net[key][0]
        net[key] = before, after
    return [(k, *v) for k, v in net.items()]


def movement(item, principal):
    assert item["key"] == "0b" + principal, item["key"]
    def balance(value):
        if value == "-":
            return 0
        return a.Reader(bytes.fromhex(value)).amount()
    return balance(item["new"]) - balance(item["old"])


def money(rows):
    return [r for r in rows if r["key"].startswith("0b")]


SCALES = tuple(10**j for j in range(256))


@lru_cache(maxsize=4096)
def storable(gross):
    # BLK-R06 maximizes over all byte exponents, then all 80-bit mantissas.
    return max(min(2**80-1, gross//unit)*unit for unit in SCALES)


def miner_credit(rows, owner, credit, checked):
    single, = money(rows)
    old = single["old"]
    prior = 0 if old == "-" else a.Reader(bytes.fromhex(old)).amount()
    after = storable(prior+credit)
    assert after >= prior
    assert movement(single, owner) == after-prior
    assert checked["rounding"] == prior+credit-after


def settlement(tx, receipt, ledger, fee, got, rows):
    base = ledger["base"]
    assert base[6:8] == [fee//U238, got//U238]
    assert base[0] == (fee-got)//U238
    assert not ledger["rounding"]
    owner = tx["main"]
    # Final HAC deduction is distinct from business changes and refunds.
    moves = money(rows)
    if fee:
        assert movement(moves.pop(), owner) == -fee
    tier = min(tx["gas_tier"] or 0, 99) if tx["kind"] == 3 else 0
    cap = 138*107**tier//100**tier if tier else 0
    prepayment = bill(tx, cap)
    net = base[1]*U238
    assert net <= prepayment and ledger["protocol"] >= net + fee-got
    if prepayment:
        assert movement(moves.pop(0), owner) == -prepayment
        if net < prepayment:
            assert movement(moves.pop(), owner) == prepayment-net
    if receipt["paid_atom"] != "-":
        assert fee == int(receipt["paid_atom"])
    if receipt["earned_atom"] != "-":
        assert got == int(receipt["earned_atom"])
    if receipt["net"] != "-":
        assert bill(tx, int(receipt["net"])) == net
    return prepayment, net


def run_candidate(ref, obs, writes, records, log, stats):
    txs = obs["input"]["txs"]
    h = obs["input"]["height"]
    events = obs["events"]
    owner = txs[0]["main"]
    committed = [event[0] == "commit" for event in events if event[:2] in (["undo", 0], ["commit", 0])]
    assert len(records) == len(txs)
    ledger = defaultdict(list)
    for row in writes:
        ledger[row["tx"]].append(row)
    post = "post"
    assert all(r["key"].startswith("5f63") for r in ledger.pop("pre", []))
    accepted = obs["outcome"] == "ACCEPT"
    owed = 0
    for pos, tx in enumerate(txs):
        assert records[pos]["tx_id"] == tx["id"] and int(records[pos]["tx"]) == pos
        stage = ledger.pop(str(pos), [])
        if pos >= len(committed):
            assert not stage
            stats["unattempted"] += 1
            continue
        if not committed[pos]:
            assert not accepted and pos + 1 == len(committed)
            assert all(r["disposition"] == "reverted" for r in stage)
            stats["restored"] += 1
            continue
        status = "frozen" if accepted else "unpublished"
        assert all(r["disposition"] == status for r in stage)
        fee = amount(tx["fee"])
        got = income(tx, fee)
        delta = raw_changes(stage)
        reward = a.issuance(h)*a.MEI
        checked = a.scope(h, delta, int(pos > 0), -got if pos else reward)
        if pos:
            escrow, gas = settlement(tx, records[pos], checked, fee, got, stage)
            stats["gas_initialized"] += bool(escrow)
            stats["legacy_discount"] += fee != got
            stats["charged"] += bool(gas)
            stats["pending_fee"] += 1
            owed += got
        else:
            assert fee == got == 0
            escrow = gas = 0
            if owner != a.BLACK_HOLE.hex():
                miner_credit(stage, owner, reward, checked)
            else:
                assert checked["blackhole"] == reward
                assert all(movement(r, owner) == 0 for r in money(stage))
            stats["coinbase"] += 1
        stats[status] += 1
        log(*ref, pos, status, fee, got, escrow, escrow-gas, gas, owed,
            checked["net"]["HAC"], checked["locked"]["HAC"], checked["interest"],
            checked["protocol"], checked["blackhole"], checked["rounding"])
    if accepted:
        assert len(committed) == len(txs)
        rows = ledger.pop(post)
        checked = a.scope(h, raw_changes(rows), 0, owed)
        if owed and owner != a.BLACK_HOLE.hex():
            miner_credit(rows, owner, owed, checked)
        elif owed:
            # Historical zero author. Its separately posted empty balance
            # may be written again. Every unit is burned on this leg.
            assert checked["blackhole"] == owed and not checked["rounding"]
            assert all(movement(r, owner) == 0 for r in money(rows))
        else:
            assert not money(rows) and not checked["blackhole"]
        stats["postlude"] += 1
        log(*ref, post, "frozen", 0, 0, 0, 0, 0, 0, checked["net"]["HAC"],
            checked["locked"]["HAC"], checked["interest"], checked["protocol"],
            checked["blackhole"], checked["rounding"])
    else:
        stats["discarded_accrual"] += owed > 0
    assert not ledger, ledger.keys()


def main(folder, witness, output):
    transactions = iter(group(entries(witness, "transactions")))
    writes = iter(group(entries(witness, "writes")))
    key, data = next(writes)
    stats = Counter()
    output.mkdir(parents=True, exist_ok=True)
    fields = "id block hash tx fate fee entitlement escrow refund gas accrued liquid locked interest protocol blackhole rounding"
    with table(output, "postings", fields.split()) as log:
        for ref, obs in observations(folder):
            try:
                identity_, txs = next(transactions)
                assert identity_ == ref
                run_candidate(ref, obs, data if key == ref else [], txs, log, stats)
                if key == ref:
                    key, data = next(writes, (None, []))
                stats["checked"] += 1
            except Exception as exc:
                raise ValueError((ref, dict(stats))) from exc
    assert key is None and next(transactions, None) is None
    print(dict(stats))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("journals", type=Path)
    parser.add_argument("witness", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    main(args.journals, args.witness, args.output)
