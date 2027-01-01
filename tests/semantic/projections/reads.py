"""READS11. Inputs are the single-order HVM intervals and the declared order inputs."""
import re
from collections import Counter
from dataclasses import dataclass
from itertools import combinations, product

from checks import Table, read, joined

E = {57: 3263500, 58: 3492000, 99: 55955500}
Y, R, G = 10_000_000_000, 9_000_000_000, 100_000_000


@dataclass(frozen=True)
class Order:
    id: str
    lo: int
    hi: int
    ok: bool
    stop: str
    units: int
    delta: int
    effect: str
    goal: str

    @property
    def met(self):
        return self.goal == "MET"

    @property
    def cost(self):
        return 10000 + 500 * self.units - self.delta if self.ok else 0

    @property
    def result(self):
        return self.effect if self.ok else "REJECT"


RESERVE = Order("RESERVE", -Y, -1, False, "RESERVE", 0, 0, "NONE", "MISS")


def find(rows, y):
    if y < 0:
        return RESERVE
    return next(r for r in rows if r.lo <= y <= r.hi)


def ids(*rows):
    return list(dict.fromkeys(r.id for r in rows if r is not RESERVE))


def merge(intervals):
    ans = []
    for l, h in sorted(intervals):
        assert l <= h
        if ans and l <= ans[-1][1] + 1:
            ans[-1] = (ans[-1][0], max(h, ans[-1][1]))
        else:
            ans.append((l, h))
    return ans


def show(intervals):
    return joined((f"{l}..{h}" for l, h in merge(intervals)), "|")


def adjacent(intervals, top):
    return {y for lr in intervals for x in lr for y in (x-1, x, x+1) if 0 <= y <= top}


def bands(cuts, top):
    points = sorted({0, top+1} | {p for p in cuts if 0 <= p <= top})
    return [(a, b-1) for a, b in zip(points, points[1:])]


def kind(a, b):
    if not a.ok:
        return "OPEN" if b.ok else "BOTH_REJECT"
    if not b.ok:
        return "CLOSE"
    if a.effect != b.effect:
        return "ACTION"
    if a.goal != b.goal:
        return "GOAL"
    return "COST" if a.cost != b.cost else "TRACE"


# Rebuild the four families from program fragments, including work lost to a
# retry. The input balance y is already net of escrow. None of these routines
# receives a verdict, budget, HVM trace or precomputed tariff.
class Bill:
    def __init__(self):
        self.crsj = [0]*4

    def pay(self, c=0, r=0, s=0, j=0):
        for i, n in enumerate((c, r, s, j)):
            self.crsj[i] += n

    def finish(self, stop, effect, met=False, delta=0):
        return (stop, effect, "MET" if met else "MISS", delta, *self.crsj)


def live(profile, y):
    order, mode, floor = profile.split("-")
    b = Bill()
    b.pay(83, 4)
    g = y - (12 if order == "FIRST" else 0)
    if g < 0:
        return b.finish("T.debit", "NONE")
    cold = True
    for amount, threshold in ((60, 80), (8, 20)):
        b.pay(j=40)
        if g < threshold:
            b.pay(88, 4)
            continue
        if cold:
            b.pay(r=35)
            cold = False
        if g-amount < 40:
            b.pay(270, 19)
            if amount == 60 and mode == "SAVED":
                b.pay(33, 4)
            continue
        if amount == 60:
            b.pay(307, 23)
            operand = g if mode == "SAVED" else g-amount
            if operand < (72 if mode == "HOLD" else 60):
                continue
        else:
            b.pay(271, 19)
        b.pay(279, 8, 288)
        if y-amount-12 < int(floor):
            return b.finish("D.true", "NONE")
        promise = next((a for a in [60, 8] if y-a-12 >= 60), 0)
        return b.finish("-", f"A{amount}", amount == promise, -amount-12)
    return b.finish("S11.short", "NONE")


def tariff(profile, y):
    attempts = {
        "CACHED": "aKF bRE", "DIRECT": "aRE bRE", "FLEX": "aRE bRF", "HIDDEN": "aKE bRE",
        "OPEN": "aRF bRE", "REVERSE": "bRE aRE", "RIGID": "aRE bKE", "STALE": "aRE bKF",
        "STOP1": "aRX bRE", "STOP2": "aRE bRX", "SWAP": "bRE aRX",
    }
    b = Bill()
    b.pay(r=41+34)
    for n, (schedule, resume, vote) in enumerate(attempts[profile].split(), 1):
        levels = (10000, 250000, 3500000) if schedule == "a" else (100000, 4000000, 56000000)
        q = sum(y >= t for t in levels)
        k = min(3, q+1)
        b.pay(132+39*k, 5*k, 64, 40)
        b.pay(17)
        d = 1 if resume == "K" else q
        b.pay(*((361, 1, 88) if resume == "K" else (427, 1, 96) if d else (237, 1, 24)))
        if vote == "X" and d > 2:
            b.pay(82, 1)
            return b.finish(f"Main{n}.U8_1", "none")
        b.pay(*{"E": (77, 1), "F": (77, 0), "X": (83, 2)}[vote])
        if d == 2 or (d and vote == "F"):
            return b.finish("-", f"send{d}", d == 2)
    return b.finish("Select.min1", "none")


def messages(profile, y):
    sequence, payable, deferred = {
        "AFTER": ("LKUQ", "01", "2"), "COUNT": ("LN", "0c1", "2"),
        "DOUBLE": ("QKQ", "LU", "s"), "EARLY": ("LKUQ", "012", "2"),
        "HOLE": ("LKU", "01", "2"), "INSERT": ("LKULQ", "01", "2"),
        "LATE": ("LKUQ", "0", "12"), "NEST": ("LN", "01", "2"),
        "POINT": ("LKTQ", "01", "2"), "SINGLE": ("KQ", "LU", "s"),
        "SWAP": ("LKQU", "01", "2"), "ZERO": ("KZAZ", "01", "2"),
    }[profile]
    literal = dict(L=1000000, U=5000000000, Q=6000000, T=6000001, Z=0, A=1)
    limits = [literal[c] for c in sequence if c in literal]
    b = Bill()
    b.pay(r=36 if profile == "EARLY" else 35, j=160 if "N" in sequence else 40)

    def check(code):
        if code == "c":
            b.pay(33, 2)
            return len(limits) != 3
        if code == "s":
            if len(limits) != 1:
                b.pay(66, 4)
                return "0622"
            b.pay(71, 5)
            bound = limits[0]
        elif code in "LU":
            b.pay(39, 5)
            bound = literal[code]
        else:
            if int(code) >= len(limits):
                b.pay(66, 5)
                return "0621." + code
            b.pay(71, 6)
            bound = limits[int(code)]
        return y >= bound if code in "1U" else y < bound

    price = 2
    for hook, tests in (("Y2", payable), ("D", deferred)):
        b.pay(*((236, 15, 128) if hook == "Y2" else (280, 2, 88)))
        if price == 2:
            for code in tests:
                failed = check(code)
                if isinstance(failed, str):
                    return b.finish(hook+"."+failed, "paid0")
                if failed:
                    if hook == "D":
                        b.pay(2)
                        return b.finish("D.status", "paid0")
                    # Discard Y2, pay for warm Y3 and skip all retail tests.
                    price = 3
                    b.pay(238, 15, 128, 40)
                    break
        b.pay(2)
    return b.finish("-", f"paid{price}", price == 2)


def piv(profile):
    any_y = (0, Y+6000)
    w, a = (12000, 21000), (16000, 19500)
    return {
        "OFFER": ("AF BG N", w, any_y, any_y), "QUOTE": ("AF BG N", any_y, w, any_y),
        "PRIOR": ("BG AF N", w, any_y, any_y), "REVIEW": ("AF BG N", w, any_y, a),
        "CHECK": ("AF BG N", w, a, any_y), "EARLY": ("FA GB N", w, any_y, a),
        "BOTH": ("FA GB N", w, a, a), "EXACT": ("AF BG N", (0, 5999), any_y, (2000, 2000)),
        "PARK": ("AF BG N Z", any_y, (300000, 2000000), (305000, 2000000)),
        "WIDE": ("BG AF N", (2**32, Y), any_y, any_y),
        "BRIDGE": ("BG AF N Z", (300000, 53700000), any_y, any_y),
        "ADVANCE": ("AF BG R", any_y, w, any_y), "DIRECT": ("AF BG T", w, any_y, any_y),
    }[profile]


def script(profile, y):
    routes, k, receiver, drain = piv(profile)
    b = Bill()
    cold = True
    for route in routes.split():
        b.pay(j=40)
        if route == "Z":
            b.pay(49)
            return b.finish("-", "P0V0-park")
        success, p, v, paid = True, 0, 0, None
        for letter in route:
            b.pay(124, 21, j=40 if len(route) == 2 else 0)
            credit = dict(A=6000, B=2000, R=2000).get(letter, 0)
            seen = y + p + credit
            if not k[0] <= seen <= k[1]:
                success = False
                continue
            p += credit
            if not credit:
                b.pay(276, 21+(35 if cold else 0), 128)
                cold = False
                if not receiver[0] <= seen <= receiver[1]:
                    success = False
                    continue
                paid = letter
                v = dict(F=4000, G=8000, T=8000, N=10000)[letter]
        if not success:
            continue
        if v:
            b.pay(320, 9, 152)
            if not drain[0] <= y+p <= drain[1]:
                return b.finish(f"D{paid}.status", "P0V0-veto"+route)
        return b.finish("-", f"P{p}V{v}", p == 2000 and v == 8000, p)
    return b.finish("outer.min", "P0V0-none")


def cuts(topic, profile):
    if topic == "LIV":
        return [12, 68, 80, 120, 132] + [z + i for z in (20, 48, 80, 100, 120, 132) for i in (0, 12)]
    if topic == "RDR":
        return [10000, 100000, 250000, 3500000, 4000000, 56000000]
    if topic == "TIL":
        return [1, 1000000, 6000000, 6000001, 5000000000]
    assert topic == "PIV"
    return [b - c for l, h in piv(profile)[1:] for b in (l, h+1) for c in (0, 2000, 6000)]


def load():
    group = {}
    fields = {}
    for topic, family in zip(("LIV", "PIV", "RDR", "TIL"), ("live", "script", "resume", "message")):
        for r in read(f"hvm/{family}-reads"):
            v = Order(r["id"], int(r["lo"]), int(r["hi"]), r["decision"] == "ACCEPT",
                      r["stop"], sum(int(r[k]) for k in "CRSJ"), int(r["delta"]), r["effect"], r["goal"])
            rows = group.setdefault(topic + "." + r["profile"], [])
            assert v.lo == (rows[-1].hi+1 if rows else 0) and v.lo <= v.hi
            assert v.ok or (v.delta == 0 and not v.met)
            assert v.units * 500 + 10000 <= min(E.values())
            rows.append(v)
            fields[v.id] = (v.stop, v.effect, v.goal, v.delta, *(int(r[k]) for k in "CRSJ"))
    n = Counter()
    for name, rows in group.items():
        topic, profile = name.split(".")
        points = {0, Y} | {p for b in cuts(topic, profile) for p in (b-1, b) if 0 <= p <= Y}
        n[topic] += len(points)
        assert rows[-1].hi == Y and all({r.lo, r.hi} <= points for r in rows)
        for y in points | adjacent(((r.lo, r.hi) for r in rows), Y):
            assert sum(r.lo <= y <= r.hi for r in rows) == 1
            r = find(rows, y)
            model = dict(LIV=live, PIV=script, TIL=messages, RDR=tariff)[topic]
            got = model(profile, y)
            assert got == fields[r.id] and r.ok == (got[0] == "-"), (r.id, profile, y, got, fields[r.id])
    assert n == dict(LIV=336, PIV=222, RDR=154, TIL=120), n
    return group


def singles(group):
    profiles = Table("profiles-11", "topic", "profile")
    turns = Table("turns-11", "topic", "profile", "left_y")
    reserve = Table("reserves-11", "topic", "profile", "low_byte", "high_byte", "x_lo")
    examples = Table("examples-11", "case_id")
    jumps = []
    for name, rows in group.items():
        t, p = name.split(".")
        ok = merge((r.lo, r.hi) for r in rows if r.ok)
        met = merge((r.lo, r.hi) for r in rows if r.met)
        miss = merge((r.lo, r.hi) for r in rows if r.ok and not r.met)
        nok = sum(h-l+1 for l, h in ok)
        sample = next((h+1 for l, h in ok if h < Y), rows[0].hi if len(rows) > 1 else 0)
        profiles.compare(t, p, traces=len(rows), ok_bands=len(ok), met_bands=len(met),
                         accept_y=show(ok), met_y=show(met), miss_y=show(miss), accept_count=nok,
                         reject_count=Y+1-nok, met_count=sum(h-l+1 for l, h in met), sample_y=sample,
                         witness=find(rows, sample).id, links=ids(*rows))
        for a, b in zip(rows, rows[1:]):
            label = kind(a, b)
            jump = turns.compare(t, p, a.hi, right_y=b.lo, left=a.id, right=b.id, kind=label,
                                 left_result=a.result, right_result=b.result, left_goal=a.goal, right_goal=b.goal,
                                 left_U=a.units, right_U=b.units, delta_U=b.units-a.units, links=ids(a, b),
                                 left_close57=a.hi+E[57]-a.cost, right_close57=b.lo+E[57]-b.cost,
                                 cash_change=1+a.cost-b.cost)
            if label == "COST":
                assert a.delta == b.delta
                jumps.append((jump, name, a, b))
        for i, j in combinations(E, 2):
            ranges = bands((x.lo + E[m] for x in rows for m in (i, j)), Y)
            for l, h in ranges:
                a, b = find(rows, l-E[i]), find(rows, l-E[j])
                for x in adjacent([(l, h)], Y):
                    same = (find(rows, x-E[i]), find(rows, x-E[j])) == (a, b)
                    assert same == (l <= x <= h)
                reserve.compare(t, p, i, j, l, x_hi=h, low_trace=a.id, high_trace=b.id, low_effect=a.result,
                                high_effect=b.result, low_goal=a.goal, high_goal=b.goal, outcome=kind(a, b),
                                close_change=a.cost-b.cost, links=ids(a, b))
    for row in read("catalog/round11"):
        t = row["id"][:3]
        p = re.split(r"[ ,]", row["pre"])[0]
        x = int(re.search(r"P=(\d+)", row["pre"])[1])
        y = x - E[57]
        a = find(group[t+"."+p], y)
        burn = 500*a.units if a.ok else 0
        examples.compare(row["id"], topic=t, profile=p, trace=a.id, m=57, x=x, y=y, stop=a.stop,
                         decision="ACCEPT" if a.ok else "REJECT", effect=a.effect, goal=a.goal,
                         delta=a.delta, U=a.units, refund=E[57]-burn if a.ok else 0,
                         burn=burn, fee=10000 if a.ok else 0, P_close=x-a.cost,
                         M_close=800010000 if a.ok else 0, links=ids(a))
    return jumps


def triangle(n):
    return 0 if n < 0 else (n+1)*(n+2)//2


def below(l, h, z):
    # Sum the vertical cross sections. At r <= z-G all credits fit.
    full = max(0, min(h, z-G)-l+1) * (G+1)
    start, end = max(l, z-G+1), min(h, z)
    tail = max(0, end-start+1) * (2*z+2-start-end) // 2
    assert full+tail == triangle(z-l)-triangle(z-h-1)-triangle(z-l-G-1)+triangle(z-h-G-2)
    return full+tail


def pairing(table, first, second, a_rows, b_rows, m1, m2):
    count = Counter()
    ok, met, grants, failed = [], [], [], []
    for a in a_rows:
        l, h = a.lo, min(a.hi, R)
        if l > h:
            continue
        area = (h-l+1)*(G+1)
        if not a.ok:
            count["cells"] += 1
            count["no_credit_cells"] += 1
            count["fail_first"] += area
            continue
        d = E[m1] - E[m2] - a.cost
        for b in [RESERVE, *b_rows]:
            low, high = b.lo-d, b.hi-d
            g0, g1 = max(0, low-h), min(G, high-l)
            n = below(l, h, high) - below(l, h, low-1)
            assert (g0 <= g1) == (n > 0)
            if a.met and b.met:
                if n:
                    grants.append((g0, g1, m1, m2, max(l, low-g0)))
                elif low > h+G:
                    failed.append((low-h-G, m1, m2, h, G, low-h-G))
                else:
                    assert high < l
                    failed.append((l-high, m1, m2, l, 0, high-l))
            if not n:
                continue
            for g in adjacent([(g0, g1)], G):
                r0, r1 = max(l, low-g), min(h, high-g)
                assert (r0 <= r1) == (g0 <= g <= g1)
                if r0 <= r1:
                    assert b.lo <= r0+g+d <= r1+g+d <= b.hi
                    assert r0 == l or r0+g+d == b.lo
                    assert r1 == h or r1+g+d == b.hi
            area -= n
            count["cells"] += 1
            if g0 == 0:
                count["no_credit_cells"] += 1
                if b.ok:
                    ok.append((max(l, low), min(h, high)))
                    if a.met and b.met:
                        met.append(ok[-1])
            key = ("fail_escrow" if b is RESERVE else "fail_body" if not b.ok else
                   "both_met" if a.met and b.met else "accepted_miss")
            count[key] += n
        assert area == 0
    keys = ("fail_first", "fail_escrow", "fail_body", "accepted_miss", "both_met")
    assert sum(count[k] for k in keys) == (R+1)*(G+1)
    for intervals, require_met in ((ok, False), (met, True)):
        for r in adjacent(merge(intervals), R):
            a = find(a_rows, r)
            b = find(b_rows, E[m1]+r-a.cost-E[m2]) if a.ok else RESERVE
            assert any(l <= r <= h for l, h in intervals) == (a.met and b.met if require_met else a.ok and b.ok)
    link = table.compare(first, second, m1, m2, no_credit_ok=show(ok), no_credit_met=show(met),
                         links=ids(*a_rows, *b_rows), cells=count["cells"], no_credit_cells=count["no_credit_cells"],
                         **{k: count[k] for k in keys})
    return link, grants, failed


def both(group, sources):
    pairs = Table("pairs-11", "first", "second", "m1", "m2")
    funding = Table("funding-11", "first", "second")
    links = {}
    for f, s in product(group, repeat=2):
        aa, bb = group[f], group[s]
        yes, no = [], []
        for i, j in product(E, repeat=2):
            link, feasible, impossible = pairing(pairs, f, s, aa, bb, i, j)
            links[f, s, i, j] = link
            yes.extend(feasible)
            no.extend(impossible)
        grants = merge((l, h) for l, h, *_ in yes)
        for g in adjacent(grants, G):
            # Alternative fixed-credit feasibility test via direct overlap in r.
            feasible = any(max(a.lo, b.lo+E[j]-E[i]+a.cost-g) <= min(R, a.hi, b.hi+E[j]-E[i]+a.cost-g)
                           for a in aa if a.met for b in bb if b.met for i, j in product(E, repeat=2))
            assert feasible == any(l <= g <= h for l, h in grants)
        if yes:
            g, i, j, r = min((l, i, j, r) for l, _, i, j, r in yes)
            label = "CREDIT" if g else "NO_CREDIT"
            gap = 0
        elif no:
            _, i, j, r, g, gap = min(no)
            assert all(v[-1]*gap > 0 for v in no)
            label = "SHORT" if gap > 0 else "EXCESS"
        else:
            label = "NO_SECOND" if any(a.met for a in aa) else "NO_FIRST"
            funding.compare(f, s, links=ids(*aa, *bb), **{"class": label},
                            **dict.fromkeys("grants min_g gap m1 m2 x y1 trace1 y2 trace2 link".split(), "-"))
            continue
        x = E[i]+r
        a = find(aa, r)
        y = x-a.cost+g-E[j]
        b = find(bb, y)
        assert a.met and b.met == bool(yes)
        source = funding.compare(f, s, grants=show(grants), min_g=g if yes else "-", gap=gap, m1=i, m2=j,
                                 x=x, y1=r, trace1=a.id, y2=y, trace2=b.id, link=links[f, s, i, j],
                                 links=ids(*aa, *bb), **{"class": label})
        sources[source] = f, s, i, j
    return links


def loss(group, jumps, sources):
    table = Table("loss-11", "first", "second", "jump", "credit_lo")
    for jump, first, a, b in jumps:
        dl, dr = a.hi-a.cost, b.lo-b.cost
        for second, rows in group.items():
            for l, h in bands((v.lo-d for v in rows for d in (dl, dr)), G):
                u, v = find(rows, dl+l), find(rows, dr+l)
                for g in adjacent([(l, h)], G):
                    assert ((find(rows, dl+g), find(rows, dr+g)) == (u, v)) == (l <= g <= h)
                if u.ok and not v.ok:
                    source = table.compare(first, second, jump, l, left_y=a.hi, right_y=b.lo, left1=a.id, right1=b.id,
                                           paid_change=b.cost-a.cost, available_change=dr-dl, credit_hi=h,
                                           left_y2=dl+l, right_y2=dr+l, left2=u.id, right2=v.id,
                                           outcome=u.effect, stop=v.stop, links=ids(a, b, u, v))
                    sources[source] = first, second, 57, 57


def settlements(group, sources, links):
    table = Table("settlements-11", "source", "x", "credit", "cut")
    # These are the selected worked inputs. Resolve their programs, budgets and
    # pair references from the independently rebuilt losses and funding witnesses.
    for source, opening, credit, cut in list(table.rows):
        f, s, i, j = sources[source]
        x, g = int(opening), int(credit)
        y1 = x-E[i]
        a = find(group[f], y1)
        assert a.ok and (g or cut != "AFTER_G")
        p = x-a.cost
        y2 = p+g-E[j]
        b = find(group[s], y2)
        if b.ok:
            kept = "1G2" if g else "12"
        else:
            kept = {"JOIN": "", "AFTER_1": "1", "AFTER_G": "1G"}[cut]
        blocks = int(bool(kept)) + int(b.ok and cut != "JOIN")
        fees = len(kept)*10000
        retained = [r for n, r in (("1", a), ("2", b)) if n in kept]
        burn = 500*sum(r.units for r in retained)
        payer = x-sum(r.cost for r in retained)+(g if "G" in kept else 0)
        donor = 2*G-(g+10000 if "G" in kept else 0)
        miner = 8*G*blocks+fees
        assert payer+donor+miner+burn == x+2*G+8*G*blocks+sum(r.delta for r in retained)
        goals = "/".join(r.goal if n in kept else "MISS" for n, r in (("1", a), ("2", b)))
        table.compare(source, x, g, cut, link=links[f, s, i, j], first=f, second=s, m1=i, m2=j, y1=y1, trace1=a.id,
                      first_local=a.result, after_first=p, y2=y2, trace2=b.id, second_local=b.result,
                      stop=b.stop, published=kept or "-", head=899999+blocks, P_close=payer, donor_close=donor,
                      M_close=miner, burn=burn, fees=fees, goals=goals, links=ids(a, b))


def run():
    group = load()
    jumps = singles(group)
    sources = {}
    loss(group, jumps, sources)
    links = both(group, sources)
    settlements(group, sources, links)
