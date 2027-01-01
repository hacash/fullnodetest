"""Bind every stability move and every length-two continuation to signed blocks.

The graph's invalid/valid and terminal labels include historical obligations.
The public projection deliberately keeps those labels distinct, even where
two graph positions have equal contract data and balances.
"""
import argparse
from collections import Counter, defaultdict
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import re

from accounting import Reader
from journals import by_id, journal, observe, read, source, tsv
from witnesses import table

SUBJECTS = dict(RQA="quota", UPR="upgrade", EVO="evolution", ATM="atomic",
                ORD="order", PEN="pending", TRI="triple", GRT="grant")
OWNERS = {"contracts": {"RQA", "UPR", "EVO"}, "assets": {"ATM"},
          "receivers": {"ORD", "PEN", "TRI", "GRT"}}
POSITIONS = by_id("review/positions-final", "node")
MOVES = by_id("review/admission-final", "edge")
NODES = {}
ROOT = {}
LABELS = defaultdict(dict)
OUT = defaultdict(list)
for topic, name in SUBJECTS.items():
    for n in read("hvm/"+name+"-nodes"):
        sid = n["id"]
        assert sid not in NODES and POSITIONS[sid]["topic"] == topic
        assert all(n[c] == POSITIONS[sid][c] for c in ("start","valid","goal","profile"))
        NODES[sid] = n
        if int(n["start"]):
            ROOT[topic,n["profile"]] = sid
    for e in read("hvm/"+name+"-edges"):
        assert all(e[k] == MOVES[e["id"]][k] for k in ("source","op","target","decision"))
        src = e["source"]
        assert e["op"] not in LABELS[src]
        LABELS[src][e["op"]] = e["id"]
        OUT[src].append(e["id"])
assert len(ROOT) == 30 and len(NODES) == 1059 and len(MOVES) == 13340


@lru_cache(maxsize=32768)
def holdings(data):
    field = Reader(bytes.fromhex(data))
    v = field.balance()
    field.finished()
    return tuple(sorted((str(asset), qty) for asset,qty in v.items() if qty))


def project(state):
    # The opening and closing business records must agree at the same
    # graph node across all histories, independently of which route got
    # there. Exclude fee accounts, inclusion markers and global counters.
    cells = []
    for k, v in state.items():
        if k[:2] in ("c9", "ca", "ce"):
            cells.append((k,v))
        if k[:4] in ("0b01","0b02"):
            value = holdings(v)
            if value:
                cells.append((k,value))
    return sha256(json.dumps(sorted(cells),separators=(",",":")).encode()).hexdigest()


def routes(item):
    p = [item[k] for k in ("finish_once","durable","one_turn","any_finite")]
    p += item["routes_by_budget"].split("|")
    return sorted(set(p) - {"-", "never", "here"})


def stem(id):
    n = NODES[id]
    current = ROOT[POSITIONS[id]["topic"], n["profile"]]
    path = []
    for op in n["witness"].split(","):
        if op != "-":
            edge = LABELS[current][op]
            path.append(edge)
            assert MOVES[edge]["decision"] == "ACCEPT"
            current = MOVES[edge]["target"]
    assert current == id
    return path


def record(b, edge, parent, fingerprints, records):
    r = MOVES[edge]
    assert b["outcome"] == r["decision"], (edge, b.get("error"))
    pub = b["publication"]
    if parent is not None:
        assert parent["publication"]["after"] == pub["before"]
        assert parent.get("child", parent["parent"]) == b["parent"]
        assert parent["height"] + int(parent["outcome"]=="ACCEPT") == b["height"]
    state = dict(pub["opening"])
    for node in ("source", "target"):
        if node == "target":
            for k, old, new in b.get("changes", []):
                assert state.pop(k, None) == old
                if new is not None:
                    state[k] = new
        fingerprints[r[node]].add(project(state))
        records[r[node], node] += 1
    if b["outcome"] == "REJECT":
        assert r["source"] == r["target"] and pub["before"] == pub["after"]
        return "r" + re.search(r"code: (\d+)",b["error"])[1]
    return "a" + ",".join(f"{u}/{v}" for u,v in b["gas"][1:])


def campaign(folder, dest, selected, sample):
    fingerprints, records, fees = defaultdict(set), Counter(), defaultdict(set)
    observed, moves, paths, starts, links = Counter(), {}, {}, {}, defaultdict(set)
    seen = set()
    fields = "first second source mid target journal line ordinal a b result_a result_b parent middle final"
    with table(dest, "pairs", fields.split()) as emit:
        for owner in selected:
            path = source(folder, "semantic_"+owner)
            for n, row, raw in journal(path):
                k = row["id"]
                try:
                    assert k not in seen and row["status"] == "MATCH" and not row["failure"]
                    seen.add(k)
                    observe(row, observed, full=True)
                    mode, label, *rest = k.split(".")
                    id = MOVES[label]["source"] if mode == "ADJ" else label
                    assert POSITIONS[id]["topic"] in OWNERS[owner]
                    seq = [x for x in row["notes"] if x in MOVES]
                    assert len(seq) == len(row["blocks"])
                    digest = sha256(raw).hexdigest()
                    if mode == "STEM":
                        assert seq == stem(id)
                        root = ROOT[POSITIONS[id]["topic"], NODES[id]["profile"]]
                        opening, = [t for t in row["notes"] if t.startswith("ROOT ")]
                        closing, = [t for t in row["notes"] if t.startswith("SOURCE ")]
                        assert opening.split()[1] == root and closing.split()[1] == id
                        a, b = opening.split()[2], closing.split()[2]
                        if seq:
                            assert row["blocks"][0]["publication"]["before"] == a
                            assert row["blocks"][-1]["publication"]["after"] == b
                        else:
                            assert a == b
                        starts[id] = dict(node=id, topic=POSITIONS[id]["topic"], profile=NODES[id]["profile"],
                                          via=">".join(seq) or "-", opening=b, journal=owner,
                                          line=n, sha256=digest, start=a)
                    elif mode == "ROUTE":
                        route = routes(POSITIONS[id])[int(rest[0])]
                        assert seq == route.split(">")
                        at = id
                        for edge in seq:
                            assert MOVES[edge]["source"] == at
                            at = MOVES[edge]["target"]
                            assert NODES[at]["valid"] == "1"
                        assert NODES[at]["goal"] == "1"
                        paths[k] = dict(node=id, route=route, target=at, journal=owner, line=n, sha256=digest)
                    else:
                        assert mode == "ADJ" and seq == [label]+OUT[MOVES[label]["target"]]
                        moves[label] = dict(**MOVES[label], journal=owner, line=n, sha256=digest,
                                            bindings=len(seq)-1, actual=row["blocks"][0]["outcome"])
                    if mode != "STEM":
                        links[id].add(row["blocks"][0]["publication"]["before"])
                    anchor = None
                    for ordinal, (b, edge) in enumerate(zip(row["blocks"],seq,strict=True)):
                        result = record(b, edge, anchor, fingerprints, records)
                        fees[edge].add(result)
                        if mode == "ADJ" and ordinal:
                            mid = MOVES[edge]["source"]
                            last = MOVES[edge]["target"]
                            emit(label, edge, id, mid, last, owner, n, ordinal,
                                 anchor["hash"], b["hash"], anchor["outcome"], b["outcome"],
                                 anchor["publication"]["before"], b["publication"]["before"],
                                 b["publication"]["after"])
                        else:
                            anchor = b
                except Exception as exc:
                    raise ValueError((path, n, k)) from exc
    topics = set.union(*(OWNERS[a] for a in selected))
    nodes = {id for id,r in POSITIONS.items() if r["topic"] in topics}
    if sample:
        for root in list(ROOT.values()):
            ids = sorted(id for id in nodes if POSITIONS[id]["topic"]==POSITIONS[root]["topic"]
                         and NODES[id]["profile"]==NODES[root]["profile"])
            if ids:
                nodes.difference_update(set(ids)-{ids[0],ids[len(ids)//2],ids[-1]})
    assert nodes == starts.keys() == links.keys()
    assert {e for id in nodes for e in OUT[id]} == moves.keys()
    assert len(paths) == sum(len(routes(POSITIONS[id])) for id in nodes)
    for id, item in starts.items():
        assert links[id] == {item["opening"]}
        root = ROOT[item["topic"],item["profile"]]
        assert item["start"] == starts[root]["opening"]
        item.update(projections=len(fingerprints[id]), sources=records[id,"source"],
                    targets=records[id,"target"], digest=sorted(fingerprints[id])[0])
    for e, item in moves.items():
        item.update(variants=len(fees[e]), measured="|".join(sorted(fees[e])))
    tsv(dest/"moves.tsv", (moves[e] for e in MOVES if e in moves))
    tsv(dest/"positions.tsv", (starts[id] for id in POSITIONS if id in starts))
    tsv(dest/"routes.tsv", (paths[k] for k in sorted(paths)))
    print(dict(observed))
    print(len(moves), "edges", len(starts), "positions", len(paths), "routes",
          sum(m["bindings"] for m in moves.values()), "pairs")
    print("node variants",Counter(len(v) for v in fingerprints.values()))
    print("cost or code variants",Counter(len(v) for v in fees.values()))
    if not sample:
        assert all(len(v)==1 for v in fingerprints.values()), [k for k,v in fingerprints.items() if len(v)>1][:10]
        assert all(len(v)==1 for v in fees.values()), [k for k,v in fees.items() if len(v)>1][:10]


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("groups", nargs="*", default=list(OWNERS))
    p.add_argument("--sample",action="store_true")
    args = p.parse_args()
    args.out.mkdir(parents=True,exist_ok=True)
    campaign(args.directory,args.out,args.groups,args.sample)
