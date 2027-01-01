# Hacash integration tests

See the [workspace guide](WORKSPACE.md) to clone the pinned repositories,
build the complete workspace and run the integration checks.
Run the commands below from this checkout unless stated otherwise.
Cargo resolves the sibling repositories by path. The original Rust fullnode
checkout is not required.

## Consensus semantics

Use the [English case catalog](semantics/README.md) to review expected block
effects before implementing a check. See [the integrated review and its coverage limits](semantics/review/REFERENCE.md),
the [HVM comparisons](semantics/hvm/README.md),
[open policy questions](semantics/review/DECISIONS.md) and
[acceptance criteria](semantics/ACCEPTANCE.md). These documents describe
predictions. They contain no execution results.

## Rust tests

```sh
cargo test --locked --no-fail-fast
cargo test -p fullnodetest --lib
cargo test -p fullnodetest --test mainnet_actions
cargo test -p vm-tests
cargo test -p testkit-tests --features calc-aot
cargo test -p sdk-tests
cargo test -p desktop-tests --lib
```

The [joint action test](tests/mainnet_actions.rs) loads the historical
[SDK fixtures](../sdk/tests/fixtures/action-descriptions.json) directly. Keep
earlier cases when adding a kind. Add at least one reference encoding for each
new kind and mark user availability according to the generated node scope.
The paired signed transaction check exercises the offline builder and node
decoder with the same bytes. Also run `cargo test --manifest-path
../mainnet/Cargo.toml -p mainnet-tx` separately to check its independent build.

The root suite includes the ACT and riscv-tests campaigns. Supply the
generated `conformance/work` and `conformance/riscv-tests` trees or set
`CALC_CONFORMANCE_DIR` to a directory containing both. They are ignored by
Git. See `conformance/dut/run-act.sh` and `conformance/dut/build-riscv-tests.sh`
for the external toolchains. The campaigns fail if no images are present.
Run a local chain smoke test without those images with
`cargo test -p fullnodetest --lib g9_body_preflight`.

The state differential tests use `rv64-probe` to build the internal next
RV64 backend from the sibling source tree. This keeps registers, memory
and cycle counts observable without exposing a new production API.
Use x86-64 Linux for the native backend tests. See
[sdk-tests/README.md](sdk-tests/README.md) for the available SDK surface.

## Desktop chain and wallet tests

`desktop-tests` owns the headless synthetic node, test peer, funding and
block production. Its `next-sandbox` example runs two local Next nodes.
The [isolated desktop GUI suite](desktop-gui/README.md) exercises the real
wallet against these fixtures without adding GTK to this Cargo workspace.

The default `cargo test --locked` includes `desktop-tests`. For desktop CI
run [scripts/desktop-regression.sh](scripts/desktop-regression.sh) with
`--headless` on Rust-only workers, `--wallet` on GTK/WebKit workers, or
`--native` on isolated Linux UI workers. The wallet job also runs the
migrated chain probes and wallet end-to-end tests. The native job adds
real single-signer and sponsored transfers, peer relay and confirmations.
Use the latter two jobs when changing the wallet or its node interfaces.

## FitSH compiler and contract tests

The `fitshc-tests` package uses the CLI entry point in `../fitshc/src/bin/fitshc.rs`.
This checkout owns the [compatibility fixtures, runners and diagnostic inventory](fitshc-tests/README.md). The reference kernel builds use Rust 1.92.0 with rust-src.

```sh
rustup toolchain install 1.92.0 --component rust-src --target riscv64imac-unknown-none-elf
cargo build --locked -p fitshc-tests --bin fitshc
python3 scripts/fitshc-locked.py --fitshc target/debug/fitshc --locked
python3 scripts/fitshc-integration.py --jobs 2
cargo run --locked -p fitshc-tests --bin diag_manifest -- --check
```

The first Python runner checks 122 contract files with the appropriate
guard levels, state fixtures and lock files. Pass a path fragment to select
a subset. The second discovers all 60 Rust suites and includes the opt-in
toolchain tests. Use `--quick` for the regular subset. Set
`FITSHC_TEST_TOOLCHAIN` to choose another kernel compiler. A different
compiler can change reference images and fees. `scripts/ft test defi-tests/smoke --locked`
runs one contract from a directory.

The two DeFi runners use [the same 19 state fixtures](defi-tests/cases.tsv)
in default and locked modes. The CI script retains its historical name and
writes 38 JUnit reports. Both accept the prebuilt compiler.

```sh
export FITSHC="$PWD/target/debug/fitshc"
bash defi-tests/run-all.sh
FITSHC_FT_ROOT="$PWD" FITSHC_JUNIT_DIR="$PWD/target/test_reports/defi" bash scripts/ci-34.sh
```

## In-memory node and Web UI

```sh
cargo build --locked -p fullnodetest --bins
scripts/run-sim.sh fullnodetest.sim.ini
# Interactive server on port 8088
scripts/run-sim.sh fullnodetest.config.ini
```

The simulation uses the next engine, chain, transaction pool, HVM and HTTP
API. Each run starts with a new in-memory genesis, funded accounts, diamonds
and assets. Blocks can share a timestamp and use test difficulty without PoW.
The loopback-only `POST /test/mine` packs pending transactions and submits
a block. The in-memory store keeps just the current state. Active forks and
readers retain their base rows until they release the snapshot. Block bodies
and receipts are stored separately. No existing process or data directory is removed.

The sim config runs all registered tests on port 18088 and exits with an
error if any fail or the filter selects zero tests. Edit `[autotest]` keys
`test_ids`, `categories` and `priorities` for a subset. The report defaults
to `target/test_reports/test_report.html`. The Web UI is at
<http://127.0.0.1:8090/tests/>. Override its port with `FULLNODETEST_WEB_PORT`.
The binary checks `FULLNODETEST_CONFIG`, its own directory and the current
directory for configuration in that order.

### Chain execution checks

Run the simulation above and the isolated Rust cases together when changing
block execution. These commands use local nodes and fixed mint proofs. They
require no mining, peer connections or historical database.

```sh
cargo test --locked -p fullnodetest --test chain_runner --test height_advance
cargo test --locked -p fullnode-tests --test historical_rules
cargo test --locked -p testkit-tests --test block_execution --test sim_ir_leave --test sim_ast_status \
  --test sim_shift_width --test sim_diamond_mint_height --test sim_asset_issuance --test sim_gas_settlement
```

| Registered examples | What they check |
|---|---|
| `SELF.HAC.1`, `SELF.AST.1`, `SELF.IR.1` | Deliberately wrong expectations, followed by signed checks of the committed result |
| `CHACT.TR.FLOOR`, `CHACT.CH`, `CHACT.IN`, `CHACT.DM` | Exact balance changes, channel state, inscription lifecycle and ordered diamond data |
| `CHOP.FIN`, `CHOP.CALL`, `CHOP.BURN` | Fixed arithmetic results, failure diagnostics, rollback and gas limits |
| `CHVM.RENT`, `CHVM.EDIT`, `CHVM.P2SH.TRUE` | Storage lifecycle, edits, authorization and revert behavior |

The `sim_ast_status` test submits signed blocks directly. An optional AST branch
catches a boolean `true` return. The integer `1` rejects the whole block. The
test checks that a valid sibling commits without retaining the rejected ID.
The `sim_shift_width` test uses u16 counts on u8 operands. It verifies truncation
on a left shift and rejection at the first out-of-range right shift.

A sandbox query checks an API response. To check execution in a block, submit
a signed call with a fixed expected result. When persistence matters, read the
state in a second transaction after mining the first. Check fields unavailable
to the VM through a canonical state reader or a receipt. Use a fresh node for
initial-state tests. The regular simulation preloads diamonds and assets,
including distinct life genes on diamonds 99 and 100 for ordering checks.

The runner confirms tracked transaction IDs against block contents before a
case passes. A competing transaction can be excluded explicitly with
`SubmittedTxNotMined`. For these cases the runner records the starting tip
and checks every block through the assertion height. The check fails if
there is no new block, a block is unavailable, or the transaction appears.
Keep the competition within the configured history window.
Each `TxFailure` consumes one failure and must identify
the expected diagnostic. Rejected submissions, rejected blocks and reverted
branches in accepted blocks are separate outcomes. The historical height
fixtures exercise selected rules in memory and do not reconstruct the chain.

### Signed assertions, shared blocks and height

The default registry converts fixed query results into signed Fitsh checks
and verifies inclusion. Expected refusals check the submission diagnostic.
The three intentional sandbox writes in `FN.ISO.2`, `EFF.18` and `SYS.9`
exercise isolation. A signed read checks that the write did not persist.
`SYS.9` also commits a write and reads it in a later transaction.

The CLI groups adjacent, independent opcode cases in rounds. Deployments
precede calls. Each case keeps its own transaction IDs, errors and receipts.
Stateful workflows run in registry order. Some height-sensitive workflows
check the previous state at the beginning of the next transaction. Others
use a signed check in place of a padding block. A transaction consumes fees
and can advance height, so a new height-sensitive fixture should specify the
height of each observation explicitly. See [the query adapter](src/tests/chain_queries.rs)
and [its regression tests](src/testing/runner/batch.rs).

| Environment setting | Effect |
|---|---|
| `FULLNODETEST_BATCH_SIZE=1` | Disable CLI grouping. The default limit is 16 cases per group. |
| `FULLNODETEST_KEEP_SANDBOX=1` | Keep original HTTP queries for API, return-format and gas checks. Existing signed probes still run. |
| `FULLNODETEST_LEGACY_HEIGHT=1` | Use a transfer per padding block to exercise the legacy runner. |

`EnsureHeightAdvance` and `EnsureMinHeight` use the loopback-only
`POST /test/advance?start=H&count=N` route. One request produces up to 128
consecutive reward-only blocks. A stale start or nonempty pool fails the
request. Each block commits separately through normal block production,
including rewards and block hooks. A mid-batch failure retains the committed
prefix. The runner refreshes the tip and reports the error.

For isolated tests of long intervals, [historical_rules.rs](fullnode-tests/tests/historical_rules.rs)
can prepare a detached parent snapshot. Intermediate rewards, hooks and
receipts are absent. These fixtures cannot serve as replay input. When
comparing two executions, use identical blocks on both sides. Changing any
of the settings above can change the block sequence and final state.

### Single-chain memory check on Linux

```sh
cargo build --locked --release -p fullnodetest --bin fullnodetest
python3 scripts/monitor-sim.py --expect 2012 --interval 0.5
```

The monitor starts one node with `fullnodetest.sim.ini` and preserves the
registry order. It writes the log, HTML report and `memory.tsv` under
`target/test_reports/single-chain/`. Change `--out` to keep separate runs.
Each sample pairs the node PID and Linux memory counters (KiB) with the
tip and stable heights from `/latest`. A blank height means the read was
unavailable. The monitor reports `anon_plus_swap_growth` over stretches
of at least 80 observed blocks with the same completed-test count. It
divides the sum of the changes in anonymous memory plus swap by the
total blocks observed in those stretches. This limits interference
from completed results, though allocator reuse and sampling still
affect the measurement. Short runs may have no qualifying stretches.

The bundled full campaign sets `[simulation] history_blocks = 8` in
`fullnodetest.sim.ini`. Each stable commit keeps the latest eight bodies,
height indexes and receipts, including the tip. Log tests 1.8.5 and 1.8.14
read five blocks back, so they need at least six. Most transaction and
ordering checks use the just-mined block. Both TEXREPEAT.DIFF.FLAT22
cases also read the previous block. The eight-block window also
covers the fee statistics lookback. Use a larger window for longer scans.
Setting zero or omitting the key keeps all history, as in the interactive
configuration and the ordinary in-process node constructors.

In Rust, `Simulation::open_with_history(cfg, author, 8)` selects the same
policy. Call `simulation.retain_history(Some(height))?` to protect one
recent height or the next block before mining. A new reservation replaces
the old one. Call `simulation.retain_history(None)?` to release it and
immediately remove expired data. A reservation cannot restore expired
history. The end-of-run `[History]` line reports actual table sizes.

Each signed transfer still adds a transaction ID and height to live
state for replay checks. Compare runs with the same transaction mix.
The monitor checks the process exit code, unique case count and completion.
The Linux launcher sets `MALLOC_ARENA_MAX=1` by default to let glibc reuse
allocations across workers in the serial campaign. An existing value wins.
For a control run with glibc's automatic arena limit, use
`MALLOC_ARENA_MAX=0 python3 scripts/monitor-sim.py --expect 2012 --out target/test_reports/control`.
This setting applies only to processes launched by the simulation scripts.
On a busy machine, compare `anon_kib + swap_kib` as well as RSS. Swapped
pages lower RSS even when the process still owns the memory.

See [testing-guide.md](testing-guide.md) for the runner and
[docs](docs/) for scenario notes. Keep fault and diagnostic assertions
specific when adding negative tests.

## Full node regression tests

With `fullnode` and its dependencies in sibling directories, run
`bash scripts/test-fullnode.sh` for the Rust tests, worker pacing, four host
feature combinations, HTTP contracts, P2P sync and receipt restart checks.
Python 3 is required. Add `--offline` to use cached Cargo packages.
Set `FULLNODE_OPENCL=1` to also run the hardware test on an OpenCL device.

For the default Rust cases alone, run `cargo test --locked -p fullnode-tests`.
The [fixtures](fullnode-tests/fixtures) are shared with the Python scripts.
Production packages expose limited hooks through their optional `test-support`
features. The Python checks build the node independently with production features.

## Rust workspace tests

Run `bash scripts/verify-runtime.sh --offline` for the independent host check. It exercises [transport isolation](kit-tests/transport/tests/runtime_isolation.rs) and a [two-node host](kit-tests/app/tests/full_node.rs) with the [alternate runtime](../kit/adapters/runtime-async/src/lib.rs).

Run `bash scripts/test-workspaces.sh --offline` for the five Rust workspaces.
To run a subset, pass a workspace name and a Cargo command to the runner.

```sh
python3 scripts/test-workspace.py base test --workspace --locked
python3 scripts/test-workspace.py protocol test --workspace --all-features --locked
python3 scripts/test-workspace.py hvm test -p hvm --features builtin --locked
python3 scripts/test-workspace.py kit test --workspace --all-features --locked
python3 scripts/test-workspace.py fitshc test -p fitsh-compiler --no-default-features --features syntax --locked
```

Each suite lives under `<workspace>-tests/`. The FitSH workspace uses
`compiler-tests/` to keep its original tests separate from `fitshc-tests/`.
These suites run independently of the main Cargo workspace, preserving each
crate's features, test-only dependencies and lockfile. Refresh a suite lockfile
with `python3 scripts/test-workspace.py base update`, substituting its name.

The Python 3 runner requires symbolic links. It creates a temporary workspace
from the current production checkout. Unchanged files link to the checkout,
while `src/foo.tests.rs` is appended to `src/foo.rs` only in the temporary
workspace. This preserves access to private items and the original Rust module
paths. HVM's two files marked `// unit-feature: execute` enable the runtime
for unit tests through dev dependencies, preserving the minimal library build.
Use a matching `.tests.rs` file for unit tests and doctests. Register a separate
unit-test file with `#[cfg(test)] mod tests;` in that file. Integration tests
belong in the corresponding package's `tests/` directory.

Place extra Cargo sections in `Cargo.test.toml` next to the corresponding
manifest path. List test-only workspace members in `members.txt`. The runner
removes the temporary workspace on exit and keeps build artifacts in
`target/workspaces` or the requested `CARGO_TARGET_DIR`.

## Runtime isolation

From the workspace root, run `bash fullnodetest/scripts/verify-explorer.sh --offline` to check the independent [Explorer and Hascan consumer](runtime-consumer/tests/embed.rs). The complete test dependency graph excludes Tokio, Axum and Reqwest. The [Desktop test](desktop-tests/tests/explorer_runtime.rs) exercises both selectable backends without a WebView.
