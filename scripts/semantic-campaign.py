#!/usr/bin/env python3
"""Run release tests including ignored sweeps, then audit all journals.

Use --plan to see the core matrix, --only to select its jobs and --audit to
verify an existing journals directory. --with-controls adds the separate
signed experiments and their observers. Use a new output folder each time.
"""

import argparse
import concurrent.futures
from dataclasses import dataclass
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys

RUN = runpy.run_path(str(Path(__file__).with_name("verify-semantic.py")))
ROOT = RUN["ROOT"]
CHECK = ROOT / "tests/semantic/evidence"
sys.path.insert(0, str(CHECK))
from replay import BASES, GRID

MAIN = "ledger access accounts assets contracts receivers contract_examples"
OTHER = ("derivations contract_histories sweeps sat kernel provisional rebate bindings mint "
         "editions recovery births")
SKIP = dict(
    assets="cash_rxp redemption_integer_domain sample_atomic signed_atomic full_atomic signed_origin_",
    contracts="full_meter_ sample_ full_shared_ signed_approval_cuts full_approval_width signed_origin_",
    receivers="sample_ signed_ full_",
)
STABILITY = {
    "contracts": ("quota_graph", "approval_graph", "upgrade_continuity"),
    "receivers": ("ord_owed_queue", "grt_grant_renewal", "pen_earned_invoices", "tri_shared_capacity"),
    "assets": ("atomic_orders",),
}
PLAN_KEYS = dict(hvm_probes="SEMANTIC_PROBE_PLAN", revision="SEMANTIC_REVISION_PLAN",
                 revision_numeric="SEMANTIC_NUMERIC_PLAN")


@dataclass(frozen=True)
class Task:
    group: str
    target: str
    options: tuple = ()
    variables: tuple = ()

    @property
    def name(self):
        return "semantic_" + self.target

    @property
    def label(self):
        return (self.group + "/" if self.group else "") + self.name

    def inputs(self):
        for key, value in self.variables:
            if key in {"SEMANTIC_JOURNALS", "SEMANTIC_JOIN"}:
                yield from map(Path, value.split(os.pathsep))
            if key == "SEMANTIC_PROBE_INPUT":
                yield Path(value) / "semantic_contracts.jsonl.zst"
            if key == "SEMANTIC_PORTFOLIO":
                for tag in "witnesses ledger contracts receivers assets bindings kernel provisional rebate".split():
                    yield Path(value) / f"semantic_{tag}.jsonl.zst"

    def job(self, output, binary, threads):
        variables = dict(self.variables)
        if self.target in PLAN_KEYS and self.group == "":
            source = Path(variables.pop("SEMANTIC_PROBE_INPUT"))
            plan = output.parent / (self.target + "-plan.jsonl")
            subprocess.run([sys.executable, "-B", CHECK / (self.target+".py"), "plan",
                            source, plan], check=True, cwd=ROOT)
            variables[PLAN_KEYS[self.target]] = str(plan)
        return RUN["capture"](output / self.group, self.name, binary, threads,
                              list(self.options), variables)


def matrix(threads, split_pairs=False):
    for name in ("contracts", "assets", "receivers"):
        yield Task("origin", name, ("signed_origin_",))
    for target, filters in STABILITY.items():
        yield Task("stability", target, filters, (("SEMANTIC_STABILITY", "full"),))
    for target in (MAIN + " " + OTHER).split():
        skip = tuple(s for part in SKIP.get(target, "").split() for s in ("--skip", part))
        yield Task("", target, skip)
    for t in SKIP:
        yield Task("samples", t, ("sample_",))
    yield Task("samples", "envelopes")
    yield Task("samples", "witnesses")
    yield Task("samples", "frames")
    yield Task("samples", "portfolio")
    yield Task("samples", "hvm_probes")
    yield Task("samples", "ledger_next")
    yield Task("samples", "assets_next")
    yield Task("samples", "revision")
    yield Task("samples", "revision_numeric")
    yield Task("samples", "joined")
    yield Task("samples", "receivers_next")
    for target, groups in zip(SKIP, (("atomic",), ("approval",), ("pending", "triple"))):
        yield Task("cuts", target, tuple(f"signed_{g}_cuts" for g in groups))
        yield Task("width", target, tuple(f"full_{g}_width" for g in groups))
    yield Task("meter", "contracts", ("full_meter_",))
    for t in ("contracts", "receivers"):
        yield Task("shared", t, ("full_shared_",))
    yield Task("cash_rxp", "assets", ("cash_rxp",))
    yield Task("redemption", "assets", ("redemption_integer_domain",))
    yield Task("receivers_grid", "receivers",
               ("lmr_retry_meter", "dmc_shipment_costs", "hfl_cash_and_cuts"),
               tuple(("SEMANTIC_FULL_" + s, "1") for s in ("LMR", "DMC", "HFL")))
    yield Task("receivers_drn_grid", "receivers", ("drn_boundaries",),
               (("SEMANTIC_FULL_DRN", "1"),))
    lanes = (("SEMANTIC_LANES", str(threads)),)
    yield Task("receivers_r10", "receivers", ("--ignored", "r10_cash_boundaries"), lanes)
    yield Task("receivers_r11_details", "receivers",
               ("--ignored", "r11_individual_boundaries", "r11_funding_endpoints",
                "r11_loss_endpoints"), lanes)
    if split_pairs:
        for i in range(19):
            group = "receivers_r11_" + (f"part{i}" if i else "first")
            yield Task(group, "receivers", ("--ignored", "r11_all_pair_cells"),
                       lanes + (("SEMANTIC_R11_SHARD", f"{i}/19"),))
    else:
        yield Task("receivers_r11_pairs", "receivers", ("--ignored", "r11_all_pair_cells"), lanes)


def companions(source):
    for key in BASES + list(GRID):
        primary = Task(key.split("/")[0], GRID[key]) if key in GRID else Task("", key)
        journal = source / (primary.label + ".jsonl.zst")
        yield Task(f"recheck/{key}", "envelopes", ("validate_envelopes",),
                   (("SEMANTIC_JOURNALS", str(journal)),))
    inputs = "ledger contracts receivers assets bindings kernel provisional rebate"
    files = [str(source / ("semantic_" + key + ".jsonl.zst")) for key in inputs.split()]
    yield Task("", "witnesses", (), (("SEMANTIC_JOURNALS", os.pathsep.join(files)),))
    yield Task("", "frames", (), (("SEMANTIC_JOURNALS", os.pathsep.join(files)),))
    yield Task("access", "frames", (), (("SEMANTIC_JOURNALS", str(source / "semantic_access.jsonl.zst")),
                                      ("SEMANTIC_FRAME_ALL", "1")))
    other = "accounts ledger contracts assets receivers editions mint"
    files = [str(source / ("semantic_" + key + ".jsonl.zst")) for key in other.split()]
    yield Task("controls", "witnesses", (), (("SEMANTIC_JOURNALS", os.pathsep.join(files)),
                                           ("SEMANTIC_CONTROLS", "1")))
    files = [str(source / ("semantic_" + key + ".jsonl.zst")) for key in ("receivers", "access")]
    yield Task("links", "witnesses", (), (("SEMANTIC_JOURNALS", os.pathsep.join(files)),
                                         ("SEMANTIC_LINKS", "1")))


def probes(source, threads):
    files = [str(source / "stability" / f"semantic_{t}.jsonl.zst") for t in STABILITY]
    yield Task("", "joined", ("signed_batches",),
               (("SEMANTIC_JOIN", os.pathsep.join(files)), ("SEMANTIC_LANES", str(threads))))
    yield Task("", "revision_numeric", (), (("SEMANTIC_PROBE_INPUT", str(source)),))
    yield Task("", "revision", (), (("SEMANTIC_PROBE_INPUT", str(source)),))
    yield Task("", "assets_next", (), (("SEMANTIC_JOURNALS", str(source / "semantic_assets.jsonl.zst")),))
    yield Task("", "receivers_next", (), (("SEMANTIC_JOURNALS", str(source / "semantic_receivers.jsonl.zst")),))
    yield Task("", "ledger_next", (), (("SEMANTIC_JOURNALS", str(source / "semantic_ledger.jsonl.zst")),))
    yield Task("", "portfolio", ("portfolio_guards",),
               (("SEMANTIC_PORTFOLIO", str(source)),))
    yield Task("", "hvm_probes", (), (("SEMANTIC_PROBE_INPUT", str(source)),))


def probe_controls(source):
    for name in ["portfolio", "hvm_probes", "ledger_next", "revision", "assets_next",
                 "revision_numeric", "joined", "receivers_next"]:
        yield Task("recheck/" + name, "envelopes", ("validate_envelopes",),
                   (("SEMANTIC_JOURNALS", str(source / ("semantic_" + name + ".jsonl.zst"))),))


def check_plan(tasks, binaries, out):
    def listing(binary, *options):
        raw = subprocess.check_output([binary, "--list", *options], cwd=ROOT, text=True)
        return {s[:-6] for s in raw.splitlines() if s.endswith(": test")}

    complete, ignored = set(), {}
    for name, binary in binaries.items():
        complete.update((name, test) for test in listing(binary))
        ignored[name] = listing(binary, "--ignored")
    covered = set()
    with (out / "tests.tsv").open("w") as fp:
        print("job", "test", sep="\t", file=fp)
        for task in tasks:
            tests = listing(binaries[task.name], *task.options)
            if "--ignored" not in task.options:
                tests -= ignored[task.name]
            else:
                assert tests <= ignored[task.name]
            if not tests:
                raise ValueError(f"Empty test selection for {task}")
            for name in sorted(tests):
                covered.add((task.name, name))
                print(task.label, name, sep="\t", file=fp)
    if covered != complete:
        raise ValueError(f"Unassigned tests {sorted(covered ^ complete)}")


def finished(tasks, binaries, root, threads):
    """Reuse only complete runs from the current directory and binary set."""
    checked = {}
    products = set()
    for task in tasks:
        base = root / task.label
        meta = base.with_suffix(".json")
        zipped = base.with_suffix(".jsonl.zst")
        if not meta.exists() and not zipped.exists():
            continue
        if base.with_suffix(".jsonl").exists() or not (meta.is_file() and zipped.is_file()):
            raise ValueError(f"Move unfinished outputs aside before resuming {task.label}")
        stamp = json.loads(meta.read_text())
        variables = dict(task.variables)
        if task.target in PLAN_KEYS and not task.group:
            variables.pop("SEMANTIC_PROBE_INPUT")
            variables[PLAN_KEYS[task.target]] = str(root.parent / (task.target + "-plan.jsonl"))
        if task.name not in checked:
            checked[task.name] = RUN["digest"](binaries[task.name])
        expected = dict(name=task.name, executable_sha256=checked[task.name],
                        args=[f"--test-threads={threads}", *task.options],
                        variables=variables, frozen_sha256=RUN["MANIFEST_HASH"],
                        journal_sha256=RUN["digest"](zipped), bytes=zipped.stat().st_size,
                        zstd_exit=0)
        if "exit" not in stamp or not all(stamp.get(k)==v for k,v in expected.items()):
            raise ValueError(f"Unfinished or changed metadata for {task.label}")
        subprocess.run(["zstd", "-qt", "--", zipped], check=True)
        products.add(zipped)
        yield task,stamp["exit"]
    for task in tasks:
        if root / (task.label + ".jsonl.zst") in products:
            if not all(p in products for p in task.inputs()):
                raise ValueError(f"Missing completed dependency of {task.label}")
    if products!=set(root.rglob("*.jsonl.zst")):
        raise ValueError("Unexpected journals. Use the original split-pairs setting")


def execute(tasks, binaries, root, args):
    # Start expensive independent grids early. A consumer may start as
    # soon as its last input has closed, including the Zstandard footer.
    order = ["receivers_drn_grid", "receivers_grid", "meter", "receivers_r11_pairs",
             "width", "redemption", "cuts", "stability", "semantic_sweeps",
             "semantic_sat", "shared", "receivers_r10", "semantic_contract_histories"]
    def priority(t):
        group = t.label.split("/", 1)[0]
        if group.startswith("receivers_r11_") and group != "receivers_r11_details":
            return order.index("receivers_r11_pairs")
        if t.group.startswith("recheck/"):
            base = t.group.split("/")[1]
            if base in {"receivers_drn_grid", "receivers_grid", "redemption", "stability", "joined"}:
                return -1
        return order.index(group) if group in order else len(order)
    queue = sorted(tasks, key=priority)
    files = {root / (t.label + ".jsonl.zst") for t in tasks}
    assert len(files) == len(tasks)
    failures = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.parallel) as pool:
        work = {}
        while queue or work:
            for task in queue.copy():
                if len(work) >= args.parallel:
                    break
                inputs = list(task.inputs())
                if any(p in files for p in inputs):
                    continue
                queue.remove(task)
                if any(not p.is_file() for p in inputs):
                    print(f"Missing input for {task.label}", file=sys.stderr)
                    failures.append(task.label)
                    files.remove(root / (task.label + ".jsonl.zst"))
                    continue
                future = pool.submit(task.job, root, binaries[task.name], args.threads)
                work[future] = task
            if not work:
                if queue:
                    raise ValueError(f"Unresolved journal dependency {[t.label for t in queue]}")
                break
            done, _ = concurrent.futures.wait(work, return_when=concurrent.futures.FIRST_COMPLETED)
            for future in done:
                task = work.pop(future)
                try:
                    rc = future.result()
                except Exception as exc:
                    print(f"{task.label} {exc}", file=sys.stderr, flush=True)
                    rc = 1
                if rc:
                    failures.append(task.label)
                files.remove(root / (task.label + ".jsonl.zst"))
    return failures


def parse():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path, help="New output folder")
    ap.add_argument("--audit", type=Path, help="Only audit this existing journals directory")
    ap.add_argument("--with-controls", action="store_true",
                    help="After the complete release run, capture and check signed supplements")
    ap.add_argument("--audit-controls", type=Path,
                    help="With --audit, also verify a separate controls/journals directory")
    ap.add_argument("--only", action="append", help="Run only a named job or directory from --plan")
    ap.add_argument("--source", type=Path, help="Input journals for a recheck-only selection")
    ap.add_argument("--plan", action="store_true")
    ap.add_argument("--build-only", action="store_true", help="Compile and compare Rust test lists")
    ap.add_argument("--run-only", action="store_true", help="Omit post-execution Python checks")
    ap.add_argument("--split-pairs", action="store_true", help="Run R11 in 19 disjoint partitions")
    ap.add_argument("--resume", action="store_true", help="Reuse completed, verified capture files in --out")
    ap.add_argument("--threads", type=int, default=3)
    ap.add_argument("--parallel", type=int, default=2)
    ap.add_argument("--build-jobs", type=int, default=3)
    args = ap.parse_args()
    if not args.plan and not args.out:
        ap.error("--out is required")
    if min(args.threads, args.parallel, args.build_jobs) < 1:
        ap.error("Concurrency must be positive")
    if args.audit and (args.only or args.source or args.build_only or args.run_only):
        ap.error("--audit needs the complete set of journals")
    if args.source and not args.only:
        ap.error("--source is only used with --only")
    if args.resume and (args.audit or args.only or args.source or args.build_only or args.plan):
        ap.error("--resume is for the complete capture matrix")
    if args.audit_controls and not args.audit:
        ap.error("--audit-controls requires --audit")
    if args.with_controls and (args.audit or args.build_only or args.only or args.run_only):
        ap.error("--with-controls needs the full run. For archived evidence use --audit-controls")
    return args


def main():
    args = parse()
    RUN["assert_frozen"]()
    out = (args.out or Path("target/semantic/example")).resolve()
    journals = out / "journals"
    tasks = list(matrix(args.threads, args.split_pairs))
    source = (args.source or journals).resolve()
    stages = [tasks, list(companions(source)), list(probes(source, args.threads)), list(probe_controls(source))]
    all_targets = {p.stem for p in (ROOT / "tests").glob("semantic_*.rs")}
    if {t.name for t in tasks} != all_targets:
        raise SystemExit(f"Target inventory changed {all_targets ^ {t.name for t in tasks}}")
    if args.only:
        def matches(t, selection):
            return t.label == selection or t.label.startswith(selection + "/")
        for key in args.only:
            if not any(matches(t, key) for stage in stages for t in stage):
                raise SystemExit(f"Unknown stage {key}")
        stages = [[t for t in group if any(matches(t, key) for key in args.only)] for group in stages]
    jobs = [t for stage in stages for t in stage]
    if args.plan:
        print("job\toptions\tenvironment")
        for t in jobs:
            print(t.label, " ".join(t.options), json.dumps(dict(t.variables)), sep="\t")
        if args.with_controls:
            programs = runpy.run_path(str(ROOT / "scripts/semantic-controls.py"))
            for name in programs["TARGETS"]:
                print("controls/"+name, "--include-ignored", "{}", sep="\t")
                for step, role in (("recheck", "REPLAY"), ("frames", "OBSERVE")):
                    print(f"controls/{step}/{name}/"+programs[role], "", "{}", sep="\t")
        return 0
    if not shutil.which("zstd"):
        raise SystemExit("zstd is required")
    out.mkdir(parents=True, exist_ok=args.resume)
    failures = []
    if args.audit:
        journals = args.audit.resolve(strict=True)
    else:
        names = sorted({t.name for t in jobs})
        binaries = RUN["build"](names, out, args.build_jobs)
        if not args.only:
            check_plan(jobs, binaries, out)
        if not args.build_only:
            if args.resume:
                done = {task.label:rc for task,rc in finished(jobs,binaries,journals,args.threads)}
                failures.extend(k for k,v in done.items() if v)
                jobs = [t for t in jobs if t.label not in done]
                print(f"Verified {len(done)} finished jobs, running {len(jobs)} remaining",flush=True)
            failures += execute(jobs, binaries, journals, args)
            if not args.only:
                rc = subprocess.call([sys.executable, "-B", CHECK / "durable.py", "run", journals,
                                      "--build-jobs", str(args.build_jobs)], cwd=ROOT)
                if rc:
                    failures.append("physical")
    if not (args.only or args.build_only or args.run_only):
        rc = subprocess.call([sys.executable, "-B", CHECK / "audit.py", journals, out / "checks",
                              "--parallel", str(args.parallel)], cwd=ROOT)
        if rc:
            failures.append("audit")
    if args.with_controls or args.audit_controls:
        command = [sys.executable, "-B", ROOT / "scripts/semantic-controls.py",
                   "--journals", journals, "--out", out / "controls",
                   "--parallel", str(args.parallel), "--threads", str(args.threads),
                   "--build-jobs", str(args.build_jobs)]
        if args.audit_controls:
            command += ["--audit", args.audit_controls.resolve(strict=True)]
        if subprocess.call(command, cwd=ROOT):
            failures.append("controls")
    RUN["assert_frozen"]()
    (out / "failures.json").write_text(json.dumps(sorted(failures), indent=2) + "\n")
    return int(bool(failures))


if __name__ == "__main__":
    sys.exit(main())
