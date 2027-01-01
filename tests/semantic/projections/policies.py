"""Both alternatives for each open rule and the eight resulting policies."""
from collections import Counter, defaultdict
from itertools import product
from checks import Table, joined, read


def verdict(p):
    return "ACCEPT" if p else "REJECT"


def selectors():
    for outer, inner in product(("", "S11", "S00"), ("", "T", "P1", "T,P1")):
        contents = f"S00[{inner}]"
        shape = f"{outer}[{contents}]" if outer else contents
        attempts = int(outer == "S11")
        commit = f"Attempts {attempts}, gas {40*attempts}, no payment. Publish ID"
        lose = "No attempt, fee, reward or ID"
        allowed = ["P1" in inner, inner != "T"]
        yield "D01", shape, [(a, commit if a else lose) for a in allowed]


def inscriptions():
    for q, steps in product((255, 256, 65535, 65536, 65537, 16777215, 16777216),
                            ("E", "E T", "T E")):
        n = (q.bit_length()+7) // 8
        owner = "B" if "T" in steps else "A"
        held = "A owns x0, h=H−200. No debit, transfer, edit or reward"
        edit = f"{owner} owns ok, h=H. Debit A {100+q} units, edit burn {q*10**8} u238"
        yield "D02", f"{steps} with q={q}, bytes {n}+2", [
            (w <= 4, edit if w <= 4 else held) for w in [n+2, n]]


def kernels():
    for caps, cash in product(product((16, 17), repeat=3), range(56, 61)):
        shape = f"caps {caps}, R={cash}, third needs {caps[2]+3}r"
        outcomes = []
        for actual in [True, False]:
            spent = done = 0
            for i, cap in enumerate(caps):
                available = cash-spent
                if available < cap+3:
                    assert i == 2
                    break
                done += 1
                spent += 3+(16 if actual else cap)
            outcomes.append((done == 3,
                f"Third has {available}r. Completed {done}, local {4*done}c and {spent}r"))
        yield "D09", shape, outcomes


def policies():
    issues = {
        "D01": ("business required", "exclude guard-only",
                "Count guard and payment terminals before any cap. Then collect outer bitmap and paid edges"),
        "D02": ("whole ≤4", "magnitude ≤4",
                "Read bill bytes, owner at E, exact protocol burn and edit eligibility at H+1"),
        "D09": ("actual output", "declared output",
                "Check each reservation, first paid difference and third admission. R excludes intervening resource work")
    }
    controls = Table("alternatives", "id")
    results = []
    for k, (issue, shape, sides) in enumerate([*selectors(), *inscriptions(), *kernels()], 1):
        (a, u), (b, v) = sides
        left, right, evidence = issues[issue]
        key = controls.compare(f"FORK-{k:03}", issue=issue, input=shape,
            reach="MODEL" if issue == "D09" else "MAIN", left=left, right=right,
            left_decision=verdict(a), right_decision=verdict(b), left_detail=u, right_detail=v,
            distinction="admission" if a != b else "charge" if u != v else "control",
            observation=evidence)
        results.append((key, issue, (a,b)))
    policies = Table("policies", "D01", "D02", "D09")
    signatures = set()
    for one, two, nine in product(range(2), repeat=3):
        choice = dict(D01=one, D02=two, D09=nine)
        signature = "".join(verdict(bits[choice[issue]])[0] for _, issue, bits in results)
        signatures.add(signature)
        policies.compare(*(issues[i][k] for i, k in choice.items()), AST_029=verdict(one),
            TX_060=verdict(one), INS_032=verdict(two), IR_036=verdict(not nine),
            inscription="replace and burn 655.37 HAC" if two else "unchanged",
            kernels="one completed, second denied" if nine else "two completed",
            accept=signature.count("A"), reject=signature.count("R"), signature=signature,
            links=[key for key,_,_ in results])
    assert len(signatures) == 8


def catalog():
    rows = read("catalog/cases")
    by_id = {r["id"]: r for r in rows}
    assert len(by_id) == len(rows) == 5212
    by_rule = defaultdict(list)
    assumed, undecided = Table("assumptions", "id"), Table("open", "id")
    for r in rows:
        by_rule[r["rule"]].append(r)
        if r["basis"] in ("OPEN", "ASSUMED"):
            table = undecided if r["basis"] == "OPEN" else assumed
            table.compare(r["id"], **{k:v for k,v in r.items() if k!="id"}, links=[r["id"]])
    rules = Table("rulebook", "rule")
    for rule, cases in by_rule.items():
        counts = Counter(r["decision"] for r in cases)
        def first(*opts):
            return next((r["id"] for r in cases if r["decision"] in opts), "-")
        def distinct(field):
            return dict.fromkeys(r[field] for r in cases)
        labels = ["ACCEPT", "REJECT", "ABORT", "OPEN"]
        scope = ("POLICY" if counts["OPEN"] else
                 "BOTH" if counts["ACCEPT"] and counts["REJECT"] else
                 "ACCEPT" if counts["ACCEPT"] else "REJECT")
        rules.compare(rule, topic=rule.split("-")[0], scope=scope, members=len(cases),
            families=len(distinct("family")), basis=joined(distinct("basis"), "|"),
            reach=joined(distinct("reach"), "|"), first_accept=first("ACCEPT"),
            first_reject=first("REJECT"), first_other=first("ABORT","OPEN"),
            cases=joined(distinct("id"),"|"), links=list(distinct("id")),
            **{label.lower():counts[label] for label in labels})
    revisions = defaultdict(list)
    for d in read("revisions"):
        assert by_id[d["id"]][d["field"]] == d["edition_03"]
        revisions[d["id"]].append(d["field"])
    for d in read("changes-04"):
        assert by_id[d["id"]][d["field"]] == d["edition_04"]
    index = Table("assumption-index", "id")
    for source in ("vm","ledger"):
        for row in read(f"{source}-challenge"):
            for c in row["cases"].split(","):
                r = by_id[c]
                assert r["basis"] == "ASSUMED" and r["rule"] == row["rule"]
                index.compare(c, rule=r["rule"], review=source, group_verdict=row["verdict"],
                              revised_fields=joined(revisions[c], ", "), links=[c])
    for topic in {c.split("-")[0] for c in by_id}:
        assert read("topics/"+topic) == [r for r in rows if r["id"].startswith(topic+"-")]


def run():
    policies()
    catalog()
