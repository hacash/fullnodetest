#!/usr/bin/env python3
"""Print direct cross-workspace Cargo edges, including feature-gated dependencies."""
from collections import defaultdict
from pathlib import Path
import argparse
import json
import os
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[2]
IGNORED = {'.git', 'node_modules', 'target', '__pycache__'}
REPOS = set(tomllib.loads((ROOT / 'fullnodetest/workspace.toml').read_text())) | {'fullnodetest'}
# These manifests are assembled into their source workspaces by test-workspace.py.
OVERLAYS = {'base-tests', 'protocol-tests', 'hvm-tests', 'kit-tests', 'compiler-tests'}


def discover():
    manifests = set()
    roots = set()
    for folder, dirs, files in os.walk(ROOT):
        rel = Path(folder).relative_to(ROOT)
        if rel == Path('.'):
            dirs[:] = [d for d in dirs if d in REPOS]
        skip = IGNORED.copy()
        if rel == Path('fullnodetest/tools/replay-host/fixtures/b3-oldhost'):
            skip |= {'legacy-source'}
        if rel == Path('fullnodetest'):
            skip |= OVERLAYS
        dirs[:] = [d for d in dirs if d not in skip]
        if 'Cargo.toml' in files:
            manifests.add(rel)
            manifest = tomllib.loads((ROOT / rel / 'Cargo.toml').read_text())
            if 'workspace' in manifest or 'Cargo.lock' in files:
                roots.add(rel)
    return manifests, roots


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--native', action='store_true', help='list host workspace roots for build-workspace.sh')
    args = parser.parse_args()
    manifests, roots = discover()
    owners = {}
    edges = defaultdict(list)
    for root in sorted(roots):
        data = json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--format-version=1', '--no-deps', '--locked'],
            cwd=ROOT / root))
        if Path(data['workspace_root']) != ROOT / root:
            continue
        for package in data['packages']:
            member = Path(package['manifest_path']).parent.relative_to(ROOT)
            owners[member] = root
            for dep in package['dependencies']:
                if 'path' in dep:
                    edges[root].append((Path(dep['path']), dep['kind'] or 'normal', dep['optional']))
    if missing := manifests - owners.keys() - roots:
        raise SystemExit(f'Unassigned manifests: {sorted(map(str, missing))}')
    if args.native:
        for root in sorted(set(owners.values())):
            if not (ROOT / root / 'riscv64im_zicclsm.json').exists():
                print(root)
        return
    print('| Workspace | Members | Normal | Optional | Build | Dev |')
    print('|---|---:|---|---|---|---|')
    for root in sorted(set(owners.values())):
        groups = defaultdict(set)
        for path, kind, optional in edges[root]:
            if path.is_relative_to(ROOT / 'fullnodetest/tools/replay-host/fixtures/b3-oldhost/legacy-source'):
                dest = Path('fullnode (legacy)')
            else:
                if not (path / 'Cargo.toml').is_file():
                    raise SystemExit(f'{root} missing {path}/Cargo.toml')
                dest = owners[path.relative_to(ROOT)]
            if dest != root:
                groups['optional' if optional and kind == 'normal' else kind].add(dest)
        cells = [f'`{root}`', str(list(owners.values()).count(root))]
        for kind in ['normal', 'optional', 'build', 'dev']:
            cells.append(', '.join(f'`{d}`' for d in sorted(groups[kind])) or '—')
        print('| ' + ' | '.join(cells) + ' |')


if __name__ == '__main__':
    main()
