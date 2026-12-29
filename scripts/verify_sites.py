"""Run the unit suites in an instrumented, disposable sibling workspace.

The keys come from diagnostics.tsv. Instrument each macro invocation separately,
including invocations inside macro definitions. Identical messages are not
evidence of reaching the same source location.
"""
import argparse
from collections import defaultdict
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

SUITE = Path(__file__).resolve().parents[1]
ROOT = SUITE.parent / "fitshc"
TSV = SUITE / "fitshc-tests/tests/fixtures/diagnostics/diagnostics.tsv"

TRACE = r'''
fn record_site(site: &str) {
    use std::io::Write;
    let mut log = std::fs::OpenOptions::new().append(true).create(true)
        .open(env!("FITSH_SITE_LOG")).unwrap();
    let thread = std::thread::current();
    let row = format!("{}\t{}\n",site,thread.name().unwrap_or("-"));
    log.write_all(row.as_bytes()).unwrap();
}
'''

def instrument(work, rows):
    for name in ("base", "protocol", "hvm", "kit", "mainnet"):
        (work.parent / name).symlink_to(ROOT.parent / name, target_is_directory=True)
    work.mkdir()
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(ROOT / name, work)
    for name in ("src", "compiler", "devchain", "view", "shared"):
        shutil.copytree(ROOT / name, work / name, ignore=shutil.ignore_patterns("target", ".git"))
    sources = {}
    traced_forms = defaultdict(set)
    for key, category, _, _, _, site_id in rows:
        path, n = key.rsplit(":", 1)
        if path not in sources:
            sources[path] = (work / path).read_text().splitlines(keepends=True)
        lines = sources[path]
        i = int(n) - 1
        form = category.split("::")[0]
        if form == "err_here":
            pattern = r'\berr_here\('
            replacement = f'traced_err_here("{site_id}", '
        else:
            traced_forms[path.split("src/", 1)[0]].add(form.removesuffix("!"))
            pattern = r'(?:sys::)?' + re.escape(form) + r'\('
            replacement = f'traced_{form}("{site_id}", '
        lines[i], count = re.subn(pattern, replacement, lines[i])
        if count != 1:
            raise ValueError(f"{key}: expected one {form}, found {count}")
    for path, lines in sources.items():
        (work / path).write_text("".join(lines))
    for file in ("lang/syntax/mod.rs", "fitshc/state.rs"):
        p = work / "compiler/src" / file
        src = p.read_text()
        pos = src.rindex("\n", 0, src.index("fn err_here("))
        wrapper = """
    pub fn traced_err_here(&self,site:&str,msg:impl std::fmt::Display) -> sys::Error {
        crate::record_site(site);
        self.err_here(msg)
    }
"""
        p.write_text(src[:pos] + wrapper + src[pos:])
    for prefix, marker in [("compiler/", "macro_rules! fail"), ("view/", "macro_rules! fail"), ("", "pub mod rv64;")]:
        p = work / prefix / "src/lib.rs"
        src = p.read_text()
        pos = src.index(marker)
        macros = ""
        for form in sorted(traced_forms[prefix]):
            target = ("sys::errf" if prefix else "errf") if form == "errf" else "fail"
            macros += ("macro_rules! traced_" + form + " { ($site:literal, $($args:tt)*) => "
                       "{{ crate::record_site($site); " + target + "!($($args)*) }}; }\n")
        p.write_text(src[:pos] + macros + src[pos:] + TRACE)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, default=os.getenv("FITSH_SITE_REPORT"), help="write observed locations, tests and site IDs")
    parser.add_argument("--inventory", type=Path, default=TSV, help="diagnostic inventory to verify")
    args = parser.parse_args()
    rows = [line.split("\t") for line in args.inventory.read_text().splitlines()[1:]]
    locations = {row[5]: row[0] for row in rows}
    if len(locations) != len(rows) or len(set(locations.values())) != len(rows):
        raise ValueError("duplicate diagnostic ID or location")
    seen = defaultdict(set)
    with tempfile.TemporaryDirectory(prefix="fitsh-sites-") as tmp:
        work = Path(tmp) / "fitshc"
        log = Path(tmp) / "hits"
        instrument(work, rows)
        env = dict(os.environ, FITSH_SITE_LOG=str(log), HARDENING_FULLNODE_ROOT=tmp)
        result = subprocess.run(["python3", SUITE / "scripts/test-workspace.py", "fitshc",
                        "test", "--locked", "--lib", "-p", "fitsh-compiler",
                        "-p", "fitsh-view", "-p", "fitshc", "--no-fail-fast", "--", "--format", "pretty"],
                        cwd=work, env=env, stdout=subprocess.PIPE, text=True)
        print(result.stdout, end="")
        passed = set(re.findall(r"^test (\S+) \.\.\. ok$", result.stdout, re.MULTILINE))
        if not log.exists():
            raise SystemExit("no diagnostic events recorded")
        for line in log.read_text().splitlines():
            key, test = line.split("\t")
            seen[key].add(test)
    if args.report:
        args.report.write_text("".join(f"{locations[k]}\t{t}\t{k}\n" for k in sorted(seen) for t in sorted(seen[k])))
    result.check_returncode()
    failures = []
    for location, _, _, status, _, site_id in rows:
        key = f"{site_id} {location}"
        observed = seen.get(site_id, set())
        if status.startswith("unit:") and status[5:] not in observed:
            failures.append(f"{key} was not reached by {status}")
        if status.startswith("proof:"):
            test, _, reason = status[6:].partition(" | ")
            if not reason.strip() or test not in passed:
                failures.append(f"{key} needs a reason and a passing invariant test ({test})")
            if observed:
                failures.append(f"{key} was reached by {sorted(observed)}")
    print(f"{len(seen)} observed diagnostic locations")
    if failures:
        raise SystemExit("\n".join(failures))


if __name__ == "__main__":
    main()
