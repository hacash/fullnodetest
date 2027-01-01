"""Compare two schedules of the same campaign by logical job and record ID.

Most rows can be compared by exact bytes without loading the JSON trees.
For residuals compare ordered candidates and model observations explicitly.
Keep both line numbers, both raw hashes and every classification in the
residual table. Compare observer event order as a separate condition.
"""
import argparse
from collections import Counter
from concurrent.futures import ProcessPoolExecutor, as_completed
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy

from journals import ROOT, by_id, contents, model_blocks, tsv
from lock_grid import KINDS, LOCK_GRID, LOCK_CHECK, grid_change, related
from report import plan

SHARD = "receivers_r11_pairs/semantic_receivers.jsonl.zst"
SLICE = re.compile(r"receivers_r11_(first|part[0-9]+)/semantic_receivers.jsonl.zst")
FIELDS = "job id first_journal first_line first_sha256 second_journal second_line second_sha256 difference".split()
PORTFOLIO = "semantic_portfolio.jsonl.zst"


def portfolio_lines(paths):
    """Prove each GUARD.line against the exact referenced original history."""
    path, = paths
    metadata = {}
    references = {}
    marker = b'\\"line\\":'
    for key,digest,raw,_,n in scan(paths):
        note = json.loads(raw)["notes"][0]
        assert note.startswith("GUARD ")
        tag = json.loads(note[6:])
        assert key == ("PORTFOLIO."+tag["id"]).encode() and key not in metadata
        assert tag["target"] in {"assets","contracts","ledger","receivers","bindings","kernel","rebate"}
        anchor = "semantic_"+tag["target"]+".jsonl.zst"
        line = tag["line"]
        assert type(line) is int and line > 0 and (anchor,line) not in references
        assert raw.count(marker) == 1
        head,tail = raw.split(marker)
        number = str(line).encode()
        assert tail.startswith(number+b",")
        stripped = sha256(head+marker+tail[len(number):]).digest()
        references[anchor,line] = key
        metadata[key] = (tag["anchor"],n,digest,stripped,len(raw),anchor,line)
    assert len(metadata) == 5212
    for target in sorted({name for name,line in references}):
        for ref,digest,raw,_,n in scan([path.parent/target]):
            k = references.pop((target,n),None)
            if k is None:
                continue
            assert metadata[k][0] == ref.decode()
            metadata[k] += (digest,)
    assert not references
    return metadata


def compare_portfolio(first,second):
    a,b = portfolio_lines(first),portfolio_lines(second)
    assert a.keys() == b.keys()
    counts = Counter()
    differences = []
    links = []
    for key,(anchor,n,d1,clean1,size1,target,x,h1) in a.items():
        end,m,d2,clean2,size2,source,y,h2 = b[key]
        if (anchor,target,h1,clean1) != (end,source,h2,clean2):
            kind = "DIFFERENT.portfolio"
        elif d1 == d2:
            assert x == y
            kind = "IDENTICAL"
        else:
            assert x != y and size1 - len(str(x)) == size2 - len(str(y))
            kind = "PORTFOLIO_LINE"
        counts[kind] += 1
        if kind != "IDENTICAL":
            differences.append((key.decode(),first[0],n,d1.hex(),second[0],m,d2.hex(),kind))
        links.append(dict(record=key.decode(),anchor=anchor,source=target,first_line=x,second_line=y,
                          first_bytes=size1,second_bytes=size2,first_anchor_sha256=h1.hex(),
                          second_anchor_sha256=h2.hex(),first_without_line=clean1.hex(),
                          second_without_line=clean2.hex(),difference=kind))
    return len(a),counts,differences,links


def streams(folder, controls=False):
    items = {}
    if controls:
        module = runpy.run_path(str(ROOT / "scripts/semantic-controls.py"))
        for target in module["TARGETS"]:
            for name in (target, f'recheck/{target}/semantic_envelopes', f'frames/{target}/semantic_frames'):
                label = name + ".jsonl.zst"
                items[label] = [folder / label]
        assert {str(p.relative_to(folder)) for p in folder.rglob("*.jsonl.zst")} == items.keys()
        return items
    for name in sorted(plan(folder)):
        logical = SHARD if SLICE.fullmatch(name) else name
        items.setdefault(logical, []).append(folder / name)
    return items


def scan(paths):
    for path in paths:
        assert path.is_file() and not path.with_suffix("").is_fifo(), path
        with contents(path) as stream:
            for i, raw in enumerate(stream, 1):
                pos = raw.rfind(b'"id":"')
                assert pos >= 0 and raw.endswith(b"\n"), (path, i)
                key = raw[pos+6:raw.index(b'"', pos+6)]
                assert b"\\" not in key
                yield key, sha256(raw).digest(), raw, path, i


def encode(value):
    obj = json.dumps(value, sort_keys=True, separators=(",",":"), ensure_ascii=False)
    return sha256(obj.encode()).digest()


def write_groups(tape):
    # Only adjacent, distinct-key writes may commute. Never reorder reads,
    # repeated writes to one key, nested checkpoints or settlement barriers.
    segment = {}
    for op in tape:
        write = op[0] in {"write", "delete"}
        if segment and (not write or op[1] in segment):
            yield from (segment[b] for b in sorted(segment))
            segment.clear()
        if write:
            segment[op[1]] = op
        else:
            yield op
    yield from (segment[b] for b in sorted(segment))


def observation(notes, prefix):
    for note in notes:
        if note.startswith(prefix):
            item = json.loads(note[len(prefix):])
            item["events"] = list(write_groups(item["events"]))
            yield [prefix, item]
        else:
            yield note


def projections(raw):
    record = json.loads(raw)
    if "blocks" not in record:
        return {"derivation": encode(record)}
    assert set(record) == {"blocks", "notes", "level", "status", "failure", "id"}
    notes = record["notes"]
    parts = dict(decision=encode([record[k] for k in ("id", "level", "status", "failure")]),
                 blocks=encode(record["blocks"]))
    prefix = None
    if record["level"] == "OBSERVER":
        prefix = "OBSERVED "
    elif record["id"].startswith("NUMERIC.NUM-"):
        prefix = "STEP "
    elif record["id"].startswith(("ORIGIN.PRICE-", "ORIGIN.VINT-")):
        prefix = "TAIL "
    if prefix:
        parts.update(trace=encode(notes), ordered=encode(list(observation(notes, prefix))))
    else:
        parts.update(notes=encode(notes))
    recorded = record["blocks"] + model_blocks(record)
    for b in recorded:
        if "changes" in b:
            changes = b["changes"]
            assert len(set(x[0] for x in changes)) == len(changes)
            changes.sort(key=lambda row:row[0])
    parts["state"] = encode(recorded)
    return parts


def compare(first, second, label=None, folder=None):
    if label == PORTFOLIO:
        return compare_portfolio(first,second)
    seen = {}
    locations = {}
    for key, digest, _, path, n in scan(first):
        assert key not in seen, key
        seen[key] = digest
        if label == LOCK_GRID:
            locations[key] = path,n
    anchors = related(folder,label,seen,scan) if label in (LOCK_GRID,LOCK_CHECK) else {}
    table = by_id('hvm/lock-meter') if label==LOCK_GRID else {}
    first_count = len(seen)
    different = {}
    changes = []
    counts = Counter()
    for key, digest, raw, path, n in scan(second):
        if label == LOCK_CHECK and key in anchors and key not in seen:
            old,loc,i = anchors.pop(key)
            reason = "LOCK_RECHECK" if digest == old else "DIFFERENT.LOCK_RECHECK"
            counts[reason] += 1
            changes.append((key.decode(),loc,i,old.hex(),path,n,digest.hex(),reason))
            continue
        old = seen.pop(key, None)
        if old is None:
            counts["DIFFERENT.EXTRA"] += 1
            changes.append((key.decode(),None,"-","-",path,n,digest.hex(),"DIFFERENT.EXTRA"))
            continue
        if old == digest:
            counts["IDENTICAL"] += 1
        else:
            if label==LOCK_GRID:
                reason = grid_change(key,raw,digest,old,anchors,table)
                if reason:
                    loc,i = locations[key]
                    changes.append((key.decode(),loc,i,old.hex(),path,n,digest.hex(),reason))
                    counts[reason] += 1
                    continue
            different[key] = (digest, projections(raw), path, n)
    if seen or different:
        for key, digest, raw, path, n in scan(first):
            if key in seen:
                assert seen.pop(key)==digest
                counts["DIFFERENT.MISSING"] += 1
                changes.append((key.decode(),path,n,digest.hex(),None,"-","-","DIFFERENT.MISSING"))
                continue
            if key not in different:
                continue
            d2, other, path2, m = different.pop(key)
            old = projections(raw)
            delta = {f for f in set(old) | set(other) if old.get(f) != other.get(f)}
            if not delta:
                kind = "ENCODING"
            elif delta == {"trace"}:
                kind = "WRITE_ORDER"
            elif delta == {"blocks"}:
                kind = "DELTA_ORDER"
            else:
                kind = "DIFFERENT." + ".".join(sorted(delta))
            counts[kind] += 1
            changes.append((key.decode(), path, n, digest.hex(), path2, m, d2.hex(), kind))
        assert not different and not seen
    size = sum(counts.values())
    assert size == (first_count+counts["DIFFERENT.EXTRA"]+counts["LOCK_RECHECK"]
                    +counts["DIFFERENT.LOCK_RECHECK"])
    return size, counts, changes, []


def batch(selected, a, b, folder, workers):
    assert workers >= 1
    if workers == 1:
        for label in selected:
            yield label, compare(a[label],b[label],label,folder)
        return
    # Give each worker complete logical jobs. A sharded input has one ID
    # set across all its physical files, including the duplicate check.
    def weight(label):
        return sum(p.stat().st_size for p in a[label]+b[label])
    with ProcessPoolExecutor(workers) as pool:
        futures = {pool.submit(compare,a[k],b[k],k,folder):k
                   for k in sorted(selected,key=weight,reverse=True)}
        for item in as_completed(futures):
            yield futures[item], item.result()


def audit(args):
    a, b = streams(args.first,args.controls), streams(args.second,args.controls)
    assert a.keys() == b.keys()
    selected = args.only or sorted(a)
    assert len(set(selected)) == len(selected) and set(selected) <= a.keys()
    output = args.output
    output.mkdir(parents=True, exist_ok=True)
    jobs = []
    changes = []
    failures = 0
    for label, (size, counts, review, links) in batch(selected, a, b, args.first, args.workers):
        if links:
            assert label == PORTFOLIO
            tsv(output/"portfolio-links.tsv", links)
        print(label, size, dict(counts), flush=True)
        for k, f, n, d1, g, m, d2, reason in review:
            fields = (label,k,str(f.relative_to(args.first)) if f else "-",n,d1,
                      str(g.relative_to(args.second)) if g else "-",m,d2,reason)
            changes.append(dict(zip(FIELDS, fields, strict=True)))
        diff = sum(v for k,v in counts.items() if k.startswith("DIFFERENT."))
        failures += diff
        jobs.append(dict(job=label, first_streams=len(a[label]), second_streams=len(b[label]),
                         rows=size, **{k:counts[k] for k in
                         ["IDENTICAL", "ENCODING", "DELTA_ORDER", "WRITE_ORDER", "PORTFOLIO_LINE", *KINDS]},
                         DIFFERENT=diff))
        assert size == sum(counts.values())
    order = {label:i for i,label in enumerate(selected)}
    jobs.sort(key=lambda r:order[r["job"]])
    changes.sort(key=lambda r:order[r["job"]])
    tsv(output/"repeat.tsv", jobs)
    residual = output/"residuals.tsv"
    if changes:
        tsv(residual, changes)
    else:
        residual.write_text("\t".join(FIELDS)+"\n")
    print("Total", len(jobs), "jobs,", sum(r["rows"] for r in jobs), "records",
          len(changes), "reviewed rows,", failures, "unresolved differences")
    return int(bool(failures))


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("first", type=Path)
    ap.add_argument("second", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument("--only", action="append")
    ap.add_argument("--workers", type=int, default=1, help="Number of logical jobs to compare in parallel")
    ap.add_argument("--controls", action="store_true", help="Compare the seven supplemental groups")
    raise SystemExit(audit(ap.parse_args()))
