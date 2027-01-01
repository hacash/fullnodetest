"""Audit all signed journals without a running node. The coordinator
continues after a discrepancy and preserves one log per independent check.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from contextlib import contextmanager
from dataclasses import dataclass
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from journals import ROOT, HERE, source, tsv
from replay import PRIMARY


@dataclass
class Job:
    name: str
    program: str
    argv: tuple
    pipe: Path | None = None

    def run(self, output):
        env = os.environ.copy()
        env.pop("PYTHONOPTIMIZE", None)
        started = time.monotonic()
        with (output / "logs" / (self.name + ".log")).open("wb") as log:
            args = [sys.executable, "-B", HERE / self.program, *map(str, self.argv)]
            stream = None
            if self.pipe:
                stream = subprocess.Popen(["zstd", "-qdc", "--", self.pipe], stdout=subprocess.PIPE)
            try:
                result = subprocess.run(args, env=env, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT,
                                        stdin=stream.stdout if stream else None)
            finally:
                if stream:
                    stream.stdout.close()
                    stream.wait()
        status = result.returncode or (stream.returncode if stream else 0)
        elapsed = round(time.monotonic()-started, 2)
        print(f"{self.name} exit={status} elapsed={elapsed}s", flush=True)
        return dict(job=self.name, program=self.program, exit=status, seconds=elapsed)


@contextmanager
def unpack(journals, dest):
    # A few independent consumers accept plain JSON Lines only. Large grids
    # use a pipe. Only the three shared small inputs need temporary copies.
    with tempfile.TemporaryDirectory(dir=dest) as tmp:
        p = Path(tmp)
        for name in ("assets", "contracts", "contract_examples"):
            raw = p / f"semantic_{name}.jsonl"
            with raw.open("wb") as f:
                subprocess.run(["zstd", "-qdc", "--", source(journals, "semantic_"+name)],
                               stdout=f, check=True)
        yield p


def plans(journals, out, raw, *, census_workers=1):
    j, q = journals, out
    main = q / "results.tsv"
    def job(group, program, *args, pipe=None):
        return Job(group, program+".py", args, pipe)
    def file(group, name="receivers"):
        return source(j / group, "semantic_" + name)
    pairs = sorted(j.glob("receivers_r11_part*/semantic_receivers.jsonl.zst"))
    if pairs:
        pairs.append(file("receivers_r11_first"))
        assert len(pairs) == 19 and not (j / "receivers_r11_pairs").exists()
    else:
        pairs.append(file("receivers_r11_pairs"))
    yield job("inventory", "evidence/inventory", j, q)
    yield job("census", "evidence/census", j, q / "census.tsv", "--workers", str(census_workers))
    for domain in ("contracts", "assets", "receivers"):
        yield job(domain+"-scope", "evidence/"+domain+"_scope", j, q / (domain+"-scope.tsv"))
    yield job("contract-traces", "evidence/contract_traces", j, q / "contract-traces.tsv")
    yield job("ledger-cases", "evidence/ledger_cases", j, q / "ledger-cases.tsv")
    yield job("ledger-next", "evidence/ledger_next", j, q / "ledger-next.tsv")
    yield job("satoshi-model", "evidence/satoshi_model", j, q / "sat")
    yield job("revision", "evidence/revision", "check", j, q / "revision.tsv")
    yield job("revision-numeric", "evidence/revision_numeric", "check", j, q / "revision-numeric.tsv")
    yield job("assets-next", "evidence/assets_next", j, q / "assets-next.tsv")
    yield job("receivers-next", "evidence/receivers_next", j, q / "receivers-next.tsv")
    yield job("stability", "evidence/stability", j / "stability", q / "stability")
    yield job("joined", "evidence/joined", j / "stability", j, q / "joined")
    yield job("receiver-cases", "evidence/receiver_cases", j, q / "receiver-cases.tsv")
    yield job("receiver-sensitivity", "evidence/receiver_sensitivity", j)
    yield job("births", "evidence/births", j, q / "births.tsv")
    yield job("hvm-probes", "evidence/hvm_probes", "check", j, q / "hvm-probes.tsv")
    yield job("portfolio", "evidence/portfolio_check", j, q / "portfolio.tsv")
    yield job("witnesses", "evidence/witnesses", j, q / "witnesses")
    yield job("payments", "evidence/payments", j, q / "payments.tsv")
    yield job("catalog", "evidence/catalog", j, main, q)
    yield job("controls", "evidence/controls", j, q / "controls.tsv")
    yield job("review", "evidence/review", j, main, q / "review-evidence.tsv")
    yield job("links", "evidence/links", j, q / "links.tsv")
    for tag, name in [("L8", "cuts"), ("W8", "width")]:
        yield job(name, "evidence/layouts", j, q / (name+".tsv"), tag)
    yield job("funding", "evidence/funding", j, q / "funding.tsv")
    yield job("recall", "evidence/recall", j, q / "recall.tsv")
    for key in PRIMARY:
        name = "paired-" + key.replace("/", "-")
        yield job(name, "evidence/replay", j, q / (name+".tsv"), key)
    for key in ("evidence", "controls"):
        yield job("contract-"+key, "contracts/check_"+key, raw)
    yield job("contract-histories", "contracts/check_histories", "/dev/stdin",
              pipe=file("", "contract_histories"))
    a = q / "assets"
    a.mkdir(exist_ok=True)
    yield job("assets-expectations", "assets/expectations", j, a / "expectations.tsv")
    for key in ("review", "controls", "blind"):
        opts = ["--rows-only"] if key == "review" else []
        yield job("assets-"+key, "assets/"+key, raw / "semantic_assets.jsonl", *opts,
                  "--output", a / (key + ".tsv"))
    for key, folder in (("cash", "cash_rxp"), ("redemption", "redemption")):
        yield job("assets-"+key, "assets/review_"+key, "/dev/stdin", "--output",
                  a / (folder+".tsv"), pipe=file(folder, "assets"))
    r = q / "receivers"
    r.mkdir(exist_ok=True)
    yield job("receivers", "receivers/audit", file(""), "--index", r / "receivers-verified.tsv",
              "--focal-index", r / "receivers-focal.tsv", "--controls-index", r / "receivers-controls.tsv")
    yield job("receivers-grid", "receivers/grid", file("receivers_grid"), file("receivers_drn_grid"))
    yield job("receivers-review", "receivers/review", file("receivers_r10"), file("receivers_r11_details"),
              *pairs, "--index", r / "receivers-expanded.tsv")
    yield job("receivers-pairs", "receivers/pair_ledger", *pairs, "--index", r / "receivers-pairs.tsv")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("journals", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--parallel", type=int, default=2)
    opt = p.parse_args()
    journals = opt.journals.resolve(strict=True)
    out = opt.output.resolve()
    (out / "logs").mkdir(parents=True)
    results = [Job("results", "evidence/results.py", (journals, out)).run(out)]
    # Results may legitimately include a discrepancy. Finish the other
    # independent audits in that case as well.
    with unpack(journals, out) as raw, ThreadPoolExecutor(max_workers=opt.parallel) as pool:
        jobs = list(plans(journals, out, raw, census_workers=2 if opt.parallel >= 4 else 1))
        assert len({j.name for j in jobs}) == len(jobs)
        # These jobs depend only on the already closed inputs. Avoid a
        # long serial tail when the short domain checks finish first.
        heavy = ["census", "paired-receivers_drn_grid", "joined", "stability",
                 "paired-receivers_grid", "paired-stability-receivers", "paired-joined"]
        jobs.sort(key=lambda j: heavy.index(j.name) if j.name in heavy else len(heavy))
        work = {pool.submit(j.run, out): j for j in jobs}
        for future in as_completed(work):
            try:
                results.append(future.result())
            except Exception as exc:
                j = work[future]
                results.append(dict(job=j.name, program=j.program, exit=-1, seconds="-"))
                print(j.name, repr(exc), file=sys.stderr)
    compare_domains(journals, out, results, opt.parallel)
    return finish(journals, out, results)


def compare_domains(journals, out, results, parallel):
    """Derive the domain and attempt tables from completed source journals."""
    results.append(Job("supplements", "evidence/supplements.py",
                       (journals, out / "results.tsv", out / "witnesses/cases.tsv.zst", out)).run(out))
    results.append(Job("postings", "evidence/postings.py",
                       (journals, out / "witnesses", out / "witnesses")).run(out))
    results.append(Job("frames", "evidence/frames.py", (journals, out)).run(out))
    results.append(Job("assurance", "evidence/assurance.py", (out, out / "assurance.tsv")).run(out))
    with ThreadPoolExecutor(max_workers=parallel) as pool:
        work = list(compared(journals, out))
        results.extend(pool.map(lambda j: j.run(out), work))
        # Requires the completed refusal index and the domain readers.
        results.extend(pool.map(lambda j: j.run(out), stops(journals, out)))
    results.append(Job("attempt-costs", "evidence/attempt_costs.py",
                       (journals, out, out / "attempt-costs.tsv")).run(out))


def finish(journals, out, results):
    """Check every storage head, bind the capture totals and render the report."""
    results.append(Job("physical", "evidence/durable.py",
                       ("check", journals, out / "physical.tsv")).run(out))
    results.append(Job("path-checks", "evidence/path_checks.py",
                       (journals, out, out / "path-checks.tsv")).run(out))
    results.append(Job("summary", "evidence/report.py", (journals, out)).run(out))
    results.append(Job("state-effects", "evidence/focal_state.py",
                       (journals, out, out / "state-effects.tsv")).run(out))
    results.append(Job("decision-sites", "evidence/decision_sites.py",
                       (out, out / "decision-sites.tsv")).run(out))
    results.append(Job("explorer", "evidence/explorer.py",
                       (journals, out, out.parent / "index.html")).run(out))
    tsv(out/"audits.tsv", sorted(results, key=lambda r: r["job"]))
    return int(any(row["exit"] for row in results))


def compared(journals, out):
    yield Job("cost-terms", "evidence/cost_terms.py", (out, out / "cost-terms.tsv"))
    for program in ("dispatch_trace", "hook_timeline", "intent_trace",
                    "ledger_crosscheck", "asset_crosscheck", "refusals", "policy_choices"):
        name = program.replace("_", "-")
        yield Job(name, "evidence/"+program+".py", (journals, out, out / (name+".tsv")))


def stops(journals, out):
    yield Job("case-files", "evidence/case_files.py", (journals, out, out / "case-files.tsv"))
    for domain in ("ledger", "asset", "contract", "receiver"):
        name = domain + "-stops"
        yield Job(name, "evidence/"+domain+"_stops.py", (journals, out, out / (name+".tsv")))


if __name__ == "__main__":
    sys.exit(main())
