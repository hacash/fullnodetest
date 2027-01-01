"""Audit asset continuations against frozen projections and signed branch bytes.

Run with JOURNALS OUT.tsv [ALTERNATE_SUPPLEMENT_FOLDER]. All additional
blocks, including a signed grant when it forms a separate block, get a row.
Only the selected representative histories are executed by this supplement.
"""
from collections import Counter
from hashlib import new, sha256
from pathlib import Path
import sys

from journals import asset, block, by_id, journal, source, tsv
from ledger_cases import HAC, ZHU, encode, holding
from ledger_next import state

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "assets"))
from expectations import MODELS, ROLES, expected_status, name, statuses, storage, storage_key, title

COUNTS = dict(CHN=1, ASSET=1, FRC=17, TTL=20, HLD=6, NET=17, RXP=30, RDM=13, RBT=12)
FIELDS = {
    "FRC": "A_tick B_tick channel",
    "HLD": "ids owner A_names B_names C_names content",
    "NET": "program B_q P_atoms decision",
    "RBT": "age decision physical_01 next_live",
    "TTL": "D_list C_list V_list A_d A_r result",
    "RDM": "profile decision",
}
PRIOR = "0042794d3800d85d3ea3ff9bac411c35748a340fb7"
K = "0c" + "01" * 16
ABORT = "ThrowAbort(652)"
EXISTS = "StorageKeyExists(560)"
NOT_FOUND = "StorageKeyNotFind(553)"
INACTIVE = "StorageNotActive(559)"


def choice(x):
    if x["A_d"] == "∅" or x["A_r"] != "∅":
        return 0
    if x["policy"] == "CLOSE":
        return 2 - int(x["A_d"])
    if x["policy"] == "LIVE":
        return 1 if "a" in x["C_list"] else 2
    return 1


def representatives(rows):
    """Select by frozen attributes alone in catalog order."""
    done, selected = set(), {}
    for k, row in rows.items():
        t = k.partition("-")[0]
        if t not in COUNTS:
            continue
        if t in ("CHN", "ASSET"):
            if k not in ("CHN-008", "ASSET-011"):
                continue
            x, shape = {}, (k,)
        elif t == "RXP":
            x, shape = {}, (row["next"].split()[-1],)
        else:
            x = MODELS[row["observe"].split(",")[0]]
            shape = tuple(x[f] for f in FIELDS[t].split())
            if t == "TTL":
                shape += (choice(x),)
        if (t, shape) not in done:
            done.add((t, shape))
            selected[k] = t, row, x
    assert Counter(t for t, _, _ in selected.values()) == COUNTS
    return selected


def be(n, width=1):
    return n.to_bytes(width, "big")


def coin(value):
    exponent = 0
    assert value > 0
    while value % 10 == 0:
        value //= 10
        exponent += 1
    width = (value.bit_length()+7)//8
    return be(exponent) + be(width) + be(value, width)


def program(code):
    return bytes.fromhex("002c00000000") + be(len(code), 2) + code


def small(n):
    return be(0x24 + n) if n <= 3 else be(0x20) + be(n)


def push(b):
    return be(0x22) + be(len(b)) + b


def pay(recipient, quantity):
    return be(1, 2) + bytes.fromhex(recipient) + coin(quantity)


def projected(state, address, h, keys):
    """Live and recovery periods after settling the frozen one-byte values."""
    view = []
    for i in range(1, keys+1):
        s = storage(state.get(storage_key(address, be(i))))
        if s is None:
            view.append(None)
            continue
        charged, live, recovery, (tag, data) = s
        assert tag == 2 and h >= charged and live % 21 == recovery % 21 == 0
        balance = live//21 - (h-charged)
        left = max(balance, 0), max(recovery//21 + min(0, balance), 0)
        view.append((*left, data) if sum(left) else None)
    return view


class Attempt:
    def __init__(self, t, row, x, replay, trial):
        self.t, self.row, self.x, self.replay = t, row, x, replay
        self.b, self.h, self.r = trial, trial["height"], ROLES[t]
        self.before, self.after = state(trial), state(trial, True)
        raw = bytes.fromhex(trial["wire"])
        self.rest = raw[131:]
        self.count = int.from_bytes(raw[75:79], "big") - 1
        self.checks = {}
        self.payers = []

    def signers(self, payer, acts, *, kind=3, second=None, lib=None, advance=0):
        """Compare the full unsigned payload, roles, signer set and gas byte.

        Signature validity comes from strict Rust admission. Recompute the
        referenced password addresses here from the recorded public keys.
        """
        addr = self.r.get(payer, payer)
        owners = {addr}
        if second:
            owners.add(self.r[second])
        prefix = (b"\x16" + bytes.fromhex(addr + self.r[lib])) if lib else bytes.fromhex(addr)
        tx = (be(kind) + be(1_899_999_901-advance, 5) + prefix + coin(10_000*ZHU) +
              be(len(acts), 2) + b"".join(acts) + be(len(owners), 2))
        assert self.rest.startswith(tx), (self.row["id"], self.rest[:len(tx)].hex(), tx.hex())
        self.rest = self.rest[len(tx):]
        while owners:
            pubkey = self.rest[:33]
            signer = "00" + new("ripemd160", sha256(pubkey).digest()).hexdigest()
            assert pubkey[0] in (2, 3) and signer in owners and len(self.rest) >= 99
            owners.remove(signer)
            self.rest = self.rest[97:]
        assert self.rest[:2] == bytes([99 if kind == 3 else 0, 0])
        self.rest = self.rest[2:]
        self.payers.append(payer)
        self.count -= 1

    def cash(self, role, n, unit=ZHU):
        assert holding(self.after, self.r[role]) == n*unit, (self.row["id"], role)
        self.checks[f"{role}.final@{len(str(unit))-1}"] = n

    def atoms(self, role, q, symbol=1025):
        assert holding(self.after, self.r[role], symbol) == q
        self.checks[f"{role}.atoms.{symbol}"] = q

    def result(self, route, refusal=None):
        assert self.count == 0 and not self.rest, (self.row["id"], self.count, len(self.rest))
        expect = "REJECT" if refusal else "ACCEPT"
        assert self.b["outcome"] == expect, (self.row["id"], route, expect)
        if refusal:
            assert refusal in self.b["error"].split(" | secondary:")[0]
            assert self.after == self.before
            self.checks["cause"] = refusal
        self.checks["payers"] = self.payers
        return route, expect, self.checks

    def grant(self, short):
        ch = self.t == "CHN"
        dest, donor = ("B", "P") if ch else ("A", "D")
        n = 100_000_000 - int(short)
        self.signers(donor, [pay(self.r[dest], n*ZHU)], kind=2)
        assert self.rest == bytes.fromhex(self.replay["wire"])[131:]
        self.count -= 1
        self.rest = b""
        self.payers.append("P" if ch else "A")
        self.checks.update(grant_zhu=n, reused_original=True)
        if short:
            error = ("balance 299999999:240 is insufficient, at least 3:248" if ch else
                     "balance 99999999:240 is insufficient, at least 1:248")
            return self.result("grant-one-short", error)
        self.cash(dest, 0)
        self.cash(donor, 99*10**8 - 10_000 - 1_000_000*ch)
        if ch:
            self.cash("A", 98, HAC)
            data = ("0000000001" + be(self.h, 5).hex() + "0000000000138800" +
                    self.r["A"] + "f80102000000" + self.r["B"] + "f801030000000000")
            assert self.after[K] == data
            self.checks["bills_HAC"] = [2, 3]
        else:
            self.atoms("A", 0, 1101)
            self.atoms("B", 100, 1101)
            assert self.after["11244d"] == "244d206402" + self.r["A"] + "02544b05546f6b656e"
        return self.result("grant-exact")

    def sweep(self, short):
        unit = 10**239
        initial = int(self.x["A_tick"])
        amount = initial + int(short)
        assert holding(self.before, self.r["A"]) == initial*unit
        assert holding(self.before, self.r["R"]) == 0
        if not amount:
            assert self.x["channel"] == "open"
            # Retain the exact original signed close and its three signatures.
            original = bytes.fromhex(self.replay["wire"])[131:]
            prefix = be(2) + be(1_899_999_901, 5) + bytes.fromhex(self.r["P"])
            cut = self.rest.index(prefix)
            assert cut > 300 and self.rest[:cut] == original[:cut]
            self.rest = self.rest[cut:]
            self.count -= 1
            self.payers.append("P")
            amount = 10**9 + int(self.x["probe_tick"])
            assert self.after[K].startswith("02")
        action = be(14, 2) + bytes.fromhex(self.r["A"] + self.r["R"]) + coin(amount*unit)
        self.signers("P", [action], kind=2, second="A")
        self.checks.update(opening_ticks=initial, attempted_ticks=amount)
        if short:
            return self.result("one-tick-over", "is insufficient")
        self.cash("A", 0)
        self.cash("R", amount, unit)
        return self.result("exact-spend" if initial else "close-then-spend")

    def named(self, j):
        ttl = self.t == "TTL"
        alphabet, roles, field = ("ab", "DCV", "_list") if ttl else ("axbyd", "ABC", "_names")
        groups = [self.x[q + field].strip("∅") for q in roles]
        assert sorted("".join(groups)) == sorted(alphabet)
        addresses = [self.r[q] for q in roles]
        owners = [next(a for a, g in zip(addresses, groups) if q in g) for q in alphabet]
        stone = lambda q: name(alphabet.index(q)+1)
        names = lambda group: b"".join(map(stone, group))
        for p in (self.before, self.after):
            for a, group in zip(addresses, groups):
                assert title(p, a) == names(group)
            for q, a in zip(alphabet, owners):
                assert p["0d" + stone(q).hex()][2:44] == a
        self.checks["ordered"] = dict(zip(roles, groups))
        route = "named-read"
        if j == 2:
            if len(set(owners)) == 1:
                groups = [g[::-1] for g in groups]
                route = "reverse-owned-list"
            else:
                i = next(i for i, a in enumerate(owners) if a != owners[0])
                owners[i], owners[0] = owners[0], owners[i]
                route = "swap-owners"

        def view(op, arg, expected):
            return push(arg) + bytes([6, op]) + push(expected) + b"\xa2\xeb"

        code = view(0x14, be(len(alphabet)) + names(alphabet), bytes.fromhex("".join(owners)))
        for a, group in zip(addresses, groups):
            code += view(0x13, bytes.fromhex(a) + be(5, 6), names(group))
        if ttl:
            n = choice(self.x)
            self.checks["choice"] = n
            status = expected_status({q: self.x["A_"+q] for q in "kdr"})
            for p in (self.before, self.after):
                assert statuses(p.get("ce" + self.r["A"])) == status
            if j == 3:
                n = (n+1) % 3
                route = "wrong-choice"
            code += bytes.fromhex("7f01281501df278d937c0080") + small(n) + bytes.fromhex("a2eb28ee")
        else:
            data = self.x["content"].encode()
            self.checks["inscription"] = data.decode()
            key = "0d" + stone("x").hex()
            assert self.before[key] == self.after[key] and self.after[key].endswith(data.hex())
            if j == 3:
                data = data[:1] + be(data[1] ^ 1)
                route = "wrong-payload"
            code += view(0x12, stone("x")+be(0), data)
            code += push(stone("x")) + bytes.fromhex("061125a2ebef")
        self.signers("P", [program(code)], lib="A" if ttl else None)
        return self.result(route, None if j == 1 else ABORT)

    def quote(self, j):
        left = int(self.x["P_atoms"])
        raw = self.x["B_q"]
        q = 0 if raw == "∅" else int(raw)
        self.checks.update(k=raw, exposed=q, residual=left)
        key = "ce" + self.r["B"]
        assert statuses(self.before.get(key)) == expected_status({"k": raw}, 5)
        assert holding(self.before, self.r["P"], 1025) == left
        route = "read-quote" if j == 1 else "wrong-quote"
        if j == 3:
            assert self.x["rounding"] == "Exact" and left in (2, 4, 6)
            action = be(17, 2) + bytes.fromhex(self.r["B"]+"2401") + be(left)
            self.signers("P", [action], advance=1)
            q, left, raw, route = 3, 0, "3", "even-lot-then-read"
        code = (bytes.fromhex("7f01281501ac04041d7c0080") + small(q+int(j == 2)) +
                bytes.fromhex("33a2eb07022104010a47480603") + small(left) + bytes.fromhex("33a2eb28ee"))
        self.signers("P", [program(code)], lib="B")
        self.atoms("P", left)
        self.atoms("B", 6-left)
        assert statuses(self.after.get(key)) == expected_status({"k": raw}, 5)
        return self.result(route, ABORT if j == 2 else None)

    def rented(self, j):
        sel = [1, 3, 4][j-1]
        code = bytes.fromhex("251401000000") + be(sel) + bytes.fromhex("42ef")
        self.signers("P", [program(code)], lib="V")
        v = self.r["V"]
        old = projected(self.before, v, self.h, 3)
        tokens = ["Nil" if a is None else f"{a[0]}+{a[1]}={a[2] if a[0] else 559}" for a in old]
        fields = self.row["next"].split()
        assert int(fields[1].rstrip(",")) == self.h and "/".join(tokens) == fields[-1]
        self.checks.update(selector=sel, before=old)
        a, b, c = old
        route, error, rebate = {1: "renew-01", 3: "create-02", 4: "check-in"}[sel], None, 0
        if sel == 1:
            if a:
                a = (a[0]+100, *a[1:])
            else:
                error = NOT_FOUND
        elif sel == 3:
            if b:
                error = EXISTS
            else:
                b = (100, 0, 2)
        elif not b:
            error = "StorageNilNotAllowed(561)"
        elif not b[0]:
            error = INACTIVE
        elif c:
            error = EXISTS
        elif not a:
            error = NOT_FOUND
        elif not a[0]:
            error = INACTIVE
        else:
            rebate = 1024 + b[0]*21//100
            a, b, c = (a[0], a[1], 3), None, (100, 0, 2)
        if not error:
            self.rental_after([a, b, c], rebate)
        return self.result(route, error)

    def rental_after(self, expected, refund):
        actual = projected(self.after, self.r["V"], self.h, len(expected))
        assert actual == expected, (self.row["id"], expected, actual)
        gross, net = self.b["gas"][1]
        assert gross-net == refund
        self.checks.update(after=actual, refund=refund)

    def redeem(self):
        old = projected(self.before, self.r["V"], self.h, 2)
        key = self.row["next"]
        assert old == {
            "At 900001 live blocks 01/02 99/Nil": [(99, 0, 2), None],
            "At 900001 live blocks 01/02 Nil/99, expired 01 bytes remain": [None, (99, 0, 2)],
            "Sibling at 900000 starts with physical OLD, 01 projects 1 live block, 02 absent":
                [(1, 0, 3), None],
            "Sibling at 900000 starts with physical OLD, 01 projects Nil, 02 absent": [None, None],
        }[key]
        if "expired" in key or "physical OLD" in key:
            assert storage_key(self.r["V"], be(1)) in self.before
        profile = self.x["profile"]
        cash = int(self.row["commit"].split(", V=")[1].split()[0])
        assert holding(self.before, self.r["V"]) == cash * ZHU
        actions = [pay(self.r["V"], ZHU)] if not cash else []
        actions.append(be(13, 2) + bytes.fromhex(self.r["V"]) + coin(ZHU))
        self.signers("I", actions)
        remove = int(profile not in ("TOKEN", "CASH", "LAPSE"))
        create = int(profile in ("TOPUP", "COPY"))
        self.checks.update(before=old.copy(), profile=profile, delete=remove+1,
                           create=create+1, grant_zhu=int(not cash))
        refund = 1024 + old[remove][0]*21//100 if old[remove] else 0
        old[remove] = None
        route = "grant-then-claim" if not cash else "claim-one-zhu"
        if old[create]:
            return self.result(route, EXISTS)
        old[create] = (100, 0, 2)
        self.rental_after(old, refund)
        self.cash("V", max(0, cash-1))
        self.atoms("V", 5-int(self.x["P_atoms"]))
        return self.result(route)

    def credits(self, j):
        split = self.row["decision"] == "REJECT"
        if not split or j == 1:
            self.signers(PRIOR, [pay(self.r["A"], HAC)], kind=2, advance=1)
            self.checks["grant_HAC"] = 1
        if split and j == 1:
            self.cash("A", int(self.x["A_zhu"]) + 100_000_000)
            return self.result("signed-grant")
        assert self.h == 900001
        live, rem = divmod(int(self.x["next_live"]), 21)
        assert rem == 0
        a = self.r["A"]
        slot = storage_key(a, be(1))
        assert (slot in self.before) == (self.x["physical_01"] == "original")
        expected = [(live, 0, 2) if live else None, None]
        assert projected(self.before, a, self.h, 2) == expected
        self.checks.update(live_blocks=live, physical_01=slot in self.before)
        if j == 1 + split:
            code = (bytes.fromhex("7f012530987c00802462") + small(live) +
                    bytes.fromhex("33a2eb80256224a2eb25309926a2eb26309838eb28ee") if live else
                    bytes.fromhex("7f012530987c008038eb25309938eb26309838eb28ee"))
            route, error = "read-credit", None
        else:
            code = bytes.fromhex("25302730259d25309927a2eb28ee")
            route, error = "allocate-01", EXISTS if live else None
            if not live:
                expected[0] = (100, 0, 3)
        self.signers("A", [program(code)])
        assert projected(self.after, a, self.h, 2) == expected
        return self.result(route, error)

    def evaluate(self, j):
        if self.t in ("CHN", "ASSET"):
            return self.grant(j == 1)
        if self.t == "FRC":
            return self.sweep(j == 1)
        if self.t in ("TTL", "HLD"):
            return self.named(j)
        if self.t == "NET":
            return self.quote(j)
        if self.t == "RXP":
            return self.rented(j)
        if self.t == "RDM":
            return self.redeem()
        assert self.t == "RBT"
        return self.credits(j)


def extent(topic, row, x):
    if topic == "RBT":
        return 2 + (row["decision"] == "REJECT")
    if topic == "NET":
        return 2 + (int(x["P_atoms"]) > 0)
    if topic in ("TTL", "HLD", "RXP"):
        return 3
    return 1 if topic == "RDM" else 2


def main(folder, output, supplement=None):
    primary = source(folder, "semantic_assets")
    extra = source(supplement or folder, "semantic_assets_next")
    selected = representatives(by_id("catalog/cases"))
    originals = {}
    for line, original, raw in journal(primary, set(selected)):
        k = original["id"]
        assert k not in originals and original["status"] == "MATCH"
        pos, = asset.focal(k, selected[k][1], original)
        originals[k] = line, sha256(raw).hexdigest(), pos, original["blocks"][pos]
    assert set(originals) == set(selected)
    report, stats, anchors = [], Counter(), Counter()
    for line, record, raw in journal(extra):
        k = record["id"].removeprefix("NEXT.")
        assert record["id"] == "NEXT." + k and record["status"] == "MATCH" and k in originals
        source_line, digest, pos, old = originals.pop(k)
        t, row, x = selected[k]
        replay, *additional = record["blocks"]
        assert len(additional) == extent(t, row, x)
        block(replay, anchors, full=True)
        assert replay["wire"][178:] == old["wire"][178:]
        for field in ("outcome", "height", "publication", "changes", "gas", "error"):
            assert replay.get(field) == old.get(field), (k, field)
        assert replay["outcome"] == row["decision"]
        if replay["outcome"] == "ACCEPT":
            # A V3 receipt is prefixed with the hash of its own enclosing block.
            assert old["receipts"][:66] == "03" + old["hash"]
            assert replay["receipts"] == "03" + replay["hash"] + old["receipts"][66:]
        tip = replay
        for j, trial in enumerate(additional, 1):
            block(trial, stats, full=True)
            previous = trial["wire"][22:86]
            if tip["outcome"] == "ACCEPT":
                assert tip["hash"] == previous and trial["height"] == tip["height"] + 1
                reach = "CHILD" if tip is replay else "AFTER_GRANT"
            else:
                assert tip["wire"][22:86] == previous and trial["height"] == tip["height"]
                reach = "SIBLING"
            assert tip["publication"]["after"] == trial["publication"]["before"]
            assert state(tip, True) == state(trial)
            route, expected, details = Attempt(t, row, x, replay, trial).evaluate(j)
            report.append(dict(id=k, attempt=j, next=row["next"], reach=reach,
                               after=trial["height"]-replay["height"], height=trial["height"],
                               header_parent=previous, actual=trial["outcome"], checks=encode(details),
                               primary=primary.name, primary_line=source_line, primary_position=pos,
                               primary_sha256=digest, supplemental=extra.name, line=line,
                               record_sha256=sha256(raw).hexdigest(), route=route, expected=expected,
                               catalog_reach=row["reach"], basis=row["basis"],
                               projection=x.get("id", row["observe"].split(",")[0] if t == "RXP" else "-")))
            if route == "signed-grant":
                tip = trial
    assert not originals and len(report) == 290
    tsv(output, report)
    print(len(selected), "histories", len(report), "additional blocks")
    print(Counter(r["actual"] for r in report), Counter(r["reach"] for r in report))


if __name__ == "__main__":
    main(*sys.argv[1:])
