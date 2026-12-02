# fullnodetest

Dedicated test suite for the fullnode: in-process integration tests (`cargo test`) plus
local chain-simulation autotests (boots a fullnode with testnet consensus and runs all
registered cases over the HTTP API), and a contract deployment/debugging Web UI. Depends
on the sibling `../fullnode` workspace.

## Quick Start

```bash
# Integration tests / in-chain simulation (in-process). The three_way harness already
# has sandbox concurrency throttling (aligned with the server-side per-IP limits) +
# rate-limit retries + a census completion gate, so the multithreaded default is fine:
cargo test
# If other processes compete for this machine's sandbox concurrency slots, fall back
# to a single thread to eliminate retry noise:
cargo test -- --test-threads=1

# Full simulation autotest run (boots the node + autotest)
cargo build
cp fullnodetest.config.ini target/debug/
./target/debug/fullnodetest
# Or scripts/run-sim.sh [config] (default fullnodetest.sim.ini, port 18088):
# kills leftover processes and clears data dirs first, suitable for running in
# parallel with the everyday node on 8088

# Report output: target/test_reports/test_report.html
# Web UI:   http://127.0.0.1:8090/tests/  (overridable via FULLNODETEST_WEB_PORT)
```

## Config

`fullnodetest.config.ini`; lookup order `FULLNODETEST_CONFIG` →
`exe_dir/fullnodetest.config.ini` → `cwd/fullnodetest.config.ini`.

- `[engine].data_dir`: simulation chain data directory (resolved relative to the
  project root); cleared before startup when `clear_data = true`.
- `[autotest]`: `enabled/clear_data/test_ids/categories/priorities/report_path`;
  `api_base` defaults to following `[server].listen_port`.
- With `[autotest] enabled = false`, only the Web UI is served.

## Testnet consensus overrides

Simulation needs fast block production, so there are two deliberate consensus
deviations from mainnet:

- `src/minter/params.rs` overrides only `[mint]` of `MAINNET_PARAMS`
  (`each_block_target_time = 1`, no retarget window); VM storage rent and other
  economic parameters match mainnet.
- The fullnode `chain` crate is built with the `fast-same-second-blocks` feature,
  which allows a block in the same second as its parent; the feature is enabled only
  in this test suite and must stay off in mainnet builds.

## Layout

```
src/
  main.rs            simulation entry: node thread + autotest + Web UI
  fullnode.rs        assembles and boots the fullnode with testnet consensus
  minter/            testnet consensus (block minting, difficulty, rent params)
  testing/           case framework: TestRunner, registry, contract sources (include_str)
  tests/             all tests: opcodes/ language & VM, amm/ flash_loan/ etc. DeFi
                     scenarios, calc_conformance/ calc conformance three gates,
                     vm_surface/ new VM surface, permissions/ permission matrix, etc.
  automation/ deploy/ explorer/ web/   autotest scheduling, deploy scripts, read-only
                     explorer, UI
conformance/dut/     calc official-conformance artifact generation scripts (artifacts
                     rebuilt by dut/*.sh)
docs/                coverage checklists and scenario notes
testing-guide.md     adding cases and framework details
```

## Calc conformance artifacts

Gates A/B in `src/tests/calc_conformance` use the official ACT/riscv-tests mirrors;
the artifact directory defaults to `conformance/` (gitignored) and can be overridden
with `CALC_CONFORMANCE_DIR`; when artifacts are missing the related cases pass as
no-ops. Rebuild with `conformance/dut/run-act.sh` and `build-riscv-tests.sh`.

## Conventions

- Every expected failure must name the expected diagnostic text; "any error" is not
  acceptable, and the failure must come from the case's own last executable step.
- When the simulation surfaces a suspected fullnode/fitshc defect, record it in
  `docs/`; never silently bake it into expectations.
- If ports are held by stale processes (8088/8090/3031), kill the old `fullnodetest`
  before running.
