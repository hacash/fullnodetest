"""Decode signed portfolio programs and bind both siblings to the source.

A portfolio is predicted from the opening and surviving events. Public
HVM reads check the prediction. These observations still depend on the
event stream, so they cannot establish the normative verdict alone.
"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

from accounting import Reader, MEI, issuance
from journals import journal, source, tsv
from portfolio import build, inputs, ZHU


def program(b, *, target=b"\xff" * 4):
    # Parse the two-transaction application body and retain only the code.
    stream = Reader(bytes.fromhex(b["wire"]))
    assert stream.number(1) == 1 and stream.number(5) == b["height"]
    timestamp = stream.number(5)
    stream.take(64)
    assert stream.number(4) == 2
    stream.take(4)
    assert stream.take(4) == target
    stream.take(2)
    assert stream.number(1) == 0
    producer = stream.take(21)
    assert stream.amount() == issuance(b["height"]) * MEI
    assert stream.number(17) == 0
    assert stream.number(1) == 3 and stream.number(5) == timestamp - 1
    assert stream.take(21) == producer and stream.amount() == 100_000 * ZHU
    assert stream.number(2) == 1 and stream.number(2) == 44
    assert stream.number(4) == 0
    code = stream.take(stream.number(2))
    assert stream.number(2) == 1
    assert stream.number(1) in (2, 3)
    stream.take(32 + 64)
    assert stream.number(1) == 99 and stream.number(1) == 0
    stream.finished()
    return producer.hex(), code


def decode(code):
    # Parse public action requests without using the bytecode generator.
    ops = Reader(code)
    while True:
        op = ops.number(1)
        if op == 0xef:  # END
            ops.finished()
            return
        assert op == 0x22  # PBUF
        request = Reader(ops.take(ops.number(1)))
        owner = request.take(21).hex()
        assert ops.number(1) == 6  # ACTVIEW
        kind = ops.number(1)
        if kind == 5:
            content = [[request.folded(), request.folded()] for _ in range(request.number(1))]
            assert 1 <= len(content) <= 12
        else:
            assert kind == 1 and ops.number(1) == 0x22
            content = ops.take(ops.number(1)).hex()
            assert ops.number(1) == 0xa2  # EQ
        request.finished()
        assert ops.number(1) == 0xeb  # AST
        yield owner, content


def clauses(items):
    for owner, pairs, *native in items:
        for i in range(0, len(pairs), 12):
            yield owner, pairs[i:i + 12]
        if native:
            expected, = native
            yield owner, expected


def inspect(row, expected):
    note, *notes = row["notes"]
    assert row["id"] == "PORTFOLIO." + expected["id"]
    assert row["status"] == "MATCH" and not row["failure"]
    assert note.startswith("GUARD ") and json.loads(note[6:]) == expected
    items = expected["items"]
    requests = list(clauses(items))
    assert requests
    owners = {r[0] for r in items}
    chunks = (len(requests) + 23) // 24
    assert len(notes) == len(row["blocks"]) == 2 * chunks
    gas = 0
    authors = set()
    for i in range(chunks):
        plus, minus = row["blocks"][2*i:2*i+2]
        assert plus["outcome"] == "ACCEPT" and minus["outcome"] == "REJECT"
        assert "ThrowAbort(652)" in minus["error"] and "code: 652," in minus["error"]
        h = expected["height"] + int(expected["expected"] == "ACCEPT")
        assert plus["height"] == minus["height"] == h
        assert plus["publication"]["before"] == minus["publication"]["before"] == expected["base"]
        assert plus["publication"]["opening"] == minus["publication"]["opening"]
        assert minus["publication"]["after"] == expected["base"]
        a, one = program(plus)
        b, two = program(minus)
        assert a == b and a not in owners
        authors.add(a)
        # Successful assertions may affect producer settlement and markers
        # only. All portfolios just read must remain untouched.
        for key, _, _ in plus["changes"]:
            if key.startswith("0b"):
                assert key[2:] == a
        assert plus["gas"][1][0] > 0
        gas += plus["gas"][1][0]
        assert len(one) == len(two) and sum((x^y).bit_count() for x, y in zip(one, two)) == 1
        plan = requests[24*i:24*i+24]
        assert list(decode(one)) == plan
        negative = list(decode(two))
        assert negative[:-1] == plan[:-1]
        who, left = plan[-1]
        who2, right = negative[-1]
        assert who == who2
        if isinstance(left, list):
            assert left[:-1] == right[:-1] and left[-1][0] == right[-1][0]
            assert left[-1][1] ^ right[-1][1] == 1
        else:
            assert int(left, 16) ^ int(right, 16) == 1
    assert len(authors) == 1
    return dict(accounts=len(owners), quantities=sum(len(v[1]) for v in items) + expected["residual"],
                native_bytes=expected["residual"], clauses=len(requests), positive=chunks,
                negative=chunks, gas=gas)


def check(folder):
    rows = iter(journal(source(folder, "semantic_portfolio")))
    totals = Counter()
    for data in inputs(folder):
        item = build(*data)
        block = item.pop("block")
        line, row, raw = next(rows)
        try:
            stats = inspect(row, item)
        except Exception as e:
            raise ValueError((line, data[0])) from e
        totals.update(stats)
        totals["cases"] += 1
        totals[item["role"]] += 1
        yield dict(id=item["id"], source=item["target"], anchor=item["anchor"], line=item["line"],
                   ordinal=item["ordinal"], role=item["role"], decision=item["expected"],
                   outcome_height=block["height"], parent=item["base"], portfolio=item["root"],
                   probe_line=line, probe_sha256=sha256(raw).hexdigest(), **stats)
    assert next(rows, None) is None and totals["cases"] == 5212
    print(dict(totals))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("journals", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    tsv(args.output, check(args.journals))
