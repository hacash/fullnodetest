# Building the Hacash workspace

The fullnodetest revision selects its 11 sibling revisions in [workspace.toml](workspace.toml).
All revisions in the selected fullnode checkout's [release lock](../fullnode/release/dependencies.toml)
must match. This covers the seven core libraries and, for application releases,
the additional explorer, hascan and desktop repositories. Each Cargo workspace
keeps its own Cargo.lock. The parent directory has no Cargo manifest.

## Restore

Start in an empty directory. After the revisions are available on GitHub, run

```sh
git clone https://github.com/hacash/fullnodetest.git
python3 fullnodetest/scripts/workspace.py init
python3 fullnodetest/scripts/workspace.py status
```

For a specific edition, check out its fullnodetest commit before running init.
For an unpublished edition, use a local parent containing the Git repositories.

```sh
src=/absolute/path/to/repositories
git clone --no-local "$src/fullnodetest" fullnodetest
python3 fullnodetest/scripts/workspace.py init --source "$src"
```

Init creates missing siblings at detached commits. It leaves existing repositories
alone and reports missing pins, mismatched revisions or uncommitted files.
Restore another edition in a separate directory to keep local work intact.
Use a full clone of fullnode. The replay fixture extracts the pinned legacy
commit from its history into an ignored local directory.

## Build on Linux

Use Python 3.11+, Git, Bash, patch, rsync, tar, a C/C++ toolchain, pkg-config,
Node.js with npm, Rust with rustup, GTK 3 and WebKitGTK 4.1 development libraries.
Install Binaryen and WABT for optimized SDK builds. The validated host compiler
is Rust 1.100.1. The isolated RISC-V kernels use Rust 1.92.0 for matching ELF bytes.

```sh
rustup target add wasm32-unknown-unknown
rustup toolchain install 1.92.0 --component rust-src --component llvm-tools-preview
cargo install wasm-bindgen-cli --version 0.2.100 --locked
python3 fullnodetest/scripts/workspace.py build
python3 fullnodetest/scripts/workspace-map.py
```

Build verifies the Git revisions, checks dependency boundaries, compiles
the desktop UI, validates generated Explorer assets, builds three WASM
variants and the native workspaces, compiles the integration tests and
mounted suites, builds the GUI fixture and compares rebuilt kernels to
their reference data. The shared Cargo target directory defaults to
`target/workspace` under the repository parent. Set CARGO_TARGET_DIR to
use another cache. Set CARGO_BUILD_JOBS to limit compiler concurrency.
Offline builds require populated Cargo and npm caches.

For development with local edits use `bash fullnodetest/scripts/build-workspace.sh`.
To run the integration test matrix on clean pinned sources use
`python3 fullnodetest/scripts/workspace.py verify`. Runtime isolation and
independent consumers can also be tested separately.

```sh
bash fullnodetest/scripts/verify-runtime.sh
bash fullnodetest/scripts/verify-explorer.sh
bash fullnodetest/scripts/verify-no-vm.sh
bash fullnodetest/scripts/verify-hvm-backend.sh
bash fullnodetest/tools/derived/check.sh
```

Kit owns [the host adapters](../kit/adapters/README.md) in separate Cargo
workspaces. The toolkit only depends on abstract runtime interfaces.
[Derived consumers](tools/derived/README.md), [the legacy store reader](tools/oldblocks)
and [the replay host](tools/replay-host) keep separate locks under fullnodetest/tools.
Replaying stored blocks requires a separate data snapshot supplied with `--data`.

## Record an edition

Commit source and lockfile changes in the sibling repositories first.
For a release, prepare and commit the fullnode dependency lock following
the fullnode release procedure. Check the pinned sources and record their
revisions in fullnodetest.

```sh
bash fullnode/release.sh check
python3 fullnodetest/scripts/workspace.py freeze
git -C fullnodetest diff -- workspace.toml
```

Commit the reviewed workspace.toml. Freeze only writes this manifest.
Make all referenced commits available before distributing the manifest.
No workspace command publishes Git changes.

To test the developer bundle from a clean checkout, choose new output
directories and run the following with cached Cargo dependencies and loopback
networking available.

```sh
python3 fullnode/release/devkit.py freeze dev-1 /tmp/dev-1
python3 fullnodetest/scripts/verify-development.py /tmp/dev-1 /tmp/dev-1-evidence
```
