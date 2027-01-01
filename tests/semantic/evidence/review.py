"""Review links, signed histories and graph classifications against the frozen tables."""
import csv
import hashlib
import itertools
from collections import Counter, defaultdict
from pathlib import Path
import re
import sys

from journals import by_id, journal, read, source, tsv
from results import interpret

NOTES = ("ledger-challenge", "vm-challenge", "ledger-reach", "cost-reach",
         "entry-reach", "hvm-map", "ledger-map", "contrasts")
NAMES = (*NOTES, "continuity", "obstructions-final", "profiles-final")
GRAPHS = dict(RQA="quota", GRT="grant", EVO="evolution", ORD="order",
              UPR="upgrade", PEN="pending", ATM="atomic", TRI="triple")
GROUPED = dict(GRT="GRANT", ORD="ORDER", PEN="PENDING", TRI="TRIPLE")
EVIDENCE = {"FRC": "fractions", "HLD": "custody", "RBT": "rebates",
            "BUD": "budget", "RLY": "relay"}
SIGNED = {"STRICT_EXECUTION", "VALIDATED_HEADER"}
H = 900000


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def combined(items):
    return digest("\n".join(items).encode())


def anchors(name, row):
    if name == "ledger-map":
        return row["positive"], row["contrast"]
    if name.endswith("-reach"):
        return [row["id"]]
    return re.split("[+,]", row["cases"])


def field_list(items):
    return " | ".join(str(x) for x in items) or "-"


def values(table, row, line, identity, *, method, result, refs, observed, expected,
           cost, projection, qualification, evidence, scope, reasons="-"):
    return dict(table=table, line=line, key=identity,
                row_sha256=digest("\t".join(row.values()).encode()),
                method=method, result=result, refs=refs, expected=expected,
                observed=observed, cost=cost, reach=scope, basis_or_limit=qualification,
                comparison=projection, evidence=evidence, exceptions=reasons)


def by_column(records, key):
    out = {}
    for row in records:
        name = row[key]
        assert name not in out, name
        out[name] = row
    return out


def block_cost(b):
    if b is None:
        return "no focal block"
    if b["outcome"] != "ACCEPT":
        assert b["publication"]["status"] == "UNCHANGED"
        assert b["publication"]["before"] == b["publication"]["after"]
        return "0 published on refused block"
    assert b["publication"]["status"] == "COMMIT_REOPEN"
    if "gas" not in b:
        return "no receipt"
    bills = b["gas"][1:]
    assert all(0 <= n <= u for u, n in bills)
    return f'{sum(s[0] for s in bills)}/{sum(s[1] for s in bills)}'


def bind_case(case, stored, packet, path, line, raw):
    # Recompute the focal observation from its authenticated journal, including
    # all custom-model and admission qualifications in the primary index.
    name = path.name.split(".")[0].removeprefix("semantic_")
    actual = interpret(case, packet, name, path, line, raw)
    for field, value in actual.items():
        assert str(value) == stored[field], (case["id"], field, value, stored[field])
    index = stored["focal"]
    block = None
    if index.isdigit():
        block = packet["blocks"][int(index)]
    elif index == "model0":
        from journals import asset
        block = asset.model_blocks(packet)[0]
    return block_cost(block)


def anchors_report(data, cases, index, costs):
    assumptions = by_id("review/assumption-index")
    actions = by_id("catalog/actions", "kind")
    projections = {k: by_id("hvm/" + v) for k, v in EVIDENCE.items()}
    pairs = set()
    challenges = set()
    for name in NOTES:
        rows = data[name]
        if name.endswith("-reach"):
            topics = {"ledger-reach": {"HLD", "FRC"}, "entry-reach": {"RLY", "LIF"},
                      "cost-reach": {"RBT", "BUD"}}[name]
            assert {r["id"] for r in rows} == {k for k in cases if k.split("-")[0] in topics}
        if name == "ledger-map":
            assert len(rows) == len(actions) == len({r["kind"] for r in rows})
        for line, row in enumerate(rows, 2):
            ids = anchors(name, row)
            assert len(ids) == len(set(ids))
            targets = [index[k] for k in ids]
            restrictions = [t["qualification"] for t in targets if t["qualification"] != "-"]
            unconfirmed = [f'{t["id"]} {t["status"]}' for t in targets if t["status"] != "MATCH"]
            method = "ANCHORS"
            projection = "-"
            key = row.get("id", row.get("rule", f"contrast-{line-1:02}"))
            if name.endswith("-challenge"):
                board = name.split("-")[0]
                revised = []
                for k in ids:
                    assert k not in challenges
                    challenges.add(k)
                    a = assumptions[k]
                    assert a["review"] == board
                    assert a["rule"] == row["rule"] == cases[k]["rule"]
                    assert a["group_verdict"] == row["verdict"]
                    if a["revised_fields"] != "-":
                        revised.append(k + " " + a["revised_fields"])
                restrictions.extend(revised)
                projection = f'{row["verdict"]} {row["action"]}'
                method = "RULE_REVIEW"
            elif name.endswith("-reach"):
                k, = ids
                c = cases[k]
                assert c["rule"] == row["rule"]
                kind = k.split("-")[0]
                if kind in projections:
                    ep = c["observe"].split(",")[0]
                    detail = projections[kind][ep]
                    assert detail["decision"] == c["decision"], k
                    if kind != "RLY":
                        assert ep in row["evidence"], k
                    restrictions.append(ep)
                if name != "entry-reach":
                    assert row["expected"].startswith(c["decision"]), k
                projection = row["first_observation"] + " / " + row["expected"]
                restrictions.extend([row["prerequisite"], row["alternative"]])
                method = "REACH_" + row["status"]
            elif name == "ledger-map":
                kind = actions[row["kind"]]
                for f in ("kind", "name", "topic", "min_tx", "scope", "top", "ast", "host"):
                    assert row[f] == kind[f], (key, f)
                assert [t["expected"] for t in targets] == ["ACCEPT", "REJECT"]
                projection = row["name"] + " / " + row["retained"] + " / " + row["distinction"]
                method = "ACTION_" + row["relation"]
                restrictions.extend((row["authority"], row["bound"], row["limitation"]))
            elif name == "hvm-map":
                pair = tuple(sorted((row["left"], row["right"])))
                assert pair[0] != pair[1] and pair not in pairs
                pairs.add(pair)
                projection = f'{row["left"]}+{row["right"]} / {row["result"]}'
                method = "PAIR_" + row["scope"]
                restrictions.append(row["limit"])
            else:
                method = "CONTRAST"
                projection = row["hypothesis"] + " / " + row["expected_difference"]
                restrictions.extend((row["change"], row["decisive_evidence"]))
            if unconfirmed:
                status = "ANCHOR_EXCEPTION"
            elif any(t["evidence"] not in SIGNED for t in targets):
                status = "QUALIFIED_ANCHORS"
            else:
                status = "ANCHORS_LINKED"
            locations = [f'{t["journal"]}:{t["line"]}#{t["focal"]} {t["line_sha256"]}' for t in targets]
            yield values(name, row, line, key, method=method, result=status, refs=",".join(ids),
                         expected=",".join(t["expected"] for t in targets),
                         observed=",".join(t["actual"] for t in targets),
                         scope=field_list(f'{t["reach"]}/{t["basis"]}/{t["evidence"]}' for t in targets),
                         cost=field_list(f'{k} {costs[k]} / {cases[k]["cost"]}' for k in ids),
                         evidence=field_list(locations), projection=projection,
                         qualification=field_list(restrictions), reasons=field_list(unconfirmed))
    assert challenges == set(assumptions)
    dimensions = set(itertools.chain.from_iterable(pairs))
    assert len(dimensions) == 10 and set(itertools.combinations(sorted(dimensions), 2)) == pairs


def zhu(raw):
    b = bytes.fromhex(raw)
    n = int.from_bytes(b[2:2+b[1]], "big")
    if b[0] >= 240:
        return n * 10**(b[0]-240)
    value, lost = divmod(n, 10**(240-b[0]))
    assert not lost
    return value


def merchant_state(raw):
    # Only one-byte keys, bytes and unsigned bytes occur in the FLOWY program.
    out = {}
    data = bytes.fromhex(raw)
    pos = 2
    for _ in range(int.from_bytes(data[:2], "big")):
        size, key, tag = data[pos:pos+3]
        assert size == 1 and key not in out and 1 <= key <= 5
        if tag == 2:
            out[key] = str(data[pos+3])
            pos += 4
        else:
            assert tag == 8 and data[pos+3:pos+5] == b"\0\3"
            out[key] = data[pos+5:pos+8].hex()
            pos += 8
    assert pos == len(data)
    return [out.get(i, "-") for i in range(1, 6)]


def flow(row, packet, link):
    key = row["id"]
    assert packet["level"] == "BLOCK" and packet["status"] == "MATCH", key
    seq = packet["blocks"]
    history = []
    for n in packet["notes"]:
        match = re.match(r"h(\d+) tx(\d+) ([0-9a-f]{64}) gas=\[([\d, ]+)\] error=(\w+)", n)
        if match:
            history.append((int(match[1]), int(match[2]), match[3],
                            sum(map(int, match[4].split(","))), match[5]))
    order, cuts, profile = row["order"], row["cuts"], row["profile"]
    assert 1 <= len(history) <= 3 and 1 <= len(seq) <= 3
    work = [x[3] for x in history]
    assert "+".join(map(str, work)) == row["work"]
    tip = H - 1
    retained, paid = [], []
    published = dict(seq[0]["publication"]["opening"])
    # Select the three distinct prefunded roles by their opening quantities.
    # Bind the miner to the coinbase recipient (89-byte header and kind),
    # and the merchant to the contract whose program receives the edit.
    roles = {}
    for role, initial in (("P", 10000000000), ("issuer", 100000000), ("script", 900000000)):
        roles[role], = [k for k, v in published.items() if k.startswith("0b") and zhu(v) == initial]
    roles["M"] = "0b" + seq[0]["wire"][180:222]
    merchant = "01d2bb554d032dfd0d18937df2c628a489cbbe313f"
    roles["merchant"] = "0b" + merchant
    assert roles["M"] not in published and roles["merchant"] not in published
    assert published["ca" + merchant][:4] == "0000"
    assert all("0b" + b["wire"][180:222] == roles["M"] for b in seq)
    traces = row["trace"].split("/")
    assert len(traces) == len(history)
    for j, (h, num, txid, cost, error) in enumerate(history):
        assert h == H + cuts[:j].count("C")
        assert num == j - cuts[:j].rfind("C")
        assert traces[j].startswith(f"{order[j]}@{h}.")
        assert error == ("Some" if j+1 == len(history) and seq[-1]["outcome"] == "REJECT" else "None")
    for j, b in enumerate(seq):
        assert b["height"] == H+j
        assert published == dict(b["publication"]["opening"])
        block_cost(b)
        if b["outcome"] == "REJECT":
            assert j == len(seq) - 1
            break
        tip = H+j
        for k, old, new in b["changes"]:
            assert published.get(k) == old
            if new is None:
                published.pop(k, None)
            else:
                published[k] = new
        for used, charged in b["gas"][1:]:
            ix = len(retained)
            h, _, txid, cost, _ = history[ix]
            assert h == tip and used == charged == cost
            assert int(published["0a" + txid], 16) == tip
            retained.append(f"{order[ix]}@{h}")
            paid.append(charged)
    outcome = seq[-1]["outcome"]
    n = len(retained)
    assert outcome == row["decision"]
    assert (n == 3) == (outcome == "ACCEPT")
    assert ("+".join(retained) or "-") == row["kept"] and int(row["head"]) == tip
    for _, _, txid, _, _ in history[n:]:
        assert "0a" + txid not in published
    booked = order[:n]
    installed = "B" in booked
    assert row["edition"] == ("X1" if installed else "X0")
    assert int(published["ca" + merchant][:4], 16) == int(installed)
    statuses = [v for k, v in published.items() if k.startswith("ce01")]
    assert len(statuses) <= 1 and (not statuses or "ce" + merchant in published)
    view = merchant_state(statuses[0]) if statuses else ["-"] * 5
    assert view == [row[k] for k in ("r", "d", "Q", "G", "D")], (key, view)
    promise, sent = (0 if s == "-" else int(s) for s in (view[2], view[4]))
    expected = 0 if "A" not in booked or profile == "WITNESS" else (
        1 if booked.startswith("B") and profile != "ADD" else 2)
    assert promise == expected
    fees, price, gas = n * 10000, 130000000 * int(installed), sum(paid) * 500
    checks = dict(attempted=sum(work), retained=sum(paid), gas=gas,
                  refund=6527*500*n-gas, fees=fees, price=price, promise=promise, shipped=sent,
                  due=max(0, promise-sent), excess=max(0, sent-promise),
                  script=900000000-200000000*bool(promise), merchant=200000000*bool(promise),
                  issuer=100000000-int("A" in booked and profile == "WITNESS"),
                  P=10000000000-fees-price-gas+int("A" in booked and profile == "WITNESS"),
                  M=(tip-H+1)*800000000+fees)
    for name, value in checks.items():
        assert int(row[name]) == value, (key, name, row[name], value)
    for field, address in roles.items():
        assert zhu(published.get(address, "0000")) == checks[field], (key, field, address)
    assert row["goal"] == ("MET" if promise and promise == sent else "MISS")
    lost = [f"{order[i]}@{history[i][0]}" for i in range(n, len(history)-1)]
    stop = row["stop"]
    assert (stop == "-") == (outcome == "ACCEPT")
    if outcome == "REJECT":
        assert stop.startswith(order[len(history)-1] + ".")
        errors = {"C.empty": "main call return error code 1", "C.mismatch": "main call return error code 1",
                  "C.select": "action ast select must succeed at least 1 but only 0",
                  "B.veto": ".Change return error code 1", "A.deferred": ".Deferred return error code 1",
                  "A.proof": "p2sh '3M3DczzVswkvfc2MwQh6FHxvqrjB3qNH2i' not found",
                  "A.signature": "SignW2 length 1 != deterministic signer count 2"}
        assert errors[stop] in seq[-1]["error"], (key, stop)
        if stop in ("C.empty", "C.mismatch"):
            before_stop = order[:len(history)-1]
            assert (stop == "C.empty") == ("A" not in before_stop or profile == "WITNESS")
    suffix = {"B.veto": "price+count26+G", "A.deferred": "T2+r+d+Q", "A.proof": "T1"}
    if stop == "C.mismatch":
        suffix[stop] = "D2" if profile == "PARENT" else "D1"
    if stop in suffix:
        lost.append(suffix[stop])
    assert ("+".join(lost) or "-") == row["lost"], (key, lost, row["lost"])
    return dict(method="SIGNED_HISTORY", result="HISTORY_CHECKED", refs=key,
                expected=row["decision"], observed=outcome, scope="MODEL/ASSUMED",
                qualification="Signed detached history. Business promise and goal are model interpretations.",
                cost=f"work={work} retained={sum(paid)} gas={gas} refund={checks['refund']} fees={fees} price={price}",
                projection=f"{row['kept']} head={tip} due={checks['due']} excess={checks['excess']} lost={row['lost']}",
                evidence=link)


def graph_data():
    nodes, edges = {}, {}
    for topic, name in GRAPHS.items():
        for row in read("hvm/" + name + "-nodes"):
            assert row["id"] not in nodes
            nodes[row["id"]] = dict(row, topic=topic)
        for row in read("hvm/" + name + "-edges"):
            assert row["id"] not in edges
            start, end = nodes[row["source"]], nodes[row["target"]]
            assert start["topic"] == end["topic"] == topic and start["profile"] == end["profile"]
            edges[row["id"]] = dict(row, topic=topic, profile=start["profile"])
    return nodes, edges


def edge_packet(packet, edges, nodes):
    # Receiver graph IDs are step markers within the main receiver journals.
    # One ID may occur more than once during reconstruction or continuation.
    key = packet["id"]
    topic = key.split("-")[0]
    seq = packet["blocks"]
    if topic in GROUPED:
        labels = [n for n in packet["notes"] if n.startswith(GROUPED[topic] + "-")]
        active = [j for j, b in enumerate(seq) if b["height"] >= H]
        assert len(active) == len(labels) > 0, key
        for edge, j in zip(labels, active, strict=True):
            assert edges[edge]["topic"] == topic
            yield edge, j
    elif key in edges:
        if edges[key]["topic"] == "ATM":
            prefix = nodes[edges[key]["source"]]["witness"]
            ordinal = 0 if prefix == "-" else len(prefix.split(","))
            yield key, ordinal
        else:
            assert len(seq) == 1, (key, len(seq))
            yield key, 0


def read_evidence(folder, cases, targets, ids, nodes, edges, timelines):
    costs, observed, histories = {}, {}, {}
    visits = Counter()
    wanted = defaultdict(set)
    for key in ids:
        wanted[targets[key]["journal"].split(".")[0]].add(key)
    wanted["semantic_contracts"].update(timelines)
    for edge, detail in edges.items():
        if detail["topic"] not in GROUPED:
            wanted["semantic_assets" if detail["topic"] == "ATM" else "semantic_contracts"].add(edge)
    wanted["semantic_receivers"].update(k for k in cases if k.split("-")[0] in GROUPED)
    for name, required in sorted(wanted.items()):
        path = source(folder, name)
        found = set()
        for line, rec, raw in journal(path, required):
            k = rec["id"]
            assert k not in found, (path, k)
            found.add(k)
            loc = f"{path.name}:{line} {digest(raw)}"
            if k in ids:
                costs[k] = bind_case(cases[k], targets[k], rec, path, line, raw)
            if k in timelines:
                histories[k] = flow(timelines[k], rec, loc)
            for label, ordinal in edge_packet(rec, edges, nodes):
                assert rec["level"] == "BLOCK" and rec["status"] == "MATCH", (k, label)
                block = rec["blocks"][ordinal]
                decision = block["outcome"]
                bill = block_cost(block)
                assert decision == edges[label]["decision"], (k, label, decision)
                assert int(block["wire"][150:158], 16) >= 2
                location = f"{label} {k} {loc}#{ordinal}"
                visits[label] += 1
                observed.setdefault(label, (decision, location, bill))
        assert found == required, (path, list(required - found)[:5])
        print(name, len(found), "journal records", flush=True)
    assert set(observed) == set(edges), list(set(edges)-observed.keys())[:5]
    assert set(costs) == ids and set(histories) == set(timelines)
    print(len(visits), "distinct graph edges across", visits.total(), "observations", flush=True)
    return costs, observed, histories


def distances(accepted, admitted, goals):
    """Build layers by forward scans, including the retained set at layer zero."""
    rank = dict.fromkeys(goals & admitted, 0)
    while True:
        candidates = {a for a in admitted - rank.keys() if any(b in rank for _, b in accepted[a])}
        if not candidates:
            return rank
        rank.update(dict.fromkeys(candidates, max(rank.values()) + 1))


def security(nodes, edges, observations):
    valid = {k for k, v in nodes.items() if v["valid"] == "1"}
    goals = {k for k, v in nodes.items() if v["goal"] == "1"}
    start, = [k for k, v in nodes.items() if v["start"] == "1"]
    names = set(nodes)
    accepted = {k: [] for k in names}
    moves = {k: [] for k in names}
    categories = Counter()
    for k, e in edges.items():
        a, b = e["source"], e["target"]
        moves[a].append(e["op"])
        if observations[k][0] == "ACCEPT":
            accepted[a].append((k, b))
        else:
            assert a == b
            categories["rejected"] += 1
    assert all(ops == moves[start] and len(ops) == len(set(ops)) for ops in moves.values())
    reachable = {start}
    while True:
        step = {y for x in reachable for _, y in accepted[x]}
        if step <= reachable:
            break
        reachable.update(step)
    assert reachable == names
    clean = valid & goals
    retained = clean.copy()
    while True:
        leave = {x for x in retained if any(y not in retained for _, y in accepted[x])}
        if not leave:
            break
        retained -= leave
    finish = distances(accepted, valid, clean)
    first = distances(accepted, valid, retained)
    levels = [first]
    obstacles = {}
    while True:
        last = levels[-1]
        safe = {x for x in valid if all(y in last for _, y in accepted[x])}
        future = distances(accepted, safe, retained)
        assert future.keys() <= last.keys()
        if future.keys() == last.keys():
            break
        for x in last.keys() - future.keys():
            immediate = [k for k, y in accepted[x] if y not in last]
            proof = immediate or [k for k, _ in accepted[x]]
            obstacles[x] = dict(level=str(len(levels)), reason="OTHER_FIRST" if immediate else "NO_CONTINUATION",
                                evidence="|".join(proof) or "-")
        levels.append(future)
    for a in names:
        for _, b in accepted[a]:
            categories["accepted"] += 1
            if a not in first:
                continue
            if b not in valid:
                categories["breaks"] += 1
            elif b not in first:
                categories["loses"] += 1
            elif first[b] < first[a]:
                categories["reaches"] += 1
            elif b == a:
                categories["stays"] += 1
            else:
                categories["preserves"] += 1
    counts = dict(start=start, nodes=len(nodes), valid=len(valid), goals=len(goals),
                  clean_goals=len(clean), retained=len(retained), finish_once=len(finish),
                  durable=len(first), one_turn=len(levels[min(1, len(levels)-1)]),
                  any_finite=len(levels[-1]))
    counts.update({k: categories[k] for k in
                   "rejected accepted stays preserves reaches loses breaks".split()})
    return counts, obstacles


def graph_report(data, all_nodes, all_edges, observations):
    profiles = {}
    problems = {}
    for topic in GRAPHS:
        names = {r["profile"] for r in all_nodes.values() if r["topic"] == topic}
        for profile in names:
            def selected(records):
                return {k: r for k, r in records.items()
                        if r["topic"] == topic and r["profile"] == profile}
            nodes, edges = selected(all_nodes), selected(all_edges)
            counts, losses = security(nodes, edges, observations)
            profiles[topic, profile] = (counts, list(edges))
            for n, fields in losses.items():
                problems[n] = (topic, profile, fields)
    for name in ("obstructions-final", "profiles-final"):
        for line, row in enumerate(data[name], 2):
            if name == "obstructions-final":
                topic, profile, computed = problems.pop(row["node"])
                assert (topic, profile) == (row["topic"], row["profile"])
                refs = [] if computed["evidence"] == "-" else computed["evidence"].split("|")
                expected = row["reason"] + " allowance=" + row["level"]
                actual = computed["reason"] + " allowance=" + computed["level"]
                detail = row["node"] + " " + computed["evidence"]
            else:
                computed, refs = profiles.pop((row["topic"], row["profile"]))
                expected = f'{row["accepted"]} accept, {row["rejected"]} reject'
                actual = f'{computed["accepted"]} accept, {computed["rejected"]} reject'
                detail = field_list(f"{k}={v}" for k, v in computed.items())
            for k, v in computed.items():
                assert str(v) == row[k], (row["id"], k, v, row[k])
            bills = [observations[k][2].split("/") for k in refs if observations[k][0] == "ACCEPT"]
            work = sum(int(a) for a, _ in bills)
            charged = sum(int(b) for _, b in bills)
            evidence = combined(observations[k][1] for k in refs)
            yield values(name, row, line, row["id"], method="FINITE_GRAPH",
                         result="RECOMPUTED", refs=",".join(refs) or "-",
                         expected=expected, observed=actual, projection=detail,
                         scope=row["topic"] + "/" + row["profile"],
                         cost=f"{len(bills)} first accepted edge samples total {work}/{charged}",
                         qualification="Validity and goal predicates are inputs. Quantified continuations are a graph property.",
                         evidence=f"{len(refs)} edge references sha256 {evidence}")
    assert not problems and not profiles


def main(folder, primary, output):
    data = {n: list(read("review/" + n)) for n in NAMES}
    cases = by_id("catalog/cases")
    with Path(primary).open(encoding="utf8") as f:
        index = by_column(csv.DictReader(f, delimiter="\t"), "id")
    assert len(index) == 5212 and index.keys() == cases.keys()
    ids = {k for n in NOTES for row in data[n] for k in anchors(n, row)}
    nodes, edges = graph_data()
    timelines = by_column(data["continuity"], "id")
    assert len({(r["profile"], r["order"], r["cuts"]) for r in timelines.values()}) == 288
    costs, observed, histories = read_evidence(folder, cases, index, ids, nodes, edges, timelines)
    rows = list(anchors_report(data, cases, index, costs))
    for line, row in enumerate(timelines.values(), 2):
        rows.append(values("continuity", row, line, row["id"], **histories[row["id"]]))
    rows.extend(graph_report(data, nodes, edges, observed))
    assert len(rows) == len({(v["table"], v["line"]) for v in rows}) == sum(map(len, data.values()))
    tsv(output, rows)
    print(len(ids), "distinct primary anchors", len(rows), "review rows", dict(Counter(x["result"] for x in rows)))
    for r in rows:
        if r["exceptions"] != "-":
            print(r["table"], r["key"], r["exceptions"])


if __name__ == "__main__":
    main(*sys.argv[1:])
