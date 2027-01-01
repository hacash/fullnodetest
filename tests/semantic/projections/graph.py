"""Reachability, guaranteed completion, and distinguishability of orders.

The fixed graphs are input. Their transitions also have strict signed tests.
No field in a review table is used to choose the outcome of a search.
"""
from collections import Counter, defaultdict, deque
from itertools import combinations

from checks import Table, read, joined

MODELS = dict(RQA="quota", GRT="grant", EVO="evolution", ORD="order",
              UPR="upgrade", PEN="pending", ATM="atomic", TRI="triple")
ARITY = dict(RQA=7, GRT=5, EVO=8, ORD=27, UPR=8, PEN=8, ATM=8, TRI=6)


def reach(sources, neighbors, within):
    # Set-independent distances. Edge ordering is applied only at reconstruction.
    queue = deque(s for s in sources if s in within)
    distance = dict.fromkeys(queue, 0)
    while queue:
        x = queue.popleft()
        for other in neighbors[x]:
            if other in within and other not in distance:
                distance[other] = distance[x] + 1
                queue.append(other)
    return distance


class Graph:
    def __init__(self, topic, nodes, edges):
        self.topic = topic
        self.nodes = {n["id"]: n for n in nodes}
        self.profile, = {n["profile"] for n in nodes}
        self.start, = [n["id"] for n in nodes if n["start"] == "1"]
        self.all = set(self.nodes)
        self.valid = {n["id"] for n in nodes if n["valid"] == "1"}
        self.goal = {n["id"] for n in nodes if n["goal"] == "1"}
        self.good = self.valid & self.goal
        self.edges = edges
        self.step = {n: {} for n in self.nodes}
        self.back = {n: set() for n in self.nodes}
        self.forward = {n: [] for n in self.nodes}
        self.moves = {n: [] for n in self.nodes}
        for e in edges:
            a, op, b = e["source"], e["op"], e["target"]
            assert op not in self.step[a] and b in self.all
            self.step[a][op] = e
            if e["decision"] == "REJECT":
                assert a == b
                continue
            assert e["decision"] == "ACCEPT"
            assert a in self.valid or b not in self.valid, (a, b)
            self.forward[a].append(b)
            self.back[b].add(a)
            self.moves[a].append(e)
        self.ops = tuple(self.step[self.start])
        assert len(self.ops) == ARITY[topic]
        assert all(tuple(actions) == self.ops for actions in self.step.values())
        self.from_start = self.walk(self.start)
        assert set(self.from_start) == self.all
        for x, route in self.from_start.items():
            assert self.nodes[x]["witness"] == joined(route), (topic, x, route)
        self.finish = self.distances(self.good, self.valid)
        self.any_goal = self.distances(self.goal)
        self.breach = self.distances(self.all - self.valid)
        self.loss = self.distances(self.all - self.finish.keys())
        self.retained = self.all - self.distances(self.all - self.good).keys()
        # A second, forward deletion method checks the closure independently.
        candidate = self.good
        while True:
            new = {x for x in candidate if all(t in candidate for t in self.forward[x])}
            if new == candidate:
                break
            candidate = new
        assert candidate == self.retained
        self.levels = [self.distances(candidate, self.valid)]
        while True:
            last = self.levels[-1]
            can_choose = {x for x in self.valid if all(t in last for t in self.forward[x])}
            rank = self.distances(candidate, can_choose)
            assert rank.keys() <= last.keys()
            if rank.keys() == last.keys():
                assert rank == last
                break
            self.levels.append(rank)

    def walk(self, src):
        seen = {src: ()}
        queue = deque([src])
        while queue:
            x = queue.popleft()
            for e in self.moves[x]:
                y = e["target"]
                if y not in seen:
                    seen[y] = (*seen[x], e["op"])
                    queue.append(y)
        return seen

    def distances(self, targets, within=None):
        return reach(targets, self.back, self.all if within is None else within)

    def choices(self, n, dist):
        return [e for e in self.moves[n]
                if n in dist and dist.get(e["target"]) == dist[n] - 1]

    def path(self, n, dist, ids=False):
        if n not in dist:
            return "never"
        out = []
        while dist[n]:
            e = self.choices(n, dist)[0]
            out.append(e["id" if ids else "op"])
            n = e["target"]
        return joined(out, ">" if ids else ",", "here")

    def cycle(self, x, restricted):
        within = self.valid - self.goal if restricted else self.all
        ranks = self.distances([x], within)
        if not ranks:
            return "never"
        best = min((e for e in self.moves[x] if e["target"] != x and e["target"] in ranks),
                   key=lambda e: ranks[e["target"]], default=None)
        return "never" if not best else best["op"] + "," + self.path(best["target"], ranks)

    def classify(self, table, profiles, obstructions, positions):
        counts = Counter()
        first, second, last = self.levels[0], self.levels[min(1, len(self.levels) - 1)], self.levels[-1]
        for edge in self.edges:
            a, b = edge["source"], edge["target"]
            if edge["decision"] == "REJECT":
                result = "REJECT"
            elif a not in first:
                result = "OUTSIDE"
            elif b not in self.valid:
                result = "BREAK"
            elif b not in first:
                result = "LOSE"
            elif first[b] < first[a]:
                result = "ADVANCE"
            elif a == b:
                result = "STAY"
            else:
                result = "PRESERVE"
            counts[result] += 1
            table.compare(edge["id"], topic=self.topic, profile=self.profile, source=a, target=b,
                          op=edge["op"], decision=edge["decision"], before=first.get(a, "-"),
                          after=first.get(b, "-"), outcome=result, next_turn=b in second, links=[edge["id"]])
        profiles.compare(self.topic, self.profile, start=self.start, nodes=len(self.all),
                         valid=len(self.valid), goals=len(self.goal), clean_goals=len(self.good),
                         retained=len(self.retained), finish_once=len(self.finish), durable=len(first),
                         one_turn=len(second), any_finite=len(last), rejected=counts["REJECT"],
                         accepted=len(self.edges)-counts["REJECT"], stays=counts["STAY"],
                         preserves=counts["PRESERVE"], reaches=counts["ADVANCE"],
                         loses=counts["LOSE"], breaks=counts["BREAK"])
        for x in self.nodes:
            budget = max((j for j, rank in enumerate(self.levels) if x in rank), default=-1)
            routes = [self.path(x, rank, True) for rank in self.levels]
            choices = self.choices(x, self.levels[budget])
            evidence = "-"
            if x not in self.valid:
                reason = "INVALID"
            elif x not in self.finish:
                reason = "CANNOT_FINISH"
            elif x not in first:
                reason = "TEMPORARY"
            elif x in self.retained:
                reason = "RETAINED"
            elif x in last:
                reason = "RESPOND"
                evidence = choices[0]["id"]
            else:
                lost = [e for e in self.moves[x] if e["target"] not in self.levels[budget]]
                reason = "OTHER_FIRST" if lost else "NO_CONTINUATION"
                evidence = joined((e["id"] for e in (lost or self.moves[x])), "|")
                obstructions.compare(x, topic=self.topic, profile=self.profile, level=budget+1,
                                     reason=reason, evidence=evidence)
            positions.compare(x, topic=self.topic, profile=self.profile, start=x == self.start,
                             valid=x in self.valid, goal=x in self.goal, retained=x in self.retained,
                             finish_once=self.path(x, self.finish, True), durable=routes[0],
                             one_turn=self.path(x, second, True), any_finite=routes[-1],
                             tolerance="ALL" if x in last else ("-" if budget < 0 else budget),
                             choice=joined((e["id"] for e in choices), "|"), reason=reason,
                             evidence=evidence, routes_by_budget=joined(routes, "|"))


    def routes(self, r7, r8, loss):
        for x in self.nodes:
            start = joined(self.from_start[x], empty="here")
            finish = self.path(x, self.finish)
            anywhere = self.path(x, self.any_goal)
            breach = self.path(x, self.breach)
            lost = self.path(x, self.loss)
            facts = dict(topic=self.topic, profile=self.profile, valid=x in self.valid, goal=x in self.goal)
            forward = self.walk(x)
            for rank in [self.finish, self.any_goal, self.breach, self.loss, self.levels[0]]:
                # Independently confirm each reverse search by a forward BFS.
                steps = min((len(path) for n, path in forward.items() if rank.get(n) == 0), default=None)
                assert steps == rank.get(x)
            if self.topic in LENSES:
                reverse = self.distances({x})
                group = min(forward.keys() & reverse.keys())
                r7.compare(x, **facts, from_start=start, to_goal=anywhere, to_valid_goal=finish,
                           to_breach=breach, to_loss=lost, to_sealed=self.path(x, self.levels[0]),
                           future_safe=x not in self.breach, state_group=group, cycle=self.cycle(x, True))
                for e in self.moves[x]:
                    y = e["target"]
                    if x in self.finish and y not in self.finish:
                        loss.compare(e["id"], topic=self.topic, profile=self.profile, source=x, target=y,
                                     op=e["op"], witness=joined((*self.from_start[x], e["op"])),
                                     before_plan=finish, after_plan=self.path(y, self.any_goal),
                                     valid_after=y in self.valid, links=[e["id"]],
                                     immediate_effect="stranded" if y in self.valid else "breach")
            else:
                r8.compare(x, **facts, begin=start, correct_finish=finish, any_finish=anywhere,
                           first_breach=breach, first_loss=lost, lost=x not in self.finish,
                           cycle=self.cycle(x, False))


# Explicit projections keep equal balances and equal obligations separate.
LENSES = {
    "RQA": ("A_HAC", "k g h e A_HAC", "paid_HAC", "member guest"),
    "GRT": ("script_hac receiver_hac", "status_b script_hac receiver_hac bound_script library_sentinel",
            "paid_hac retained_f_zhu", "phase holder open_hac old_hac fresh_hac stale_hac"),
    "EVO": ("quote", "A_rev L_rev A_k A_a A_m quote provider", "retained_txs", "quote A_m"),
    "ORD": ("A_HAC X_HAC Y_HAC Z_HAC", "enrolled q_byte A_HAC X_HAC Y_HAC Z_HAC", "F_zhu", "paid owed")
}
PARTITIONS = {
    "RQA": [(73, 4), (209, 4), (209, 2), (139, 4)],
    "GRT": [(4, 3), (15, 3), (15, 3), (16, 3)],
    "EVO": [(17, 2), (19, 2), (42, 2), (41, 2)],
    "ORD": [(125, 7), (131, 5), (131, 3), (228, 5)]
}


def distinguish(topic, graphs, history, obs):
    service, records, amounts, promise = [s.split() for s in LENSES[topic]]
    nodes = {x: r for g in graphs for x, r in g.nodes.items()}
    step = {x: row for g in graphs for x, row in g.step.items()}
    ops, = {g.ops for g in graphs}

    def read_fields(record, keys):
        return tuple(record[k] for k in keys)

    def search(left, right, nkeys, ekeys):
        roots = (left, right)
        seen = {roots}
        queue = deque([(roots, ())])
        for k in nkeys:
            if nodes[left][k] != nodes[right][k]:
                return ("different", "here", left, right, k, nodes[left][k], nodes[right][k], 1)
        while queue:
            (a, b), prefix = queue.popleft()
            for op in ops:
                x, y = step[a][op], step[b][op]
                pair = (x["target"], y["target"])
                for content, other, keys in ((x, y, ekeys), (nodes[pair[0]], nodes[pair[1]], nkeys)):
                    for k in keys:
                        if content[k] != other[k]:
                            return ("different", joined((*prefix, op)), x["id"], y["id"],
                                    k, content[k], other[k], len(seen))
                if pair not in seen:
                    seen.add(pair)
                    queue.append((pair, (*prefix, op)))
        return ("equal", "never", "-", "-", "-", "-", "-", len(seen))

    def group(keys):
        index = {}
        return {x: index.setdefault(value, len(index)) for x, value in keys.items()}

    def partition(node_keys, edge_keys):
        parts = group({x: read_fields(row, node_keys) for x, row in nodes.items()})
        depth = 0
        while True:
            after = group({x: (parts[x], tuple((read_fields(e, edge_keys), parts[e["target"]])
                                             for e in step[x].values())) for x in nodes})
            if parts == after:
                return parts, depth
            parts = after
            depth += 1

    for i, (lens, keys) in enumerate([("Decision", []), ("Service", service), ("Records", records),
                                       ("Promise", promise + ["goal", "valid"])]):
        edge_keys = ["decision"] + (amounts if lens in {"Service", "Records"} else [])
        parts, depth = partition(keys, edge_keys)
        assert (len(set(parts.values())), depth) == PARTITIONS[topic][i]
        for a, b in combinations(graphs, 2):
            outcome, path, l, r, field, lv, rv, seen = search(a.start, b.start, keys, edge_keys)
            assert (outcome == "equal") == (parts[a.start] == parts[b.start])
            obs.compare(topic, a.profile, b.profile, lens, relation=outcome, shortest=path,
                        left_ref=l, right_ref=r, field=field, left_value=lv, right_value=rv,
                        pairs_seen=seen, links=[] if l == "-" else [l, r])
        if lens != "Records":
            continue
        for g in graphs:
            by_observation = defaultdict(list)
            for x, row in g.nodes.items():
                by_observation[read_fields(row, records)].append(x)
            for equal in by_observation.values():
                for a, b in combinations(equal, 2):
                    assert parts[a] == parts[b]
                    result = search(a, b, keys, edge_keys)
                    assert result[0] == search(a, b, service, edge_keys)[0] == "equal"
                    history.compare(a, b, topic=topic, profile=g.profile,
                                    left_path=joined(g.from_start[a], empty="here"),
                                    right_path=joined(g.from_start[b], empty="here"),
                                    left_valid=a in g.valid, right_valid=b in g.valid,
                                    left_goal=a in g.goal, right_goal=b in g.goal,
                                    obligation_left=joined(read_fields(nodes[a], promise)),
                                    obligation_right=joined(read_fields(nodes[b], promise)),
                                    left_safe_route=g.path(a, g.finish), right_safe_route=g.path(b, g.finish),
                                    equal_pairs=result[7])


def graphs():
    for topic, prefix in MODELS.items():
        groups = defaultdict(list)
        for node in read(f"hvm/{prefix}-nodes"):
            groups[node["profile"]].append(node)
        edges = read(f"hvm/{prefix}-edges")
        unique = {e["id"] for e in edges}
        assert len(unique) == len(edges)
        result = []
        for nodes in groups.values():
            ids = {n["id"] for n in nodes}
            result.append(Graph(topic, nodes, [e for e in edges if e["source"] in ids]))
        assert sum(len(g.edges) for g in result) == len(edges)
        yield topic, result


def run():
    profiles = Table("profiles-final", "topic", "profile")
    moves = Table("admission-final", "edge")
    obs = Table("observations-07", "topic", "left_profile", "right_profile", "lens")
    histories = Table("histories-07", "left", "right")
    lost = Table("loss-07", "edge")
    r7 = Table("routes-07", "node")
    r8 = Table("routes-08", "node")
    pos = Table("positions-final", "node")
    obstacles = Table("obstructions-final", "node")
    for topic, models in graphs():
        for g in models:
            g.classify(moves, profiles, obstacles, pos)
            g.routes(r7, r8, lost)
        if topic in LENSES:
            distinguish(topic, models, histories, obs)

