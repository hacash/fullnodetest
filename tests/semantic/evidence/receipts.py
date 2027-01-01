"""Independent V3 framing and publication checks for raw accepted blocks."""
from collections import Counter

import accounting as ledger

U238 = 10**238


class Record(ledger.Reader):
    def var(self, bits=64):
        value = 0
        for shift in range(0, bits, 7):
            digit = self.number(1)
            value |= (digit & 127) << shift
            if digit < 128:
                assert (digit or not shift) and value < 1 << bits
                return value
        raise ValueError("overlong receipt integer")

    def paths(self, selected):
        path = ()
        for _ in range(self.var()):
            code = self.number(1)
            if code == 0:
                path = ()
            elif code == 8:
                path = (0,)
            elif 1 <= code <= 7:
                path = tuple(self.take(code))
            elif code == 15:
                path = tuple(self.var(32) for _ in range(self.var()))
                assert path
            elif code == 9:
                assert path
            elif code == 10:
                assert 2 <= len(path) <= 65
                path = path[:-1]
            elif code == 11:
                assert 1 <= len(path) <= 65 and path[-1]+1 < 2**32
                path = (*path[:-1], path[-1]+1)
            else:
                raise ValueError(("receipt path", code))
            selector = self.var(16), self.var(16)
            assert selector in selected
            version = self.number(1)
            yield path, selector, version, Record(self.take(self.var()))

    def gas(self):
        code = self.var()
        if code == 1:
            gross, net = self.var(63), self.var(63)
            assert 0 < net < gross
            return [gross, net]
        return [code >> 1, (code >> 1) * (code & 1)]


def ast(selector, payload):
    if selector == (3, 1):
        assert payload.number(1) in (0, 1)
    else:
        size = payload.number(1)
        if size == 255:
            size += payload.var()
        bitmap = payload.take((size+7)//8)
        if size % 8:
            assert not bitmap[-1] >> (size % 8)
    payload.finished()


def check(block):
    body = Record(bytes.fromhex(block["receipts"]))
    assert body.number(1) == 3
    assert body.take(32).hex() == block["hash"]
    items = [(body.var(16), body.var(16)) for _ in range(body.var())]
    assert items == sorted(set(items))
    selected = set(items)
    count = body.var()
    assert count == len(block["gas"]) and block["gas"][0] == [0, 0]
    wire = bytes.fromhex(block["wire"])
    assert count == int.from_bytes(wire[75:79], "big")
    assert int.from_bytes(wire[1:6], "big") == block["height"]
    # The prelude starts immediately after the 89-byte header.
    assert wire[89] == 0
    miner = wire[90:111]
    counters = Counter()
    totals = Counter()
    for index in range(count+1):
        if index < count:
            gas = body.gas() if (0, 0) in selected else [0, 0]
            assert gas == block["gas"][index]
        fee_owner = gas_owner = None
        for path, selector, version, p in body.paths(selected):
            counters[selector] += 1
            if selector in {(3, 1), (3, 2)} and version == 1:
                ast(selector, p)
                continue
            if selector[0] != 1 or selector[1] not in range(1, 5):
                continue
            assert version == 1 and not path
            account = p.take(21)
            v = p.amount()
            if selector == (1, 4):
                assert index == 0 and account == miner
                assert v == ledger.issuance(block["height"])*ledger.MEI
            elif selector == (1, 2):
                assert index == count and account == miner
                totals["credit"] += v
            elif selector == (1, 1):
                assert 0 < index < count and fee_owner is None
                fee_owner = account
                separate = p.number(1)
                assert separate in (0, 1)
                got = p.amount() if separate else v
                assert got in (v, v//10) and (got == v or v == got*10)
                totals["paid"] += v//U238
                totals["income"] += got//U238
                totals["gross"] += got
                totals["legacy"] += (v-got)//U238
            else:
                assert 0 < index < count and gas_owner is None
                gas_owner = account
                used, separate = p.amount(), p.number(1)
                assert separate in (0, 1)
                if separate:
                    assert p.amount() + used == v
                assert 0 <= used <= v and v % U238 == used % U238 == 0
                if (0, 0) in selected:
                    assert bool(used) == bool(gas[1])
                totals["gas"] += used//U238
            p.finished()
        if gas_owner is not None and (1, 1) in selected:
            assert fee_owner == gas_owner
    body.finished()
    if (1, 4) in selected:
        assert counters[1, 4] == 1
    if (1, 1) in selected:
        assert counters[1, 1] == count-1
        if (1, 2) in selected:
            assert totals["gross"] == totals["credit"]
            assert counters[1, 2] == int(totals["credit"] > 0)
        change = {bytes.fromhex(k): [bytes.fromhex(v) if v else None for v in (old, new)]
                  for k, old, new in block["changes"] if k == "01"}
        base = ledger.difference(change, ledger.BASE, ledger.BASE_WIDTH)
        assert base[6:8] == [totals["paid"], totals["income"]]
        assert base[0] == totals["legacy"]
        if (1, 3) in selected:
            assert base[1] == totals["gas"]
    return sum(counters.values())

