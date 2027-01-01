"""Independent checks on the emitted state bytes. Uses no node codec.

The unit of account for HAC here is 10^-248 HAC. Even the smallest
non-standard parent amount is integral on this scale. Signed differences
never pass through floating point, u238 or the node's Amount arithmetic.
"""
from collections import Counter
from hashlib import sha3_256

MEI = 10**248
BLACK_HOLE = bytes(21)
BASE = b"\x01"
MINT = b"_mint.total"
RECON = b"_hac.reconcile"
KNOWN = {1, 2, 10, 11, 12, 13, 14, 15, 16, 17, 18, 95, 201, 202, 205, 206}
BASE_WIDTH = (12, 12, 12, 8, 8, 12, 12, 12, 12, 8, 8, 8)
MINT_WIDTH = (3, 12, 8, 12, 8, 8, 8, 12, 8, 12, 8, 8, 8, 8, 8, 8, 8, 8, 12)


def issuance(height):
    for stop, number in ((200000, 1), (300000, 2), (400000, 3), (500000, 5),
                         (1600000, 8), (2600000, 5), (3600000, 3), (4600000, 2)):
        if height < stop:
            return number
    return 1


class Reader:
    __slots__ = ("b", "p")

    def __init__(self, data):
        self.b, self.p = data, 0

    def take(self, n):
        i = self.p
        self.p += n
        assert self.p <= len(self.b), (self.p, len(self.b))
        return self.b[i:self.p]

    def number(self, n):
        return int.from_bytes(self.take(n), "big")

    def folded(self):
        count, high = divmod(self.number(1), 32)
        val = high * 256**count + self.number(count)
        assert count == 0 or val >= 32 * 256**(count-1)
        return val

    def amount(self):
        unit, count = self.take(2)
        assert count < 128, "negative balance or cumulative amount"
        return self.number(count) * 10**unit

    def balance(self):
        amounts = {"HAC": self.amount(), "SAT": self.folded(), "HACD": self.folded()}
        assert amounts["SAT"] <= 21_000_000 * 10**8
        size = self.number(1)
        assert size <= 20
        for _ in range(size):
            serial, count = self.folded(), self.folded()
            assert serial not in amounts and serial >= 1025 and count > 0, (serial, count)
            amounts[serial] = count
        return amounts

    def finished(self):
        assert self.p == len(self.b), (self.p, len(self.b))


def difference(delta, k, widths):
    if k not in delta:
        return [0]*len(widths)
    def values(v):
        if v is None:
            return [0]*len(widths)
        r = Reader(v)
        result = [r.number(w) if w else r.amount() for w in widths]
        r.finished()
        return result
    before, after = map(values, delta[k])
    return [a-b for a,b in zip(after,before)]


def moves(old_and_new):
    for sign, data in zip((-1, 1), old_and_new):
        if data is not None:
            yield sign, Reader(data)


def add(counter, amounts, sign):
    for symbol, count in amounts.items():
        counter[symbol] += sign*count


def clean(c):
    return {k:v for k, v in c.items() if v}


def budget(delta):
    # One byte of format version, then two independent 96-bit byte counts.
    # The expansion fixture changes the supplement and preserves prior use.
    def unpack(value):
        assert len(value) == 25 and value[0] == 1
        balance, cap = int.from_bytes(value[1:13], "big"), int.from_bytes(value[13:], "big")
        assert 0 <= balance <= cap
        return balance, cap
    for suffix in (b"start", b"used"):
        assert delta[b"_contract_storage_budget_" + suffix] == (None, None)
    old, new = delta[b"\x12"]
    after, capacity = unpack(new)
    assert capacity in (1_000_000, 2_000_000)
    rate = capacity // 1000
    balance, prior = unpack(old) if old is not None else (capacity, capacity)
    assert prior <= capacity
    start = balance + capacity - prior
    # At saturation the observable final balance only bounds the consumption.
    # Otherwise there is a unique feasible debit before the refill.
    if after == capacity:
        assert start + rate >= after
    else:
        assert 0 <= start + rate - after <= min(start, 16_384)


def check(height, raw, gas):
    return scope(height, raw, len(gas)-1, issuance(height)*MEI, block=True)["markers"]


def scope(height, raw, expected_markers, external, *, block=False):
    """Check a whole block or one checkpoint with an explicit outside flow.

    A transaction owes its miner entitlement to the block. A rejected later
    transaction can still have an earlier, temporarily successful sibling.
    """
    delta = {bytes.fromhex(k): (bytes.fromhex(a) if a is not None else None,
                               bytes.fromhex(b) if b is not None else None)
             for k, a, b in raw}
    assert len(delta) == len(raw)
    if block:
        budget(delta)
    base = difference(delta, BASE, BASE_WIDTH)
    mint = difference(delta, MINT, MINT_WIDTH)
    interest, cost, sunk, loss = difference(delta, RECON, (0,)*4)
    assert min(interest, cost, sunk, loss) >= 0
    assert all(n >= 0 for n in base), base
    net, locked, serials, diamonds, titles, reverse = [Counter() for _ in range(6)]
    markers = channels = 0
    for key, change in delta.items():
        kind = key[0]
        assert kind in KNOWN, key
        if kind == 10:
            markers += 1
            assert len(key) == 33 and change[1] == height.to_bytes(5, "big")
            if change[0] is not None:
                assert int.from_bytes(change[0], "big") == 63448 and height == 63449
                assert key[1:].hex() == "f22deb27dd2893397c2bc203ddc9bc9034e455fe630d8ee310e8b5ecc6dc5628"
        elif kind == 11:
            assert len(key) == 22
            for sign, reader in moves(change):
                amounts = reader.balance()
                reader.finished()
                add(net, amounts, sign)
                diamonds[key[1:]] += sign*amounts["HACD"]
                if key[1:] == BLACK_HOLE and sign == 1:
                    assert not any(amounts.values())
        elif kind == 12:
            assert len(key) == 17
            for sign, reader in moves(change):
                status = reader.number(1)
                assert status in range(4)
                if status > 1:
                    continue
                channels += sign
                reader.take(4+5+5+2+1)
                for _ in range(2):
                    reader.take(21)
                    add(locked, reader.balance(), sign)
        elif kind == 13:
            assert len(key) == 7
            for sign, reader in moves(change):
                reader.take(1)
                owner = reader.take(21)
                if owner != BLACK_HOLE:
                    titles[owner, key[1:]] += sign
        elif kind == 16:
            assert len(key) == 22
            for sign, reader in moves(change):
                n = reader.number(4)
                assert not n % 6
                data = [reader.take(6) for _ in range(n//6)]
                assert len(data) == len(set(data))
                for name in data:
                    reverse[key[1:], name] += sign
                reader.finished()

        elif kind == 17:
            k = Reader(key[1:])
            asset = k.folded()
            k.finished()
            assert change[0] is None and change[1] is not None
            meta = Reader(change[1])
            assert meta.folded() == asset
            serials[asset] = meta.folded()
        elif kind in (201, 202):
            obj, edition = (bytes([p])+key[1:] for p in (201, 202))
            assert obj in delta and edition in delta
            data, metadata = delta[obj][1], delta[edition][1]
            assert metadata == data[1:3] + len(data).to_bytes(4, "big") + sha3_256(data).digest()
    assert markers == expected_markers, ("markers", markers, expected_markers)
    assert net["HAC"] + locked["HAC"] + cost + sunk + loss == external + interest, (
        "HAC", net["HAC"], locked["HAC"], cost, sunk, loss, interest, external)
    assert net["SAT"] + locked["SAT"] + base[9] == 0, ("SAT", net, locked, base)
    assert net["HACD"] + locked["HACD"] + base[11] == mint[0], ("HACD", net, base, mint)
    assert clean(titles) == clean(reverse), ("reverse title delta", clean(titles), clean(reverse))
    inventory = Counter()
    for (owner, _), number in titles.items():
        inventory[owner] += number
    assert clean(inventory) == clean(diamonds), ("balance/title delta", clean(diamonds), clean(inventory))
    assert channels == mint[2], ("channel count", channels, mint[2])
    assert len(serials) == mint[6], ("issuance", serials, mint[6])
    residual = {s:serials[s]-net[s]-locked[s] for s in set(net)|set(locked)|set(serials) if isinstance(s,int)}
    # The counter records black-hole operations, not burnt quantities.
    assert all(n >= 0 for n in residual.values()) and bool(clean(residual)) == bool(base[10]), (
            "serial supply", residual, base)
    assert len(clean(residual)) <= base[10]
    return dict(markers=markers, net=net, locked=locked, base=base, mint=mint,
                interest=interest, protocol=cost, blackhole=sunk, rounding=loss)
