"""Join independent controls to the chosen case, preserving the original verdict.

The overlay reconstruction checks the observable execution. It cannot certify
a policy decision, manufacture a legal parent or inspect local VM variables.
"""
import argparse
from collections import Counter, defaultdict
import csv
from hashlib import sha256
from pathlib import Path
import re

from journals import contents, journal, model_blocks, read, source, tsv

EXTRA = "bindings kernel rebate editions provisional mint recovery".split()
PAIRS = {"CHN-009", "MIX-004", "MIX-011", "MIX-015", "MIX-027"}
ANCHORS = PAIRS | {"IR-015", "DIA-019", "HOOK-037", "PAY-048", "PAY-049", "AST-040"}


def load_originals(folder):
    found = {}
    for name in ["sweeps", "assets", "contracts", "receivers", "ledger"]:
        for _, row, _ in journal(source(folder, "semantic_"+name), ANCHORS):
            k = row["id"]
            assert k not in found
            found[k] = row["blocks"]
            if name == "sweeps" and {"PAY-048", "PAY-049"} <= found.keys():
                break
    assert found.keys() == ANCHORS
    return found


def compare(a, b, compact=False):
    for field in ("hash", "height", "wire", "outcome", "error", "changes", "gas", "receipts"):
        assert a.get(field) == b.get(field), field
    a, b = a["publication"].copy(), b["publication"].copy()
    if compact:
        del b["opening"]
    assert a == b


def controls(folder):
    original = load_originals(folder)
    for target in EXTRA:
        path = source(folder, "semantic_"+target)
        for n, row, raw in journal(path):
            assert row["status"] == "MATCH" and not row["failure"]
            k = row["id"]
            blocks, model = row["blocks"], model_blocks(row)
            comments = " ".join(row["notes"])
            def evidence(case, category, pos, interpretation, custom=False):
                b = (model if custom else blocks)[pos]
                code = re.search(r"code: (\d+)", b.get("error", ""))
                return dict(case_id=case, observation=k, evidence=category,
                            journal=path.name, line=n, line_sha256=sha256(raw).hexdigest(),
                            packet=("model" if custom else "block"), ordinal=pos,
                            height=b["height"], block_hash=b["hash"], observed=b["outcome"],
                            code=code[1] if code else "-", before=b["publication"]["before"],
                            after=b["publication"]["after"], scope=interpretation)
            if target == "bindings":
                assert k in ("PAY-048", "PAY-049")
                for a, b in zip(original[k], blocks, strict=True):
                    compare(a, b, compact=True)
                yield evidence(k, "OPENING", 0, "Full opening for the identical first grid point and probes.")
            elif target == "provisional":
                _, case, side = k.split(".")
                assert case in PAIRS
                pos = ("left", "right").index(side)
                compare(original[case][pos], blocks[0])
                yield evidence(case, "PRECOMMIT", 0, "Same signed candidate, opening and result as side "+side+".")
            elif target == "kernel":
                case = k.split(".")[1]
                assert case in ("IR-034", "IR-035")
                exact = k.count(".") == 1
                if exact:
                    remaining = "[500, 200, 19]" if case == "IR-034" else "[500, 3, 19]"
                    assert "remaining g/c/r="+remaining in comments
                    assert "OutOfGas(401)" in blocks[2]["error"]
                yield evidence(case, "SIGNED_LIMIT" if exact else "NEIGHBOUR", 2,
                               "Calibrated guest entry at the specified remaining budget." if exact else
                               "Adjacent signed control with a changed reservation or budget.")
            elif target == "rebate":
                if model:
                    case = k.split(".")[1]
                    for i, b in enumerate(model):
                        yield evidence(case, "REBATE_MODEL", i, "Derived chain 61002. "+b["role"], True)
                else:
                    case = "GAS-030" if k.endswith("030") else "GAS-031"
                    edit = k.endswith("EDIT")
                    assert ("Q=120 " if edit else "Q=1044 ") in comments
                    for i in (1, 2) if edit else (1,):
                        yield evidence(case, "MAIN_CREDIT" if edit else "MAIN_GROSS", i,
                            "SEDIT matches the credit only." if edit else "SDEL gives a larger credit.")
            elif target == "recovery":
                assert k == "RECOVERY.AST-040"
                left, right = blocks
                assert left["wire"] == right["wire"] == original["AST-040"][0]["wire"]
                assert left["outcome"] == "REJECT" and right["outcome"] == "ACCEPT"
                assert "code: 581," in left["error"] and "AST balance interrupted" in left["error"]
                assert "code: 582," in original["AST-040"][0]["error"]
                assert left["publication"]["opening"] == right["publication"]["opening"]
                assert left["publication"]["before"] == left["publication"]["after"]
                compare(original["AST-040"][1], right)
                yield evidence("AST-040", "READ_INTERRUPTION", 0,
                               "Fatal error 581 at F1 on the intact opening. No state is published.")
                yield evidence("AST-040", "RETRY", 1,
                               "The same candidate bytes and opening select Q3 after read recovery.")
            elif target == "editions":
                _, case = k.split(".")
                if case == "IR-015":
                    compare(original[case][2], blocks[3])
                    for i, code in enumerate([None, 205, 206, 206]):
                        if code:
                            assert f"code: {code}," in blocks[i]["error"]
                        else:
                            assert blocks[i]["outcome"] == "ACCEPT"
                        yield evidence(case, "PRECEDENCE", i,
                            "Jump PC " + ("3" if i < 2 else "4") + ", terminal " + ("NOP." if i%2 else "END."))
                elif case == "HOOK-037":
                    for idx in (0, 1):
                        compare(original[case][idx], blocks[idx])
                    assert "ActDisabled" in blocks[1]["error"]
                    yield evidence(case, "HOST_RESTRICTION", 1, "Ordinary action policy stops dispatch.")
                    for i, b in enumerate(model):
                        yield evidence(case, "HOST_MODEL", i, "One policy substitution. " + b["role"], True)
                else:
                    assert case == "CODE-052"
                    assert blocks[2]["wire"][178:] == blocks[5]["wire"][178:]
                    assert blocks[2]["publication"]["before"] != blocks[5]["publication"]["before"]
                    for i in (2, 5):
                        yield evidence(case, "FRESH_SIBLING", i,
                            "Equal revision and size on separate branches. A live replacement still needs the draft.")
            else:
                assert k == "MINT.DIA-019.order"
                for i in (0, 2, 3):
                    compare(original["DIA-019"][i], blocks[i])
                assert "difficulty" in blocks[1]["error"]
                for i in (0, 1):
                    yield evidence("DIA-019", "PROOF_CONTROL", i,
                        "The second action fails independently. The two-proof premise is still unbound.")


def cases(folder, results, witness, output):
    supplemental = list(controls(folder))
    assert len(supplemental) == len({(r["observation"], r["packet"], r["ordinal"]) for r in supplemental})
    tsv(output / "supplements.tsv", supplemental)
    extra = defaultdict(list)
    for item in supplemental:
        extra[item["case_id"]].append(item["evidence"])
    with contents(witness) as raw:
        observation = {r["id"]: r for r in csv.DictReader((line.decode() for line in raw), delimiter="\t")}
    with results.open() as fp:
        rows = {r["id"]: r for r in csv.DictReader(fp, delimiter="\t")}
    assert len(rows) == 5212 and extra.keys() <= rows.keys()
    result = []
    for n, ref in enumerate(read("catalog/cases"), 2):
        k = ref["id"]
        r, w = rows[k], observation[k]
        assert r["basis"] == ref["basis"] and r["expected"] == ref["decision"]
        assert r["status"] == w["status"]
        if k not in ("PAY-048", "PAY-049"):
            assert w["original_line"] == r["line"] and w["original"] in r["journal"]
        else:
            assert w["original"] == "bindings"
        normative = r["status"]
        if normative == "MATCH":
            normative = {"ASSUMED": "AWAITING_APPROVAL", "DERIVED": "CONDITIONAL",
                         "SPEC": "SCOPED_OBSERVATION"}[r["basis"]]
        result.append(dict(id=k, catalog_line=n, basis=r["basis"], reach=r["reach"],
                           status=r["status"], interpretation=normative,
                           initial=r["evidence"], supplements="|".join(sorted(set(extra.get(k, ())))) or "-",
                           trace=w["observer_line"], blocks=w["blocks"], admission=w["admission"],
                           reads=w["read"], writes=w["write"], deletes=w["delete"],
                           commits=w["commit"], undos=w["undo"], reverted=w["reverted"],
                           unpublished=w["unpublished"]))
    tsv(output / "claims.tsv", result)
    print(len(result), "cases", len(extra), "supplemented cases", len(supplemental), "controls")
    print(dict(Counter(r["interpretation"] for r in result)))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("journals", type=Path)
    p.add_argument("results", type=Path)
    p.add_argument("witness", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    cases(args.journals, args.results, args.witness, args.output)
