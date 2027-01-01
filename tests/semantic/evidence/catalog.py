"""Cross-check complete access, finite ledger and policy components."""
from collections import Counter
from itertools import combinations, product
from pathlib import Path
import argparse
import csv
import re

from journals import by_id, journal, read, source, tsv


def line_ref(k, label, path, pos, r, idx, expected, outcome):
    b = r["blocks"][idx] if idx is not None else {}
    return dict(id=k, table=label, journal=path.name, line=pos, level=r["level"],
                focal=idx if idx is not None else "-", expected=expected, observed=outcome,
                status=r["status"], block_hash=b.get("hash","-"))


def access(folder):
    path = source(folder, "semantic_access")
    policy = by_id("hvm/permissions")
    sites = by_id("hvm/sites","site")
    calls = by_id("hvm/calls")
    assert {(r["site"],r["kind"]) for r in policy.values()} == set(product(
        sites, (r["kind"] for r in read("catalog/hosts"))))
    targets = {(r["target"],r["requested"]) for r in calls.values()}
    assert len(sites) == 22 and len(targets) == 19
    assert {(r["site"],(r["target"],r["requested"])) for r in calls.values()} == set(product(sites,targets))
    pairs = {"PAIR.{first_kind}.{second_kind}".format(**r): r for r in read("catalog/top-pairs")}
    kinds = {"KIND."+r["kind"]: r for r in read("catalog/actions")}
    assert len(pairs) == len(kinds)**2 == 3844
    hosts = {"ABI."+r["kind"]: r for r in read("catalog/hosts")}
    ops = {"OPCODE."+r["byte"][2:].lower(): r["name"] for r in read("catalog/opcodes")}
    assert len(ops) == 190
    all_keys = set(policy) | set(calls) | set(pairs) | set(kinds) | set(hosts)
    all_keys |= {f"OPCODE.{i:02x}" for i in range(256)}
    seen = Counter()
    for i,r,_ in journal(path):
        k = r["id"]
        all_keys.remove(k)
        assert r["status"] == "MATCH"
        notes = r["notes"]
        seq = r["blocks"]
        idx = None
        if k in policy:
            topic = "hvm/permissions"
            rule = policy[k]
            expected = rule["permission"]
            idx = len(seq)-1
            if seq[idx]["outcome"] == "ACCEPT":
                value = "DISPATCH"
            else:
                assert "ActDisabled" in seq[idx]["error"]
                value = "DENY"
        elif k in calls:
            topic = "hvm/calls"
            rule = calls[k]
            idx = len(seq)-1
            prefix = "site={site} target={target} effect={requested} gate={gate} actual providers=".format(**rule)
            note, = [n for n in notes if n.startswith(prefix)]
            gate = rule["gate"]
            # A direct-parent-only request from an already linked parent
            # reaches resolution, where it has no legal grandparent.
            missing = rule["target"] == "Super" and sites[rule["site"]]["code"] in {"U","L"} and (
                    rule["site"] in {"M2","M7","M8","A1","A2","A5","A7"})
            expected = "CallNotExist" if gate == "RESOLVE" and missing else gate
            if seq[idx]["outcome"] == "ACCEPT":
                assert re.fullmatch(r"\[\d+\]", note.removeprefix(prefix))
                value = "RESOLVE"
            else:
                assert expected in seq[idx]["error"] and note.endswith("=[]"), (k,expected,seq[idx]["error"])
                value = expected
            if r["level"] == "MODEL":
                assert any(b["outcome"] == "REJECT" for b in seq[:idx]), k
        elif k in pairs:
            topic = "catalog/top-pairs"
            expected = pairs[k]["scope_result"]
            value = notes[0].split(" ",1)[0]
            idx = 0
            if expected == "SHAPE_ONLY" and seq[idx]["outcome"] == "REJECT":
                assert "sign" in seq[0]["error"].lower() and seq[1]["outcome"] == "ACCEPT"
                assert "Stored bill signer" in notes[-1]
                seen["bill"] += 1
            else:
                assert (seq[idx]["outcome"] == "ACCEPT") == (expected == "SHAPE_ONLY")
        elif k in kinds:
            topic = "catalog/actions"
            expected = kinds[k]["name"]
            value = notes[0].split(" ",1)[0]
            assert notes[0].endswith(" min " + kinds[k]["min_tx"])
        elif k in hosts:
            topic = "catalog/hosts"
            expected = hosts[k]["source_name"]
            value = re.search(r'source_name: "([^"]*)"',notes[0])[1]
            assert "source_arity: "+hosts[k]["argc"] in notes[0]
        else:
            topic = "catalog/opcodes"
            expected = ops.get(k,"unassigned")
            value, = notes
        if k in kinds:
            # Display names include Rust variants and snake_case forms.
            assert expected.lower() == value.replace("_","").lower(), (k, expected, value)
        else:
            assert expected == value, (k,expected,value)
        seen[topic,r["level"]] += 1
        yield line_ref(k,topic,path,i,r,idx,expected,value)
    assert not all_keys
    print("Access", dict(seen),flush=True)


def ledger(folder):
    examples = by_id("catalog/cases")
    expected = {}
    for name in ["flow", "order"]:
        for item in read("catalog/"+name):
            expected[item["id"]] = "catalog/"+name, item["decision"]
    tex = {"TEXCELL."+r["id"] for r in read("catalog/tex-cells")}
    for k in tex:
        expected[k] = "catalog/tex-cells", "LINKED"
    families = {
        "TX-075": (f"{a:02}.{b:02}" for a,b in product(range(1,51),repeat=2)),
        "TX-076": (f"{a:02}.{b:02}" for a,b in combinations(range(1,21),2)),
        "TX-077": (f"{a:03}" for a in range(2,236)),
        "PAY-011": (f"{a:03}" for a in range(1,101)),
    }
    for anchor, marks in families.items():
        for i, tail in enumerate(marks):
            name = anchor if i == 0 else anchor+"."+tail
            expected[name] = anchor, examples[anchor]["decision"]
    for binary in ("ledger", "accounts"):
        if binary == "accounts":
            for n in range(10):
                expected[f"LEDGER.E{n}"] = "review/ACCOUNTING", (
                        "ACCEPT" if n in (0,4,6,8) else "REJECT")
        path = source(folder,"semantic_"+binary)
        for i,r,_ in journal(path,expected):
            k = r["id"]
            label, decision = expected.pop(k)
            assert r["status"] == "MATCH"
            if k in tex:
                assert r["level"] == "CONFIG" and not r["blocks"]
                assert all(key in examples and key.startswith("TEX-") for key in r["notes"][0].split(","))
                outcome = "LINKED"
                idx = None
            else:
                idx, = [int(n[6:]) for n in r["notes"] if n.startswith("FOCAL ")]
                outcome = r["blocks"][idx]["outcome"]
                assert outcome == decision, (k,outcome,decision)
            yield line_ref(k,label,path,i,r,idx,decision,outcome)
    assert not expected, sorted(expected)[:8]


def policies(folder, primaries):
    expected = by_id("review/alternatives")
    observation = {}
    for name in ("ledger","assets","contracts"):
        path = source(folder,"semantic_"+name)
        for i,record,_ in journal(path, expected):
            key = record["id"]
            r = expected[key]
            assert key not in observation
            rule = r["issue"]
            pos = int(rule == "D09")
            seq = record["blocks"]
            current = seq[pos]["outcome"]
            chosen = "right" if rule == "D01" else "left"
            if rule == "D09":
                # The second control pays an explicit pad. It is not a
                # second production policy for the same transaction bytes.
                assert len(seq) == 3 and seq[1]["parent"] == seq[2]["parent"]
                assert seq[2]["outcome"] == r["right_decision"]
                other = "SIGNED_PADDING"
            else:
                other = "RECALC"
            assert current == r[chosen+"_decision"]
            observation[key] = dict(id=key, issue=rule, current=current,
                left=r["left_decision"], right=r["right_decision"], contrast=r["distinction"],
                other_policy_evidence=other, journal=path.name, line=i, focal=pos,
                block_hash=seq[pos].get("hash","-"))
    assert observation.keys() == expected.keys()
    signature = "".join(observation[k]["current"][0] for k in expected)
    match, = [s for s in read("review/policies") if s["signature"] == signature]
    assert match["id"] == "FORKZ-05"
    with primaries.open() as f:
        for r in csv.DictReader(f,delimiter="\t"):
            if r["basis"] == "OPEN":
                assert r["status"] == "INCOMPLETE"
                assert r["actual"] == match[r["id"].replace("-","_")]
    print("Descriptive policy", match["id"], signature, flush=True)
    return [observation[k] for k in expected]


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("primaries", type=Path)
    ap.add_argument("out", type=Path)
    args = ap.parse_args()
    tsv(args.out / "access.tsv", sorted(access(args.journals), key=lambda r:r["id"]))
    tsv(args.out / "ledger.tsv", sorted(ledger(args.journals), key=lambda r:r["id"]))
    tsv(args.out / "policies.tsv", policies(args.journals, args.primaries))

