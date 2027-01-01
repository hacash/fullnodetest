"""Run all independent calculations, retaining a separate journal for them."""
import hashlib
import os
from pathlib import Path

import cash
import checks
import early
import graph
import meter
import policies
import reads
import schedules
import shared


def frozen():
    here = checks.ROOT
    manifest = (here / "tests/semantic/baseline.sha256").read_text()
    hashes = {p: h for h, p in (pair.split("  ", 1) for pair in manifest.splitlines())}
    found = {f.relative_to(here).as_posix(): hashlib.sha256(f.read_bytes()).hexdigest()
             for f in checks.BASE.rglob("*") if f.is_file()}
    assert found == hashes, "Reference changed"


def main():
    if not __debug__:
        raise RuntimeError("Python assertions are required")
    frozen()
    root = Path(os.environ.get("SEMANTIC_OUT", checks.ROOT / "target/semantic/results"))
    root.mkdir(parents=True, exist_ok=True)
    with (root / "semantic_derivations.jsonl").open("w", encoding="utf8") as f:
        checks.SINK = f
        for group in [policies, early, graph, schedules, meter, cash, reads, shared]:
            group.run()
            f.flush()
            print(group.__name__, sum(checks.COUNTS.values()), flush=True)
    checks.finish()
    frozen()


if __name__ == "__main__":
    main()
