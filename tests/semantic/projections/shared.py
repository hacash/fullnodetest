"""Exhaustive integer partition for shared-state histories (SHARED.md).

Each translated interval carries both state and economic history. Intersections
are computed separately for the initial balance and the post-credit balance.
"""
import re
from collections import Counter, defaultdict
from dataclasses import dataclass
from itertools import combinations, product
from math import prod

from checks import Table, read, joined

FEE = 10_000
PRICE = 500
RESERVE = {57: 3_263_500, 58: 3_492_000, 99: 55_955_500}
MAX_X = 9_000_000_000
MAX_Y = 10_000_000_000
MAX_G = 100_000_000
DONOR = 200_000_000
ADJUST = 40_000_000_000
REWARD = 800_000_000
PARENT = 899_999
MODELS = dict(DBL="double", RSP="grant", HND="owner", RID="ticket")
ACCESS = ("NO_CREDIT", "ONE_CREDIT", "ADJUST")


def gas(r):
    return sum(int(r[k]) for k in "CRSJ") if r else 0


def cost(r):
    return FEE + PRICE * gas(r) - int(r["delta"])


def path(steps):
    return joined((r["id"] if r else "RESERVE" for r in steps), ">")


def ways(l, h, d, f):
    """Integral count of (x, g) in the rectangle with d <= x+g <= f."""
    def triangle(n):
        return (n + 2) * (n + 1) // 2 if n >= 0 else 0

    def leq(v):
        return (triangle(v-l) - triangle(v-h-1)
                - triangle(v-l-MAX_G-1) + triangle(v-h-2-MAX_G))

    points = leq(f) - leq(d-1)
    # Independent sum by credit. min(h, f-g) and max(l, d-g) switch once.
    lo, hi = max(0, d-h), min(MAX_G, f-l)
    cuts = sorted({lo, hi+1} | {v for v in (f-h, d-l) if lo < v <= hi})
    width = lambda g: min(h, f-g) - max(l, d-g) + 1
    assert points > 0 and points == sum((b-a) * (width(a) + width(b-1)) // 2
                                         for a, b in zip(cuts, cuts[1:]))
    return points


@dataclass
class Span:
    meters: tuple
    bounds: tuple
    steps: tuple
    identifier: str = ""

    def __post_init__(self):
        l, h, d, f = self.bounds
        self.low, self.high = max(0, d-h), min(MAX_G, f-l)
        self.n = ways(l, h, d, f)
        self.zero = max(0, min(f, h) - max(d, l) + 1)
        self.label = path(self.steps)
        self.gas = joined(self.meters, "-")
        self.done = [r for r in self.steps if r and r["decision"] == "ACCEPT"]
        self.stop = self.steps[-1]["stop"] if self.steps[-1] else "RESERVE"
        self.decision = "ACCEPT" if len(self.done) == len(self.meters) else "REJECT"
        self.goal = self.done[-1]["goal"] if self.done else "MISS"

    def cheapest(self, positive=False):
        g = max(int(positive), self.low)
        x = max(self.bounds[0], self.bounds[2] - g)
        assert x <= min(self.bounds[1], self.bounds[3] - g)
        return g, x

    def check(self, table, topic, profile):
        l, h, d, f = self.bounds
        self.identifier = table.compare(topic, profile, self.gas, self.label,
            x_lo=l, x_hi=h, z_lo=d, z_hi=f, credit_lo=self.low, credit_hi=self.high,
            points=self.n, zero_points=self.zero, stop=self.stop, prefix=len(self.done),
            states=joined(["ROOT", *(r["after"] for r in self.done)], ">"),
            effects=joined((r["effect"] if r else "NONE" for r in self.steps), ">"),
            U=joined(map(gas, self.steps), "/"),
            deltas=joined((r["delta"] if r else 0 for r in self.steps), "/"),
            decision=self.decision, local_goal=self.goal, links=[r["id"] for r in self.steps if r])

    def close(self, x, g, cuts):
        # Run a publication cursor. A rejection discards only the open block.
        tokens = [1] + (["G"] if g else []) + list(range(2, len(self.meters)+1))
        assert len(cuts)+1 == len(tokens)
        accepted = pending = 0
        height, posted, dirty = PARENT, [], []
        for token, boundary in zip(tokens, cuts+"C", strict=True):
            if token != "G":
                if token > len(self.done):
                    break
                pending += 1
            dirty.append(token)
            if boundary == "C":
                height += 1
                posted.extend((item, height) for item in dirty)
                accepted = pending
                dirty = []
        keep = self.done[:accepted]
        credited = any(token == "G" for token, _ in posted)
        burn = PRICE * sum(gas(r) for r in keep)
        delta = sum(int(r["delta"]) for r in keep)
        fees = FEE * len(posted)
        p = x + credited*g - sum(cost(r) for r in keep)
        d = DONOR - credited*(g+FEE)
        m = REWARD*(height-PARENT) + fees
        assert p+d+m+burn == x+DONOR+delta+REWARD*(height-PARENT)
        return dict(published=joined((f"{t}@{h}" for t, h in posted), ">"), head=height,
                    goal=keep[-1]["goal"] if keep else "MISS", state=keep[-1]["after"] if keep else "ROOT",
                    U=burn//PRICE, burn=burn, delta=delta, fees=fees, P_close=p, M_close=m)


def partition(groups, meters, steps=(), before="ROOT", bounds=None, spent=0):
    i = len(steps)
    base = spent + RESERVE[meters[i]]
    options = groups[i+1, before]
    for row in [None] + options:
        lo, hi = (0, base-1) if not row else (int(row["lo"])+base, int(row["hi"])+base)
        if i == 0:
            l, h = lo, min(hi, MAX_X)
            if l > h:
                continue
            coords = l, h, l, h+MAX_G
        else:
            l, h, d, f = bounds
            coords = l, h, max(d, lo), min(f, hi)
            if coords[2] > coords[3]:
                continue
        seq = steps + (row,)
        if not row or row["decision"] == "REJECT" or i+1 == len(meters):
            yield Span(meters, coords, seq)
        else:
            assert cost(row) > 0
            yield from partition(groups, meters, seq, row["after"], coords, spent+cost(row))


def plans_for(plans, cuts, topic, profile, spans):
    for credit in [0, 1]:
        live = [(s, s.n-s.zero if credit else s.zero) for s in spans]
        live = [(s, n) for s, n in live if n]
        assert sum(n for _, n in live) == (MAX_X+1)*(MAX_G if credit else 1)
        for bits in product("JC", repeat=len(spans[0].meters)-1+credit):
            cut = "".join(bits)
            counts, witness = Counter(), []
            for s, n in live:
                g, x = s.cheapest(credit)
                a = s.close(x, g, cut)
                counts[s.decision, a["goal"]] += n
                if (s.decision, a["goal"]) == ("ACCEPT", "MET"):
                    witness.append((g, x, s.identifier))
                if s.decision == "ACCEPT":
                    continue
                for i, bit in enumerate(bits):
                    if bit != "J":
                        continue
                    alt = cut[:i]+"C"+cut[i+1:]
                    b = s.close(x, g, alt)
                    if a["goal"] != b["goal"]:
                        cuts.compare(s.identifier, credit, cut, alt, topic=topic, profile=profile,
                                     gas=s.gas, x=x, g=g, path=s.label, stop=s.stop,
                                     keep_a=a["published"], keep_b=b["published"], goal_a=a["goal"],
                                     goal_b=b["goal"], P_a=a["P_close"], P_b=b["P_close"],
                                     M_a=a["M_close"], M_b=b["M_close"])
            g, x, win = min(witness, default=("-", "-", "-"))
            plans.compare(topic, profile, spans[0].gas, credit, cut, cells=len(live),
                          accept_met=counts["ACCEPT", "MET"], accept_miss=counts["ACCEPT", "MISS"],
                          reject_met=counts["REJECT", "MET"], reject_miss=counts["REJECT", "MISS"],
                          min_x=x, min_g=g, witness=win)


def matched(table, topic, profile, cells):
    ready = [s for s in cells if s.zero and s.decision == "ACCEPT"]
    for a, b in combinations(ready, 2):
        changed = [i for i, pair in enumerate(zip(a.meters, b.meters)) if pair[0] != pair[1]]
        if len(changed) != 1 or a.goal == b.goal:
            continue
        l, h = max(*(max(s.bounds[::2]) for s in (a, b))), min(*(min(s.bounds[1::2]) for s in (a, b)))
        if l > h:
            continue
        def value(s):
            return sum(map(gas, s.done)), sum(int(r["delta"]) for r in s.done), s.done[-1]["kept"]
        u, delta, retained = value(a)
        if value(a) != value(b):
            continue
        price = len(a.meters)*FEE
        table.compare(a.identifier, b.identifier, topic=topic, profile=profile, change=changed[0]+1,
                      left_gas=a.gas, right_gas=b.gas, x_lo=l, x_hi=h,
                      left_path=a.label, right_path=b.label, left_state=a.done[-1]["after"],
                      right_state=b.done[-1]["after"], kept=retained, left_goal=a.goal, right_goal=b.goal,
                      U=u, delta=delta, P_lo=l+delta-price-u*PRICE, M=REWARD+price)


def examples(table, topic, profile, cells, cases, length):
    for r in cases:
        if not r["id"].startswith(topic + "-") or profile not in r["features"].split("|"):
            continue
        cuts, = [v for v in r["features"].split("|") if re.fullmatch("[JC]{%d}" % (length-1), v)]
        x = int(re.search(r"P=(\d+)", r["pre"])[1])
        meters = tuple(map(int, re.split("[-/]", re.search(r"m=([0-9/-]+)", r["pre"])[1])))
        if len(meters) == 1:
            assert "each" in r["pre"]
            meters *= length
        s, = [s for s in cells if s.meters == meters and max(s.bounds[::2]) <= x <= min(s.bounds[1::2])]
        assert r["decision"] == s.decision
        amounts, opening = [], x
        for m, local in zip(meters, s.steps):
            y = opening - RESERVE[m]
            amounts.append(y)
            if local:
                assert int(local["lo"]) <= y <= int(local["hi"])
                opening -= cost(local)
            else:
                assert y < 0
        table.compare(r["id"], topic=topic, profile=profile, span=s.identifier, gas=s.gas, cuts=cuts,
                      x=x, path=s.label, ys=joined(amounts, "/"), stop=s.stop, decision=s.decision,
                      **s.close(x, 0, cuts), links=[r["id"]])


def routes(groups, n, seq=(), before="ROOT"):
    for r in groups[len(seq)+1, before]:
        steps = seq+(r,)
        if len(steps) == n or r["decision"] == "REJECT":
            yield steps
        else:
            yield from routes(groups, n, steps, r["after"])


def split_funding(seq):
    # Reconstruct the separate, all-57 construction at the lower endpoint.
    p0 = p = RESERVE[57] + int(seq[0]["lo"])
    d, steps, moves = ADJUST, [], []
    fees = burn = delta = 0
    for i, r in enumerate(seq):
        dst = RESERVE[57] + int(r["lo"])
        transfers = []
        if p < dst:
            transfers = [dst-p]
        elif p > dst+FEE:
            transfers = [dst+FEE-p]
        elif p > dst:
            transfers = [FEE+1, dst-p-1]
        if i:
            moves.append(joined((f"{a:+}" for a in transfers), "/", "="))
        bp, bd = p, d
        for v in transfers:
            p += v - FEE*(v < 0)
            d -= v + FEE*(v > 0)
            assert min(p, d) >= RESERVE[57]
        assert p == dst
        if r["decision"] == "REJECT":
            p, d = bp, bd
            break
        p -= cost(r)
        steps.append(r)
        burn += gas(r)*PRICE
        delta += int(r["delta"])
        fees += (len(transfers)+1)*FEE
    m = REWARD*len(steps)+fees
    assert p+d+m+burn == p0+ADJUST+delta+REWARD*len(steps)
    return dict(moves=joined(moves, ">", "none"), kept_split=len(steps), split_head=PARENT+len(steps),
                split_goal=steps[-1]["goal"] if steps else "MISS", split_P=p, split_D=d, split_M=m,
                split_burn=burn, split_fees=fees, split_delta=delta)


def funded_routes(route_table, reach, topic, profile, groups, length, cells):
    lookup = defaultdict(list)
    for item in cells:
        g, x = item.cheapest()
        lookup[item.label].append((g, item.gas, x, item.identifier))
    visited = defaultdict(list)
    size = 0
    for seq in routes(groups, length):
        name = path(seq)
        g, assignment, x, key = min(lookup[name], default=("-", "-", "-", "-"))
        klass = ACCESS[2] if g == "-" else ACCESS[1] if g else ACCESS[0]
        total = prod(int(r["hi"])+1-int(r["lo"]) for r in seq) * (MAX_Y+1)**(length-len(seq))
        size += total
        end = seq[-1]
        row = route_table.compare(name, topic=topic, profile=profile, decision=end["decision"], goal=end["goal"],
            **{"class": klass}, min_credit=g, witness=key, gas=assignment, opening=x,
            y_vector=joined((r["lo"] for r in seq), "/"), state=end["after"], stop=end["stop"],
            points=total, **split_funding(seq), links=[r["id"] for r in seq])
        for r in seq:
            visited[r["id"]].append((ACCESS.index(klass), row))
    assert size == (MAX_Y+1)**length
    for group in groups.values():
        for r in group:
            choices = visited[r["id"]]
            counts = Counter(idx for idx, _ in choices)
            rank, sample = min(choices)
            reach.compare(r["id"], topic=topic, profile=profile, paths=len(choices), direct=counts[0],
                          single=counts[1], adjusted=counts[2], access=ACCESS[rank], sample=sample,
                          **{k: r[k] for k in ("step", "before", "lo", "hi", "decision", "after", "goal")},
                          links=[r["id"]])


def run():
    paths = Table("paths-12", "topic", "profile", "gas", "path")
    routes_table = Table("routes-12", "path")
    reach = Table("reach-12", "trace")
    plans = Table("plans-12", "topic", "profile", "gas", "credit", "cuts")
    cuts = Table("cuts-12", "span", "credit", "cuts_a", "cuts_b")
    matches = Table("matches-12", "left", "right")
    bindings = Table("examples-12", "case_id")
    cases = read("catalog/shared")
    histories = states = 0
    for topic, prefix in MODELS.items():
        profiles = defaultdict(lambda: defaultdict(list))
        for r in read(f"hvm/{prefix}-reuse"):
            profiles[r["profile"]][int(r["step"]), r["before"]].append(r)
        for profile, groups in profiles.items():
            length = max(k[0] for k in groups)
            states += len(groups)
            for group in groups.values():
                start = 0
                for row in group:
                    assert start == int(row["lo"]) <= int(row["hi"])
                    start = int(row["hi"]) + 1
                assert start == MAX_Y+1
            cells = []
            for meters in product(RESERVE, repeat=length):
                histories += 1
                spans = list(partition(groups, meters))
                assert sum(s.n for s in spans) == (MAX_X+1)*(MAX_G+1)
                assert sum(s.zero for s in spans) == MAX_X+1
                for span in spans:
                    span.check(paths, topic, profile)
                plans_for(plans, cuts, topic, profile, spans)
                cells.extend(spans)
            matched(matches, topic, profile, cells)
            examples(bindings, topic, profile, cells, cases, length)
            funded_routes(routes_table, reach, topic, profile, groups, length, cells)
    assert (histories, states) == (630, 226)

