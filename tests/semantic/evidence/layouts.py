"""Independently walk each signed requested word, candidate and retained tip.

The graph supplies only first-order transition decisions and immutable node
identities. A separate projection already checks pair qualification. Membership
plus distinctness and a per-source cardinality check prove finite coverage.
"""
from collections import Counter, defaultdict
from itertools import combinations
from math import factorial
import argparse
from pathlib import Path

from journals import journal, observe, read, source, summary, tsv

TOPICS = dict(UPR="upgrade", ATM="atomic", PEN="pending", TRI="triple")


BASE_HEIGHT = {}


def graph():
    families = {}
    steps = defaultdict(dict)
    safe = defaultdict(set)
    for topic, name in TOPICS.items():
        for node in read("hvm/" + name + "-nodes"):
            assert node["id"] not in families
            families[node["id"]] = topic
            witness = node["witness"]
            BASE_HEIGHT[node["id"]] = 900000 + (0 if witness == "-" else len(witness.split(",")))
        for edge in read("hvm/" + name + "-edges"):
            assert edge["op"] not in steps[edge["source"]]
            steps[edge["source"]][edge["op"]] = edge
    for pair in read("review/orders-08"):
        if pair["pair_safe"] == "1":
            safe[pair["source"]].add((pair["a"], pair["b"]))
            safe[pair["source"]].add((pair["b"], pair["a"]))
    assert set(families) == steps.keys()
    return families, steps, safe


def candidates(blocks, cuts, count, tip):
    first = 0
    prev = None
    for pos in cuts:
        block = next(blocks)
        if prev is not None:
            assert block["parent"] == prev["child"]
            assert block["height"] == prev["height"] + 1
            assert block["publication"]["before"] == prev["publication"]["after"]
        else:
            assert block["height"] == BASE_HEIGHT[tip[0]]
        if pos > count:
            assert block["outcome"] == "REJECT"
            return tip[first]
        assert block["outcome"] == "ACCEPT"
        assert len(block["gas"]) == (pos - first) + 1
        first = pos
        prev = block
    return tip[first]


def check(row, steps, safe):
    tag, node, *ops = row["id"].split(".")
    assert row["status"] == "MATCH" and row["level"] == "BLOCK"
    assert all(op in steps[node] for op in ops)
    cur = node
    visited = [cur]
    edges = []
    for op in ops:
        edge = steps[cur][op]
        edges.append(edge["id"])
        if edge["decision"] == "REJECT":
            break
        cur = edge["target"]
        visited.append(cur)
    n = len(visited)-1
    done = n == len(ops)
    seq = iter(row["blocks"])
    if tag == "L8":
        assert len(ops) == 3
        alone = candidates(seq, [1, 2, 3], n, visited)
        tips = [candidates(seq, ends, n, visited) for ends in ([3], [2,3], [1,3])] + [alone]
        assert row["notes"] == [f"edges={','.join(edges)} singletons={n}",
                                "cuts=00,01,10,11 tips=" + ",".join(tips)]
        reasons = {b["error"] for b in row["blocks"] if b["outcome"] == "REJECT"}
        assert len(reasons) == int(not done)
        qualified = True
    else:
        assert tag == "W8" and ops and len(ops) == len(set(ops))
        qualified = all(pair in safe[node] for pair in combinations(ops, 2))
        assert len(ops) <= 2 or qualified
        if len(edges) == len(ops):
            last = next(seq)
            assert (last["outcome"] == "ACCEPT") == done
            assert last["height"] == BASE_HEIGHT[node] + len(ops) - 1
            if done:
                assert len(last["gas"]) == 2
        if len(ops) >= 2:
            candidates(seq, [len(ops)], n, visited)
        joined = cur if done else node
        assert row["notes"] == [f"edges={','.join(edges)} successful={n} "
                                f"qualified={int(qualified)} tips={joined},{cur}"]
    assert next(seq, None) is None
    return node, tuple(ops), qualified, done


def expected(width, symbols, pairs):
    if not width:
        return len(symbols)**3, 0
    sizes = [factorial(n) for n in range(2, len(symbols)+1)
             for group in combinations(symbols, n)
             if all(p in pairs for p in combinations(group, 2))]
    safe = sum(sizes)
    return len(symbols)**2 + safe - len(pairs), safe


def campaign(folder, tag):
    columns = "cuts" if tag == "L8" else "width"
    families, steps, safe = graph()
    visited = defaultdict(set)
    counts = Counter()
    for binary in ["assets", "contracts", "receivers"]:
        path = source(folder / columns, "semantic_"+binary)
        stats = Counter()
        for line, row, _ in journal(path):
            try:
                assert row["id"].startswith(tag+".")
                observe(row, stats)
                node, word, good, done = check(row, steps, safe)
                assert word not in visited[node]
                visited[node].add(word)
                counts[node,"accepted"] += done
                counts[node,"qualified"] += good and len(word) >= 2 and tag == "W8"
                counts[node,"blocks"] += len(row["blocks"])
            except Exception as e:
                raise ValueError((str(path), line, row["id"])) from e
        print(summary(columns+"/"+binary, stats), flush=True)
    assert set(visited) == set(families)
    rows = []
    for node, family in families.items():
        total, safe_count = expected(tag == "W8", steps[node], safe[node])
        assert len(visited[node]) == total, (node, total, len(visited[node]))
        assert counts[node,"qualified"] == safe_count
        accepted = counts[node,"accepted"]
        rows.append(dict(grid=tag, topic=family, source=node, trials=total, pair_qualified=safe_count,
                         joined_accept=accepted, joined_reject=total-accepted, blocks=counts[node,"blocks"]))
    if tag == "W8":
        assert sum(r["pair_qualified"] for r in rows) == 575406
    else:
        assert sum(r["trials"] for r in rows) == 143792
    return rows


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument("tags", nargs="*", default=["L8", "W8"])
    args = ap.parse_args()
    tsv(args.output, (r for tag in args.tags for r in campaign(args.journals, tag)))

