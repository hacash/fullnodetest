"""CASH10. Solve the opening inequalities and independently replay cash at each cut."""
import re
from collections import defaultdict
from itertools import product

from checks import Table, joined, read

E = {57: 3263500, 58: 3492000, 99: 55955500}
MAX = 10_000_000_000
GAS = tuple(product(E, repeat=3))
BASE = GAS[0]
ABC = "ABC"


# Independent reference programs for the four three-step families. State
# strings carry business facts separately from the physical writes. The
# attempt tuples contain stop, effect, C/R/S/J, rebate, delta and peak.
def route(effect, c, r, s, j=0, *, stop="-", rebate=0, delta=0, peak=0):
    return stop, effect, c, r, s, j, rebate, delta, peak


class Float:
    def __init__(self, profile):
        self.vote, self.transfer, self.pad = profile.split("-")
        self.e, self.v, self.u = 4000000, 3000000, 0
        self.k = self.early = 0

    def state(self):
        return f"E{self.e}.V{self.v}.U{self.u}.K{self.k}.X{self.early}", self.u > 0 and not self.early

    def step(self, op, height):
        if op == "A":
            self.e = 0
            return route("WAGE", 0, 0, 0, delta=4000000)
        if op == "B":
            self.v += 3000000
            self.k = 1
            return route("DEPOSIT", 363, 41+(6059 if self.pad == "FULL" else 0), 64,
                         delta=-3000000, peak=3000000)
        check = self.vote == "CHECK"
        first = self.transfer == "SEND"
        if check and not self.k:
            return route("REFUSED", 279, 34, 72, stop="PermitHAC.true", peak=3000001 if first else 0)
        self.early = 1-self.k
        self.v -= 3000000
        self.u, self.k = 3000001, 0
        return route("EARLY" if self.early else "EARNED", 278+check, 33+check, 72,
                     delta=-1, peak=3000001 if first else 1)


class Edit:
    def __init__(self, profile):
        self.p = profile
        self.revision = self.q = self.d = self.g = 0
        self.promise = self.sent = 0

    def state(self):
        token = f"{self.p}.X{self.revision}.Q{self.q}.D{self.d}.G{self.g}.O{self.promise}.S{self.sent}"
        return token, self.revision and self.sent == self.promise > 0

    def step(self, op, height):
        offer = 1 if self.revision and self.p != "ADD" else 2
        load = 68+self.revision
        if op == "A":
            self.q = self.promise = offer
            return route(f"BOOK{offer}", 224, load, 64)
        if op == "B":
            price = 26*5000000
            if self.p == "GUARD" and self.q > self.d:
                return route("VETO", 361, 68, 80, stop="Change.open", peak=price)
            self.revision = 1
            self.g = 3 if self.p == "ADD" else 2
            c, s = {"GUARD": (361, 80), "ADD": (233, 64)}.get(self.p, (230, 64))
            return route("APPEND" if self.p == "ADD" else "SHADOW", c, load, s, peak=price, delta=-price)
        target = {"SELF": 2, "KEEP": self.q}.get(self.p, offer)
        c, s = {"SELF": (285, 72), "KEEP": (337, 80), "EXACT": (355, 80)}.get(self.p, (291, 72))
        load += self.p == "EXACT"
        if not self.q:
            return route("NOORDER", c, load, s, stop="Main.empty")
        if self.p == "EXACT" and self.q != target:
            return route("MISMATCH", c, load, s, stop="Main.mismatch")
        self.sent = self.d = target
        label = "SHORT" if target < self.promise else "OVER" if target > self.promise else f"SHIP{target}"
        return route(label, c, load, s)


class Grant:
    def __init__(self, profile):
        self.p = profile
        self.q = self.r = "n"
        self.deposit = self.paid = self.retired = self.late = 0

    def state(self):
        a, b, c, l = self.deposit, self.paid, self.retired, self.late
        token = f"I{2-a}X{9-b-c-l}V{a+b+c+l}.q{self.q}.r{self.r}.a{a}b{b}c{c}l{l}o{2*a-b}"
        return token, (a, b, c, l) == (1, 2, 0, 0)

    def step(self, op, height):
        if op == "A":
            self.deposit, self.q = 1, "1"
            return route("grant", 224, 44, 64)
        if op == "C":
            if self.p == "OMIT":
                return route("noProof", 0, 0, 0, 120, stop="W.lookup")
            if self.p == "PIN":
                return route("lockFace", 123, 6, 0, 160)
            if self.p == "TAG":
                return route("lockTag", 128, 14, 0, 160)
        c, r = (8, 6) if self.p == "PIN" else (0, 0)
        if self.q == "n":
            return route("noGrant", 433+c, 66+r, 128, 160)
        if height > (900002 if self.p == "LOOSE" else 900001):
            return route("expired", 433+c, 66+r, 136, 160)
        if op == "C" and self.p == "VETO":
            return route("veto", 663, 68, 192, 120, stop="D.status")
        self.q = "n"
        if op == "C":
            self.retired, self.r, effect = 3, "3", "stale"
        elif height > 900001:
            self.late, self.r, effect = 2, "2", "late"
        else:
            self.paid, self.r, effect = 2, "2", "paid"
        return route(effect, 663+c, 68+r, 192, 120)


class Rent:
    def __init__(self, profile):
        age = {"RESCUE": 199, "REOPEN": 100}.get(profile, 99)
        recovery = 2100 if profile in ("GRACE", "RESCUE", "PRIOR", "HOLD") else 0
        self.lease = (900000-age, 2100, recovery, 1)
        self.ticket = None
        if profile in ("PRIOR", "HOLD"):
            self.ticket = (900000-age, 2100, 2100 if profile == "HOLD" else 0, 2)
        self.archive = None
        self.replace = profile in ("SWAP", "REOPEN")
        self.a = self.b = self.c = "-"

    def state(self):
        body = "/".join(joined(record, ".") if record else "-" for record in (self.lease, self.ticket, self.archive))
        return f"{body}~{self.a}.{self.b}.{self.c}", self.c == "O1"

    @staticmethod
    def settle(record, h):
        if record:
            earlier, live, recovery, value = record
            left = live - 21*(h-earlier)
            if left+recovery > 0:
                return h, max(0, left), recovery+min(0, left), value

    def step(self, op, height):
        # The settled view only becomes physical if its particular operation
        # survives. An expired record can still be restored after an attempt.
        lease = self.settle(self.lease, height)
        ticket = self.settle(self.ticket, height)
        which = "X" if self.b == "X" else "O"
        if op == "A":
            if not lease:
                return route("Gone", 139, 35, 0, stop="A.SRENT.553")
            self.lease = (height, lease[1]+2100, *lease[2:])
            self.a = which
            return route("Renew"+which, 144, 35, 21)
        if op == "B":
            if ticket:
                return route("Collision", 236, 35, 1045, 40, stop="B.SNEW02.560")
            self.ticket = (height, 2100, 0, 2)
            if self.replace:
                self.lease = self.ticket
                self.b = "X"
                return route("IssueX", 241, 35, 2090, 40, rebate=1024+lease[1]//100 if lease else 0)
            self.b = "O"
            return route("IssueO", 386, 35, 3135, 80)
        if not ticket:
            return route("NoReceipt", 172, 35, 0, stop="C.SNEW03.561")
        if not ticket[1]:
            return route("Dormant", 107, 35, 0, stop="C.SLOAD02.559")
        if not lease:
            return route("NoLease", 267, 35, 1066, stop="C.SEDIT01.553")
        if not lease[1]:
            return route("Inactive", 267, 35, 1066, stop="C.SEDIT01.559")
        self.c = ("D" if self.b == "-" else which) + str(int(self.a == which))
        self.archive = (height, 2100, 0, ticket[3])
        self.ticket = None
        self.lease = (*lease[:3], 3)
        return route("Spend"+self.c, 272, 35, 1150, rebate=1024+ticket[1]//100)


def check_path(key, steps):
    topic, profile, order, cuts = key
    model = dict(EDT=Edit, HFL=Float, RXP=Rent, SGX=Grant)[topic](profile)
    for i, step in enumerate(steps):
        assert model.state()[0] == step["before"], step["id"]
        attempt = model.step(order[i], 900000 + cuts[:i].count("C"))
        after, met = model.state()
        reference = (step["stop"], step["effect"], *(int(step[k]) for k in ("C", "R", "S", "J", "rebate", "delta", "peak")))
        assert attempt == reference, (step["id"], attempt, reference)
        assert (attempt[0] == "-") == step["ok"]
        assert (after, bool(met)) == (step["after"], step["goal"] == "MET"), (step["id"], after, met)


def load():
    paths = defaultdict(list)
    for topic, name in zip(("HFL", "EDT", "RXP", "SGX"), ("float", "edit", "rent", "grant")):
        for r in read(f"hvm/{name}-sequence"):
            order, cut = r["order"], r["cuts"]
            path = paths[topic, r["profile"], order, cut]
            i = len(path)
            assert int(r["step"]) == i+1 and r["op"] == order[i]
            assert int(r["height"]) == 900000 + cut[:i].count("C")
            if path:
                assert path[-1]["after"] == r["before"] and path[-1]["ok"]
            r["ok"] = r["decision"] == "ACCEPT"
            if not r["ok"]:
                assert r["before"] == r["after"]
            r["gross"] = sum(int(r[c]) for c in "CRSJ")
            r["gas"] = 500*max(0, r["gross"]-int(r["rebate"]))
            r["shift"] = int(r["delta"]) - r["gas"] - 10000
            r["peak"] = int(r["peak"])
            assert r["gross"] <= 6527 and (not r["peak"] or topic in ("HFL", "EDT"))
            path.append(r)
    assert len(paths) == 648
    assert all(len(steps) == 3 or not steps[-1]["ok"] for steps in paths.values())
    for key, steps in paths.items():
        check_path(key, steps)
    return paths


def probe(cuts):
    return {v for c in cuts for v in (c-1, c, c+1) if 0 <= v <= MAX}


def ids(steps):
    return [s["id"] for s in steps]


def labels(gas):
    return joined(gas, "-")


def partial(topic, profile, row):
    if topic == "EDT":
        assert row["op"] == "B"
        return 0
    assert topic == "HFL"
    if row["op"] == "B":
        return 53 + (6059 if profile.endswith("FULL") else 0)
    assert row["op"] == "C"
    return 0 if "-SEND-" in profile else row["gross"]


def simulate(key, steps, gas, x, detail=False):
    # Money moves in protocol order. Confirmed cash and the working balance
    # only coincide at a successful cut. The final step always has a cut.
    topic, profile, order, cuts = key
    saved = current = x
    keep = 0
    for i, step in enumerate(steps):
        before = current
        e = E[gas[ABC.index(step["op"])]]
        after = pre_fee = "-"
        units = 0
        if current < e:
            event = "RESERVE"
            break
        current -= e
        after = current
        if current < step["peak"]:
            event = "FUND"
            units = partial(topic, profile, step)
            break
        units = step["gross"]
        if not step["ok"]:
            event = "BODY"
            break
        current += int(step["delta"])
        current += e-step["gas"]
        pre_fee = current
        if current < 10000:
            event = "FEE"
            break
        current -= 10000
        if i == 2 or cuts[i] == "C":
            keep, saved = i+1, current
    else:
        event = "PASS"
        assert keep == 3
    if not detail:
        return i+1, event, keep, saved
    retained = steps[:keep]
    blocks = int(retained[-1]["height"])-899999 if keep else 0
    return dict(step_id=step["id"], step=i+1, decision="ACCEPT" if event == "PASS" else "REJECT",
                event=event, goal=retained[-1]["goal"] if keep else "MISS", P_before=before,
                reserve=e, after_reserve=after, peak=step["peak"], pre_fee=pre_fee, local_U=units,
                retained=order[:keep] or "-", restored=order[keep:i] or "-", skipped=order[i+1:] or "-",
                head=899999+blocks, P_close=saved, M_close=blocks*800000000+keep*10000,
                gas_burn_zhu=sum(r["gas"] for r in retained), fee_zhu=keep*10000,
                business_zhu=sum(int(r["delta"]) for r in retained),
                state=retained[-1]["after"] if keep else steps[0]["before"])


def project(table, key, steps, gas):
    _, _, order, cuts = key
    gates = ["-"]*3
    ranges = []
    shift = lo = keep = 0
    for i, s in enumerate(steps):
        reserve = E[gas[ABC.index(s["op"])]] - shift
        fund = reserve+s["peak"]
        fee = -s["shift"]-shift if s["ok"] else "-"
        gates[i] = f"{reserve}/{fund}/{fee}"
        for event, bound in (("RESERVE", reserve), ("FUND", fund), ("FEE", fee)):
            if bound != "-" and bound > lo:
                ranges.append((lo, bound-1, i+1, event, keep))
                lo = bound
        if not s["ok"]:
            ranges.append((lo, MAX, i+1, "BODY", keep))
            break
        shift += s["shift"]
        if i == 2 or cuts[i] == "C":
            keep = i+1
    else:
        ranges.append((lo, MAX, 3, "PASS", 3))
    assert 0 <= lo <= MAX
    for x in probe(coord for row in ranges for coord in row[:2]):
        _, _, pos, event, k = next(row for row in ranges if row[0] <= x <= row[1])
        predicted = x+sum(s["shift"] for s in steps[:k])
        assert simulate(key, steps, gas, x) == (pos, event, k, predicted)
    snapshot = simulate(key, steps, gas, MAX, True)
    ok = snapshot["decision"] == "ACCEPT"
    encoded = joined((f"{l}..{h}={i}{order[i-1]}.{event}/{k}" for l, h, i, event, k in ranges), "|")
    trace = ids(steps)
    cid = table.compare(*key, labels(gas), steps=joined(trace), gate1=gates[0], gate2=gates[1], gate3=gates[2],
                        ranges=encoded, count=len(ranges), full_from=lo, result=snapshot["decision"],
                        stop=steps[-1]["stop"], retained=snapshot["retained"], goal=snapshot["goal"],
                        tip=snapshot["state"], P_shift=snapshot["P_close"]-MAX, fee_zhu=snapshot["fee_zhu"],
                        gas_zhu=snapshot["gas_burn_zhu"], blocks=snapshot["head"]-899999, links=trace)
    return (lo if ok else MAX+1, cid)


def box(table, key, steps, costs):
    limits, delta, fee = {}, 0, 0
    ok = steps[-1]["ok"]
    parts = {0, MAX+1}
    for s in steps:
        limits[s["op"]] = {m: e + s["peak"] - delta for m, e in E.items()}
        delta += s["shift"]
        fee = max(fee, -delta)
        parts.update(v for v in limits[s["op"]].values() if 0 <= v <= MAX)
        if 0 <= -delta <= MAX:
            parts.add(-delta)
    ordered = sorted(parts)
    boxes = []
    for left, next_left in zip(ordered, ordered[1:]):
        right = next_left-1
        available = None
        for x in (left, right):
            if not ok or x < fee:
                group = set()
            else:
                group = set(product(*[[m for m in E if limits[c][m] <= x] for c in ABC]))
            assert group == {g for g in GAS if x >= costs[g][0]}
            assert available is None or available == group
            available = group
        if available:
            top = tuple(map(max, zip(*available)))
            if boxes and boxes[-1][2] == top:
                boxes[-1] = boxes[-1][0], right, top
            else:
                boxes.append((left, right, top))
    last = simulate(key, steps, BASE, MAX, True)
    table.compare(*key, steps=joined(ids(steps)), outcome=last["decision"], stop=steps[-1]["stop"],
                  goal=last["goal"], min_cash=boxes[0][0] if boxes else "-", band_count=len(boxes),
                  budget_boxes=joined((f"{l}..{h}={labels(top)}" for l, h, top in boxes), "|"), links=ids(steps))


def plans(table, profile, keys, paths, costs):
    assert len(keys) == 24
    for gas in GAS:
        complete = sorted((*costs[key][gas], key) for key in keys if costs[key][gas][0] <= MAX)
        met = [e for e in complete if paths[e[-1]][-1]["goal"] == "MET"]
        miss = [e for e in complete if paths[e[-1]][-1]["goal"] == "MISS"]
        cheap, cheapest = complete[0][:2] if complete else ("-", "-")
        lo, goal = met[0][:2] if met else ("-", "-")
        alt, other = miss[0][:2] if miss else ("-", "-")
        table.compare(*profile, labels(gas), complete=len(complete), compliant=len(met),
                      incomplete_goal=len(miss), rejected=24-len(complete), cheapest=cheap, cheap_id=cheapest,
                      met_floor=lo, met_id=goal, miss_floor=alt, miss_id=other, extra_for_goal=lo-cheap if met else "-",
                      worst_met=met[-1][0] if met else "-", met_orders=joined(t[2]+t[3] for _, _, t in met),
                      links=[s["id"] for key in keys for s in paths[key]])


def gaps(table, profile, order, paths, costs):
    fields = ("before", "after", "decision", "stop", "C", "R", "S", "J", "rebate", "delta", "peak", "effect", "goal")
    for left, right in (("JJ", "JC"), ("JJ", "CJ"), ("JC", "CC"), ("CJ", "CC")):
        extra, = [i+1 for i in range(2) if left[i] != right[i]]
        a = (*profile, order, left)
        b = (*profile, order, right)
        aa, bb = paths[a], paths[b]
        sa, sb = simulate(a, aa, BASE, MAX, True), simulate(b, bb, BASE, MAX, True)
        diff = next((i+1 for i, (s, t) in enumerate(zip(aa, bb)) if any(s[f] != t[f] for f in fields)), "-")
        if diff != "-":
            label = "TIME"
        elif len(aa) <= extra:
            label = "UNREACHED"
        elif sa["retained"] != sb["retained"]:
            label = "KEEP"
        else:
            label = "LAYOUT"
        sample = []
        l = r = 0
        for gas in GAS:
            (x, lid), (y, rid) = costs[a][gas], costs[b][gas]
            if x == y:
                continue
            l += x < y
            r += x > y
            sample.append((min(x, y), lid, rid))
        cash, ll, rr = min(sample) if sample else ("-", "-", "-")
        table.compare(*profile, order, left, right, extra_cut=extra, changed_at=diff, left_result=sa["decision"],
                      right_result=sb["decision"], left_keep=sa["retained"], right_keep=sb["retained"],
                      left_goal=sa["goal"], right_goal=sb["goal"], left_base=costs[a][BASE][1], right_base=costs[b][BASE][1],
                      changed_budgets=l+r, left_only=l, right_only=r, sample_cash=cash, sample_left=ll, sample_right=rr,
                      links=ids(aa)+ids(bb), **{"class": label})


def twins(table, profile, keys, paths, costs):
    sep = {"HFL": ".X", "EDT": ".O", "RXP": "~", "SGX": ".a"}[profile[0]]
    groups = defaultdict(lambda: defaultdict(list))
    for key in keys:
        s = simulate(key, paths[key], BASE, MAX, True)
        if s["event"] == "PASS":
            signature = (s["state"].split(sep)[0], s["P_close"]-MAX, s["gas_burn_zhu"], s["head"]-899999)
            groups[signature][s["goal"]].append(key)
    for (state, shift, burn, blocks), pair in groups.items():
        for a, b in product(pair["MET"], pair["MISS"]):
            (x, aid), (y, bid) = costs[a][BASE], costs[b][BASE]
            table.compare(*profile, aid, bid, met=a[2]+a[3], miss=b[2]+b[3], physical=state,
                          P_shift=shift, gas_zhu=burn, blocks=blocks, same_order=a[2] == b[2],
                          same_cuts=a[3] == b[3], same_floor=x == y, floor_met=x, floor_miss=y,
                          same_all=sum(costs[a][g][0] == costs[b][g][0] for g in GAS),
                          links=ids(paths[a])+ids(paths[b]))


def examples(paths, costs):
    table = Table("examples-10", "case_id")
    for row in read("catalog/round10"):
        topic = row["id"][:3]
        profile = (row["features"].split("|")[0] if topic == "EDT" else re.split("[ ,]", row["pre"])[0])
        order, cut = row["sequence"][:6].split()
        key = topic, profile, order, cut
        if topic == "HFL":
            x = int(re.search(r"P=(\d+)", row["pre"])[1])
            gas = tuple(map(int, re.search(r"mABC=([0-9-]+)", row["pre"])[1].split("-")))
        else:
            assert "100 HAC" in row["pre"]
            x, gas = MAX, BASE
        facts = simulate(key, paths[key], gas, x, True)
        table.compare(row["id"], topic=topic, profile=profile, order=order, cuts=cut, gas_ABC=labels(gas), x=x,
                      cash_id=costs[key][gas][1], links=ids(paths[key][:facts["step"]]), **facts)


def run():
    paths = load()
    cash = Table("cash-10", "topic", "profile", "order", "cuts", "gas_ABC")
    boxes = Table("boxes-10", "topic", "profile", "order", "cuts")
    plan = Table("plans-10", "topic", "profile", "gas_ABC")
    cut = Table("cuts-10", "topic", "profile", "order", "left", "right")
    twin = Table("twins-10", "topic", "profile", "left", "right")
    costs = {}
    by_profile = defaultdict(list)
    for key, steps in paths.items():
        costs[key] = {gas: project(cash, key, steps, gas) for gas in GAS}
        box(boxes, key, steps, costs[key])
        by_profile[key[:2]].append(key)
    for profile, keys in by_profile.items():
        plans(plan, profile, keys, paths, costs)
        twins(twin, profile, keys, paths, costs)
        for order in sorted({key[2] for key in keys}):
            gaps(cut, profile, order, paths, costs)
    examples(paths, costs)
