"""Derive all pair, width, triple and cut results from individual transitions."""
from collections import Counter
from itertools import combinations, combinations_with_replacement, permutations

from checks import Table, joined
from graph import graphs

FIELDS = {
    "UPR": "add_visits reserved_delta installed",
    "PEN": "retained_f_zhu booked_hac to_o_hac to_n_hac rights_effect",
    "ATM": "retained F_zhu",
    "TRI": "payment_HAC retained_f_zhu attempted_edit"
}


def effects(graph):
    fields = FIELDS[graph.topic].split()
    by_key = {}
    for edge in graph.edges:
        a, b = edge["source"], edge["target"]
        outcome = tuple(edge[k] for k in fields)
        if graph.topic == "TRI":
            outcome += (int(graph.nodes[b]["charge"]) - int(graph.nodes[a]["charge"]),)
        by_key[a, edge["op"]] = outcome if edge["decision"] == "ACCEPT" else None
    return by_key


class RequestOrder:
    def __init__(self, graph, source, effect, tokens):
        self.requests = tokens
        self.visits = [source]
        self.effects = []
        self.changed = []
        self.edges = []
        here = source
        for token in tokens:
            edge = graph.step[here][token]
            self.edges.append(edge["id"])
            result = effect[here, token]
            if result is None:
                break
            self.effects.append((token, result))
            if result != effect[source, token]:
                self.changed.append(token)
            here = edge["target"]
            self.visits.append(here)
        self.passed = len(self.visits) - 1
        self.complete = self.passed == len(tokens)
        self.valid = all(x in graph.valid for x in self.visits)
        self.tip = self.visits[-1] if self.complete else source
        self.outcome = tuple(sorted(self.effects))

    def tips(self):
        if self.complete:
            return (self.tip,) * 4
        # Publication before a rejection is possible only at a requested cut.
        return tuple(self.visits[max([0] + [t for t in range(1, self.passed+1) if bits[t-1] == "1"])]
                     for bits in ("00", "01", "10", "11"))


def pairs_at(g, x, effect, table):
    passed, ids = set(), {}
    for a, b in combinations(g.ops, 2):
        fwd = RequestOrder(g, x, effect, (a, b))
        rev = RequestOrder(g, x, effect, (b, a))
        if not fwd.complete and not rev.complete:
            label = "neither"
        elif fwd.complete != rev.complete:
            label = "one"
        elif fwd.tip != rev.tip:
            label = "state"
        elif fwd.outcome != rev.outcome:
            label = "effect"
        elif fwd.changed or rev.changed:
            label = "dependent"
        else:
            label = "stable"
        safe = label == "stable" and fwd.valid and rev.valid
        if safe:
            passed.add(frozenset([a, b]))
        ids[frozenset([a, b])] = table.compare(x, a, b, topic=g.topic, profile=g.profile,
            **{"class": label}, forward=joined(fwd.edges), backward=joined(rev.edges),
            ab_tip=fwd.tip, ba_tip=rev.tip, ab_first=fwd.visits[1] if fwd.passed else "-",
            ba_first=rev.visits[1] if rev.passed else "-", pair_safe=safe, links=fwd.edges + rev.edges)
    return passed, ids


def qualified(pairs, group):
    return all(frozenset(two) in pairs for two in combinations(group, 2))


def widths(g, x, effect, pairs, table):
    endpoints = {frozenset(): x} if x in g.valid else {}
    checked = 0
    for size in range(1, len(g.ops)+1):
        summary = Counter()
        example = "-"
        for group in combinations(g.ops, size):
            summary["tested"] += 1
            key = frozenset(group)
            if not qualified(pairs, group):
                continue
            summary["pair"] += 1
            prev = [(endpoints.get(key - {op}), op) for op in group]
            smaller = all(here for here, _ in prev)
            dest = {g.step[here][op]["target"] for here, op in prev if here}
            full = smaller and len(dest) == 1 and dest <= g.valid and all(
                effect[here, op] is not None and effect[here, op] == effect[x, op] for here, op in prev)
            if full:
                endpoints[key], = dest
                summary["full"] += 1
            else:
                summary["minimal" if smaller else "inherited"] += 1
                if example == "-":
                    example = joined(group)
            if size < 2:
                continue
            # Independent replay of every prefix of all pair-qualified orders.
            all_orders = x in g.valid
            by_prefix = {}
            for order in permutations(group):
                checked += 1
                here, prefix = x, frozenset()
                for op in order:
                    edge = g.step[here][op]
                    prefix |= {op}
                    if (edge["decision"] != "ACCEPT" or edge["target"] not in g.valid
                            or effect[here, op] != effect[x, op]
                            or edge["target"] != by_prefix.setdefault(prefix, edge["target"])):
                        all_orders = False
                        break
                    here = edge["target"]
            assert all_orders == full
        if size > 1:
            table.compare(x, size, topic=g.topic, profile=g.profile, subsets=summary["tested"],
                          pairwise=summary["pair"], every_prefix=summary["full"], minimal=summary["minimal"],
                          inherited=summary["inherited"], example_failure=example)
    return checked


def triple(g, x, group, pairs, ids, effect, sets, special, cuts):
    schedules = [RequestOrder(g, x, effect, w) for w in dict.fromkeys(permutations(group))]
    kept = [w for w in schedules if w.complete]
    all_tips = [t for w in schedules for t in w.tips()]
    unique = {w.tip for w in kept}
    outcomes = {w.outcome for w in kept}
    altered = sum(bool(w.changed) for w in kept)
    if len(set(group)) != 3:
        label = "repeat"
    elif not qualified(pairs, group):
        label = "prior"
    elif len(schedules) != len(kept):
        label = "reject"
    elif not all(w.valid for w in kept):
        label = "breach"
    elif len(unique) > 1:
        label = "state"
    elif len(outcomes) > 1:
        label = "effect"
    elif altered:
        label = "dependent"
    else:
        label = "stable"
    stops = Counter(w.passed for w in schedules)
    info = dict(topic=g.topic, profile=g.profile)
    links = list(dict.fromkeys(e for w in schedules for e in w.edges))
    key = sets.compare(x, joined(group), **info, classification=label, orders=len(schedules),
                       stop1=stops[0], stop2=stops[1], stop3=stops[2], complete=len(kept),
                       valid_complete=sum(w.valid for w in kept), endpoints=len(unique),
                       outcomes=len(outcomes), altered=altered, split_sensitive=sum(len(set(w.tips()))>1 for w in schedules),
                       all_tips=len(set(all_tips)), invalid_layouts=sum(t not in g.valid for t in all_tips),
                       lost_layouts=sum(t not in g.finish for t in all_tips), links=links)
    for w in schedules:
        tips = w.tips()
        word = joined(w.requests)
        columns = dict(zip(("tip_00", "tip_01", "tip_10", "tip_11"), tips))
        if label not in ("stable", "prior", "repeat"):
            special.compare(x, word, **info, group_id=key, first=w.edges[0], second=w.edges[1],
                            third=w.edges[2], passed=w.passed, result=label, changed=joined(w.changed),
                            solo_targets=joined(g.step[x][op]["target"] for op in w.requests),
                            pair_ids=joined(ids[frozenset(pair)] for pair in combinations(w.requests, 2)),
                            valid_tip=w.tip in g.valid, **columns, links=w.edges)
        valid, viable = ["".join(str(int(n in domain)) for n in tips) for domain in (g.valid, g.finish)]
        if len(set(valid)) == len(set(viable)) == 1:
            continue
        mode = "viability" if len(set(valid)) == 1 else "history" if len(set(viable)) == 1 else "both"
        cuts.compare(x, word, **info, group_id=key, reached=joined(w.edges), failed=w.requests[w.passed],
                     successful=w.passed, **columns, valid_bits=valid, viable_bits=viable, mode=mode, links=w.edges)
    return len(schedules)


def run():
    pair_table = Table("orders-08", "source", "a", "b")
    width_table = Table("width-08", "source", "width")
    sets = Table("sets-08", "source", "tokens")
    special = Table("triples-08", "source", "word")
    cuts = Table("cuts-08", "source", "word")
    triples = permutations_seen = 0
    for topic, models in graphs():
        if topic not in FIELDS:
            continue
        for g in models:
            effect = effects(g)
            for x in g.nodes:
                pairs, ids = pairs_at(g, x, effect, pair_table)
                permutations_seen += widths(g, x, effect, pairs, width_table)
                for group in combinations_with_replacement(g.ops, 3):
                    triples += triple(g, x, group, pairs, ids, effect, sets, special, cuts)
    assert triples == 143792 and permutations_seen == 575406

