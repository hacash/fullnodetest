#!/usr/bin/env python3
"""Compile the real desktop application against the isolated wallet test provider.

The disposable tree mounts unmodified application files read-only by convention.
Only new regular files are ever written (including the module roots
extended with Rust test declarations). No public wallet API is required.
"""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
DESKTOP = HERE.parents[1] / 'desktop'
APP = DESKTOP / 'app'
LOCK = HERE / 'Cargo.lock'
TX = Path('wallet/tx')
# The original HTTP provider remains available for the regular app tests.
MODULES = {
    'mod.rs': ('pub(crate) mod commands_support;', '''
pub(crate) mod node;
#[cfg(test)]
mod e2e_tests;
'''),
    'profile.rs': ('pub(crate) struct ChainProfile', '''
#[cfg(test)]
#[path = "asset_probe_tests.rs"]
mod asset_probe_tests;
'''),
    'profile_vectors.rs': ('fn golden_vector_is_stable()', 'include!("chain_profile_vectors.rs");\n'),
    'sponsored_tests.rs': ('fn sponsored_build_whitelist_and_required_set()', 'include!("chain_sponsored_tests.rs");\n'),
    'commands_support.rs': ('#[path = "transport.rs"]', '''
#[cfg(test)]
pub(crate) use transport::GatewayFromSource;
#[cfg(test)]
#[path = "registry_tests.rs"]
mod registry_tests;
'''),
}


def manifest():
    text = (APP / 'Cargo.toml').read_text()
    parsed = tomllib.loads(text)
    if parsed['package']['name'] != 'hacash-desktop' or 'dev-dependencies' in parsed:
        raise ValueError('desktop package layout changed, review test dependencies')
    workspace = tomllib.loads((DESKTOP / 'Cargo.toml').read_text())['workspace']['package']
    text = text.replace('name = "hacash-desktop"', 'name = "hacash-desktop-gui"')
    # Resolve relative path dependencies before relocating the manifest.
    text = re.sub(r'path\s*=\s*"([^"]+)"',
                  lambda match: f'path = "{(APP / match[1]).resolve().as_posix()}"', text)
    return text + f'''
[dependencies.desktop-tests]
path = "{HERE.parent / 'desktop-tests'}"

[dev-dependencies]
chain = {{ path = "{HERE.parents[1] / 'kit/chain'}" }}
engine = {{ path = "{HERE.parents[1] / 'kit/engine'}" }}
devchain = {{ path = "{HERE.parents[1] / 'fitshc/devchain'}", features = ["execute"] }}

[workspace]
resolver = "2"

[workspace.package]
edition = "{workspace['edition']}"
version = "{workspace['version']}"
'''


def prepare(root, update_lock):
    dest = root / 'app'
    dest.mkdir()
    (dest / 'Cargo.toml').write_text(manifest())
    shutil.copyfile(DESKTOP / 'Cargo.lock' if update_lock else LOCK, dest / 'Cargo.lock')
    for name in ('build.rs', 'tauri.conf.json', 'icons', 'permissions', 'capabilities'):
        src = APP / name
        # Tauri writes generated permissions and schemas during builds.
        if src.is_dir():
            shutil.copytree(src, dest / name)
        else:
            shutil.copyfile(src, dest / name)
    (root / 'ui').symlink_to(DESKTOP / 'ui', target_is_directory=True)
    modules = set(MODULES)
    for src in (APP / 'src').rglob('*'):
        rel = src.relative_to(APP / 'src')
        out = dest / 'src' / rel
        if src.is_dir():
            out.mkdir(parents=True, exist_ok=True)
            continue
        out.parent.mkdir(parents=True, exist_ok=True)
        if rel.parent == TX and rel.name in MODULES:
            anchor, declarations = MODULES[rel.name]
            body = src.read_text()
            if body.count(anchor) != 1:
                raise ValueError(f'Unexpected module layout in {src}')
            out.write_text(body + '\n' + declarations)
            modules.remove(rel.name)
        elif rel == TX / 'transport.rs':
            out.with_name('http_transport.rs').symlink_to(src)
            out.symlink_to(HERE / 'tx/fixture_gateway.rs')
        else:
            out.symlink_to(src)
    if modules or not (dest / 'src' / TX / 'http_transport.rs').is_file():
        raise ValueError(f'Incomplete wallet module layout: {modules}')
    for src in (HERE / 'tx').glob('*.rs'):
        if src.name != 'fixture_gateway.rs':
            (dest / 'src' / TX / src.name).symlink_to(src)
    return dest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('test', 'build', 'check', 'update-lock'))
    parser.add_argument('args', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    update = args.action == 'update-lock'
    if any(arg in {'--release', '--profile'} or arg.startswith('--profile=') for arg in args.args):
        parser.error('the synthetic GUI is debug-only')
    env = os.environ.copy()
    env['CARGO_TARGET_DIR'] = str(Path(env.get('CARGO_TARGET_DIR', HERE / 'target')).resolve())
    with tempfile.TemporaryDirectory(prefix='wallet-gui-') as temp:
        dest = prepare(Path(temp), update)
        if update:
            subprocess.run(['cargo', 'tree', '-e', 'normal', '--depth', '0'], cwd=dest, env=env, check=True)
            shutil.copyfile(dest / 'Cargo.lock', LOCK)
            return
        command = ['cargo', args.action, '--locked']
        if args.action == 'build':
            command.extend(['--features', 'custom-protocol'])
        elif args.action == 'check':
            command.append('--all-targets')
        result = subprocess.run(command + args.args, cwd=dest, env=env)
        raise SystemExit(result.returncode)


if __name__ == '__main__':
    main()
