"""Check the publication boundaries of all signed PAY sweeps independently."""
import argparse
from collections import Counter
from pathlib import Path

from journals import journal, observe, source, summary, tsv

K = 2_100_000_000_000_000
ONE = 100_000_000


def hac(path):
    pending = {(p, q, r) for q in range(1,101) for r in range(1,q+1)
               for p in range(q-r+1,101)}
    assert len(pending) == 338350
    counts = Counter()
    stats = Counter()
    for line, data, _ in journal(path):
        if data["id"].startswith("SAMPLE."):
            observe(data, stats)
            continue
        key, *fields = data["id"].split(".")
        if not fields:
            fields = (1,1,1) if key == "PAY-048" else (1,2,2)
        p,q,r = map(int, fields)
        pending.remove((p,q,r))
        assert data["level"] == "BLOCK" and data["status"] == "MATCH"
        observe(data, stats)
        try:
            valid = p >= q
            assert key == ("PAY-048" if valid else "PAY-049")
            counts[key] += 1
            fixed = max(q-p, 0)
            balances = [(max(p-q,0)+r-1)*ONE, 0, (q-r)*ONE]
            assert data["notes"] == [f"p={p} q={q} r={r} initial={fixed} M,A,B zhu={balances}"]
            seq = data["blocks"]
            assert seq[0]["height"] == 810001
            if not valid:
                assert seq[0]["outcome"] == "REJECT" and "insufficient" in seq[0]["error"]
                assert seq[1]["hash"] == seq[0]["hash"] and seq[1]["height"] == 810001
                assert seq[1]["publication"]["before"] != seq[0]["publication"]["before"]
                seq = seq[1:]
            assert seq[0]["outcome"] == "ACCEPT" and seq[0]["gas"] == [[0,0],[0,0]]
            if p == q and r == 1:
                assert all(b["parent"] == seq[0]["child"] for b in seq[1:])
                assert [b["outcome"] for b in seq[1:]] == ["ACCEPT"] * (1 + (q > r)) + ["REJECT"]
            else:
                assert len(seq) == 1
        except Exception as exc:
            raise ValueError((data["id"], line)) from exc
    assert not pending
    print(dict(counts),flush=True)
    return summary("semantic_sweeps",stats)


def strip_extrema():
    # Intersect each pair of folded lengths with a periodic band of adjacent
    # residues. Find its first and last intersecting period using inequalities.
    def widths():
        start = 0
        for last in range(7):
            yield (start, min(32*(256**last)-1, K))
            start = 32*256**last
    extrema = set()
    pairs = bands = 0
    for a,b in widths():
        for c,d in widths():
            lo,hi = max(a,K-d,1),min(b,K-c)
            if hi < lo:
                continue
            pairs += 1
            for exponent in range(7):
                w = 256**exponent
                t = 256*w
                size = 0
                for digit in range(256):
                    for offset,count in ((0,K%w+1),(K%w+1,w-K%w-1)):
                        if not count:
                            continue
                        left = digit*w+offset
                        right = left+count-1
                        q0, q1 = -((right-lo)//t), (hi-left)//t
                        if q0 > q1:
                            continue
                        bands += 1
                        first, last = max(lo,q0*t+left), min(hi,q1*t+right)
                        assert first <= last
                        size += ((q1-q0+1)*count - (first-q0*t-left) - (q1*t+right-last))
                        extrema.update((first,last))
                assert size == hi-lo+1
    return extrema,pairs,bands


def sat(path):
    extrema, pairs, strips = strip_extrema()
    proof = (f"{K} arithmetic paths, {pairs} width pairs, {strips} nonempty digit and borrow strips,"
             f" {len(extrema)} distinct witnesses.")
    stats, actual, sample = Counter(), set(), set()
    domain = 0
    for line, data, _ in journal(path):
        assert data["status"] == "MATCH"
        observe(data,stats)
        if data["id"] == "PAY-050.DOMAIN":
            assert data["level"] == "ALGEBRA" and not data["blocks"]
            assert data["notes"][0].startswith(proof)
            domain += 1
            continue
        assert data["level"] == "BLOCK"
        n = int(data["id"].split(".")[-1])
        assert 1 <= n <= K
        found = sample if data["id"].startswith("SAMPLE.") else actual
        assert n not in found
        found.add(n)
        a,b = data["blocks"]
        assert a["outcome"] == b["outcome"] == "ACCEPT"
        assert b["height"] == 810002 and a["height"] == 810001
        assert a["child"] == b["parent"] and a["publication"]["after"] == b["publication"]["before"]
        assert a["gas"] == b["gas"] == [[0,0],[0,0]]
        assert data["notes"] == [f"s={n} initial_B={K-n} closed_A=0 closed_B={K} returned={n}"]
    assert sample == {1,31,32,8191,8192,K//2,K-1,K} and domain == 1
    assert extrema <= actual | {K}
    assert len({n*65536//K for n in actual}) == 65536
    assert len({(K-n) % 65536 for n in actual}) == len({n%65536 for n in actual}) == 65536
    assert len(actual) == 101978
    print(proof,len(actual),"distinct partitioned signed amounts",
          len(actual | sample),"including smoke controls",flush=True)
    return summary("semantic_sat",stats)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("journals", type=Path)
    ap.add_argument("out", type=Path)
    args = ap.parse_args()
    tsv(args.out, [sat(source(args.journals,"semantic_sat")),hac(source(args.journals,"semantic_sweeps"))])

