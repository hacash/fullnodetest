"""Prove the PAY-050 arithmetic and canonical Fold64 round trips with bit-vectors.

Run with JOURNALS DIRECTORY. This model covers the variable SAT component
of two transfers on distinct funded accounts. It assumes every other
operation, including authorization, succeeds. Its proofs do not describe
execution of one signed block for every integer or verify compiled Rust.
"""
import argparse
import ctypes
from ctypes.util import find_library
from hashlib import sha256
from pathlib import Path
import shutil
import subprocess

from journals import ROOT, journal, source, tsv

K = 2_100_000_000_000_000
FILES = ("base/field/src/types/fold64.rs", "protocol/field/src/types/satoshi.rs",
         "protocol/base/src/corestate/balances.rs",
         "protocol/protocol/src/actions/guard/execute.rs")


def constant(x):
    return f"(_ bv{x} 64)"


def width_intervals():
    # Derive the partition from powers of two, separately from the signed
    # sweep's strip-enumeration logic. The header uses five payload bits.
    ranges = [((1 << (5 + 8*i-8)) if i else 0, (1 << (5+8*i))-1) for i in range(7)]
    spans = []
    for i, (left, right) in enumerate(ranges, 1):
        for j, (a, b) in enumerate(ranges, 1):
            lo, hi = max(left, K-b, 1), min(right, K-a)
            if lo <= hi:
                spans.append((lo, hi, i, j))
    frontier = 1
    for lo, hi, i, j in sorted(spans):
        assert frontier == lo and hi >= lo
        frontier = hi + 1
        yield lo, hi, i, j
    assert len(spans) == 13 and frontier == K + 1


def formula():
    # Independent symbolic functions representing the field codec. For each
    # selected width, take the low bytes, replace the high three bits with
    # width - 1, decode the prefix, and rebuild using shifts and OR.
    script = ["(set-logic QF_BV)", "(set-option :timeout 30000)",
              "(declare-const s (_ BitVec 64))"]
    def bind(name, expression, typ="(_ BitVec 64)"):
        script.append(f"(define-fun {name} () {typ} {expression})")

    def both(args):
        return "(and " + " ".join(args) + ")"

    def codec(name, value, width):
        shift = 8 * (width-1)
        cap = 1 << (5 + shift)
        # Equivalent to the width computation using significant bit count.
        test = f"(bvult {value} {constant(cap)})"
        if width > 1:
            test = both([test, f"(bvuge {value} {constant(cap >> 8)})"])
        bind(name+"Size", test, "Bool")
        top = f"((_ extract {shift+4} {shift}) {value})"
        head = f"(concat (_ bv{width-1} 3) {top})"
        bind(name+"Head", head, "(_ BitVec 8)")
        prefix = f"(= ((_ extract 7 5) {name}Head) (_ bv{width-1} 3))"
        carry = f"((_ zero_extend 59) ((_ extract 4 0) {name}Head))"
        for i in range(width - 2, -1, -1):
            byte = f"((_ zero_extend 56) ((_ extract {8*i+7} {8*i}) {value}))"
            carry = f"(bvor (bvshl {carry} {constant(8)}) {byte})"
        bind(name, carry)
        return [name+"Size", prefix, f"(= {name} {value})", f"(bvule {name} K)"]

    bind("zero", constant(0))
    bind("one", constant(1))
    bind("K", constant(K))
    bind("remaining", "(bvsub K s)")
    # Every probe includes a satisfiable control. This catches an empty
    # assumption set or broken positive bounds before testing the negation.
    script += ["(assert (and (bvugt s zero) (bvule s K)))"]
    obligations = []
    groups = list(width_intervals())
    for i, (lo, hi, src, dst) in enumerate(groups):
        prefix = f"r{i}_"
        script += ["(push)", f"(assert (and (bvuge s {constant(lo)}) (bvule s {constant(hi)})))",
                   "(check-sat)"]
        a, b, a1, b1, a2, b2 = [prefix+k for k in ("a", "b", "a1", "b1", "a2", "b2")]
        conditions = codec(a, "s", src) + codec(b, "remaining", dst)
        # Outward payment. The source covers it, debit zero and filled
        # destination must survive re-encoding in the composite balances.
        bind(prefix+"sub", f"(bvsub {a} s)")
        bind(prefix+"add", f"(bvadd {b} s)")
        conditions += [f"(bvuge {a} s)", f"(bvuge {prefix}add {b})"]
        conditions += codec(a1, prefix+"sub", 1) + codec(b1, prefix+"add", 7)
        conditions += [f"(= {a1} zero)", f"(= {b1} K)", f"(bvuge {b1} K)"]
        # Return payment. Include both new balance floors, no borrow on
        # the sender, no wrap on the recipient and exact conservation.
        bind(prefix+"returnA", f"(bvadd {a1} s)")
        bind(prefix+"returnB", f"(bvsub {b1} s)")
        conditions += [f"(bvuge {b1} s)", f"(bvuge {prefix}returnA {a1})"]
        conditions += codec(a2, prefix+"returnA", src) + codec(b2, prefix+"returnB", dst)
        conditions += [f"(= {a2} {a})", f"(= {b2} {b})",
                       f"(bvuge {a2} s)", f"(bvuge {b2} remaining)",
                       f"(= (bvadd {a2} {b2}) K)"]
        # Neighbours distinguish the instruction limit, debit limit and
        # strict recipient capacity. The one-unit underpayment misses K.
        conditions += [f"(bvugt (bvadd s one) {a})",
                       f"(bvugt (bvadd (bvadd {b} one) s) K)",
                       f"(bvult (bvadd {b} (bvsub s one)) K)"]
        obligations.append(len(conditions))
        script += ["(assert (not " + both(conditions) + "))", "(check-sat)", "(pop)"]
    return "\n".join(script)+"\n", groups, obligations


def solve(script):
    binary = shutil.which("z3")
    if binary:
        return subprocess.check_output([binary, "-in"], text=True, input=script).split()
    # The C API is enough on systems that ship libz3 but no Python package.
    path = find_library("z3")
    if not path:
        raise RuntimeError("The optional PAY-050 proof needs the z3 executable or libz3")
    api = ctypes.CDLL(path)
    ptr = ctypes.c_void_p
    for attr, args, result in [
            ("Z3_mk_config", (), ptr), ("Z3_del_config", (ptr,), None),
            ("Z3_mk_context", (ptr,), ptr), ("Z3_del_context", (ptr,), None),
            ("Z3_eval_smtlib2_string", (ptr, ctypes.c_char_p), ctypes.c_char_p)]:
        method = getattr(api, attr)
        method.argtypes, method.restype = args, result
    cfg = api.Z3_mk_config()
    ctx = api.Z3_mk_context(cfg)
    api.Z3_del_config(cfg)
    try:
        return api.Z3_eval_smtlib2_string(ctx, script.encode()).decode().split()
    finally:
        api.Z3_del_context(ctx)


def check(folder, dest):
    dest.mkdir(parents=True, exist_ok=True)
    script, groups, clauses = formula()
    (dest / "pay-050.smt2").write_text(script)
    answer = solve(script)
    (dest / "pay-050.out").write_text("\n".join(answer)+"\n")
    assert answer == ["sat", "unsat"] * len(groups), answer
    rows = []
    for file in FILES:
        rows.append(dict(path=file, digest=sha256((ROOT.parent / file).read_bytes()).hexdigest()))
    tsv(dest / "model-sources.tsv", rows)

    # Join the two actual signed candidates per amount. Duplicate boundary
    # smokes count only once. Width pairs in the symbolic table must each
    # have both endpoints represented by real executions.
    sampled = set()
    for _, row, _ in journal(source(folder, "semantic_sat")):
        if row["id"] == "PAY-050.DOMAIN":
            continue
        assert row["status"] == "MATCH" and len(row["blocks"]) == 2
        assert all(b["outcome"] == "ACCEPT" for b in row["blocks"])
        sampled.add(int(row["id"].split(".")[-1]))
    total = 0
    for i, ((lo, hi, a, b), terms) in enumerate(zip(groups, clauses, strict=True)):
        assert lo in sampled and hi in sampled
        count = sum(lo <= s <= hi for s in sampled)
        total += count
        yield dict(id="PAY-050", lo=lo, hi=hi, width_A=a, width_B=b, paths=hi-lo+1,
                   assertions=terms, inhabited=answer[2*i], counterexample=answer[2*i+1],
                   signed_distinct=count)
    assert total == len(sampled)
    print(K, "integer values in the model,", len(groups), "width pairs,", total, "signed witnesses")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("journals", type=Path)
    p.add_argument("directory", type=Path)
    opt = p.parse_args()
    tsv(opt.directory / "pay-050.tsv", check(opt.journals, opt.directory))
