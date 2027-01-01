"""Independent charge paths and projections for the four round-nine models.

Only the names and input intervals are taken from the source coordinates.
Generate the normal path, its unwind obligations and the business result from
the guides. Reprice at each end before constructing the review summaries.
"""
import re
from collections import Counter, defaultdict
from dataclasses import dataclass
from itertools import pairwise, product

from checks import Table, read, joined


BUDGET = {57: 6527, 58: 6984, 99: 111911}
SOURCES = {"LMR": "lock-meter", "DMC": "drain-meter", "RDM": "redemption", "RCL": "recall-meter"}
LOCK = "LOCK PAY GROUP BARE LATE WIDE RESCUE UNUSED".split()
DRAIN = "stamp cancel Bno Ano A5220 B5220 A5277 A5278 retry".split()
REDEEM = "TOKEN LAPSE CASH COPY TOPUP CLASH REUSE".split()
OWNERS = "AA AB AC AD DA DD DE DC".split()
PADS = (16743, 16744, 16791, 16792, 16797, 16798, 16925, 16926, 17000)
ZERO = (0, 0, 0, 0)


def profiles():
    yield from (("LMR", name) for name in LOCK)
    yield from (("DMC", route + "-" + order) for order in DRAIN for route in ("direct", "host"))
    yield from (("RDM", name) for name in REDEEM)
    for parts in product(["read", "hold"], ["old", "new"], OWNERS):
        yield "RCL", "-".join(parts)
    yield from (("RCL", f"w{w}-old-DE") for w in PADS)


def plus(v, w):
    return (v[0]+w[0], v[1]+w[1], v[2]+w[2], v[3]+w[3])


def unit(c=0, r=0, s=0, j=0):
    return c, r, s, j


def label(prefix, step):
    return prefix + "." + step


@dataclass(frozen=True)
class Step:
    op: str
    charge: tuple
    # Subsequent work owed on failure, outside the rejected instruction.
    unwind: tuple = ()
    error: str = ""


def body(owner, base, operations, outer=()):
    close = (label(owner, "base"), unit(base))
    for op, charge in operations:
        yield Step(label(owner, op), charge, (close, *outer))
    yield Step(*close, outer)


def singles(text):
    return [(k, unit(1)) for k in text.split()]


def lock(profile):
    yield Step("edge.group", unit(j=40))
    cold = True
    size = 7 if profile in ("WIDE", "UNUSED") else 6
    for attempt in "12":
        if attempt == "2":
            yield Step("edge.guard", unit(j=40))
        yield Step("edge.T" + attempt, unit(j=40))
        ops = [] if profile == "BARE" else [*singles("P1 P2"), ("MONCE", unit(12, 22))]
        ops += [("P3", unit(1)), ("ITEMGET", unit(1, 3)), ("PBUF", unit(1, 1)),
                ("EQ", unit(2, 1)), ("RET", unit(1))]
        yield from body("K" + attempt, 64, ops)
        if profile == "LOCK" and attempt == "1":
            continue
        ops = [("load", unit(r=27+size))] if cold else []
        cold = False
        ops += [("PNIL", unit(1)), ("defer", unit(16, 8)), *singles("POP P1"),
                ("ITEMGET", unit(1, 2)), ("PBUF", unit(1, 1)), ("EQ", unit(2, 1)), ("RET", unit(1))]
        yield from body("Y" + attempt, 80, ops)
    if profile in ("RESCUE", "UNUSED"):
        yield Step("edge.F", unit(j=40))
    else:
        vote = "PTRUE" if profile == "LATE" else "PFALSE"
        yield from body("D", 80, [("P1", unit(1)), ("PBUF", unit(1, 1)),
                                 ("SPUT", unit(128, s=32*(1+size))), *singles(vote + " RET")])
        if profile == "LATE":
            yield Step("D.status", ZERO, error="STATUS")


def drain(profile):
    route, order = profile.split("-")
    host = route == "host"
    refusal = order in ("retry", "cancel")
    yield Step("edge.X", unit(j=40))
    base = (("M.base", unit(48)),)
    outer = (("M.action", unit(48, 4)), *base) if host else ()
    if host:
        yield Step("M.push", unit(1, 2), base)
    prefix = [("nil", unit(1)), ("defer", unit(16, 8)), ("pop", unit(1))]
    for owner in "AB":
        end = singles("true ret" if refusal and owner == "B" else "end")
        yield from body(owner, 80, [("load", unit(r=40)), *prefix, *end], outer)
    if host:
        yield Step("M.action", unit(48, 4 if refusal else 427), base)
        if not refusal:
            yield Step("M.end", unit(1), base)
        yield Step(*base[0])
    elif not refusal:
        yield Step("X.fee", unit(j=423))
    if refusal:
        yield Step("edge.second", unit(j=40))
        if order == "cancel":
            return
        yield from body("A2", 80, [*prefix, ("end", unit(1))])
        yield Step("Y.fee", unit(j=423))
    for owner in ("A" if refusal else "BA"):
        veto = order == owner + "no"
        seq = singles("key value")
        if order.startswith(owner) and order[1:].isdigit():
            seq += [("term", unit(1)), ("new", unit(64, s=1024+21*int(order[1:])))]
        else:
            seq += [("put", unit(128, s=64))]
        yield from body("D" + owner, 80, seq + singles("true ret" if veto else "end"))
        if veto:
            yield Step("D" + owner + ".vote", ZERO, error="STATUS")
            return


def redeem(profile):
    for hook in ("T" if profile in ("TOKEN", "LAPSE") else "TH"):
        yield Step("edge." + hook, unit(j=40))
        seq = [("load", unit(r=34))] if hook == "T" else []
        seq += [("key", unit(1)), ("SDEL", unit(28)), ("PNIL", unit(1)),
                ("NTCTL", unit(16, 8)), *singles("POP vote RET")]
        yield from body(hook, 80, seq)
    if profile in ("TOKEN", "LAPSE"):
        yield Step("T.extra9", unit(j=234))
    seq = singles("key value period")
    if profile == "CLASH":
        # An occupied key requests just the compute charge. If this fails
        # the storage error is superseded. The surrounding base is separate.
        for op, charge in seq:
            yield Step("D." + op, charge, (("D.base", unit(80)),))
        yield Step("D.SNEW", unit(64), (("D.base", unit(80)),), "PAID_ERROR")
    else:
        yield from body("D", 80, [*seq, ("SNEW", unit(64, s=1045)), ("END", unit(1))])


def recall(profile):
    behavior, edition, targets = profile.split("-")
    warm = set()

    def load(owner):
        if owner in warm:
            return []
        warm.add(owner)
        return [("load" + owner, unit(r=40+int(owner == "L" and edition == "new")))]

    if behavior.startswith("w"):
        yield Step("W", unit(int(behavior[1:])+50))
    for i, owner in enumerate(targets, 1):
        yield Step(f"{i}.edge", unit(j=40))
        ops = [("arg", unit(1)), ("ext", unit(24)), *load(owner)]
        if owner in "DE":
            ops += load("U")
        lib = "K" if owner == "C" else "L"
        ops += [*singles("key peek"), ("get", unit(64, s=8)), ("pass", unit(1)),
                ("use", unit(24)), *load(lib)]
        if edition == "new" and lib == "L":
            ops += [("self", unit(10)), *singles("nine iret")]
        else:
            ops += [("this", unit(16)), *singles("ikey iread"), ("iget", unit(64, s=8)),
                    ("ione", unit(1)), ("iadd", unit(2)), ("iput", unit(128, s=64)),
                    *singles("izero iret")]
        ops += singles("bridge drop")
        if behavior != "hold":
            ops += [*singles("forget seek"), ("reread", unit(64, s=8))]
        ops += [("one", unit(1)), ("add", unit(2)), ("put", unit(128, s=64)),
                *singles("zero ret pop vote exit")]
        yield from body(str(i), 48, ops)


def program(topic, profile):
    yield Step("Pad", unit(50))
    yield from dict(LMR=lock, DMC=drain, RDM=redeem, RCL=recall)[topic](profile)


def constraints(vector, budget, n):
    c, r, s, j = vector
    return tuple(k for k, fail in (("C", c > 18009), ("R", r+n > 6100),
                                   ("S", s > 111911), ("TX", c+r+s+j+n > budget)) if fail)


def cash(profile):
    return 0 if profile in ("TOKEN", "LAPSE") else 10000 if profile == "TOPUP" else 9999


def rebate(profile):
    return 1024 if profile in ("TOKEN", "CASH") else 0


def tariff(topic, profile):
    # A second path, using whole-entry costs, checks the upper endpoint
    # independently of first failures and of the individual step list.
    if topic == "LMR":
        bare = profile == "BARE"
        fallback = profile in ("RESCUE", "UNUSED")
        y = 1 if profile == "LOCK" else 2
        wide = profile in ("WIDE", "UNUSED")
        return (50 + 2*(70 if bare else 84) + y*104 + (0 if fallback else 212),
                (10 if bare else 54) + y*12 + 33 + wide + (not fallback),
                0 if fallback else 224+32*wide, 200 if fallback else 160)
    if topic == "DMC":
        route, order = profile.split("-")
        refusal = order in ("cancel", "retry")
        retries = order == "retry"
        stamps = dict(cancel=0, retry=1, Bno=1).get(order, 2)
        rental = order[1:].isdigit()
        c, r, s = 50 + (2+retries)*99 + refusal, 80 + (2+retries)*8, 0
        j = 40 + 40*refusal + 423*(retries or (not refusal and route == "direct"))
        if route == "host":
            c += 97 if refusal else 98
            r += 6 if refusal else 429
        if rental:
            stamps -= 1
            c, s = c+148, 1024+21*int(order[1:])
        return c + 211*stamps + order.endswith("no"), r, s + 64*stamps, j
    if topic == "RDM":
        token = profile in ("TOKEN", "LAPSE")
        k = 1 if token else 2
        return 50+129*k+148, 34+8*k, 1045, 274 if token else 80
    behavior, edition, targets = profile.split("-")
    loads = dict(AA=2, AB=3, AC=4, AD=4, DA=4, DD=3, DE=4, DC=5)
    hold = behavior == "hold"
    count = sum(owner != "C" and edition == "new" for owner in targets)
    extra = int(behavior[1:])+50 if behavior.startswith("w") else 0
    return (1216-132*hold-203*count+extra, 40*loads[targets]+int(edition == "new"),
            304-16*hold-72*count, 80)


def last_success(topic, profile, budget):
    c, r, s, j = tariff(topic, profile)
    if profile.endswith("no") or profile in ("LATE", "CLASH") or c > 18009 or s > 111911:
        return -1
    gross = c + r + s + j
    maximum = min(6100-r, budget-gross)
    if topic == "RDM":
        maximum = min(maximum, budget+rebate(profile)-gross-(10000-cash(profile)+499)//500)
    return max(-1, maximum)


def token(topic, profile, stop, limit, post, unpaid):
    if topic == "LMR":
        if limit == "LOGIC":
            return "LATE"
        if limit != "-":
            suffix = "_BOTH" if len(unpaid) > 1 else f"_U{post[0]}" if post[0] else ""
            return limit + "_" + stop.replace(".", "_") + suffix
        return {"RESCUE": "F1", "UNUSED": "F1", "WIDE": "PAY7"}.get(profile, "PAY6")
    if topic == "RDM":
        if limit != "-":
            return {"D.END": "NO_END", "D.SNEW": "NO_WRITE", "D.SNEW.560": "OCCUPIED",
                    "D.base": "NO_BASE", "D.key": "NO_PUSH", "D.period": "NO_PUSH",
                    "D.value": "NO_PUSH", "H.NTCTL": "NO_REG", "T.NTCTL": "NO_REG",
                    "P.fee": "SHORT", "T.extra9": "NO_X9", "T.load": "NO_LOAD"}[stop]
        return "ATOMS" if not cash(profile) else "CASH01" if profile in ("CASH", "REUSE") else "CASH02"
    if limit != "-":
        return "NONE"
    if topic == "DMC":
        return {"cancel": "F", "retry": "AE"}.get(profile.split("-")[1], "AB")
    mode, edition, targets = profile.split("-")
    this = targets[-1] == "C" or edition == "old"
    return targets[-1] + ("6" if this and mode != "hold" else "5")


def evaluate(topic, profile, path, budget, n):
    prior = ZERO
    for step in path:
        need = step.charge
        prospective = plus(prior, need)
        miss = constraints(prospective, budget, n)
        if miss:
            limit, stop, event = miss[0], step.op, "UNPAID"
            break
        if step.error:
            event = step.error
            limit, stop = "LOGIC", step.op + (".560" if event == "PAID_ERROR" else "")
            break
        prior = prospective
    else:
        step = Step("-", ZERO)
        need, prospective, miss = ZERO, prior, ()
        net = max(0, sum(prior)+n-rebate(profile))
        if topic == "RDM" and cash(profile)+500*(budget-net) < 10000:
            limit, stop, event = "FEE", "P.fee", "FEE"
        else:
            limit, stop, event = "-", "-", "COMPLETE"
    paid = prior if miss else prospective
    post, unwind = ZERO, []
    for op, charge in step.unwind:
        after = plus(paid, charge)
        if constraints(after, budget, n):
            unwind.append(op + "~")
        else:
            unwind.append(op + "+")
            post, paid = plus(post, charge), after
    result = token(topic, profile, stop, limit, post, miss)
    accepted = event == "COMPLETE"
    retained = rebate(profile) if accepted else 0
    state = dict(decision="ACCEPT" if accepted else "REJECT", limit=limit, stop=stop,
                 C=paid[0], R0=paid[1], S=paid[2], J=paid[3], rebate=retained, result=result)
    bill = dict(event=event, prior_C=prior[0], prior_R0=prior[1], prior_S=prior[2], prior_J=prior[3],
                need_C=need[0], need_R=need[1], need_S=need[2], need_J=need[3],
                prefix_max_n=min(6100-prior[1], budget-sum(prior)), R_max_n=6100-prospective[1],
                TX_max_n=budget-sum(prospective), unwind=joined(unwind, ">"),
                post_C=post[0], post_R=post[1], post_S=post[2], post_J=post[3])
    assert n <= bill["prefix_max_n"] and not constraints(paid, budget, n)
    return state, bill, joined(miss, "+")


@dataclass(frozen=True)
class Band:
    id: str
    lo: int
    hi: int
    accepted: bool
    limit: str
    stop: str
    result: str
    bill: tuple
    rebate: int

    def gross(self, n):
        return sum(self.bill) + n

    def net(self, n):
        return max(0, self.gross(n)-self.rebate)


def reconstruct(key, raw, charges, counts):
    topic, profile, m = key
    budget = BUDGET[m]
    path = list(program(topic, profile))
    nominal = ZERO
    for step in path:
        nominal = plus(nominal, step.charge)
    if profile != "CLASH":
        assert nominal == tariff(topic, profile), (key, nominal, tariff(topic, profile))
    bands = []
    for row in sorted(raw, key=lambda r: int(r["lo"])):
        lo, hi = int(row["lo"]), int(row["hi"])
        assert lo == (bands[-1].hi+1 if bands else 0) and lo <= hi <= 6100 and int(row["budget"]) == budget
        a, bill, first = evaluate(topic, profile, path, budget, lo)
        b, second, last = evaluate(topic, profile, path, budget, hi)
        # Each affordability check is monotone while the preceding choices
        # match. Counterfactual secondary shortages may change inside a band.
        assert a == b and bill == second, (row["id"], a, b, bill, second)
        diff = {k: (row[k], v) for k, v in a.items() if row[k] != str(v)}
        assert not diff, (row["id"], diff)
        paid = tuple(a[k] for k in ("C", "R0", "S", "J"))
        accepted = a["decision"] == "ACCEPT"
        band = Band(row["id"], lo, hi, accepted, a["limit"], a["stop"], a["result"], paid, a["rebate"])
        if accepted:
            assert paid == nominal
        bands.append(band)
        charges.compare(band.id, topic=topic, profile=profile, m=m, lo=lo, hi=hi, decision=a["decision"],
                        limit=band.limit, stop=band.stop, unpaid_at_lo=first, unpaid_at_hi=last,
                        **bill, links=[band.id])
        counts[bill["event"]] += 1
        if bill["event"] == "UNPAID":
            counts["gas_short"] += hi-lo+1
            if "+" in bill["unwind"]:
                counts["later_paid"] += hi-lo+1
    assert bands[-1].hi == 6100
    return bands


def summarize(key, bands, table):
    topic, profile, m = key
    limits = Counter()
    top = last_success(topic, profile, BUDGET[m])
    for b in bands:
        assert (b.hi <= top if b.accepted else b.lo > top)
        limits[b.limit] += b.hi - b.lo + 1
    assert limits["-"] == top+1
    end = next((b for b in bands if b.hi == top), None)
    refusal = next(b for b in bands if b.lo == top + 1)
    table.compare(*key, budget=BUDGET[m], intervals=len(bands), accept=top+1, reject=6100-top,
                  **{k: limits[k] for k in ("C", "R", "S", "TX", "LOGIC", "FEE")},
                  last_n=top if end else "-", last_id=end.id if end else "-",
                  outcome=end.result if end else "-", gross_at_last=end.gross(top) if end else "-",
                  net_at_last=end.net(top) if end else "-", gas_burn_zhu=end.net(top)*500 if end else "-",
                  first_bad_n=top+1, first_bad_id=refusal.id, first_limit=refusal.limit,
                  first_stop=refusal.stop, links=[b.id for b in bands])


def boundary(key, a, b, table):
    i, j = a.hi, b.lo
    dc, dr, ds, dj = [y-x for x, y in zip(a.bill, b.bill)]
    if a.accepted and not b.accepted:
        kind = "CLOSE"
    elif a.limit != b.limit:
        kind = "LIMIT"
    elif a.stop != b.stop:
        kind = "STEP"
    elif a.bill != b.bill or a.rebate != b.rebate:
        kind = "BILL"
    else:
        kind = "TRACE"
    table.compare(*key, i, right_n=j, left_id=a.id, right_id=b.id, kind=kind,
                  left_limit=a.limit, right_limit=b.limit, left_stop=a.stop, right_stop=b.stop,
                  left_result=a.result, right_result=b.result, dC=dc, dR=dr+1, dS=ds, dJ=dj,
                  d_rebate=b.rebate-a.rebate, left_gross=a.gross(i), right_gross=b.gross(j),
                  delta_gross=b.gross(j)-a.gross(i), links=[a.id, b.id])


def contrast_pairs():
    for topic, profile in profiles():
        if not profile.startswith("w"):
            for left, right in ((57, 58), (58, 99), (57, 99)):
                yield topic, "budget", profile, left, profile, right
    for m in BUDGET:
        for axis, topic, pairs in (
            ("script", "LMR", "LOCK:PAY PAY:GROUP GROUP:BARE GROUP:LATE GROUP:WIDE RESCUE:UNUSED"),
            ("credit", "RDM", "TOKEN:LAPSE CASH:COPY COPY:TOPUP COPY:CLASH CLASH:REUSE"),
        ):
            for pair in pairs.split():
                a, b = pair.split(":")
                yield topic, axis, a, m, b, m
        for k in DRAIN:
            yield "DMC", "route", "direct-" + k, m, "host-" + k, m
        for route in ("direct-", "host-"):
            for pair in "A5220:B5220 A5277:A5278 cancel:retry cancel:Bno Bno:Ano".split():
                a, b = pair.split(":")
                yield "DMC", "queue", route + a, m, route + b, m
        for pair in OWNERS:
            for edition in ("-old-", "-new-"):
                yield "RCL", "resume", "read"+edition+pair, m, "hold"+edition+pair, m
            for mode in ("read-", "hold-"):
                yield "RCL", "edition", mode+"old-"+pair, m, mode+"new-"+pair, m


def contrast(key, left, right, table):
    priority = ("only_left", "only_right", "different_result", "different_charge",
                "same_stop_new_bill", "changed_stop", "both_accept", "neither")
    examples, counts = {}, Counter()
    for a, b in product(left, right):
        lo, hi = max(a.lo, b.lo), min(a.hi, b.hi)
        if lo > hi:
            continue
        classes = []
        if a.accepted and b.accepted:
            classes.append("both_accept")
            if a.result != b.result:
                classes.append("different_result")
            # No net bill clips at zero on these paths. The same affine
            # offset applies to the entire intersection.
            assert a.gross(lo) >= a.rebate and b.gross(lo) >= b.rebate
            if a.net(lo) != b.net(lo):
                classes.append("different_charge")
        elif a.accepted or b.accepted:
            classes.append("only_left" if a.accepted else "only_right")
        else:
            classes.append("neither")
            if (a.limit, a.stop) != (b.limit, b.stop):
                classes.append("changed_stop")
            elif a.bill != b.bill:
                classes.append("same_stop_new_bill")
        for group in classes:
            counts[group] += hi-lo+1
            examples.setdefault(group, (lo, a.id, b.id))
    assert sum(counts[x] for x in ("both_accept", "only_left", "only_right", "neither")) == 6101
    n, x, y = next(examples[k] for k in priority if k in examples)
    table.compare(*key, **{k: counts[k] for k in priority}, sample_n=n, sample_left=x, sample_right=y,
                  links=[b.id for b in left + right])


def run():
    charges = Table("charges-09", "source_id")
    thresholds = Table("thresholds-09", "topic", "profile", "m")
    boundaries = Table("boundaries-09", "topic", "profile", "m", "left_n")
    contrasts = Table("contrasts-09", "topic", "axis", "left_profile", "left_m", "right_profile", "right_m")
    inputs, paths, events, points = defaultdict(list), {}, Counter(), Counter()
    for topic, name in SOURCES.items():
        for row in read("hvm/" + name):
            inputs[topic, row["profile"], int(row["m"])].append(row)
    anchors = {}
    for topic, profile in profiles():
        for m in ([99] if profile.startswith("w") else BUDGET):
            key = topic, profile, m
            bands = reconstruct(key, inputs.pop(key), charges, events)
            paths[key] = bands
            for b in bands:
                assert b.id not in anchors
                anchors[b.id] = topic, b
                points[b.accepted] += b.hi - b.lo + 1
            summarize(key, bands, thresholds)
            for a, b in pairwise(bands):
                boundary(key, a, b, boundaries)
    assert not inputs and len(paths) == 204
    assert points == {True: 859934, False: 384670}
    assert events == dict(UNPAID=3586, PAID_ERROR=4, STATUS=15, FEE=6, COMPLETE=156,
                          gas_short=282455, later_paid=218283)
    selected = set()
    for row in read("catalog/round9"):
        match = re.match(r"^([A-Z]+-\d+), n=(\d+)\b", row["observe"])
        code, operand = match.groups()
        topic, band = anchors[code]
        assert row["id"].startswith(topic+"-") and band.lo <= int(operand) <= band.hi
        assert band.accepted == (row["decision"] == "ACCEPT")
        selected.add((code, int(operand)))
    assert len(selected) == 331
    for key in contrast_pairs():
        topic, axis, a, x, b, y = key
        contrast(key, paths[topic, a, x], paths[topic, b, y], contrasts)
