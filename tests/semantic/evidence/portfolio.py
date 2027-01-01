"""Predict public balances using only preimages, input actions and events.

Never use the candidate's closing balance to prepare a guard. A paid fee
and its burn, a transfer and its black-hole destruction, or a TEX diamond
booking and the corresponding named settlement are each counted once.
"""
from collections import Counter, defaultdict
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

from journals import by_id, journal, source, tsv
from receipts import Record
from witnesses import candidates
from results import position

ZERO = "00" * 21
ZHU = 10**240
NATIVE = {"HAC": 1, "SAT": 2, "HACD": 3}
REQUIRED = {(0, 0), (1, 1), (1, 2), (1, 3), (1, 4), (1, 5), (2, 1)}


def balance(value):
    if value is None:
        return Counter()
    data = Record(bytes.fromhex(value))
    positions = data.balance()
    data.finished()
    return Counter({NATIVE.get(key, key): val for key, val in positions.items()})


def asset(payload):
    typ = payload.number(1)
    if typ == 1:
        return 1, payload.amount()
    if typ == 2:
        return 2, payload.number(8)
    if typ == 3:
        n = payload.number(1)
        payload.take(6*n)
        return 3, n
    assert typ == 4
    return payload.folded(), payload.folded()


def forecast(opening, info, receipt):
    accounts = defaultdict(Counter)
    for key, val in opening:
        if key.startswith("0b") and len(key) == 44:
            accounts[key[2:]] = balance(val)

    def move(address, serial, delta):
        if address != ZERO:
            accounts[address][serial] += delta
        else:
            accounts[ZERO][serial] += 0

    if not receipt:
        return accounts
    stream = Record(bytes.fromhex(receipt))
    assert stream.number(1) == 3 and stream.take(32).hex() == info["hash"]
    selected = {(stream.var(16), stream.var(16)) for _ in range(stream.var())}
    if not REQUIRED <= selected:
        raise LookupError("limited features")
    count = stream.var()
    assert count == len(info["txs"])
    for i in range(count+1):
        if i < count:
            stream.gas()
        for path, (space, kind), version, p in stream.paths(selected):
            if space in (3, 4):
                continue
            assert version == 1
            if space == 1:
                owner = p.take(21).hex()
                if kind == 1:
                    move(owner, 1, -p.amount())
                    if p.number(1):
                        p.amount()
                elif kind in (2, 4):
                    move(owner, 1, p.amount())
                elif kind == 3:
                    p.amount()
                    move(owner, 1, -p.amount())
                    if p.number(1):
                        p.amount()
                else:
                    assert kind == 5
                    serial, units = asset(p)
                    action = p.var(16)
                    # Direct protocol charges and separately rounded producer
                    # credits have no transfer leg. Other burn events describe
                    # an existing fee, gas charge or named transfer.
                    if action in (16, 32, 33, 34, 35, 36, 40, 41, 0xfffb):
                        move(owner, serial, -units)
                    else:
                        # A transfer burn names the payer. The resolved leg
                        # already moved these units to the zero destination.
                        assert action in (0xffff, 0xfffe, 0xfffd, 0xfffc, 1, 5, 6, 7, 8, 10, 11,
                                          12, 13, 14, 17, 18, 19, 22, 23), (action, owner)
            elif space == 2 or (space == 8 and kind in (1, 3)):
                if (space, kind) == (8, 1):
                    p.var(16), p.var(32), p.var(32)
                origin, target = p.take(21).hex(), p.take(21).hex()
                serial, units = asset(p)
                move(origin, serial, -units)
                move(target, serial, units)
                if space == 2:
                    p.var(16)
            elif space == 8:
                assert kind == 2
                p.var(16), p.var(32), p.var(32)
                owner, pay = p.take(21).hex(), p.number(1)
                if p.number(1) == 1:
                    serial, units = asset(p)
                    if serial != 3:
                        move(owner, serial, -units if pay else units)
                else:
                    p.var(32)
            elif space == 6 and kind == 3:
                p.take(4)
                for _ in range(2):
                    owner = p.take(21).hex()
                    p.amount()
                    move(owner, 1, p.amount())
                    move(owner, 2, p.number(8))
                p.take(8)
            elif (space, kind) in ((6, 2), (5, 4), (7, 16)):
                # These events carry a reference to a top-level action.
                # Read its original arguments, never the installed object.
                actions = info["txs"][i]["actions"]
                act = Record(bytes.fromhex(actions[path[0] if path else 0]))
                assert act.number(2) == kind
                if kind == 2:
                    act.take(16)
                    for _ in range(2):
                        move(act.take(21).hex(), 1, -act.amount())
                    act.finished()
                elif kind == 4:
                    act.take(6+3+32+8)
                    move(act.take(21).hex(), 3, 1)
                else:
                    serial, units = act.folded(), act.folded()
                    act.take(1)
                    move(act.take(21).hex(), serial, units)
                continue
            else:
                assert space == 5 and 32 <= kind <= 36
                continue
            p.finished()
    stream.finished()
    return accounts


def inputs(folder):
    catalog = by_id("catalog/cases")
    seen = set()
    proof = iter(journal(source(folder, "semantic_witnesses")))
    override = {"KERNEL.IR-034": ("IR-034", 2), "KERNEL.IR-035": ("IR-035", 2),
                "REBATE.MAIN-030": ("GAS-030", 1), "REBATE.MAIN-031": ("GAS-031", 1)}
    hold = {v[0] for v in override.values()}
    for name, n, row in candidates(folder, "", catalog):
        _, w, _ = next(proof)
        key = row["id"]
        assert w["id"] == "WITNESS."+key and w["status"] == "MATCH"
        if key in override:
            k, ordinal = override[key]
            category = "signed_control"
        elif key not in catalog or key in hold:
            continue
        else:
            k, category = key, "focal"
            if name == "bindings":
                ordinal = 0
            else:
                _, _, ordinal, _ = position(name, catalog[key], row)
            if not isinstance(ordinal, int):
                ordinal = 1 if k == "HOOK-037" else 0
                category = "signed_control"
            if k == "AST-040":
                # Its corrupt record intentionally has no readable balance.
                # Probe the ordinary, successfully restored sibling.
                ordinal, category = 1, "healthy_control"
        assert k not in seen
        seen.add(k)
        b = row["blocks"][ordinal]
        note = w["notes"][ordinal + int(k == "DIA-032")]
        if "stage" in b:
            assert note.startswith("ADMISSION ")
            info = None
        else:
            info = json.loads(note.removeprefix("OBSERVED "))["input"]
            assert info["hash"] == b["hash"]
        yield k, category, name, n, key, ordinal, b, info
    assert seen == catalog.keys() and next(proof, None) is None


def native_bytes(hac, sat, diamonds):
    # The composite coin view has no sub-zhu truncation. Encode the
    # coefficient directly from the integer portfolio in 10^-248 HAC.
    unit = 0
    while hac and hac % 10 == 0 and unit < 255:
        hac //= 10
        unit += 1
    width = (hac.bit_length()+7)//8
    assert width < 128
    return (diamonds.to_bytes(4, "big") + sat.to_bytes(8, "big") +
            bytes([unit, width]) + hac.to_bytes(width, "big")).hex()


def public(accounts):
    items = []
    remainder = 0
    for address, holdings in sorted(accounts.items()):
        row = []
        for serial in sorted(set(holdings) | {1, 2, 3}):
            units = holdings[serial]
            assert units >= 0, (address, serial, units)
            if serial == 1:
                units, dust = divmod(units, ZHU)
                if dust or units >= 2**64:
                    remainder += 1
                    continue
            assert 0 <= units < 2**64
            row.append([serial, units])
        item = [address, row]
        if row[0][0] != 1:
            item.append(native_bytes(holdings[1], holdings[2], holdings[3]))
        items.append(item)
    return items, remainder


def compare(accounts, opening, changes):
    # Check the entire numeric portfolio, including the component for which
    # the public u64-in-zhu query cannot represent a residue.
    original = dict(opening)
    for key, _, value in changes:
        original[key] = value
    expected = {a: +p for a, p in accounts.items() if +p}
    actual = {k[2:]: balance(v) for k, v in original.items()
              if k.startswith("0b") and len(k) == 44 and +balance(v)}
    for address in expected.keys() | actual.keys():
        assert expected.get(address) == actual.get(address), (
            address, expected.get(address), actual.get(address))


def build(k, category, name, pos, key, ordinal, b, info):
    source_block = b["publication"]
    opening = source_block["opening"]
    accepted = b["outcome"] == "ACCEPT"
    if accepted and "receipts" not in b:
        raise LookupError("silent block")
    accounts = forecast(opening, info, b.get("receipts"))
    # For rejected candidates cover the named principals as well, even
    # when the account had no value in the opening state.
    if info is not None:
        for tx in info["txs"]:
            accounts[tx["main"]]
    items, residual = public(accounts)
    # Separate the a-priori construction above from the attempted match.
    compare(accounts, opening, b.get("changes", []))
    statement = json.dumps(items, separators=(",", ":"))
    return dict(id=k, anchor=key, role=category, target=name, line=pos, ordinal=ordinal,
                height=b["height"], expected=b["outcome"], base=source_block["after"],
                root=sha256(statement.encode()).hexdigest(), residual=residual,
                items=items, block=b)


def process(folder, *, diagnose=False, emit=False):
    counts = Counter()
    for data in inputs(folder):
        k = data[0]
        try:
            item = build(*data)
            if not item["items"]:
                raise ValueError("empty portfolio")
        except Exception as err:
            if not diagnose:
                raise ValueError(k) from err
            import traceback
            failed = traceback.extract_tb(err.__traceback__)[-1]
            category = f"{type(err).__name__} {failed.name}:{failed.lineno}"
            counts[category] += 1
            if counts[category] < 7:
                print(k, category, str(err)[:201], file=sys.stderr, flush=True)
            continue
        counts["covered"] += 1
        counts["accounts"] += len(item["items"])
        counts["residual"] += item["residual"]
        if emit:
            print(json.dumps(item, separators=(",", ":")))
    print(counts, file=sys.stderr, flush=True)
    assert counts["covered"] == 5212


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("journals", type=Path)
    p.add_argument("--diagnose", action="store_true")
    p.add_argument("--emit", action="store_true")
    args = p.parse_args()
    process(args.journals, diagnose=args.diagnose, emit=args.emit)
