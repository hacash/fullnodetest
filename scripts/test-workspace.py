#!/usr/bin/env python3
"""Run Cargo with external private tests in their original Rust module scopes."""
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory


SUITES = Path(__file__).resolve().parents[1]
ROOT = Path(os.environ.get("HARDENING_FULLNODE_ROOT", SUITES.parent)).resolve()
WORKSPACES = ("base", "protocol", "hvm", "kit", "fitshc")
SKIP = {".git", "target", "node_modules", "dist", "__pycache__"}


def link_tree(source, dest):
    # Relative #[path] attributes and Cargo path dependencies may cross out
    # of a test crate. Keep each directory in the assembled workspace.
    if source.is_dir():
        dest.mkdir()
        for child in source.iterdir():
            if child.name not in SKIP:
                link_tree(child, dest / child.name)
    else:
        dest.symlink_to(source)


def assemble(source, tests, output):
    """Link unchanged files and generate only the Rust modules with test additions."""
    output.mkdir()
    for marker in ("members.txt", "Cargo.test.toml"):
        if (tests / marker).exists() and not (source / "Cargo.toml").is_file():
            raise FileNotFoundError(f"Missing production manifest for {tests / marker}")
    for entry in source.iterdir():
        if entry.name in SKIP or entry.name == "Cargo.lock":
            continue
        dest = output / entry.name
        asset = tests / entry.name
        if entry.is_dir():
            if asset.is_dir():
                assemble(entry, asset, dest)
            else:
                dest.symlink_to(entry, target_is_directory=True)
        elif entry.name == "Cargo.toml":
            manifest = entry.read_text()
            extra = tests / "Cargo.test.toml"
            if extra.exists():
                manifest += "\n" + extra.read_text()
            members = tests / "members.txt"
            if members.exists():
                paths = ", ".join(f'"{p}"' for p in members.read_text().splitlines())
                if manifest.count("members = [") != 1:
                    raise ValueError(f"Expected one workspace member list in {entry}")
                manifest = manifest.replace("members = [", f"members = [{paths}, ", 1)
            dest.write_text(manifest)
        elif entry.suffix == ".rs" and asset.with_suffix(".tests.rs").exists():
            unit = entry.read_text()
            additions = asset.with_suffix(".tests.rs").read_text()
            # The original HVM unit target exercises its runtime with dev
            # dependencies even when downstream callers disable execution.
            if additions.startswith("// unit-feature: execute\n"):
                guard = '#[cfg(feature = "execute")]'
                if guard not in unit:
                    raise ValueError(f"No execution gate in {entry}")
                unit = unit.replace(guard, '#[cfg(any(feature = "execute", test))]')
            dest.write_text(unit + "\n" + additions)
        else:
            dest.symlink_to(entry)

    for asset in tests.iterdir():
        if asset.name in SKIP or asset.name in {"Cargo.test.toml", "members.txt"}:
            continue
        if asset.name.endswith(".tests.rs"):
            if not (source / asset.name.replace(".tests.rs", ".rs")).is_file():
                raise FileNotFoundError(f"Missing production module for {asset}")
            continue
        if asset.name == "Cargo.lock":
            (output / asset.name).write_bytes(asset.read_bytes())
        elif not (source / asset.name).exists():
            if asset.is_dir():
                dangling = next(asset.rglob("*.tests.rs"), None)
                if dangling or (asset / "Cargo.test.toml").exists():
                    raise FileNotFoundError(f"Missing production directory for {dangling or asset}")
            link_tree(asset, output / asset.name)
        elif not asset.is_dir():
            raise FileExistsError(f"Test file shadows production file: {asset}")


def check_modules(tests):
    """Catch orphaned Rust files after a unit test module is renamed."""
    files = list(tests.rglob("*.rs"))
    registered = set()
    for path in files:
        text = path.read_text()
        # Rust modules are resolved beside mod.rs or below the declaring file.
        stem = path.name.removesuffix(".tests.rs").removesuffix(".rs")
        base = path.parent if stem in ("lib", "main", "mod") else path.parent / stem
        for name in re.findall(r"\bmod\s+(\w+)\s*;", text):
            registered.update((base / (name + ".rs"), base / name / "mod.rs"))
        for rel in re.findall(r'(?:#\[path\s*=\s*|include!\s*[{(]\s*)"([^"]+\.rs)"', text):
            registered.add(path.parent / rel)
    for path in files:
        parts = path.relative_to(tests).parts
        if "src" not in parts or "tests" in parts[:parts.index("src")]:
            continue
        if path.name.endswith(".tests.rs") or path.name in ("lib.rs", "main.rs"):
            continue
        if path not in registered:
            raise ValueError(f"No unit test module declaration found for {path}")


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in WORKSPACES:
        sys.exit(f"Usage: {sys.argv[0]} {'|'.join(WORKSPACES)} test --workspace --locked")
    name = sys.argv[1]
    suite = "compiler" if name == "fitshc" else name
    tests = SUITES / f"{suite}-tests"
    check_modules(tests)
    target = Path(os.environ.get("CARGO_TARGET_DIR", tests.parent / "target" / "workspaces"))
    os.environ["CARGO_TARGET_DIR"] = str(target.resolve())
    with TemporaryDirectory(prefix=f"{name}-tests-") as scratch:
        root = Path(scratch)
        for dep in (*WORKSPACES, "adapters", "mainnet", "sdk", "doc"):
            if dep != name and (ROOT / dep).is_dir():
                (root / dep).symlink_to(ROOT / dep, target_is_directory=True)
        (root / "fullnodetest").symlink_to(SUITES, target_is_directory=True)
        assemble(ROOT / name, tests, root / name)
        command = [os.environ.get("CARGO", "cargo"), *sys.argv[2:]]
        status = subprocess.call(command, cwd=root / name)
        if status == 0 and command[1] in ("generate-lockfile", "update") and "--dry-run" not in command:
            (tests / "Cargo.lock").write_bytes((root / name / "Cargo.lock").read_bytes())
        return status


if __name__ == "__main__":
    sys.exit(main())
