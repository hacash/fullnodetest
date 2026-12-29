# Fitshc golden pack

One directory holding several contracts/lockscripts and test entries. Entries
are selected by the caller; `fitshc test <dir>` and `fitshc build --all` expand
this directory via `fitsh.toml` plus the flavor overlay. Sources name libraries
only; addresses, paths, and environment-specific values live in toml.

Pack tests:

```bash
cargo test -p fitshc-tests --test golden_pack
cargo test -p fitshc-tests --test golden_artifacts
cargo test -p fitshc-tests --test golden_cli
cargo test -p fitshc-tests --test p2sh_accept_gate
```

- `golden_pack` covers overlay/`[src]`/compile-time include/`.fi` bodies/
  same-file units/`build --all`/missing `[addr]`/whole-pack `--locked`.
- `golden_artifacts` pins the committed artifacts against a fresh build.
- `golden_cli` pins the CLI surface with the real binary; fixtures use `/tmp`.
- `p2sh_accept_gate` re-runs `tests/p2sh_accept/` with `--locked`.

For the pinned kernel toolchain, see the [compatibility guide](../../README.md).
Run `python3 scripts/fitshc-locked.py --locked golden/` from fullnodetest.
The [CLI comparison](../../../scripts/compare_cli.py) synchronizes
timestamps to compare the complete unsigned transaction.

## Committed artifacts

`build --all` writes `<target>/<flavor>/<unit>.*`; `build --all --debug` writes
`debug/`. `[deploy]` in `fitsh.toml` makes deploy pricing local (no node).
`*.tx` carries wall-clock data and is gitignored.

Regenerate from the repository root (relative paths keep `contractmap.json`
`source` and `build.json` `sources` stable):

```bash
cargo run -p fitshc-tests --bin fitshc -- build --all fitshc-tests/tests/golden
cargo run -p fitshc-tests --bin fitshc -- build --all fitshc-tests/tests/golden --debug
cd fitshc-tests/tests/golden
cargo run -p fitshc-tests --bin fitshc -- deploy --unit App
cargo run -p fitshc-tests --bin fitshc -- deploy --unit Client
```

`golden_artifacts.rs` regenerates into a temporary `--target` and compares:
same file set (`*.tx` excluded), byte equality, and `*.submit.json` equality
except `tx`/`sign_hash`.

## Locks and `--bless`

Each entry has a committed `<file-full-name>.lock` next to it. `--bless` writes
locks (merge when selectors are given); `--locked` requires an exact match and
is read-only. A failing root does not write a new entry; with `--prune` the old
entry is dropped.

Re-run locked entries from `fitshc-tests/tests/golden/`:

```bash
cargo run -p fitshc-tests --bin fitshc -- test contract.test.fitsh --locked
cargo run -p fitshc-tests --bin fitshc -- test p2sh.test.fitsh --locked
cargo run -p fitshc-tests --bin fitshc -- test harness.test.fitsh --locked
cargo run -p fitshc-tests --bin fitshc -- test design.test.fitsh --locked
cargo run -p fitshc-tests --bin fitshc -- test sections.test.fitsh --locked
cargo run -p fitshc-tests --bin fitshc -- test kernel.test.fitsh --locked
cargo run -p fitshc-tests --bin fitshc -- test release.test.fitsh --release --locked
```
