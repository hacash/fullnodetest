#!/usr/bin/env python3
"""Run signed balance guards on the auxiliary histories and ABST state probes.

The supplied portfolio is determined by the opening and surviving movements.
A separate verifier decodes the signed action on each branch. Typed ABST
assertions come from the frozen selector, status and provider combination.
"""
import argparse
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import sys

RUN = runpy.run_path(str(Path(__file__).with_name("verify-semantic.py")))
sys.path.insert(0, str(RUN["ROOT"]/"tests/semantic/evidence"))
from accounting import Reader, issuance, MEI
from assurance import rows
from journals import by_id, contents, journal, source, tsv
import portfolio
import portfolio_check

ABST = by_id("hvm/abst")
DOMAINS = ("receivers", "contracts", "assets", "ledger")
TEST = "auxiliary_guards"
# Deployment of the original World::new("abst") parent and its instance.
U = "011f5181c15de1753a5cab3d4f0d6e1dbda9513c08"
A = "016f1e0fc87803a8ea6850444ef0e75782e246eb7c"


def folded(n):
    following = (n.bit_length()+2)//8
    assert 0 <= n < 2**61
    return ((following << (5+8*following)) | n).to_bytes(following+1,"big")


def buf(content):
    return bytes([0x22,len(content)]) + content


def codepiece(owner, request, bad):
    address = bytes.fromhex(owner)
    assert len(address) == 21
    if isinstance(request,str):
        coin = bytearray.fromhex(request)
        coin[-1] ^= int(bad)
        return buf(address) + b"\x06\x01" + buf(coin) + b"\xa2\xeb"
    data = address + bytes([len(request)])
    for i,(serial,count) in enumerate(request):
        data += folded(serial)+folded(count ^ int(bad and i == len(request)-1))
    return buf(data) + b"\x06\x05\xeb"


def programs(items):
    clauses = list(portfolio_check.clauses(items))
    assert clauses
    for i in range(0,len(clauses),24):
        group = clauses[i:i+24]
        prefix = b"".join(codepiece(a,q,False) for a,q in group[:-1])
        yield [(prefix+codepiece(*group[-1],bad)+b"\xef").hex() for bad in (False,True)]


def views(k, b, note):
    rule = ABST[k]
    assert b["outcome"] == rule["decision"] and rule["this"] == "A"
    assert rule["provider"] == rule["code"] and rule["code"] in ("A","U")
    instance = "none" if rule["selector"] == "0" and rule["decision"] == "REJECT" else (
        "7" if rule["entry_status"] == "OK" else "nil")
    # Read U.k first. A failed construction leaves no A to invoke.
    targets = [U,A]
    request = "22016b150100000001"
    second = "22016b150200000001"
    first, bad_first = request+"2009a2eb",request+"2008a2eb"
    other, bad_other = {
        "none": ("",""),
        "7": (second+"2007a2eb",second+"2006a2eb"),
        "nil": (second+"38eb",second+"38a8eb"),
    }[instance]
    programs_ = [first+other+"ef",bad_first+other+"ef"]
    if other:
        programs_.append(first+bad_other+"ef")
    # Check the separately signed, original follow-up. Reconstruct its
    # positive condition without learning a value from its result.
    original = note["input"]["txs"][1]
    assert original["addresses"][1:] == targets
    assert original["actions"] == ["002c00000000"+f"{len(programs_[0])//2:04x}"+programs_[0]]
    return dict(proof=dict(id="VIEW."+k, anchor=k, ordinal=1, expected=rule["decision"],
                           selector=rule["selector"], code=rule["provider"], parent_value=9,
                           instance_value=instance, base=b["publication"]["after"]),
                targets=targets, programs=[programs_], block=b)


def plans(dest, domain, skipped):
    original = journal(dest/"input.jsonl.zst")
    overlays = journal(source(dest, "semantic_witnesses"))
    seen = set()
    for meta, (n, row, raw), (m, w, _) in zip(rows(dest/"inputs.tsv"), original, overlays, strict=True):
        k = meta["id"]
        assert row["id"] == meta["observer"] == "CONTROL.AUX."+k
        assert m == n and w["id"] == "WITNESS."+row["id"] and w["status"] == "MATCH"
        assert meta["input_sha256"] == sha256(raw).hexdigest() and k not in seen
        seen.add(k)
        if k in ABST:
            assert domain == "receivers" and len(row["blocks"]) == 3
            yield views(k, row["blocks"][1], json.loads(w["notes"][2][9:]))
        for i,(b,note) in enumerate(zip(row["blocks"],w["notes"],strict=True)):
            if "stage" in b:
                assert b["outcome"] == "REJECT" and note.startswith("ADMISSION ")
                skipped["admission"] += 1
                continue
            assert note.startswith("OBSERVED ")
            packet = json.loads(note[9:])
            info = packet["input"]
            assert info["hash"] == b["hash"] and b["outcome"] == packet["outcome"]
            label = f"AUX.{domain}.{k}.{i}"
            try:
                data = portfolio.build(label, "auxiliary", domain, int(meta["source_line"]),
                                       k, i, b, info)
                code = list(programs(data["items"]))
            except Exception as err:
                raise ValueError((label,b["height"],b["outcome"])) from err
            data.pop("block")
            yield dict(proof=data, programs=code, block=b)
    if domain == "receivers":
        assert set(ABST) <= seen


def generate(dest, domain, out):
    index = Counter()
    skipped = Counter()
    with (out/"plan.jsonl.zst").open("xb") as fp:
        with subprocess.Popen(["zstd","-q","-3","-T1","-c"],stdin=subprocess.PIPE,stdout=fp) as proc:
            for item in plans(dest,domain,skipped):
                index["plans"] += 1
                index["typed"] += "targets" in item
                index["positive"] += len(item["programs"])
                index["negative"] += sum(len(a)-1 for a in item["programs"])
                proc.stdin.write(json.dumps(item,separators=(",",":")).encode()+b"\n")
            proc.stdin.close()
            assert proc.wait() == 0
    tsv(out/"counts.tsv",[dict(domain=domain,plans=index["plans"],typed=index["typed"],
                               positive=index["positive"],negative=index["negative"],
                               admission=skipped["admission"])])
    print(domain, dict(index),dict(skipped),flush=True)


def capture(dest, domain, out, binary):
    out.mkdir(parents=True)
    generate(dest,domain,out)
    variables = {"SEMANTIC_AUXILIARY_PLAN":str(out/"plan.jsonl.zst")}
    rc = RUN["capture"](out, TEST, binary, 1, (), variables)
    assert not rc, (domain, out)


def inspect_view(r, item):
    p = item["proof"]
    assert r["id"] == "PORTFOLIO."+p["id"] and r["status"] == "MATCH" and not r["failure"]
    assert r["notes"][0].startswith("GUARD ") and json.loads(r["notes"][0][6:]) == p
    programs_, = item["programs"]
    assert len(r["notes"]) == len(programs_) + 1
    charges = 0
    producer = None
    before = None
    for i,(b,expected) in enumerate(zip(r["blocks"],programs_,strict=True)):
        assert r["notes"][i+1].startswith(f"part=0 variant={i} error=")
        ref = item["block"]
        assert b["height"] == ref["height"] + int(ref["outcome"] == "ACCEPT")
        assert b["publication"]["before"] == p["base"]
        if i == 0:
            before = b["publication"]["opening"]
            assert b["outcome"] == "ACCEPT" and b["gas"][1][0] > 0
            charges = b["gas"][1][0]
            assert all(not key.startswith(("ce","cf")) for key,_,_ in b["changes"])
        else:
            assert b["publication"]["opening"] == before
            assert b["outcome"] == "REJECT" and b["publication"]["after"] == p["base"]
            assert "ThrowAbort(652)" in b["error"] and "code: 652," in b["error"]
        stream = Reader(bytes.fromhex(b["wire"]))
        assert stream.number(1) == 1 and stream.number(5) == b["height"]
        timestamp = stream.number(5)
        stream.take(64)
        assert stream.number(4) == 2
        stream.take(4)
        assert stream.number(4) == 0xffffffff
        stream.take(2)
        assert stream.number(1) == 0
        author = stream.take(21)
        if i == 0:
            producer = author
        assert author == producer and author.hex() not in item["targets"]
        assert stream.amount() == issuance(b["height"])*MEI and stream.number(17) == 0
        assert stream.number(1) == 3 and stream.number(5) == timestamp-1
        assert stream.number(1) == 23 and stream.take(21) == author
        assert [stream.take(21).hex(),stream.take(21).hex()] == [U,A]
        assert stream.amount() == 100000*portfolio.ZHU
        assert stream.number(2) == 1 and stream.number(2) == 44 and stream.number(4) == 0
        assert stream.take(stream.number(2)).hex() == expected
        assert stream.number(2) == 1 and stream.number(1) in (2,3)
        stream.take(96)
        assert stream.number(1) == 99 and stream.number(1) == 0
        stream.finished()
    n = 1 + int(p["instance_value"] != "none")
    assert len(programs_) == n+1
    return dict(accounts=0, quantities=0, native_bytes=0, clauses=n, positive=1, negative=n, gas=charges)


def requests_in(raw):
    with contents(raw/"plan.jsonl.zst") as stream:
        for n, data in enumerate(stream, 1):
            assert data.endswith(b"\n")
            yield n, json.loads(data), data


def audit(dest, domain, raw, out):
    out.mkdir(parents=True)
    skipped = Counter()
    summary = Counter()
    typed = []
    stamp = json.loads((raw/(TEST+".json")).read_text())
    assert stamp["name"] == TEST and stamp["exit"] == stamp["zstd_exit"] == 0
    assert stamp["frozen_sha256"] == RUN["MANIFEST_HASH"]
    assert RUN["digest"](source(raw,TEST)) == stamp["journal_sha256"]

    def checks():
        seen = set()
        recorded = journal(source(raw, TEST))
        requests = requests_in(raw)
        for item, (n, row, data), (m, req, _) in zip(plans(dest,domain,skipped),recorded,requests,strict=True):
            assert n == m and req == item
            p = item["proof"]
            k = p["id"]
            assert k not in seen
            seen.add(k)
            view = "targets" in item
            try:
                if view:
                    stats = inspect_view(row,item)
                    typed.append(dict(**p,line=n,sha256=sha256(data).hexdigest(),**stats))
                else:
                    stats = portfolio_check.inspect(row,p)
                    for i,b in enumerate(row["blocks"]):
                        assert row["notes"][i+1].startswith(f"part={i//2} variant={i%2} error=")
                        assert portfolio_check.program(b)[1].hex() == item["programs"][i//2][i%2]
            except Exception as exc:
                raise ValueError((domain,n,k)) from exc
            summary.update(stats)
            summary["plans"] += 1
            summary["typed"] += view
            yield dict(id=k,anchor=p["anchor"],ordinal=p["ordinal"],source=item["block"]["hash"],
                       source_outcome=p["expected"],parent=p["base"],portfolio=p.get("root","-"),
                       line=n,sha256=sha256(data).hexdigest(),**stats)
    tsv(out/"assertions.tsv",checks())
    if domain == "receivers":
        assert len(typed) == len(ABST)
        tsv(out/"abst.tsv",sorted(typed,key=lambda r:r["id"]))
    else:
        assert not typed
    status, = rows(raw/"counts.tsv")
    assert status["domain"] == domain and int(status["admission"]) == skipped["admission"]
    for field in ("plans","typed","positive","negative"):
        assert int(status[field]) == summary[field]
    print(domain, "audited", dict(summary),flush=True)
    return dict(domain=domain,admission=skipped["admission"],**dict(summary))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--auxiliary", type=Path, required=True, help="Completed auxiliary journals directory")
    ap.add_argument("--out", type=Path, required=True, help="New destination")
    ap.add_argument("--audit", type=Path, help="Completed guard journals directory")
    ap.add_argument("--domain", choices=DOMAINS, action="append")
    ap.add_argument("--parallel", type=int, default=3)
    ap.add_argument("--capture-only", action="store_true")
    args = ap.parse_args()
    domains = args.domain or list(DOMAINS)
    assert len(set(domains)) == len(domains) and args.parallel > 0
    assert not (args.capture_only and args.audit)
    RUN["assert_frozen"]()
    inputs = args.auxiliary.resolve(strict=True)
    root = args.out.resolve()
    root.mkdir(parents=True)
    with ProcessPoolExecutor(args.parallel) as pool:
        if args.audit:
            raw = args.audit.resolve(strict=True)
        else:
            raw = root/"journals"
            binary = RUN["build"]([TEST],root,2)[TEST]
            jobs = [pool.submit(capture,inputs/d,d,raw/d,binary) for d in domains]
            for job in jobs:
                job.result()
        if not args.capture_only:
            jobs = [pool.submit(audit,inputs/d,d,raw/d,root/"checks"/d) for d in domains]
            tsv(root/"checks/guards.tsv",[job.result() for job in jobs])
    RUN["assert_frozen"]()


if __name__ == "__main__":
    main()
