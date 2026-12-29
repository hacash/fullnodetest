#!/usr/bin/env python3
"""Restore or verify the sibling Git checkouts selected by this test suite."""
import argparse
import re
import subprocess
import tomllib
from tempfile import TemporaryDirectory
from pathlib import Path

SUITE = Path(__file__).resolve().parents[1]
ROOT = SUITE.parent
LOCK = SUITE / "workspace.toml"
CORE = ("base", "protocol", "kit", "hvm", "mainnet", "fitshc", "sdk")
APPS = ("hascan", "explorer", "desktop")
REPOS = (*CORE, "fullnode", *APPS)


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True).strip()


def read_lock(path, *layouts):
    pins = tomllib.loads(path.read_text())
    if not any(set(pins) == set(names) for names in layouts) or not all(
        isinstance(v, str) and re.fullmatch("[0-9a-f]{40}", v) for v in pins.values()
    ):
        raise SystemExit(f"Invalid repository pins in {path}")
    return pins


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["init", "status", "freeze", "build", "verify"])
    parser.add_argument("--source", type=Path, help="Local repository parent for init, default GitHub hacash")
    args = parser.parse_args()
    if args.source and args.command != "init":
        parser.error("--source applies only to init")
    freeze = args.command == "freeze"
    pins = {} if freeze else read_lock(LOCK, REPOS)
    errors = []
    if not freeze and git(SUITE, "status", "--porcelain"):
        errors.append("fullnodetest has uncommitted changes")
    for name in REPOS:
        repo = ROOT / name
        if args.command == "init" and not repo.exists():
            source = (args.source.resolve() / name if args.source else
                      f"https://github.com/hacash/{name}.git")
            # Leave no partial checkout if a pin has not been published yet.
            with TemporaryDirectory(dir=ROOT, prefix=f".init-{name}-") as tmp:
                stage = Path(tmp) / name
                subprocess.run(["git", "clone", "--no-local", "--no-checkout", source, stage],
                               check=True)
                git(stage, "checkout", "--detach", pins[name])
                stage.rename(repo)
        if not (repo / ".git").exists():
            errors.append(f"{name} missing, run init")
            continue
        head = git(repo, "rev-parse", "HEAD")
        if freeze:
            pins[name] = head
        if head != pins[name]:
            errors.append(f"{name} expected {pins[name]}, found {head}")
        if git(repo, "status", "--porcelain"):
            errors.append(f"{name} has uncommitted changes")
        print(name, head, flush=True)
    if errors:
        raise SystemExit("\n".join(errors))
    release = read_lock(ROOT / "fullnode/release/dependencies.toml", CORE, (*CORE, *APPS))
    conflicts = [name for name, sha in release.items() if pins[name] != sha]
    if conflicts:
        raise SystemExit("Revisions disagree with fullnode/release/dependencies.toml: "
                         + ", ".join(conflicts))
    if freeze:
        LOCK.write_text("".join(f'{name} = "{pins[name]}"\n' for name in REPOS))
    elif args.command in ("build", "verify"):
        script = "build-workspace.sh" if args.command == "build" else "check-workspace.sh"
        subprocess.run(["bash", SUITE / "scripts" / script], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
