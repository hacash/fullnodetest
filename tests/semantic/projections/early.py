"""Compare the early finite products, separation groups and successor claims.

The inputs are the product rows and the field priorities in SEPARATION*.md.
No example, group, route or state from the four output tables drives a search.
"""
import re
from collections import Counter, defaultdict, deque
from itertools import combinations
from operator import itemgetter

from checks import BASE, Table, read


# File, input arity, acceptances, rejections. The first sixteen products
# establish the earlier cumulative matrix boundary in MATRICES.md.
FIRST = {
    "catalog/leases": (4, 358, 622),
    "catalog/gates": (4, 85, 644),
    "hvm/aliases": (5, 158, 82),
    "hvm/consent": (7, 46, 338),
    "hvm/exits": (4, 291, 45),
    "hvm/settlement": (7, 128, 256),
    "hvm/rounding": (5, 1216, 224),
    "hvm/relay": (4, 62, 48),
    "hvm/budget": (5, 184, 200),
    "hvm/custody": (4, 43, 57),
    "hvm/fractions": (6, 122, 70),
    "hvm/rebates": (4, 111, 105),
    "hvm/status-space": (5, 276, 252),
    "hvm/drain": (5, 234, 198),
    "hvm/claims": (4, 2224, 896),
    "hvm/entry-stack": (3, 51, 117),
}
ROUND5 = {
    "RNT": ("reentrance", 4, 204, 216),
    "BND": ("bindings", 6, 200, 270),
    "LCK": ("stamps", 6, 586, 566),
    "PRV": ("provider-switch", 5, 272, 112),
    "FUS": ("weave", 7, 216, 112),
}
ROUND6 = {
    "CLR": ("clearing", 7, 416, 448),
    "MND": ("mandates", 6, 608, 352),
    "DUE": ("due", 5, 426, 294),
    "VST": ("vintage", 5, 876, 660),
    "TTL": ("titles", 7, 492, 468),
    "TAG": ("tickets", 7, 328, 156),
}


def source(path, arity, accepts, rejects):
    rows = read(path)
    axes = list(rows[0])[1:arity+1]
    assert len({r["id"] for r in rows}) == len(rows)
    assert len({itemgetter(*axes)(r) for r in rows}) == len(rows), (path, axes)
    assert Counter(r["decision"] for r in rows) == dict(ACCEPT=accepts, REJECT=rejects)
    check_matrix(path, rows)
    return axes, rows


def layers(topic, axes, header, sixth):
    # The guide defines which fee, charge, and local fields are excluded.
    text = (BASE / "review" / ("SEPARATION6.md" if sixth else "SEPARATION.md")).read_text()
    section = text.split("### " + ("[" + topic + "]" if sixth else topic))[1].split("\n#")[0]
    fields = {"DECISION": ["decision"]}
    for line in section.splitlines():
        if line.startswith("- "):
            name = line.split()[1].strip("*")
            keys = " ".join(re.findall(r"`([^`]+)`", line)).split()
            if name == "INPUT":
                assert keys == axes
            else:
                fields[name] = keys
    target = "DECISION PAYMENT STATE HISTORY " + ("OBLIGATION " if sixth else "") + "LOCAL METER"
    assert list(fields) == target.split()
    keys = [k for group in fields.values() for k in group]
    assert len(set(keys)) == len(keys) and set(keys) <= header.keys() - set(axes)
    return fields


def difference(a, b, fields):
    for name, keys in fields.items():
        for k in keys:
            if a[k] != b[k]:
                return name, k, a[k], b[k]
    return "TIED", "-", "-", "-"


def fact(r, topic):
    if topic == "MND":
        assert r["retained"] == "MJT" and r["policy"] == "CARRY"
        signers = len(set(r["release"]) & {"Y", "Z"})
        who, amount = r["claim"]
        payment = int(r[who + "_HAC"])
        assert payment == int(amount) and int(r["A_HAC"]) == 6-payment
        return "T_trustees", signers, "unapproved_HAC", payment if signers < 2 else 0
    assert topic == "TTL" and r["retained"] == "TJ"
    initial = r["buyers"][r["offer"].index("a")]
    owner = {"V": "C", "C": "V"}[initial] if r["move"] == "inT" else initial
    award, sub_zhu = divmod(int(r["C_zhu"]), 100_000_000)
    assert sub_zhu == 6 and award + int(r["S_HAC"]) + int(r["A_HAC"]) == 9
    return "owner_at_T_close", owner, "C_due_HAC", max(0, (2 if owner == "C" else 0)-award)


def compare_fact(table, topic, axis, a, b):
    assert a["decision"] == b["decision"] == "ACCEPT"
    observation, left, obligation, x = fact(a, topic)
    observed, right, claim, y = fact(b, topic)
    assert observation == observed and claim == obligation and left != right and x != y
    assert (str(x), str(y)) == (a[obligation], b[obligation])
    table.compare(a["id"], b["id"], topic=topic, axis=axis, decision="ACCEPT",
                  retained=a["retained"], observation=observation, fact_left=left,
                  fact_right=right, requirement=obligation, value_left=x, value_right=y,
                  unit="HAC", links=[a["id"], b["id"]])


def separate(products, facts=None):
    sixth = facts is not None
    table = Table("separation-06" if sixth else "separation", "topic", "axis", "left", "right", "layer")
    counts = Counter()
    payment_ties = prefixes = 0
    for topic, (path, *config) in products.items():
        axes, rows = source("hvm/" + path, *config)
        fields = layers(topic, axes, rows[0], sixth)
        if sixth:
            prefixes += sum(r["decision"] == "REJECT" and int(r["blocks"]) > 0 for r in rows)
        pairs = set()
        for axis in axes:
            groups = defaultdict(list)
            for r in rows:
                groups[tuple(r[k] for k in axes if k != axis)].append(r)
            totals = defaultdict(list)
            for group in groups.values():
                for a, b in combinations(sorted(group, key=itemgetter(axis)), 2):
                    layer, *example = difference(a, b, fields)
                    key = (a[axis], b[axis], layer)
                    totals[key].append((a["id"], b["id"], *example))
                    counts[layer] += 1
                    pairs.add(tuple(sorted([a["id"], b["id"]])))
                    if sixth and layer not in {"DECISION", "PAYMENT"}:
                        payment_ties += any(a[k] != b[k] for k in fields["OBLIGATION"])
                    if layer == "OBLIGATION":
                        compare_fact(facts, topic, axis, a, b)
            for key, examples in totals.items():
                a, b, col, x, y = examples[0]
                # All members are dependencies, including groups in which the
                # column distinguishing the first pair is not universal.
                refs = dict.fromkeys(i for pair in examples for i in pair[:2])
                table.compare(topic, axis, *key, pairs=len(examples), example_left=a,
                              example_right=b, column=col, value_left=x, value_right=y, links=refs)
        coords = [(r["id"], itemgetter(*axes)(r)) for r in rows]
        # Compare every unordered pair independently to check sparse products.
        direct = set()
        for (a, x), (b, y) in combinations(coords, 2):
            if sum(l != r for l, r in zip(x, y)) == 1:
                direct.add(tuple(sorted([a, b])))
        assert direct == pairs
    if sixth:
        assert prefixes == 849 and payment_ties == 1353
        assert counts == dict(DECISION=8194, PAYMENT=8124, STATE=2659, HISTORY=4113,
                              OBLIGATION=76, LOCAL=8966, TIED=7528)
    else:
        assert counts == dict(DECISION=3662, PAYMENT=1890, STATE=1840, HISTORY=1182,
                              LOCAL=3834, METER=392, TIED=5027)


def ledger(plan, state):
    rev, c, d = state
    qc, qd = (3, 5) if rev else dict(PIN=(3, 5), LIVE=(5, 5), POOL=(4, 4), SWAP=(5, 3))[plan]
    x, y, cash = max(0, qc-c), max(0, qd-d), 8-c-d
    steps = {"C": (rev, c+x, d) if x <= cash else state, "D": (rev, c, d+y) if y <= cash else state}
    if not rev:
        steps["R"] = (1, c, d)
    return x, y, steps


def vintage():
    table = Table("vintage-closure", "plan", "revision", "C_zhu", "D_zhu")
    reached, spans = {}, Counter()
    for plan in ("PIN", "LIVE", "POOL", "SWAP"):
        def name(state):
            return plan + "-" + "".join(map(str, state)) if state is not None else "-"

        start = (0, 0, 0)
        paths, reverse = {start: ""}, defaultdict(set)
        queue = deque([start])
        while queue:
            x = queue.popleft()
            for op, y in ledger(plan, x)[2].items():
                reverse[y].add(x)
                if y not in paths:
                    paths[y] = paths[x] + op
                    queue.append(y)
        # Fill the distance from all solvent, fully paid endpoints backwards.
        length = {s: 0 for s in paths if s[1:] == (3, 5)}
        queue = deque(length)
        while queue:
            y = queue.popleft()
            for x in reverse[y]:
                if x not in length:
                    length[x] = length[y] + 1
                    queue.append(x)
        for state, witness in paths.items():
            rev, c, d = state
            cash, due_c, due_d = 8-c-d, max(0, 3-c), max(0, 5-d)
            debt = due_c + due_d
            q1, q2, edges = ledger(plan, state)
            excess = max(c-3, 0) + max(d-5, 0)
            topup = max(0, debt-cash)
            assert (state in length) == (topup == 0)
            spans[length.get(state, "impossible")] += 1
            it, route = state, ""
            while length.get(it):
                op, it = next((op, y) for op, y in ledger(plan, it)[2].items()
                              if length.get(y) == length[it]-1)
                route += op
            table.compare(plan, rev, c, d, id=name(state), A_zhu=cash, due_C=due_c, due_D=due_d,
                          excess=excess, min_topup=topup, witness=witness or "start",
                          quote_C=q1, quote_D=q2, C_successor=name(edges["C"]),
                          D_successor=name(edges["D"]), R_successor=name(edges.get("R")),
                          fulfilled=debt == 0, shortest_settlement=route or ("impossible" if debt else "done"))
            reached[name(state)] = [cash, due_c, due_d, excess, topup]
    assert spans == {0: 5, 1: 12, 2: 8, 3: 5, "impossible": 10}
    for r in read("hvm/vintage"):
        key = r["plan"] + "-" + r["A_rev"] + r["C_zhu"] + r["D_zhu"]
        assert key == r["node"]
        assert reached[key] == [int(r[k]) for k in ("A_zhu", "due_C", "due_D", "excess", "min_topup")]


def run():
    for path, params in FIRST.items():
        source(path, *params)
    separate(ROUND5)
    separate(ROUND6, Table("facts-06", "left", "right"))
    vintage()


def check_matrix(path, rows):
    """The independent reconstructions and count partitions in MATRICES.md."""
    accepted = [r for r in rows if r["decision"] == "ACCEPT"]
    rejected = [r for r in rows if r["decision"] == "REJECT"]

    def counts(group, field, values):
        assert Counter(r[field] for r in group) == values, (path, field)

    def split(group, *keys):
        groups = defaultdict(list)
        for row in group:
            groups[itemgetter(*keys)(row)].append(row)
        return groups.values()

    match path.split("/")[-1]:
        case "leases":
            counts(accepted, "boundary", dict(KEEP=122, DROP=122, SPLIT=114))
            kept = [r for r in accepted if r["boundary"] == "KEEP"]
            counts(kept, "age", {"1": 34, "74": 34, "75": 18, "149": 18, "150": 18})
        case "gates":
            counts(accepted, "full_demand", dict(zip("514 554 563 748 757 788 797".split(),
                                                      [28, 30, 6, 8, 6, 5, 2])))
            assert all((int(r["budget"]) >= int(r["full_demand"])) == (r["decision"] == "ACCEPT")
                       for r in rows)
        case "aliases":
            counts(accepted, "site", dict(DIRECT=80, NOW=60, FINAL=18))
        case "consent":
            for rs in split(rows, "site"):
                assert len(rs) == 128 and sum(r["route"] == "static" for r in rs) == 110
            counts(accepted, "route", dict(fallback=14, deliver=32))
            counts([r for r in rows if r["route"] == "dynamic"], "site", dict(MAIN=2, PAY=6))
        case "exits":
            counts(accepted, "site", dict(DATA=42, FINAL=33,
                    **dict.fromkeys("PASS LOCK PERMIT PAY PARENT RESUME".split(), 36)))
        case "settlement":
            counts(accepted, "order", dict(IUTW=64, ITUW=32, ITWU=32))
            counts(rejected, "stop", dict(U=96, T=80, W=80))
            for r in rows:
                stop = r["order"].find(r["stop"])
                keep = 4 if stop == -1 else r["cuts"][:stop].rfind("1")+1
                assert r["surviving_ids"] == (r["order"][:keep] or "∅")
                assert int(r["ordinary_fees_zhu"]) == keep*10000
        case "rounding":
            for rs in split(accepted, "program", "layout"):
                one = rs[0]["program"] == "TX" and rs[0]["layout"] == "ONE"
                assert len(rs) == (160 if one else 132)
                assert sum(r["rounding"] != "Exact" for r in rs) == 128
        case "relay":
            counts(accepted, "stage", dict(ROOT=6, TAIL=6, AFTER=15, LOCK=14, HOOK=12, FINAL=9))
        case "budget":
            counts(accepted, "order", dict(DUT=92, DTU=92))
            counts(rejected, "stop", {"U approval": 92, "T deferred": 94, "U price": 14})
            counts([r for r in rejected if r["stop"] == "U price"], "order", dict(DUT=8, DTU=6))
        case "custody":
            counts(accepted, "position", dict(BEFORE=8, HELD=4, AFTER=10, SAME=7, NEXT=14))
        case "fractions":
            counts(rejected, "blocks", {"0": 35, "1": 35})
            assert Counter(len(g) for g in split(accepted, "bill", "age", "gift_tick")) == {16: 5, 6: 7}
        case "rebates":
            counts(rejected, "stop", {"X surcharge": 88, "fee": 17})
            counts([r for r in rows if r["stop"] != "X surcharge"], "path", dict(KEEP=64, SAME=32, MISS=32))
        case "status-space":
            counts(rejected, "stop", dict(d=216, q=36))
        case "drain":
            for g in split(accepted, "p", "n"):
                counts(g, "route", dict(keep=8, direct=4, again=1))
        case "claims":
            counts(rejected, "policy", dict(READ=14*32, FLAG=5*32, DELTA=9*32))
        case "entry-stack":
            counts(accepted, "path", dict(delivery=40, fallback=11))
            counts(rejected, "path", {"admission": 100, "status fault": 11, "cleanup failure": 6})
        case "reentrance":
            counts(accepted, "settlement", dict(full=192, replace=12))
        case "bindings":
            counts(accepted, "ending", dict(Pay=100, Retry=100))
            counts(rejected, "ending", dict(Pay=170, Veto=100))
        case "stamps":
            counts(rows, "second_route", {"lock refuses": 32, "memory fault": 12, "deliver": 277,
                   "receiver refuses": 277, "receiver fault": 277, "cleanup refuses": 277})
        case "provider-switch":
            counts(rejected, "first_stop", {"U miss": 32, "T miss": 16, "T Deferred": 64})
        case "weave":
            for g in split(accepted, "order", "cut"):
                counts(g, "selection", {"01": 6, "02": 48})
            counts(rejected, "stop", {"status type": 64, "a absent": 32, "audit": 8, "pop": 4, "unbound": 4})
        case "clearing":
            counts(accepted, "layout", dict(JOIN=208, SAME=104, CUT=104))
            counts(accepted, "promise", dict(empty=144, open=224, cured=12, even=36))
        case "mandates":
            counts(rows, "outcome", dict(pay=256, recover=352, reject=352))
            counts(rows, "route_difference", dict(same=928, denied=8, divert=8, stale=16))
        case "due":
            counts(rejected, "stop", {"B.Deferred.true": 213, "D.SLOAD.559": 81})
            counts(accepted, "outcome", dict(HONORED=166, PENDING=213, MISPAID=47))
        case "vintage":
            counts(rejected, "stop", {"1 receiver": 192, "1 Deferred": 192, "2 Deferred": 84, "R Change": 192})
            assert sum(int(r["min_topup"]) > 0 for r in accepted) == 168
            assert sum(int(r["min_topup"]) > 0 for r in rejected) == 38
        case "titles":
            counts(rejected, "first_stop", {"TEX residual": 240, "J Permit": 156, "T Deferred": 72})
        case "tickets":
            counts(rejected, "stop", {"B foreign": 4, "A Deferred": 64, "J Permit": 88})
        case _:
            raise AssertionError(path)
