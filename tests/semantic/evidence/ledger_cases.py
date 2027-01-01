"""Per-rule audit of frozen ledger cases using the signed candidates and observations.

Run with JOURNALS OUT.tsv. The witnesses table is joined by ID and wire.
Ordinary transaction preimages and Merkle leaves are reconstructed before
the case predicates. Local experiments and admission failures are distinct.
"""

import json
import re
import sys
from collections import Counter
from fractions import Fraction
from hashlib import new, sha256, sha3_256
from pathlib import Path

import accounting
from journals import by_id, journal, source, tsv
from witnesses import decode_events

TOPICS = {"AST", "TX", "BLK", "ERA", "PAY", "TEX", "GAS"}
LOCAL = {"AST-041", "GAS-030", "GAS-031"}
HAC = 10**248
ZHU = 10**240
TICK = 10**238
N = 2**80-1
ZERO = "00"*21
# Public fixture addresses from semantic A/B/C/miner/witness and the
# supplementary principals used by the historical and capacity branches.
ROLES = {
    "A": "0036eff45dbf63f35f2de752ffedd165644c3e053c",
    "B": "00f675e4f1d4e3cb0f7c777e048becb3096294382d",
    "C": "00342388c7b47a4dd28cf7f07a40efbdc4217fcfb7",
    "M": "007e3b92a96a0b076afc533e6fa723859509b2fae4",
    "W": "00f15fb100701544d3a22e20610e8b117664c0fbba",
    "D": "00ad7cde1853701adbc51ce733980b3c791dc66875",
    "X": "003a79ac51d97abbb3654e4c43970033cb1842c3a1",
    "Z": "008015d4da00e174690a97f776826d9bd97f316973",
    "K": "00a3e8a4993ac15cdbc7e644563d87225445ac63bc",
    "L": "00f99d8e1b2db4115d563fad5a02f227e799dc095d",
    "Y": "0053a89627dcf487c57cc6120e19ab5fa7a70d4bea",
    "Q": "00a548d20dc9d41504dc2cb6dc1a0feb1d0bf3d921",
    "S": "000aaa28975c4acba3a3c3009ab32104cfb5b37f8e",
}
ROLES["0"] = ZERO


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def raw_amount(raw):
    r = accounting.Reader(bytes.fromhex(raw))
    value = r.amount()
    r.finished()
    return value


def holding(state, address, unit="HAC"):
    raw = state.get("0b" + address)
    if raw is None:
        return 0
    r = accounting.Reader(bytes.fromhex(raw))
    quantities = r.balance()
    r.finished()
    return quantities.get(unit, 0)


def unpack(b, observation):
    """Rebuild I without the outer signatures or fee and H with the fee."""
    if "stage" in b:
        assert observation == "ADMISSION " + json.dumps(b["stage"])
        return [], []
    assert observation.startswith("OBSERVED ")
    obs = json.loads(observation[9:])
    assert obs["outcome"] == b["outcome"] and obs["input"]["hash"] == b["hash"]
    wire = bytes.fromhex(b["wire"])
    seq = obs["input"]["txs"]
    assert len(seq) == int.from_bytes(wire[75:79], "big")
    cursor, level = 89, []
    for pos, t in enumerate(seq):
        assert t["start"] == cursor and pos == t["tx"]
        part = wire[cursor:cursor+t["length"]]
        cursor += len(part)
        assert part[0] == t["kind"]
        if pos == 0:
            assert t["kind"] == 0
            identity = version = part
        else:
            count = len(t["actions"]).to_bytes(2, "big")
            actions = count + bytes.fromhex("".join(t["actions"]))
            fee = bytes.fromhex(t["fee"])
            boundary = part.index(fee + actions, 6)
            head = part[:boundary]
            end = part[-2:] if t["kind"] == 3 else b""
            identity = head + actions + end
            version = head + fee + actions + end
            start = len(head + fee + actions)
            n = int.from_bytes(part[start:start+2], "big")
            assert len(part) == start+2+97*n+2
            t["outer"] = [part[j:j+97].hex() for j in range(start+2, len(part)-2, 97)]
            t["tail"] = part[-2:].hex()
            t["time"] = int.from_bytes(part[1:6], "big")
            t["head"] = head.hex()
        assert sha3_256(identity).hexdigest() == t["id"]
        level.append(sha3_256(version).digest())
        t["leaf"] = level[-1].hex()
        t["raw"] = part.hex()
    assert cursor == len(wire)
    while len(level) > 1:
        level = [sha3_256(level[i] + level[min(i+1, len(level)-1)]).digest()
                 for i in range(0, len(level), 2)]
    assert level[0] == wire[43:75]
    return seq, obs["events"]


class Case:
    def __init__(self, row, packet, notes):
        self.r, self.id = row, row["id"]
        self.t, serial = self.id.split("-")
        self.i = int(serial)
        self.notes = "\n".join(packet["notes"])
        self.blocks = packet["blocks"]
        self.frames = [unpack(b, note) for b, note in zip(self.blocks, notes, strict=True)]
        self.checks = {}
        self.local = self.id in LOCAL
        self.pattern = "".join(b["outcome"][0] for b in self.blocks)
        self.cause = "-"
        self.hist = []
        self.scope = "SIGNED"
        self.receipts = []
        if self.local:
            self.focal = None
            self.scope = "ISOLATED"
            self.actual, = re.findall(r"LOCAL-VERDICT (\w+)", self.notes)
        else:
            if self.id in {"PAY-048", "PAY-049"}:
                self.focal = 0
            else:
                self.focal, = map(int, re.findall(r"^FOCAL (\d+)$", self.notes, re.M))
            self.step = b = self.blocks[self.focal]
            self.seq, self.trace = self.frames[self.focal]
            self.wire = bytes.fromhex(b["wire"])
            self.height = b["height"]
            if "opening" in b["publication"]:
                self.before = dict(b["publication"]["opening"])
            else:
                assert self.id in ("PAY-048", "PAY-049")
                self.scope = "SWEEP_SAMPLE"
                # Sweep samples omit the full opening. Reconstruct only
                # first reads and the explicit before-images of changed keys.
                self.before = {k: old for k, old, _ in b.get("changes", ()) if old is not None}
                written = set()
                for op, *xs in self.trace:
                    if op in ("write", "delete"):
                        written.add(xs[0])
                    elif op == "read" and xs[0] not in written and xs[1] is not None:
                        self.before.setdefault(xs[0], xs[1])
            self.after = dict(self.before)
            self.actual = b["outcome"]
            if "stage" in b:
                self.scope = "ADMISSION"
            elif self.id == "AST-040":
                assert self.actual == "REJECT" and "LOCAL-VERDICT ABORT" in self.notes
                self.actual = "ABORT"
                self.scope = "LOCAL_IO"
            if self.actual == "ACCEPT":
                for k, old, new in b["changes"]:
                    assert self.after.get(k) == old
                    if new is None:
                        self.after.pop(k, None)
                    else:
                        self.after[k] = new
                if "receipts" in b:
                    def receive(_, tx, seq, path, ns, code, version, raw):
                        self.receipts.append((tx, path, ns, code, raw))
                    decode_events(b["receipts"], receive, [b["hash"]])
                for tx in self.seq[1:]:
                    assert self.marker(tx) == self.height
            else:
                assert b["publication"]["before"] == b["publication"]["after"]
            for j, extra in enumerate(self.blocks):
                if j == self.focal:
                    continue
                opening = dict(extra["publication"].get("opening", ()))
                relation = "setup" if j < self.focal else (
                    "tip" if opening == self.after else "opening" if opening == self.before else "variant")
                self.hist.append(f'{j}@{extra["height"]}/{relation}/{extra["outcome"]}')
        if row["decision"] == "OPEN":
            assert self.id in {"AST-029", "TX-060", "PAY-050"} and self.actual == "ACCEPT"
            self.scope = "OPEN"
        else:
            self.eq("decision", self.actual, row["decision"])

    def eq(self, name, actual, expected):
        assert actual == expected, (self.id, name, actual, expected)
        assert name not in self.checks
        self.checks[name] = expected

    def holds(self, role, unit="HAC", before=False):
        return holding(self.before if before else self.after, ROLES.get(role, role), unit)

    def money(self, name, amount, unit=HAC, before=False):
        q = Fraction(amount)*unit
        assert q.denominator == 1
        label = name + (".in" if before else ".out") + "." + str(len(str(unit))-1)
        self.eq(label, str(Fraction(self.holds(name, before=before), unit)), str(Fraction(amount)))

    def moved(self, role, amount, unit=ZHU, asset="HAC"):
        d = self.holds(role, asset) - self.holds(role, asset, True)
        self.eq(f"{role}.{asset}.delta@{len(str(unit))-1}", str(Fraction(d, unit)), str(Fraction(amount)))

    def marker(self, tx, before=False):
        return int((self.before if before else self.after).get("0a"+tx["id"], "0"), 16)

    def bills(self, expected):
        self.eq("gas", self.step["gas"][1:], [[n, n] if isinstance(n, int) else n for n in expected])

    def require(self, patterns):
        if self.actual in ("REJECT", "ABORT"):
            pattern = next((v for group, v in patterns.items() if self.i in group), None)
            msg = self.step["error"].split(" | secondary:")[0]
            assert pattern and re.search(pattern, msg, re.I), (self.id, pattern, msg)
            self.cause = pattern

    def order(self, expected):
        self.eq("layout", self.pattern, expected)

    def progress(self, role, asset="HAC"):
        """All tentative post-write balances in order, including restored ones."""
        key = "0b" + ROLES.get(role, role)
        return [holding({key: v}, key[2:], asset) for op, *args in self.trace
                if op in ("write", "delete") and args[0] == key for v in [args[1] if op == "write" else None]]

    def ast_events(self, expected):
        self.eq("selectors", [(path, selector, raw) for tx, path, ns, selector, raw in self.receipts if ns == 3],
                expected)

    def ast(self):
        i = self.i
        if self.local:
            assert "local test restore | secondary: main call return error code 1" in self.notes
            self.cause = "local restoration fault before secondary call fault"
            self.order("A")
            self.eq("healthy.bitmap", self.frames[0][0][1]["actions"][0][:10], "0019010102")
            return
        self.require({
            (3, 14, 16): "main call return error code 1", (6,): "max cannot be less than min",
            (9,): "num cannot exceed 200", (15,): "at least 2 but only 1",
            (19,): "at least one chain id", (20,): "900001 cannot exceed right height 900000",
            (22,): "2:248 is lower than floor 3:248", (23,): "signer count 2",
            (25,): "1044.*not allowed from AST", (26,): "1793.*not allowed from AST",
            (27,): "all GUARD", (31,): "depth 7 exceeded max 6",
            (35,): "PayableHAC return error code 1", (38,): "gas has run out",
            (40,): "code: 582,.*state decode", (42,): "Deferred return error code 1",
            (43,): "41 can only combine with guard", (44,): "action 25 requires tx type >= 3",
        })
        self.eq("height", self.height, 900000)
        self.eq("signers", sorted(self.seq[1]["supplied"]),
                sorted(ROLES[a] for a in ("AB" if i in (10, 24) else "AC" if i == 25 else "A")))
        if i in (8, 9):
            self.eq("selector.count", int(self.seq[1]["actions"][0][8:10], 16), 192+i)
        if i in (30, 31):
            self.eq("wrapper.depth", self.seq[1]["actions"][0].count("0019010101"), i-23)
        if i == 40:
            assert "code: 581," in self.notes and "spent 40" in self.notes
            self.eq("faults", sum(x[0] == "fault" for x in self.trace), 0)
        # The setup pays one zhu to a contract before the nested rollback in row 37.
        if i in (38, 39):
            left = 79 + (i-38)
            parts = [50, 97-left, 0, 40*(i-37)]
            assert f"leaves {left} at S11, paid {parts}" in self.notes
            self.eq("preselector", 147-sum(parts[:3]), left)
        elif i != 40:
            m = re.search(r"attempts=(\d+) C/R/S/J=\[([\d, ]+)\] credits=(\d+)", self.notes)
            expected = re.search(r"\bG(\d+)", self.r["cost"])
            attempts = int(expected[1]) if expected else 0
            self.eq("attempts", int(m[1]), attempts)
            vm = {3: [50, 0, 0], 14: [50, 0, 0], 16: [50, 0, 0], 32: [50, 0, 0],
                  33: [50, 0, 0], 34: [82, 33, 0], 35: [82, 33, 0], 36: [134, 79, 8],
                  37: [316, 123, 0], 42: [182, 41, 0]}
            parts = vm.get(i, [0]*3) + [40*attempts]
            self.eq("meter", list(map(int, m[2].split(", "))), parts)
            self.eq("credits", int(m[3]), 0)
        if self.actual != "ACCEPT":
            tent = {3: [2], 15: [3], 22: [2], 42: [2]}.get(i, [])
            self.eq("staged.B", self.progress("B"), [n*HAC for n in tent])
            self.eq("staged.C", self.progress("C"), [])
            return
        branch = i in (7, 10, 11, 12, 21, 24, 30, 32, 33)
        if branch:
            false = i in (11, 21, 32)
            choices = ([("0.2", 2, "0202" if i == 11 else "0101")] if false else
                       [("0.0", 2, "0100" if i == 12 else "0101"), ("0.1", 2, "0101")])
            choices.append(("0", 1, "00" if false else "01"))
        else:
            root = "1" if i in (37, 39) else "0"
            mask = {1: "0303", 2: "0306", 4: "0301", 5: "0100", 8: "c801"+"00"*24,
                    18: "0306", 28: "0301", 29: "00"}.get(i, "0202")
            choices = [(root, 2, mask)]
        self.ast_events(choices)
        self.bills([sum(parts)])
        delta = dict(re.findall(r"([ABC])\+(\d+)", self.r["commit"]))
        b, c = (int(delta.get(a, 0)) for a in "BC")
        self.moved("B", b, HAC)
        self.moved("C", c, HAC)
        self.moved("A", -(b+c)*10**8-1-500*sum(parts)-(i == 37))
        if i == 10:
            self.eq("condition.credit_then_spend", self.progress("B"), [2*HAC, 0])
        if i in (11, 13, 17, 36, 37):
            self.eq("failed_child.B", self.progress("B"), [])

    def blk(self):
        i, wire = self.i, self.wire
        self.require({
            (1,): "trailing bytes.*131 of 290", (2,): "first transaction must be a prelude",
            (3,): "prelude transaction cannot appear at index 2", (5,): "count 1001 exceeds max 1000",
            (7,): "payload 1048577 exceeds max 1048576", (8,): "wire size 1048677",
            (9,): "size 16385 exceeds max 16384", (10,): "prev hash.*does not match parent",
            (11,): "1600000 does not extend parent height 1599998", (12,): "must be later than parent",
            (13,): "timestamp 1900000001 is in the future", (15,): r"tx\(2\) timestamp 1900000001",
            (17,): "system address", (18,): "expected 5:248 but got 501:246",
            (22,): "insufficient, at least 2:248", (24,): "fee size cannot exceed 6",
            (25,): "TexCellRepeat not enabled at height 800000", (28,): "already exists in height 900000",
            (29,): "already exists in height 63448", (30, 32): "0:0 is insufficient, at least 1:246",
        })
        self.order({8: "RRA", 12: "RR", 16: "A", 20: "A", 21: "A", 23: "A",
                    33: "ARA", 34: "A", 35: "A"}.get(i, self.actual[0]+"A"))
        h = re.search(r"\bh=(\d+)", self.r["pre"])
        height = int(h[1]) if h else 1_600_000 if i == 11 else 900_000
        self.eq("declared", int.from_bytes(wire[1:6], "big"), height)
        clock = 1_900_000_000
        parent = clock-301
        self.eq("block.time", int.from_bytes(wire[6:11], "big"),
                {12: parent, 13: clock+1}.get(i, clock-1))
        if i <= 9:
            sizes = {1: [42, 159], 2: [159, 42], 3: [42, 159, 42], 4: [42]+[159]*999,
                     5: [42]+[159]*1000, 9: [42, 159, 16385]}
            if i in (6, 7, 8):
                sizes[i] = [42]+[16384]*63+[{6: 16342, 7: 16343, 8: 16354}[i]]
            self.eq("wire.bytes", len(wire), 89+sum(sizes[i]))
            self.eq("declared.count", int.from_bytes(wire[75:79], "big"),
                    1 if i == 1 else len(sizes[i]))
            at = 89
            for j, size in enumerate(sizes[i]):
                assert wire[at] == (0 if size == 42 else 2)
                if size > 159:
                    blob = at+1+5+21+3+2
                    assert wire[blob:blob+2] == b"\x04\x02"
                    assert int.from_bytes(wire[blob+2:blob+4], "big") == size-163
                    assert not any(wire[blob+4:blob+4+size-163])
                if size != 42 and i >= 4:
                    stamp = int.from_bytes(wire[at+1:at+6], "big")
                    assert stamp == parent-(j if i != 9 else j-1)
                at += size
        if i in (14, 15):
            self.eq("tx.times", [int.from_bytes(wire[j+1:j+6], "big") for j in (131, 290)],
                    [clock, clock+1 if i == 15 else parent])
        if i in (16, 17):
            self.eq("coinbase", wire[90:111].hex(), ZERO)
        if i in (18, 19, 20):
            self.eq("coinbase.gross", raw_amount(wire[111:115 if i == 18 else 114].hex())//10**246,
                    {18: 501, 19: 500, 20: 100}[i])
        if 21 <= i <= 24:
            self.eq("fee.width", len(self.seq[1]["fee"])//2, 7)
            self.eq("fee.u238", raw_amount(self.seq[1]["fee"])//TICK, 2**32+1)
        if 25 <= i <= 27:
            self.eq("tex.kind", int(self.seq[2]["actions"][0][:4], 16), 22 if i == 26 else 23)
            self.eq("staged.B", self.progress("B"), [HAC])
        if i == 28:
            left, right = self.seq[1:]
            self.eq("duplicate", (left["id"] == right["id"], left["leaf"] == right["leaf"]), (True, False))
            self.eq("old", self.marker(left, True), 0)
        if i == 29:
            self.eq("old", self.marker(self.seq[2], True), 63448)
        if 30 <= i <= 32:
            values = [800, 801, 1, 0, 2] if i == 31 else [800, 0]
            self.eq("staged.M.cent", [str(Fraction(v, HAC//100)) for v in self.progress("M")],
                    list(map(str, values)))
            self.eq("staged.D", self.progress("C"), [8*HAC])
            self.eq("staged.B", self.progress("B"), [HAC] if i == 30 else [])
        if self.actual != "ACCEPT":
            return
        if i < 34:
            for role, amount in re.findall(r"\b([ABMDZ])=([0-9.]+)", self.r["commit"]):
                self.money({"D": "C", "Z": "0"}.get(role, role), amount)
        if i == 33:
            name = "0d" + b"WTYUIA".hex()
            self.eq("inscription.height", int(self.after[name][44:54], 16), 900000)
            self.eq("inscription.count", int(self.after[name][54:56], 16), 1)
        if i >= 34:
            q = 10**(225 if i == 36 else 224)
            opening = {34: 7*q, 35: 0, 36: N*q-8*HAC}[i]
            self.money("A", 10, q, True)
            self.money("M", opening//q, q, True)
            self.money("A", {34: 7, 35: 0, 36: 9}[i], q)
            self.money("M", {34: 8*HAC//q, 35: 8*HAC//q+10, 36: N}[i], q)
            dust = opening + 10*q + 8*HAC - self.holds("A") - self.holds("M")
            self.eq("precision.loss", divmod(dust, q), ({34: 10, 35: 0, 36: 1}[i], 0))
        self.bills([0, 6] if i == 27 else [0]*(len(self.seq)-1))

    def gas(self):
        i = self.i
        if self.local:
            probe = re.findall(r"meter probe last (\d+), gross (\d+) credits (\d+) remaining (\d+) settled (\w+)", self.notes)
            self.eq("isolated", probe, [("0", "100", "120", "0", "true")] if i == 30 else
                    [("48", "100", "120", "47", "false"), ("47", "147", "120", "0", "true")])
            if i == 31:
                self.cause = "last charge exceeds remaining gross by one"
            return
        self.require({
            (2,): "deprecated after height 33,033", (3,): "17 requires tx type >= 2",
            (7,): "type 2 gas_max must be zero", (9,): "gas not initialized",
            (10, 12, 24, 26, 29): "gas has run out", (18,): "5595549999:238 is insufficient",
            (20,): "99:238 is insufficient", (22,): "999999:238 is insufficient",
        })
        self.eq("height", self.height, {1: 33033, 2: 33034, 3: 33033}.get(i, 810000))
        tx = self.seq[-1]
        tier = re.search(r"\bm=(\d+)", self.r["pre"])
        m = int(tier[1]) if tier else 8 if i == 32 else 0
        self.eq("raw.tier", tx["gas_tier"], m)
        n = min(m, 99)
        cap = 138*107**n//100**n if n and tx["kind"] == 3 else 0
        fee = raw_amount(tx["fee"])
        size = tx["length"]
        self.eq("wire.size", size, {5: 211, 12: 160, 13: 161, 14: 258, 15: 187, 16: 162,
                                    18: 256, 23: 216, 24: 216, 25: 221, 26: 221, 27: 259,
                                    28: 261, 29: 261}.get(i, 159))

        def quote(units):
            numerator = max(fee // 10**232, 50_000_000_000*size) * units
            return (numerator + size*10**6 - 1) // (size*10**6)

        progress = [str(Fraction(v, TICK)) for v in self.progress("A")]
        if i in (17, 18, 19, 20, 21, 22):
            amounts = {17: [1, 0, 5595550000, 5594550000], 18: [], 19: [100, 0, 11850000, 10850000],
                       20: [99], 21: [850000, 850000, 1000000, 0], 22: [849999, 849999, 999999]}
            self.eq("tentative.A.u238", progress, list(map(str, amounts[i])))
        if i in (23, 24, 25, 26):
            n = {23: 80, 24: 40, 25: 394, 26: 354}[i]
            assert f"charged gross [0, 0, 0, {n}]" in self.notes
            self.eq("remaining.gross", cap-n, {23: 67, 24: 107, 25: 13, 26: 26}[i])
        if self.actual != "ACCEPT":
            if i in (10, 12, 24, 26, 29):
                self.eq("stopped.short", cap < {10: 234, 12: 240, 24: 274, 26: 394, 29: 1188}[i], True)
                self.eq("prepayment.u238", progress[0], str(Fraction(self.holds("A", before=True), TICK)-quote(cap)))
            return
        if i == 4:
            self.money("A", 0)
            self.money("B", 1, 10**224)
            self.money("M", 8)
            self.eq("tiny.fee", fee, 10**224)
            return
        cost = {k: Fraction(v) for k, v in re.findall(r"([EGCULR])([\d.]+)", self.r["cost"])}
        used = int(cost.get("U", 0))
        self.bills([0, used] if i == 32 else [used])
        self.eq("escrow", quote(cap), int(cost.get("E", 0)))
        self.eq("settlement", quote(used), int(cost["C"]))
        self.eq("refund", quote(cap)-quote(used), int(cost.get("R", 0)))
        self.eq("total.fees", str(Fraction(sum(raw_amount(t["fee"]) for t in self.seq[1:]), TICK)),
                str(cost["G"] + cost.get("L", 0)))
        self.moved("M", cost["G"] + (1 if i == 1 else 8)*10**10, TICK)
        transfer = {1: 100, 5: 100, 8: 100, 17: 1, 19: 100, 23: 100, 25: 100, 27: -4600}.get(i, 0)
        self.moved("B", transfer, TICK)
        self.moved("A", -transfer-cost["G"]-cost.get("L", 0)-cost["C"], TICK)
        count = {5: 5, 6: 1, 11: 1, 13: 1, 14: -1, 15: 5, 16: 1, 21: 1, 28: -2, 32: 5}.get(i, 0)
        self.moved("A", -count, 1, 1025)
        self.moved("B", count, 1, 1025)
        if i in (23, 25):
            self.ast_events([("0", 2, "0302" if i == 23 else "0202")])
        if i == 27:
            self.eq("B.payments", self.progress("B"), [v*ZHU for v in reversed(range(46))])

    def totals(self, key, widths):
        delta = {bytes.fromhex(k): (bytes.fromhex(old) if old else None, bytes.fromhex(new) if new else None)
                 for k, old, new in self.step["changes"]}
        return accounting.difference(delta, key, widths)

    def pay(self):
        i = self.i
        self.require({
            (2,): "signature verification", (4,): "ptr index 2 out of range",
            (6, 7, 9, 10): "balance 0:0 is insufficient", (13,): "0:0 is lower than floor 6",
            (14,): "6:248 is lower than floor 7", (15,): "floor is empty",
            (16,): "floor hacash.*negative", (17,): "asset serial 7 is duplicated",
            (18,): "all GUARD", (20,): "insufficient, at least 3:248", (22, 25): "not positive",
            (24,): "non-privkey address cannot transfer HAC to self", (27,): "satoshi 4 is insufficient",
            (29,): "cannot transfer to self", (30,): "satoshi sub amount cannot be empty",
            (31, 33): "2100000000000001 exceeds max 2100000000000000",
            (35,): "9999999999999999999999999:223 size exceeds", (36,): "2000000000000000000000001:224 size exceeds",
            (37,): "computing size overflow", (38,): "10000000000000000000000000:223 size exceeds",
            (41,): f"{N+1}:224 size exceeds", (45,): "0:0 is lower than floor 1",
            (46,): "cannot transfer to system address", (49,): "balance 1:248 is insufficient",
        })
        self.eq("height", self.height, 199999 if i in (19, 21, 25) else 200000 if i in (20, 22)
                else 810002 if i == 10 else 810001)
        # PAY M/A/B/C correspond to fixture addresses A/B/C/payment-C.
        people = "ABCZ"
        cap = 21_000_000*10**8
        if i in (1, 2, 3, 4, 19, 20, 21, 22, 29):
            roles = "ABC" if i <= 2 else "AC" if i == 3 else "A" if i in (21, 22) else "AB"
            self.eq("address.table", self.seq[1]["addresses"], [ROLES[x] for x in roles])
        if i in (1, 3, 4, 5, 6, 7, 8, 9, 10, 12, 13, 14, 15, 16, 17, 19, 20, 23, 30, 45, 48, 49):
            trace = {
                1: ([4, 2, 7, 6], [4, 0], [4, 8, 3]), 3: ([4, 2, 1], [], [3, 5]),
                4: ([3], [2], []), 5: ([5, 1, 0], [0], [4]), 6: ([], [], []),
                7: ([5, 0], [1], [5]), 8: ([], [1, 0], [8, 1, 0]), 9: ([], [1, 0], [8, 0]),
                10: ([], [], [0]), 12: ([3, 1, 0], [6], [2]), 13: ([], [], []),
                19: ([3, 2], [0], []), 20: ([], [], []), 23: ([1, 0], [], [4]),
                30: ([1], [1], []), 45: ([], [2], []), 48: ([1, 0, 1, 0], [0], [1, 0]),
                49: ([1], [0], []),
            }.get(i, ([3], [6], []))
            for a, expected in zip(people, trace):
                self.eq(a+".staged", [str(Fraction(v, HAC)) for v in self.progress(a)], list(map(str, expected)))
        if i == 27:
            self.eq("staged.HAC", self.progress("C")[-1], 6*HAC)
            self.eq("staged.SAT", self.progress("B", "SAT")[-1], 4)
        if i in (31, 32, 33):
            amount = int(self.seq[1]["actions"][0][-16:], 16)
            self.eq("sat.amount", amount, {31: cap+1, 32: cap, 33: 1}[i])
            if i == 33:
                self.eq("dest.full", self.holds("C", "SAT", True), cap)
                self.eq("source.tried", self.progress("B", "SAT"), [0])
        if 34 <= i <= 41:
            exp = {35: 223, 37: 209, 38: 223, 39: 223}.get(i, 224)
            quantity = 10**25 if i in (38, 39) else 1
            self.eq("mantissa", raw_amount(self.seq[1]["actions"][0][88:]), quantity*10**exp)
            self.eq("exponent", int(self.seq[1]["actions"][0][88:90], 16), exp)
            if i in (40, 41):
                self.money("C", N-1, 10**224, True)
                self.eq("first.credit", self.progress("C"), [N*10**224])
            if i in (35, 36, 37, 38, 41):
                staged = {35: [], 36: [1], 37: [], 38: [10**24], 41: [1, 2]}[i]
                self.eq("source.staged", self.progress("B"), [HAC-q*10**224 for q in staged])
        if i in (46, 47):
            p = "00"*17+f"{2**32+i-48:08x}"
            self.eq("endpoint", self.seq[1]["actions"][0][46:88], p)
            self.money(p, int(i == 47))
        if i in (48, 49):
            self.eq("sample", [raw_amount(action[46:])//HAC if j != 2 else raw_amount(action[88:])//HAC
                               for j, action in enumerate(self.seq[1]["actions"][:3])],
                    [1, 1, 1] if i == 48 else [1, 2, 2])
        if self.actual != "ACCEPT":
            return
        self.bills([0]*(len(self.seq)-1))
        if i <= 25:
            amounts = {1: [6, 0, 3], 3: [1, 0, 5], 5: [0, 0, 4], 8: [0, 0, 0, 7],
                       11: [0, 1, 0, 0], 12: [0, 6, 2], 19: [2, 0], 21: [0], 23: [0, 0, 4]}
            for a, n in zip(people, amounts[i]):
                self.money(a, n)
        if i in (26, 28, 32, 44, 50):
            amounts = {26: [(1, 1), (0, 0), (6, 9)], 28: [(0, 0), (0, 31), (2, 0), (0, 32)],
                       32: [(0, 0), (0, 0), (0, cap)], 44: [(0, 0), (2, 2)],
                       50: [(0, 0), (1, 0), (7, cap)]}
            for a, (cash, sat) in zip(people, amounts[i]):
                self.money(a, cash)
                self.eq(a+".sat", self.holds(a, "SAT"), sat)
            if i == 50:
                self.eq("sample.sat", self.holds("B", "SAT", True), cap)
        if i in (34, 39, 40):
            self.money("A", 0)
            self.money("B", 0 if i == 39 else 10**24-1, 10**224)
            self.money("C", {34: 1, 39: 2*10**24, 40: N}[i], 10**224)
        if i in (42, 43, 44):
            burned = 3*HAC if i == 44 else 12*10**237
            self.eq("sink.HAC", self.holds("0"), 0)
            self.eq("sink.SAT", self.holds("0", "SAT"), 0)
            self.eq("sink.total", self.totals(accounting.RECON, (0,)*4)[2], burned)
            self.eq("sink.stats", self.totals(accounting.BASE, accounting.BASE_WIDTH)[8:10],
                    {42: [0, 0], 43: [1, 0], 44: [3*10**10, 7]}[i])
            self.moved("B", -burned//10**237, 10**237)
        if i in (47, 48):
            self.money("A", 0)
            self.money("B", 1 if i == 47 else 0)
            if i == 48:
                self.money("C", 0)

    def tex_bundle(self, raw):
        parties = {ROLES[k]: v for k, v in zip("ABCX", "MABC")}
        r = accounting.Reader(raw)
        kind = r.number(2)
        assert kind in (22, 23)
        n = 1 if kind == 22 else r.number(2)
        address = r.take(21).hex()
        count = r.number(1)
        cells = []
        for _ in range(count):
            k = r.number(1)
            who = ""
            if k >= 29:
                if r.b[r.p] >= 20:
                    ptr = r.number(1)-20
                    who = "@" + (str(ptr) if ptr else "")
                else:
                    who = parties[r.take(21).hex()]
            if k in (5, 33, 34):
                names = [r.take(6) for _ in range(r.number(1))]
                seq = [sum(b"WTYUIAHXVMEKBSZN".index(v) << (4*j) for j, v in enumerate(name)) for name in names]
                if self.i in (32, 33):
                    assert seq == list(range(seq[0], seq[-1]+1))
                    value = f"d{seq[0]}" + (f"…d{seq[-1]}" if len(seq) > 1 else "")
                else:
                    value = "".join(" abcd"[v] for v in seq)
                symbol, amount = "D", "{"+value+"}"
            elif k in (7, 8, 20, 21, 22, 35, 36):
                symbol, amount = {1025: "X", 1026: "Y"}[r.folded()], str(r.folded())
            elif k in (23, 24, 25):
                symbol, amount = ("c", str(r.number(4))) if k == 25 else ("h", str(r.number(5)))
            else:
                symbol = ("Z" if k in (1, 2, 11, 12, 13, 29, 30) else
                          "S" if k in (3, 4, 14, 15, 16, 31, 32) else "P" if 26 <= k <= 28 else "D")
                amount = str(r.number(3) if k == 6 else r.folded())
            if k <= 8:
                cells.append(("−" if k % 2 else "+") + symbol + amount)
            elif k >= 29:
                cells.append((">" if k % 2 else "<") + who + " " + symbol + amount)
            else:
                cells.append(symbol+"≤≥="[(k-11)%3]+amount)
        signer = "00" + new("ripemd160", sha256(r.take(33)).digest()).hexdigest()
        assert signer == address
        r.take(64)
        r.finished()
        inside = ",".join(cells) if count != 8 else "8*"+cells[0]
        if count == 8:
            assert len(set(cells)) == 1
        return parties[address]+(f"×{n}" if kind == 23 else "")+"["+inside+"]", n, count

    def titles(self, a, numbers):
        owner = ROLES[a]
        expected = b"".join(bytes(b"WTYUIAHXVMEKBSZN"[(v >> (4*j)) & 15] for j in range(6))
                            for v in numbers)
        actual = bytes.fromhex(self.after.get("10"+owner, "00000000"))
        assert actual == len(expected).to_bytes(4, "big")+expected
        for j in range(0, len(expected), 6):
            assert self.after["0d"+expected[j:j+6].hex()][2:44] == owner
        self.eq(a+".titles", self.holds(a, "HACD"), len(numbers))

    def tex(self):
        i = self.i
        self.require({
            (2,): "one contiguous", (3, 9, 34): "coin settlement", (4, 25, 29): "diamond TWWWWW does not belong",
            (5,): "balance 9:240 is insufficient", (7,): "0:0 is insufficient",
            (10, 40): "condition zhu", (12,): "condition chain id", (14,): "asset <1025> does not exist",
            (15, 31): "asset <1025> settlement", (17,): "quantity cannot exceed 20",
            (19,): "direct get source", (20,): "direct pay target", (21,): "authorizer itself",
            (26,): "projected dia", (28,): "diamond YWWWWW does not belong", (30,): "already recorded",
            (32,): "number.*200|num cannot exceed 200", (35,): "10200 exceeds per-tx cap 10000",
            (36,): "get total cannot exceed 10000", (37,): "not enabled at height 800000",
            (39,): r"named diamond cell cannot repeat \(times 2\)", (42,): "1026 > 1024",
            (43,): "201 > 200", (44,): "gas has run out",
        })
        self.eq("height", self.height, 800000 if i == 37 else 802500)
        acts = [bytes.fromhex(x) for tx in self.seq[1:] for x in tx["actions"]]
        if i == 39:
            assert self.wire[163:167].hex() == "00170002"
            acts = [self.wire[163:-101]]
        bundles = [self.tex_bundle(act) for act in acts if act[:2] in (b"\x00\x16", b"\x00\x17")]
        requested = re.findall(r"[MABC](?:×\d+)?\[[^\]]+\]", self.r["sequence"])
        self.eq("cells", [v[0] for v in bundles], requested)
        if i in (41, 42, 43):
            self.eq("expanded", sum(x[1] for x in bundles), {41: 129, 42: 130, 43: 201}[i])
            self.eq("repeat.cells", sum(n*k for _, n, k in bundles if n > 1), {41: 1024, 42: 1026, 43: 200}[i])
        if i in (34, 35, 36):
            self.eq("requested.count", 200*bundles[0][1]+(i == 36), {34: 10000, 35: 10200, 36: 10001}[i])
        if i in (1, 3, 5, 6, 7, 10, 12, 38, 40):
            values = {1: [7, 0], 3: [4], 5: [0], 6: [7, 2], 7: [], 10: [], 12: [1], 38: [2, 1, 0], 40: [1]}
            self.eq("A.staged", [str(Fraction(v, ZHU)) for v in self.progress("B")], list(map(str, values[i])))
        if i in (16, 17):
            self.eq("opening.count", self.holds("B", 1025, True)+sum(self.holds("B", a, True)
                    for a in range(1027, 1046)), 20)
        if i in (32, 33):
            self.eq("opening.names", self.holds("B", "HACD", True), 201 if i == 32 else 400)
        if self.actual != "ACCEPT":
            return
        gross = int(re.fullmatch(r"BASE\((\d+)\)", self.r["cost"])[1])
        self.bills([gross])
        tx = self.seq[1]
        size = tx["length"]
        numerator = max(raw_amount(tx["fee"])//10**232, size*50_000_000_000)
        burn = (numerator*gross+size*10**6-1)//(size*10**6)
        a, b, c = {1: (0, 0, 7), 6: (2, -7, 5), 11: (3, 0, 0), 38: (-3, 0, 0)}.get(i, (0, 0, 0))
        for role, quantity in zip("BCX", (a, b, c)):
            self.moved(role, quantity)
        self.moved("A", -(a+b+c)*100-10**8-burn, TICK)
        if i == 8:
            self.eq("SAT.staged", self.progress("B", "SAT"), [4, 0, 4, 0])
        if i == 13:
            self.eq("X", self.holds("B", 1025), 0)
        if i == 16:
            for role, x, y in (("B", 0, 1), ("C", 1, 0)):
                self.eq(role+".XY", [self.holds(role, a) for a in (1025, 1026)], [x, y])
            self.eq("untouched", [self.holds("B", a) for a in range(1027, 1046)], [1]*19)
        if i == 18:
            self.eq("A.X", self.progress("B", 1025), [3, 1])
            self.moved("A", -1, 1, 1025)
        if i in (22, 23, 24, 27, 33):
            transfers = {22: ([4], [], [], [1, 2, 3]), 23: ([], [], [], [1, 2, 3, 4]),
                         24: ([], [1, 2], [], []), 27: ([], [], [1], []), 33: ([], [], range(1, 401), [])}
            for a, names in zip("ABCX", transfers[i]):
                self.titles(a, names)

    def era(self):
        i = self.i
        self.require({
            (2,): "deprecated after height 33,033", (4, 31, 38): "signature verification",
            (5,): "1:246 is insufficient", (6,): "already exists in height 33033",
            (9, 14): "fee size cannot exceed 6", (12,): "gas has run out",
            (13,): "already exists in height 199999", (16,): "signer count 2",
            (17, 18, 19, 28): r"InstDisabled\(222\)", (27,): "TexCellRepeat not enabled",
            (30,): "cell condition check", (33, 34): "23.*not allowed from AST",
            (35,): "1:248 is insufficient, at least 1001:245", (37,): "must be 5:248 but got 8:248",
            (40,): "asset serial overflow", (42,): "0:0 is insufficient, at least 1001:245",
            (43,): "channel is not open", (44,): "HISXVZ inscription cooldown",
            (47,): "cost expected.*75.*got.*7", (48,): "425:246 is insufficient, at least 43:247",
            (50,): "VMYIZI inscription cooldown", (51,): "already exists in height 1600000",
            (52,): "cost expected.*105.*got.*75",
        })
        h = 1_600_000
        height = {
            (1, 5, 6): 33033, (2, 3, 4): 33034, (7, 11): 199999, (8, 12, 13): 200000,
            (9, 10, 14): 200001, (15, 16, 26): 799999, (17, 27, 33): 800000,
            (19,): 801250, (18, 23, 24, 25, 28, 29): 802499,
            (20, 21, 22, 30, 31, 32, 34): 802500, (35, 36, 40, 44, 45): h-1,
            (37, 38, 39, 41, 42, 43, 46, 47, 48, 49): h, (50,): h+199, (51, 52, 53, 54): h+200,
        }
        self.eq("era", self.height, next(v for keys, v in height.items() if i in keys))
        tx = self.seq[1]
        self.eq("miner", self.seq[0]["main"], ROLES["M" if i < 35 else "A"])
        if i <= 6:
            kinds = {1: [1, 2], 2: [2, 1], 3: [2], 4: [2], 5: [1], 6: [1, 1]}
            self.eq("kinds", [t["kind"] for t in self.seq[1:]], kinds[i])
            if len(kinds[i]) == 2:
                self.eq("same.id", self.seq[1]["id"] == self.seq[2]["id"], i == 6)
                self.eq("same.version", self.seq[1]["leaf"] == self.seq[2]["leaf"], False)
            if i in (2, 6):
                self.eq("prior.delivery", self.progress("C"), [HAC])
                self.eq("prior.fee", self.progress("A"), [HAC//100, 0])
            if i in (1, 3):
                self.bills([0]*len(kinds[i]))
                for a, v in zip("ABCM", [0, 0, 2, "1.02" if i == 1 else "2.02"]):
                    self.money(a, v)
            return
        if i <= 34:
            used = 0
            local = re.search(r"observed C/R/S/J=\[([\d, ]+)\]", self.notes)
            if local:
                amounts = list(map(int, local[1].split(", ")))
                quote = re.search(r"U=([\d+=]+)", self.r["cost"])
                used = int(quote[1].split("=")[-1]) if quote else 0
                self.eq("local.used", sum(amounts), used)
            else:
                assert i in (16, 27, 33, 34)
            if i <= 14:
                fee = (2**32+1)*10**234 if i in (7, 8, 9, 14) else 10**244
                self.eq("fee", raw_amount(tx["fee"]), fee)
                self.eq("tier", tx["gas_tier"], 1 if i in (11, 12) else 4)
                if i in (13, 14):
                    self.eq("marker.previous", self.marker(tx, True), 199999 if i == 13 else 200000)
            if i in (26, 27, 28, 29, 30, 31, 32):
                expiry = 802500 if i in (31, 32) else 802499
                repeat = 1 if i in (28, 29) else 2
                self.eq("exchange.expiry", self.tex_bundle(bytes.fromhex(tx["actions"][1]))[0],
                        "A"+("×2" if repeat == 2 else "")+f"[h≤{expiry},>@ Z1]")
            if self.actual != "ACCEPT":
                return
            self.bills([used])
            refund = re.search(r"refund ([0-9.]+)", self.r["cost"])[1]
            cap = {1: 147, 4: 180, 15: 380}[tx["gas_tier"]]
            self.eq("refund.zhu", (cap-used)*500, int(Fraction(refund)*10**8))
            for a, amount in re.findall(r"\b([ABCDM])=([0-9.]+(?:[+−]W)?(?:−0\.\d+)?)", self.r["commit"]):
                pieces = re.findall(r"([+−]?)(W|[\d.]+)", amount)
                wide = Fraction(2**32+1, 10**14)
                value = sum((wide if v == "W" else Fraction(v))*(-1 if sign=="−" else 1) for sign, v in pieces)
                self.money(a, value)
            if i in (7, 11):
                self.ast_events([("0.0", 2, "0203"), ("0", 2, "0201")])
            elif i in (8, 10):
                self.ast_events([("0", 2, "0202")])
            elif i in (15, 25):
                self.ast_events([("0.0", 2, "0203"), ("0", 2, "0301")])
            elif 20 <= i <= 23:
                self.ast_events([("0.1", 2, "0203"), ("0", 2, "0302")])
            elif i == 24:
                self.ast_events([("0", 2, "0304")])
            return
        if i <= 43:
            self.era_issue()
        else:
            self.era_inscribe()

    def era_issue(self):
        i = self.i
        serial = 1101 if i <= 39 else 835593
        price = 8 if i in (35, 36, 37) else 5
        raw = accounting.Reader(bytes.fromhex(self.seq[1]["actions"][0]))
        self.eq("issuance", (raw.number(2), raw.folded(), raw.folded(), raw.number(1)), (16, serial, 100, 2))
        self.eq("issuer", raw.take(21).hex(), ROLES["A"])
        self.eq("metadata", raw.take(9).hex(), b"\x02TK\x05Token".hex())
        self.eq("issue.HAC", raw.amount(), price*HAC)
        raw.finished()
        self.eq("eligible", 1025 <= serial <= 1025+self.height-765432, i != 40)
        k = "0c" + "01"*16
        old = self.before[k]
        self.eq("K.opened", int(old[10:20], 16), 1590000)
        self.eq("K.initial", old[:2], "02" if i == 43 else "00")
        if i not in (37, 40):
            self.eq("D.staged", self.progress("D", serial), [40])
        if self.actual != "ACCEPT":
            return
        self.bills([0])
        earned = 1000+int(self.height >= 1_600_000)
        self.money("A", Fraction(earned, 10000))
        self.money("B", Fraction(earned, 1000))
        self.eq("issued.atoms", [self.holds(a, serial) for a in "AD"], [60, 40])
        encoded = "244d" if serial == 1101 else "4cc009"
        self.eq("record", self.after["11"+encoded], encoded+"206402"+ROLES["A"]+b"\x02TK\x05Token".hex())
        closed = self.after[k]
        self.eq("K.close", (closed[:2], closed[2:20], int(closed[20:30], 16)), ("02", old[2:20], self.height))
        expected = [0]*19
        expected[2:4] = [-1, -2*10**10]
        expected[5:8] = [(earned-1000)*2*10**7, 1, price*10**10]
        expected[17:] = [1, 2*10**10]
        self.eq("mint.delta", self.totals(accounting.MINT, accounting.MINT_WIDTH), expected)

    def era_inscribe(self):
        i = self.i
        high = i not in (46, 54)
        prior = i >= 50
        opening = self.before[accounting.MINT.hex()]
        values = accounting.difference({accounting.MINT: (None, bytes.fromhex(opening))},
                                       accounting.MINT, accounting.MINT_WIDTH)
        paid = (1240 if high else 1180)+(75 if high else 70)*prior
        self.eq("history", [values[v] for v in (0, 1, 8, 9, 10, 15)],
                [40001, (1000107 if high else 1000098)*10**9, 79+prior, paid*10**8, 79+2*prior, 2])
        quote = (50 if prior else 20)*10 + 50*(10+int(high))
        expected = quote//10
        price = {46: 70, 47: 70, 50: 105, 53: 105, 54: 105}.get(i, 75)
        self.eq("quote.cent", expected, (105 if high else 100) if prior else 75 if high else 70)
        raw = self.seq[1]["actions"][0]
        self.eq("push.names", raw[:30], "002002"+b"VMYIZIHISXVZ".hex())
        self.eq("push.cent", raw_amount(raw[30:-6]), price*10**246)
        if i == 51:
            self.eq("marker.previous", self.marker(self.seq[1], True), 1600000)
        for name, count in (("VMYIZI", 39), ("HISXVZ", 40)):
            key = "0d"+name.encode().hex()
            age = 201 if count == 39 or i == 45 else 200
            height = 1600000-(0 if prior else age)
            items = [str(j).encode() for j in range(count)]+[b"n"]*prior
            owner = bytes.fromhex("01"+ROLES["A"])

            def make(h, contents):
                data = b"".join(bytes([1, len(v)])+v for v in contents)
                return (owner+h.to_bytes(5, "big")+bytes([len(contents)])+data).hex()

            assert self.before[key] == make(height, items)
            success = self.actual == "ACCEPT"
            assert self.after[key] == make(self.height, items+[b"n"]) if success else self.after[key] == self.before[key]
            self.eq(name+".count", int(self.after[key][54:56], 16), count+prior+success)
            for prefix in ("0f", "10"):
                aux = prefix + (key[2:] if prefix == "0f" else ROLES["A"])
                assert self.after[aux] == self.before[aux]
        if self.actual != "ACCEPT":
            if i == 48:
                self.eq("pre_fee", self.progress("A")[-1], 425*10**246)
            return
        self.money("A", re.search(r"A=([\d.]+)", self.r["commit"])[1])
        expected = [0]*19
        expected[8:11] = [1, price*10**8, 2]
        self.eq("mint.delta", self.totals(accounting.MINT, accounting.MINT_WIDTH), expected)

    def tx(self):
        i = self.i
        self.require({
            (2, 35, 67): "signature verification", (5,): "merkle root", (7,): "timestamp 1900000001 is in",
            (8,): "prelude transaction cannot appear at index 2", (10,): "deprecated after height 33,033",
            (11,): "1042 requires tx type >= 2", (13,): "fee size cannot exceed 6", (15,): "gas_max must be zero",
            (16,): "ano_mark must be zero", (18,): "ptr index 235", (19,): "ptr index 1",
            (21,): "fee address version", (22,): "main address.*system address", (23,): "version 2 invalid",
            (25, 36): "length 3 != deterministic signer count 2", (26,): "undeclared Type3 signer",
            (27,): "duplicate public key", (29, 40): "overlap", (30,): "duplicated", (31,): "must be PRIVAKEY",
            (32,): "system address", (33,): "RequiredSigners cannot be empty", (39,): "length 1 != deterministic signer count 2",
            (42,): "size 16447 exceeds max 16384", (43,): "deterministic signer count 200",
            (44,): "signer count 201 exceeds maximum 200", (46,): "size 16385 exceeds max 16384",
            (47,): "1044 must be unique", (48, 59): "all GUARD", (49,): "action 25 requires tx type >= 3",
            (50,): "1044.*not allowed from AST", (51,): "1793.*not allowed from TOP", (52,): "4 must be the only top",
            (53,): "41 can only combine with guard", (54,): "one contiguous", (56,): "201 > 200",
            (58,): "depth 7 exceeded max 6", (62,): "chains 1 but on chain 0", (64,): "900001 cannot exceed right height 900000",
            (65,): "already exists in height 900000", (66,): "already exists in height 899999",
            (70,): "already exists in height 63449", (71,): "already exists in height 63447",
            (72,): "already exists in height 63448", (74,): "balance 9999:240 is insufficient",
        })
        self.eq("height", self.height, {9: 33033, 10: 33034, 11: 33033, 12: 200000, 13: 200001, 14: 200001,
                                        69: 63449, 70: 63449, 71: 63448, 72: 63449}.get(i, 900000))
        body = self.wire[131:]
        if i in (5, 7, 8, 23, 33, 42, 46):
            if i == 5:
                cb = sha3_256(self.wire[89:131]).digest()
                assert body[27:30].hex() == "f40102"
                fee_leaves = [sha3_256(body[:27]+bytes.fromhex("f401")+bytes([f])+body[30:58]).digest()
                              for f in (1, 2)]
                self.eq("merkle.version", [sha3_256(cb+x).digest() == self.wire[43:75] for x in fee_leaves], [True, False])
            if i == 7:
                self.eq("tx.timestamp", int.from_bytes(body[1:6], "big"), 1900000001)
            if i == 8:
                self.eq("types", [self.wire[89], body[0], body[159]], [0, 2, 0])
            if i == 23:
                self.eq("list.tag", (body[6], body[7], body[28]), (22, 0, 2))
            if i == 33:
                self.eq("empty", body[32:36].hex(), "04140000")
            if i == 42:
                self.eq("bytes", len(body), 159+4+138*(21+97))
                self.eq("E.count", int.from_bytes(body[34:36], "big"), 138)
            if i == 46:
                self.eq("bytes", len(body), 16385)
                self.eq("blob.bytes", int.from_bytes(body[34:36], "big"), 16222)
            return
        tx = self.seq[1]
        if i in (1, 2, 9):
            self.eq("fee.zhu", raw_amount(tx["fee"])//ZHU, 20000)
            self.eq("prior.marker", self.marker(tx, True), 0)
        if i in (3, 4, 65, 76):
            other = self.seq[2]
            self.eq("id.equal", tx["id"] == other["id"], i == 65)
            self.eq("leaf.equal", tx["leaf"] == other["leaf"], False)
            if i == 3:
                self.eq("recipient.forms", (tx["actions"][0][4:46], other["actions"][0][4:6]), (ROLES["C"], "15"))
            if i == 4:
                self.eq("tiers", [tx["gas_tier"], other["gas_tier"]], [99, 100])
            if i == 65:
                self.compare_fees(tx, other, True)
            if i == 76:
                self.eq("reverse", tx["actions"], list(reversed(other["actions"])))
        if i == 6:
            self.eq("tx.timestamp", tx["time"], 1900000000)
        if 12 <= i <= 14:
            self.eq("fee.width", len(tx["fee"])//2, 6 if i == 14 else 7)
            self.eq("fee.u238", raw_amount(tx["fee"])//TICK, 2**32-int(i == 14))
        if i in (15, 16):
            self.eq("tail", tx["tail"], "0100" if i == 15 else "0001")
        if i in (17, 18):
            self.eq("table", len(tx["addresses"]), 235)
            self.eq("ptr", int(tx["actions"][0][4:6], 16)-20, 217+i)
        if i in (19, 20, 22, 28, 29, 30):
            roles = {19: "A", 20: "ABB", 22: "0", 28: "AB", 29: "AB", 30: "AW"}[i]
            self.eq("table", tx["addresses"], [ROLES[r] for r in roles])
        if i in (21, 31):
            self.eq("version", tx["addresses"][int(i == 31)][:2], "01" if i == 21 else "05")
        if 24 <= i <= 40 and i != 33:
            order = {24: "WBA", 25: "WBA", 26: "AW", 27: "AA", 28: "AB", 29: "AB", 30: "AW",
                     31: "A", 32: "A", 34: "CAB", 35: "AB", 36: "ABC", 37: "ABC", 38: "BA", 39: "A", 40: "AB"}
            self.eq("outer", tx["supplied"], [ROLES[a] for a in order[i]])
            if tx["required"] is not None:
                self.eq("required", sorted(tx["required"]), sorted(ROLES[a] for a in ("ABC" if i == 34 else "AB")))
        if i in (34, 35, 36, 37):
            key, = [k for k in self.before if k.startswith("0c")]
            success = i in (34, 37)
            self.eq("d.state", self.after[key][:2], "02" if success else "00")
            if success:
                self.eq("d.closed", int(self.after[key][20:30], 16), 900000)
                self.eq("d.supply", self.totals(accounting.MINT, accounting.MINT_WIDTH)[2:4], [-1, -5*10**10])
        if i in (41, 43, 44):
            extras = {41: 137, 43: 199, 44: 200}[i]
            signed = 1+extras if i == 41 else 1
            self.eq("signers", (len(set(tx["required"])), len(tx["supplied"])), (1+extras, signed))
            self.eq("bytes", tx["length"], 159+4+21*extras+97*(signed-1))
        if i == 45:
            self.eq("bytes", tx["length"], 16384)
            assert tx["actions"][0] == "04023f5d"+"00"*16221
        if i in (47, 48, 49, 50, 51, 52, 53, 54):
            expected = {47: [1044, 1044, 1], 48: [1044, 1042], 49: [25], 50: [25], 51: [1, 1793],
                        52: [1042, 4], 53: [41, 25], 54: [22, 1042, 22]}
            self.eq("top", [int(a[:4], 16) for a in tx["actions"]], expected[i])
        if i in (55, 56):
            self.eq("payments", len(tx["actions"]), 145+i)
            assert len(set(tx["actions"])) == 1
        if i in (57, 58):
            self.eq("depth", tx["actions"][0].count("0019010101"), i-51)
        if i in (66, 67, 68):
            previous = self.frames[0][0][1]
            self.eq("index", self.marker(tx, True), 0 if i == 68 else 899999)
            if i == 68:
                self.eq("same.body", tx["raw"] == previous["raw"], True)
            else:
                self.compare_fees(previous, tx, i == 66)
        if 69 <= i <= 72:
            original = "f22deb27dd2893397c2bc203ddc9bc9034e455fe630d8ee310e8b5ecc6dc5628"
            self.eq("exception.id", tx["id"] == original, i != 72)
            self.eq("original.marker", self.marker(tx, True), 63447 if i == 71 else 63448)
            writes = [int(x[2], 16) for x in self.trace if x[:2] == ["write", "0a"+tx["id"]]]
            self.eq("exception.writes", writes, [63449] if i in (69, 70) else [])
            if i == 69:
                self.moved("000a1dc92ba8452c7c7bf3d3aed66783226e213332", 221176776)
                self.moved("00f1d51d569f16508aebd61ea2f078452a6b37aaee", 225000000)
                self.moved("0070b611414ff374eec4e06c5e351f2920bd8288b3", -446191776)
        if i in (73, 74):
            self.eq("fee.funds", self.progress("A"), [10000*ZHU, 0] if i == 73 else [9999*ZHU])
        if self.actual != "ACCEPT":
            return
        paid = {38: 40, 57: 240, 63: 80}.get(i, 0)
        self.bills([paid]*(len(self.seq)-1))
        if i == 69:
            return
        fee = (2**32-int(i == 14))*TICK if i in (12, 14) else 10000*ZHU*(2 if i in (1, 9) else len(self.seq)-1)
        changes = {1: (0, -1, 1), 3: (-2, 0, 2), 4: (-2, 0, 2), 17: (0, -1, 1), 20: (0, -3, 1),
                   24: (0, -1, 1), 28: (0, -1, 1), 34: (0, 1, 4), 37: (0, 1, 4),
                   55: (-200, 0, 200), 60: (0, 0, 0), 68: (0, -1, 1),
                   73: (Fraction(1, 10000), Fraction(-1, 10000), 0),
                   75: (0, 0, 1), 76: (-6, 2, 4), 77: (1, -1, 0)}
        payer, a, b = changes.get(i, (-1, 0, 1))
        self.moved("A", payer*10**8-Fraction(fee, ZHU)-500*paid)
        self.moved("B", a, HAC)
        self.moved("C", b, HAC)
        self.moved("W", 2 if i == 20 else 0, HAC)
        if i == 75:
            self.eq("size", (len(tx["actions"]), len(set(tx["supplied"]))), (2, 3))
            self.moved(tx["actions"][1][4:46], -1, HAC)
        if i == 77:
            self.eq("source.ptr", (len(tx["addresses"]), tx["actions"][0][4:6]), (2, "15"))
        if i in (38, 60, 63):
            self.ast_events([{38: ("0", 2, "0201"), 60: ("0", 2, "00"), 63: ("1", 2, "0202")}[i]])

    def compare_fees(self, prior, current, renewed):
        self.eq("same.id", prior["id"] == current["id"], True)
        self.eq("same.fee.leaf", prior["leaf"] == current["leaf"], False)
        self.eq("main.renewed", prior["outer"][0] != current["outer"][0], renewed)
        self.eq("partner.retained", prior["outer"][1] == current["outer"][1], True)

    def continuation(self):
        """Check the scope and result of extra probes without treating all as the named next step."""
        i, t = self.i, self.t
        if self.local:
            return "isolated case with signed healthy control"
        groups = {
            "AST": {"": (3, 6, 9, 14, 15, 16, 19, 20, 35, 42), "AA": (2, 24, 28, 32, 39), "AR": (18, 29)},
            "ERA": {"": (2, 13, 14, 17, 18, 19, 27, 33, 44, 47, 48, 50, 51), "AARAR": (36, 39, 41),
                    "R": (43,), "ARA": (45, 46, 49), "ARAR": (53,), "ARAA": (54,)},
            "GAS": {"R": (1,), "": (6, 8, 13, 14, 15, 16, 19, 21, 23, 25, 27, 28)},
            "PAY": {"AA": (1, 3, 8, 11, 23, 26, 32, 39, 47, 50), "AR": (5, 12, 19, 21, 42, 48),
                    "R": (14, 16, 29, 30, 31, 37, 40), "AAA": (28,), "AAAR": (44,)},
            "TEX": {"AA": (1, 2, 4, 6, 18, 23, 24, 25, 27, 29, 30, 33, 37, 40, 41, 42, 43),
                    "ARR": (8,), "AR": (11, 16, 26, 38), "AAR": (13,), "AAA": (22, 28),
                    "R": (34, 35), "RA": (36,)},
            "TX": {"AR": (75, 77), "ARR": (76,)},
        }
        extra = self.pattern[self.focal+1:]
        if t in groups:
            default = "" if t == "TX" and self.actual == "REJECT" else "A"
            expected = next((s for s, ids in groups[t].items() if i in ids), default)
            self.eq("controls", extra, expected)
        bound, direct = 0, 0
        for j in range(self.focal+1, len(self.blocks)):
            block = self.blocks[j]
            txs = self.frames[j][0]
            if len(txs) != 2 or not self.equalities(block, txs[1]):
                direct += 1
                continue
            bound += 1
        self.eq("extras", len(extra), bound+direct)
        if t == "AST":
            if i in (1, 4, 5, 8, 10, 11, 13, 15, 17, 19, 30, 33, 39):
                floor = 2 if i in (1, 4, 8, 33, 39) else 1
                self.eq("B.floor", self.holds("B") >= floor*HAC, i in (1, 4, 30, 33, 39))
            if i == 21:
                self.eq("B.SAT", self.holds("B", "SAT"), 4)
            if i in (3, 9, 38, 42):
                self.money("B", 0)
            if i in (6, 12, 14, 16, 20, 42):
                self.money("C", 0)
            if i in (2, 24, 32):
                leg = self.frames[-1][0][1]["actions"][0]
                self.eq("next.kind", leg[:4], "000d")
                self.eq("next.amount", raw_amount(leg[46:])//HAC, {2: 4, 24: 2, 32: 3}[i])
            if i in (18, 29):
                assert ("must succeed" if i == 18 else "already exists") in self.blocks[-1]["error"]
        if t == "GAS":
            if i in (14, 23, 25, 28):
                self.eq("remaining.X", self.holds("A", 1025), {14: 101, 23: 1, 25: 100, 28: 102}[i])
            if i in (8, 19, 21, 27):
                self.money("B" if i in (8, 27) else "A", {8: 100, 19: 10850000, 21: 0, 27: 0}[i], TICK)
            if i in (7, 9, 10, 17, 18, 24, 26, 29):
                self.eq("corrected.tier", self.frames[-1][0][1]["gas_tier"],
                        {7: 0, 9: 8, 10: 8, 17: 99, 18: 98, 24: 11, 26: 16, 29: 32}[i])
            if i == 22:
                self.eq("retry.fee", raw_amount(self.frames[-1][0][1]["fee"])//TICK, 999999)
        if t == "TX":
            if i in (20, 38, 73):
                self.money("B" if i != 73 else "A", {20: 97, 38: 100, 73: 0}[i])
            if i in (75, 76, 77):
                reason = {75: "overlap", 76: "already exists", 77: "out of range"}[i]
                assert reason in self.blocks[-1]["error"]
        if bound:
            return "signed balance bounds and controls" if direct else "signed balance bounds"
        return "signed controls" if direct else "primary history only"

    def equalities(self, block, tx):
        """Recognize a signed lower bound and the contrapositive one-zhu upper bound."""
        actions = tx["actions"]
        if tx["main"] != ROLES["W"] or not any(a.startswith("001a00190101010413") for a in actions):
            return False
        assert block["outcome"] == "ACCEPT"
        opening = dict(block["publication"].get("opening", ()))
        if not opening:
            assert self.id in ("PAY-048", "PAY-049")
            opening = self.after

        def floor(raw):
            assert raw.startswith("0413") and raw.endswith("00"*12)
            return raw[4:46], raw_amount(raw[46:-24])

        lower = None
        for action in actions[:-1]:
            if action.startswith("0413"):
                assert lower is None
                lower = floor(action)
                continue
            prefix = "001a0019010101"
            then = "00190101010412"+f'{block["height"]+1:010x}'+"00"*5+"0019000000"
            assert action.startswith(prefix) and action.endswith(then)
            address, upper = floor(action[len(prefix):-len(then)])
            assert upper >= ZHU and upper % ZHU == 0
            expected = upper-ZHU
            assert (lower is None and not expected) or lower == (address, expected)
            assert holding(opening, address) == holding(self.after, address) == expected
            self.eq("bound."+address, expected//ZHU, holding(self.after, address)//ZHU)
            lower = None
        assert lower is None and actions[-1] == "0001"+ROLES["W"]+"f00101"
        return True


def compare_groups(items):
    """Check fee replacement, era and historical exception invariants across independently selected candidates."""
    links = {k: [] for k in items}

    def relate(key, peer, relation, left=1, right=1):
        a, b = items[key].seq[left], items[peer].seq[right]
        same_id, same_leaf = a["id"] == b["id"], a["leaf"] == b["leaf"]
        if relation == "identical":
            assert a["raw"] == b["raw"], (key, peer)
        elif relation == "renewed":
            assert same_id and not same_leaf
            assert a["outer"][0] != b["outer"][0] and a["outer"][1:] == b["outer"][1:]
        elif relation == "retained":
            assert same_id and not same_leaf and a["outer"] == b["outer"]
        elif relation == "stale":
            assert same_id and same_leaf and a["outer"][0] != b["outer"][0] and a["outer"][1:] == b["outer"][1:]
        elif relation == "embedded":
            assert a["actions"][-1][-194:] == b["actions"][-1][-194:]
            assert not same_id and not same_leaf
        elif relation == "new_maker":
            assert a["actions"][-1][:-194] == b["actions"][-1][:-194]
            assert a["actions"][-1][-194:] != b["actions"][-1][-194:]
            assert not same_id and not same_leaf
        elif relation == "secondary":
            assert not same_id and not same_leaf and a["outer"][1] == b["outer"][1]
        elif relation == "omitted":
            assert same_id and same_leaf and a["outer"][:1] == b["outer"]
        else:
            raise AssertionError(relation)
        links[key].append(peer+"."+relation)
        links[peer].append(key+"."+relation)

    def group(t, first, *others):
        for j in others:
            relate(f"{t}-{first:03}", f"{t}-{j:03}", "identical")

    group("TX", 1, 66)
    group("TX", 2, 67)
    group("TX", 69, 70, 71)
    relate("TX-001", "TX-002", "stale")
    relate("TX-001", "TX-065", "renewed")
    relate("TX-002", "TX-065", "retained")
    for first, *others in [(1, 6), (2, 3), (7, 8, 9, 14), (10, 13), (11, 12), (15, 17, 20),
                           (18, 21), (19, 22), (26, 27, 30), (36, 37), (40, 41, 43),
                           (44, 45, 48, 51), (46, 47), (50, 53, 54)]:
        group("ERA", first, *others)
    for a, b in ((1, 5), (7, 10), (35, 36), (44, 49)):
        relate(f"ERA-{a:03}", f"ERA-{b:03}", "retained" if a == 1 else "renewed")
    relate("ERA-001", "ERA-004", "secondary")
    relate("ERA-015", "ERA-016", "omitted")
    for j in (28, 29, 31):
        relate("ERA-026", f"ERA-{j:03}", "embedded")
    relate("ERA-031", "ERA-032", "new_maker")
    relate("ERA-035", "ERA-038", "secondary")
    return links


def main(folder, output):
    folder = Path(folder)
    catalog = {k: v for k, v in by_id("catalog/cases").items() if k.split("-")[0] in TOPICS}
    witness = source(folder, "semantic_witnesses")
    observations = {}
    for line, record, raw in journal(witness, {"WITNESS."+k for k in catalog}):
        key = record["id"][8:]
        assert key not in observations and record["status"] == "MATCH"
        observations[key] = (line, sha256(raw).hexdigest(), record["notes"])
    results, items = {}, {}
    for stem in ("semantic_ledger", "semantic_sweeps"):
        path = source(folder, stem)
        for line, packet, raw in journal(path, catalog):
            key = packet["id"]
            assert key not in items
            row = catalog[key]
            wline, wdigest, notes = observations.pop(key)
            try:
                case = Case(row, packet, notes)
                getattr(case, case.t.lower())()
                extra = case.continuation()
                assert case.checks and (case.actual == "ACCEPT" or case.cause != "-")
            except Exception:
                print("ledger case failed", key, path.name, line, file=sys.stderr)
                raise
            items[key] = case
            txs = [] if case.local else case.seq[1:]
            index = "-" if case.local else str(case.focal)
            results[key] = dict(
                id=key, rule=row["rule"], basis=row["basis"], reach=row["reach"],
                row_sha256=sha256("\t".join(row.values()).encode()).hexdigest(),
                journal=path.name, line=line, record_sha256=sha256(raw).hexdigest(),
                witness=witness.name, witness_line=wline, witness_sha256=wdigest,
                scope=case.scope, expected=row["decision"], actual=case.actual,
                focal=index, cause=case.cause, controls=extra, history=",".join(case.hist) or "-",
                identities=",".join(t["id"] for t in txs) or "-",
                leaves=",".join(t["leaf"] for t in txs) or "-", checks=encode(case.checks))
    assert not observations and len(results) == len(catalog) == 337
    for key, peers in compare_groups(items).items():
        results[key]["paired"] = ",".join(peers) or "-"
    tsv(output, [results[k] for k in catalog])
    print(len(items), "rows", Counter((c.scope, c.actual) for c in items.values()))
    print(sum(bool(txs) for c in items.values() for txs, _ in c.frames), "reconstructed Merkle roots")
    print(sum(len(txs) for c in items.values() for txs, _ in c.frames), "transaction preimages including rewards")
    print(sum(sum(k.startswith("bound.") for k in c.checks) for c in items.values()), "signed exact balance pairs")


if __name__ == "__main__":
    main(*sys.argv[1:])
