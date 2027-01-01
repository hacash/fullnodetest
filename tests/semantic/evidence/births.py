"""Check consecutive mint bodies, smelts, bid counters and signed probes.

These are supplemental historical controls, with a funded synthetic opening
and the original bids, heights, signers, headers and intermediate bodies.
"""
from collections import defaultdict
import argparse
import csv
from hashlib import sha256
from pathlib import Path

from journals import HERE, journal, source, tsv
from assets.birth_windows import sources, WINDOWS, UNIT
from portfolio_check import program
from accounting import Reader

BURN = b"_mint.hacd_bid_burn".hex()
MINT = b"_mint.total".hex()


def public(items, probes, last):
    req = bytes([len(items)]) + b"".join(sm[:6] for sm in items)
    answers = [
        (0x14, b"".join(sm[78:99] for sm in items)),
        (0x16, b"".join(bytes(5) + sm[6:9] for sm in items)),
        (0x18, b"".join(sm[-32:] for sm in items)),
    ]
    for i, b in enumerate(probes):
        assert b["publication"]["before"] == last["publication"]["after"]
        assert b["parent"] == last["child"]
        assert bytes.fromhex(b["wire"])[11:43].hex() == last["hash"]
        _, code = program(b, target=bytes(4))
        stream = Reader(code)
        for j, (op, answer) in enumerate(answers, 1):
            assert stream.number(1) == 0x22 and stream.take(stream.number(1)) == req
            assert stream.take(3) == bytes([6, op, 0x22])
            got = stream.take(stream.number(1))
            if i == j:
                answer = answer[:-1] + bytes([answer[-1] ^ 1])
            assert got == answer
            assert stream.take(2) == b"\xa2\xeb"
        assert stream.number(1) == 0xef
        stream.finished()
        if i == 0:
            assert b["outcome"] == "ACCEPT"
        else:
            assert b["outcome"] == "REJECT" and "ThrowAbort(652)" in b["error"]


def check(folder):
    table = sources()
    windows = defaultdict(list)
    with (HERE / "fixtures/births.tsv").open() as fp:
        for line in csv.DictReader(fp, delimiter="\t"):
            windows[int(line["window"])].append(line)
    assert list(windows) == [s for s, _ in WINDOWS]
    seen = set()
    tally = 0
    for (first, end), (pos, row, _) in zip(WINDOWS, journal(source(folder, "semantic_births")), strict=True):
        assert row["id"] == f"BIRTHS.{first}" and row["status"] == "MATCH" and not row["failure"]
        blocks, probes = row["blocks"][:-4], row["blocks"][-4:]
        previous = None
        smelts = []
        for ordinal, (leg, b) in enumerate(zip(windows[first], blocks, strict=True)):
            tally += 1
            h, n = int(leg["height"]), int(leg["mint"])
            raw = bytes.fromhex(leg["body"])
            assert b["height"] == h and b["wire"] == raw.hex() and b["outcome"] == "ACCEPT"
            assert int.from_bytes(raw[1:6], "big") == h == int(table[first]["height"]) + ordinal
            if previous:
                assert previous["hash"] == raw[11:43].hex() and b["parent"] == previous["child"]
                assert b["publication"]["before"] == previous["publication"]["after"]
            previous = b
            state = dict(b["publication"]["opening"])
            assert int(state.get(BURN, "0"), 16) == int(leg["open_burn"])
            for key, before, after in b["changes"]:
                assert state.pop(key, None) == before
                if after:
                    state[key] = after
            assert int(state.get(BURN, "0"), 16) == int(leg["close_burn"])
            if not n:
                assert leg["open_burn"] == leg["close_burn"] and state["02"] == smelts[-1].hex()
                continue
            assert n == first + len(smelts) and n not in seen
            seen.add(n)
            rec = table[n]
            mint = bytes.fromhex(rec["mint_action_hex"])
            smelt = bytes.fromhex(rec["smelt_hex"])
            assert raw.count(mint) == 1
            name = mint[2:8]
            assert name == smelt[0:6] == rec["name"].encode()
            assert len(mint) == (72 if n <= 20000 else 104)
            assert smelt[14:46].hex() == b["hash"] and smelt[46:78] == mint[11:43]
            assert smelt[78:99] == mint[51:72] and smelt[-42:-34] == mint[43:51]
            if smelts:
                assert smelt[46:78] == smelts[-1][14:46]
            smelts.append(smelt)
            assert state["02"] == state["0f" + name.hex()] == smelt.hex()
            assert state["0d" + name.hex()].startswith("01" + smelt[78:99].hex())
            assert state["0e" + n.to_bytes(3, "big").hex()] == name.hex()
            assert int(state[MINT][:6], 16) == n
            fee = Reader(smelt[99:-42])
            price = fee.amount()
            fee.finished()
            burn = 9 * price // (10 * UNIT) if n > 30000 else 0
            close = int(leg["open_burn"]) + burn
            assert close == int(leg["close_burn"])
            avg = 10 if n <= 40000 else close // (10**10 * (n-30000)) + 1
            assert avg == int.from_bytes(smelt[-34:-32], "big")
            yield dict(number=n, name=name.decode(), height=h, first=first, journal_line=pos, ordinal=ordinal,
                       wire_sha256=sha256(raw).hexdigest(), block=b["hash"], prev_birth=mint[11:43].hex(),
                       bid=smelt[99:-42].hex(), burn_238=burn, total_238=close, average=avg,
                       reward=smelt[78:99].hex(), life_gene=smelt[-32:].hex(), probe_ordinal=len(blocks))
        assert len(smelts) == end-first+1 and len(probes) == 4
        public(smelts, probes, previous)
    assert seen == table.keys() and tally == 57
    print(len(seen), "archived births in", tally, "original blocks,", 4*len(WINDOWS), "signed probes")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("journals", type=Path)
    p.add_argument("output", type=Path)
    opt = p.parse_args()
    tsv(opt.output, check(opt.journals))
