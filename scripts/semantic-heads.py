#!/usr/bin/env python3
"""Execute and reopen the remaining full-image candidates in temporary redb.

Input is a completed semantic-campaign output with its controls and checks.
The normal physical run already covers all primary histories. This command
fills the other streams with complete opening images, including large grids.
Each invocation checks input identity and the exact output partition.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/"tests/semantic/evidence"))
from assurance import rows
from durable import SUBSET

RUN = runpy.run_path(str(ROOT/"scripts/verify-semantic.py"))
digest = RUN["digest"]


@dataclass(frozen=True)
class Stream:
    name: str
    path: Path
    digest: str
    mode: str
    attempts: int
    accepted: int
    refused: int
    admission: int
    parts: int

    def part(self, n):
        assert 0<=n<self.parts
        return f"{self.name.removesuffix('.jsonl.zst')}.{n:02d}-of-{self.parts:02d}"


def select(root,controls):
    physical = {v["journal"]:v for v in rows(root/"checks/physical.tsv")}
    covered = set()
    for r in rows(root/"checks/campaign.tsv"):
        name=r["journal"]
        if not int(r["openings"]):
            continue
        assert r["blocks"]==r["openings"]
        base=physical.get(name,{})
        if base:
            covered.add(name)
        n=int(r["openings"])-int(r["model"])-int(r["admission"])-int(base.get("candidates",0))
        if n==0:
            continue
        if base:
            assert name in {f"semantic_{k}.jsonl.zst" for k in SUBSET}
        # Models can appear alongside real signed counterparts. The reader
        # checks decisions in these mixed streams against the block lists.
        group="additional" if base else "all"
        assert n>0
        count=max(1,(n+59999)//60000)
        yield Stream("core/"+name,root/"journals"/name,r["compressed_sha256"],group,n,
                     int(r["ACCEPT"])-int(base.get("ACCEPT",0)) if not int(r["model"]) else -1,
                     int(r["REJECT"])-int(r["admission"])-int(base.get("REJECT",0)) if not int(r["model"]) else -1,
                     int(r["admission"])-int(base.get("admission",0)),count)
    assert covered==physical.keys()
    targets=runpy.run_path(str(ROOT/"scripts/semantic-controls.py"))["TARGETS"]
    items={r["name"]:r for r in rows(controls/"checks/controls.tsv")}
    assert items.keys()==set(targets)
    for k in targets:
        r=items[k]
        name=k+".jsonl.zst"
        assert int(r["blocks"])>0 and int(r["model_blocks"])==int(r["admission"])==0
        yield Stream("controls/"+name,controls/"journals"/name,r["sha256"],"all",
                     int(r["blocks"]),int(r["ACCEPT"]),int(r["REJECT"]),0,1)


def guards(root, domains):
    """Extra signed assertions are disjoint from the core head inventory."""
    assert len(set(domains)) == len(domains)
    for domain in domains:
        if domain == "reentry":
            assert len(domains) == 1
            j = root/"journals"
            table = list(rows(root/"reentry.tsv"))
            assert len(table) == 420
            p, n = (sum(int(r[field]) for r in table) for field in ("positive","negative"))
            assert (p,n) == (420,840)
        else:
            j = root/"journals"/domain
            entry, = rows(j/"counts.tsv")
            assert entry["domain"] == domain
            p, n = int(entry["positive"]), int(entry["negative"])
        stamp = json.loads((j/"auxiliary_guards.json").read_text())
        assert stamp["name"] == "auxiliary_guards" and stamp["exit"] == stamp["zstd_exit"] == 0
        assert stamp["frozen_sha256"] == RUN["MANIFEST_HASH"]
        stream = "auxiliary_guards.jsonl.zst"
        # Large transaction tables can contain many repeated opening rows.
        parts = 6 if domain == "ledger" else max(1, (p+n+27999)//28000)
        yield Stream("guards/"+domain+"/"+stream,j/stream,stamp["journal_sha256"],
                     "all",p+n,p,n,0,parts)


def binary(out,jobs):
    cmd=["cargo","test","--release","--locked","--no-run","--message-format=json-render-diagnostics",
         "-j",str(jobs),"-p","fullnode-tests","--test","semantic_redb"]
    with (out/"build.log").open("ab") as log:
        data=subprocess.check_output(cmd,cwd=ROOT,stderr=log,
                                     env={**os.environ,"CARGO_INCREMENTAL":"0"})
    exe,=[i["executable"] for i in map(json.loads,data.splitlines())
          if i.get("target",{}).get("name")=="semantic_redb" and i.get("executable")]
    return Path(exe)


def info(stream,part):
    return dict(journal=stream.name,journal_sha256=stream.digest,selection=stream.mode,
                part=part,parts=stream.parts)



def run(stream,part,exe,exehash,out,temporary):
    base=stream.part(part)
    dest=out/"streams"/(base+".tsv.zst")
    meta=out/"streams"/(base+".json")
    meta.parent.mkdir(exist_ok=True,parents=True)
    data=dict(**info(stream,part),executable_sha256=exehash)
    if meta.exists():
        old=json.loads(meta.read_text())
        assert all(old[k]==v for k,v in data.items()) and old["heads_sha256"]==digest(dest)
        print(base,"already captured",flush=True)
        return
    t=time.monotonic()
    path=dest.with_suffix("")
    log=out/"streams"/(base+".log")
    assert not path.exists() and not dest.exists(), base
    env={k:v for k,v in os.environ.items() if not k.startswith("SEMANTIC_")}
    if temporary:
        env["TMPDIR"]=str(temporary)
    env.update(SEMANTIC_JOURNALS=str(stream.path),SEMANTIC_REDB_OUTPUT=str(path),
               SEMANTIC_REDB_SLICE=f"{part}/{stream.parts}",SEMANTIC_REDB_SELECT=stream.mode)
    with log.open("wb") as outlog:
        subprocess.run([exe,"--ignored","--nocapture","--exact","reopened_additional_heads"],
                       env=env,cwd=ROOT,stdout=outlog,stderr=subprocess.STDOUT,check=True)
    assert "test result: ok. 1 passed" in log.read_text(), base
    with path.open("rb") as f:
        count=sum(1 for _ in f)-1
    assert count>0
    subprocess.run(["zstd","-q","-T1","-3","-o",dest,"--",path],check=True)
    subprocess.run(["zstd","-qt","--",dest],check=True)
    data.update(seconds=round(time.monotonic()-t,3),heads_sha256=digest(dest),attempts=count,
                temporary=str(temporary) if temporary else "platform")
    meta.write_text(json.dumps(data,indent=2)+"\n")
    path.unlink()
    print(base,count,f"{data['seconds']}s",flush=True)


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root",type=Path,required=True)
    ap.add_argument("--controls",type=Path,help="Defaults to ROOT/controls")
    ap.add_argument("--guards",nargs="+",choices=("receivers","contracts","assets","ledger","reentry"),
                    help="Use these auxiliary guard captures under ROOT/journals")
    ap.add_argument("--out",type=Path,required=True)
    ap.add_argument("--temporary",type=Path,help="Temporary directory for redb devices")
    ap.add_argument("--parallel",type=int,default=3)
    ap.add_argument("--build-jobs",type=int,default=2)
    choose=ap.add_mutually_exclusive_group()
    choose.add_argument("--plan",action="store_true")
    choose.add_argument("--resume",action="store_true",help="Reuse completed parts with identical inputs and binary")
    choose.add_argument("--audit",type=Path,help="Check a completed capture directory without running Rust")
    opt=ap.parse_args()
    if not __debug__ or min(opt.parallel,opt.build_jobs)<1:
        ap.error("Use positive job counts and enable assertions")
    RUN["assert_frozen"]()
    root=opt.root.resolve(strict=True)
    if opt.guards and opt.controls:
        ap.error("Supply one capture type per output directory")
    if opt.temporary:
        opt.temporary=opt.temporary.resolve(strict=True)
        assert opt.temporary.is_dir()
    out=opt.out.resolve()
    if opt.guards:
        targets=list(guards(root,opt.guards))
    else:
        targets=list(select(root,(opt.controls or root/"controls").resolve(strict=True)))
    assert len({s.name for s in targets})==len(targets)
    print(len(targets),"streams",sum(s.attempts for s in targets),"additional candidates",flush=True)
    if opt.plan:
        for s in targets:
            print(s.name,s.parts,s.mode,s.attempts,s.admission)
        return
    out.mkdir(parents=True,exist_ok=opt.resume)
    for s in targets:
        assert s.path.is_file() and not s.path.with_suffix("").is_fifo()
        assert digest(s.path)==s.digest,s.name
    if not opt.audit:
        exe=binary(out,opt.build_jobs)
        pin=digest(exe)
        pending=[(s,t) for s in targets for t in range(s.parts)]
        pending.sort(key=lambda p:-p[0].attempts/p[0].parts)
        errors=[]
        with ThreadPoolExecutor(max_workers=opt.parallel) as pool:
            jobs={pool.submit(run,s,t,exe,pin,out,opt.temporary):s.part(t) for s,t in pending}
            for job in as_completed(jobs):
                try:
                    job.result()
                except Exception as exc:
                    errors.append(jobs[job])
                    print("ERROR",jobs[job],repr(exc),flush=True)
        if errors:
            raise SystemExit("Incomplete redb runs "+str(errors))
        assert digest(exe)==pin
    from additional_heads import check
    captures=opt.audit.resolve(strict=True) if opt.audit else out
    check(targets,captures,out,opt.parallel,info)
    RUN["assert_frozen"]()


if __name__=="__main__":
    main()

