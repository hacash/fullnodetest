"""Reconcile every RXP opening, compact publication and local paid path."""
import argparse
import hashlib
import json
from collections import Counter
from itertools import groupby
from pathlib import Path

from review import ROOT, rows


MAX = 10_000_000_000
H = 900000
RESERVE = {"57": 3263500, "58": 3492000, "99": 55955500}


def plans():
    cash = {r["id"]: (r, sha) for r, sha in rows("review/cash-10") if r["topic"] == "RXP"}
    answer = {}
    for key, (r, digest) in cash.items():
        points = []
        expected = 0
        for segment in r["ranges"].split("|"):
            bounds, label = segment.split("=")
            a, b = map(int, bounds.split(".."))
            assert a == expected and b >= a
            expected = b+1
            points += [(x, label) for x in sorted({a, b})]
        assert expected == MAX+1 and MAX == points[-1][0]
        answer["R10."+key] = r, digest, points
    assert len(cash) == 4536 and sum(len(v[2]) for v in answer.values()) == 24212
    for anchor, digest in rows("review/examples-10"):
        if anchor["topic"] == "RXP":
            r, _, points = answer["R10."+anchor["cash_id"]]
            assert int(anchor["x"]) == MAX
            answer["R10."+anchor["id"]] = r, digest, [points[-1]]
    assert len(answer) == 4608
    return answer


def charges(step):
    gross = sum(int(step[k]) for k in "CRSJ")
    return [gross, max(0, gross-int(step["rebate"]))]


def verify_endpoint(plan, steps, point, block_it, local_it, event_it, close_it, counts):
    x, label = point
    order = plan["order"]
    reserve = dict(zip("ABC", map(RESERVE.get, plan["gas_ABC"].split("-")), strict=True))
    cash, keep, event = x, 0, "PASS"
    for pos, step in enumerate(steps, 1):
        paid = [int(step[k]) for k in "CRSJ"]
        failed = False
        if cash < reserve[step["op"]]:
            paid = [0] * 4
            event, failed = "RESERVE", True
        elif step["decision"] == "REJECT":
            event, failed = "BODY", True
        else:
            cash -= 500*charges(step)[1] + 10000
            assert cash >= 0
            if pos == 3 or plan["cuts"][pos-1] == "C":
                keep = pos
        local = next(local_it)
        assert local.startswith(f'{step["id"]} local={paid} rebate=')
        assert local.endswith("error=None") == (not failed)
        if failed:
            break
    assert label == f'{pos}{order[pos-1]}.{event}/{keep}'
    assert f'x={x} event={label} stop={steps[pos-1]["id"]}' in next(event_it)
    counts[event] += 1
    previous = None
    blocks, burn = 0, 0
    for h, batch in groupby(steps[:pos], key=lambda s: int(s["height"])):
        group = list(batch)
        block = next(block_it)
        assert block["height"] == h == H+blocks and block["parent"] and block["hash"]
        if previous:
            assert block["parent"] == previous
        retained = int(group[-1]["step"]) <= keep
        publish = block["publication"]
        if retained:
            assert block["outcome"] == "ACCEPT" and publish["status"] == "COMMIT_REOPEN"
            payments = [charges(s) for s in group]
            assert block["gas"] == [[0, 0], *payments]
            burn += 500*sum(payment[1] for payment in payments)
            previous = block["child"]
            blocks += 1
        else:
            assert block["outcome"] == "REJECT" and publish["status"] == "UNCHANGED"
            assert block["error"] and publish["before"] == publish["after"]
            if event == "RESERVE":
                assert "insufficient" in block["error"]
        counts[publish["status"]] += 1
    tip = steps[keep-1]["after"] if keep else steps[0]["before"]
    goal = steps[keep-1]["goal"] if keep else "MISS"
    p, m = x - burn - 10000*keep, 800000000*blocks + 10000*keep
    title = order[:keep] or "-"
    assert next(close_it) == f"confirmed={title} P={p} M={m} gas_zhu={burn} tip={tip} {goal}"
    return event, keep, p, m, burn, blocks, tip, goal


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", nargs="*", type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "target/semantic/assets-cash-review.tsv")
    args = parser.parse_args()
    pending = plans()
    source = {r["id"]: r for r, _ in rows("hvm/rent-sequence")}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    counts = Counter()
    with args.output.open("w") as dst:
        print("id", "source_sha256", "evidence_sha256", "cash_id", "x", "event", "kept",
              "P_zhu", "M_zhu", "gas_zhu", "blocks", "tip", "goal", sep="\t", file=dst)
        for log in args.journal or [ROOT / "target/semantic/results/semantic_assets.jsonl"]:
            with log.open("rb") as f:
                for line in f:
                    if b'"R10.' not in line:
                        continue
                    record = json.loads(line)
                    key = record["id"]
                    assert record["status"] == "MATCH" and not record["failure"], (key, record["failure"])
                    plan, source_digest, endpoints = pending.pop(key)
                    evidence = hashlib.sha256(line).hexdigest()
                    branch = iter(record["blocks"])
                    local = (s for s in record["notes"] if " local=" in s)
                    events = (s for s in record["notes"] if " event=" in s)
                    closing = (s for s in record["notes"] if s.startswith("confirmed="))
                    steps = [source[step] for step in plan["steps"].split(",")]
                    for point in endpoints:
                        result = verify_endpoint(plan, steps, point, branch, local, events, closing, counts)
                        print(key, source_digest, evidence, plan["id"], point[0], *result, sep="\t", file=dst)
                    assert all(next(it, None) is None for it in (branch, local, events, closing))
    assert not pending, list(pending)[:5]
    print("4536 schedules, 24212 endpoints and 72 additional case bindings", dict(counts))


if __name__ == "__main__":
    main()
