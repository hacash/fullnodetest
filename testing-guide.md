# fullnodetest — Automation Testing Guide

> **Scope notice (FIX WP1, 2026-11-24)**: this guide describes a different
> test system (HTTP autotest / the `src/testing/` fullnode automation
> framework; it is unrelated to fitshc). For DeFi contract unit tests
> (test DSL) use [`defi-tests/README.md`](defi-tests/README.md); the
> single gate is `bash defi-tests/run-all.sh`. The old step-DSL track was
> retired and removed in FIX WP1.

A practical guide for developers and AI assistants to add tests, run the automation suite, and understand the chain simulation environment.

---

## 1. Project Structure and Test Framework

### 1.1 Module Layout

```
fullnodetest/
├── src/
│   ├── main.rs              # Entry: clear data, deploy, run autotest, start fullnode
│   ├── fullnode.rs          # Fullnode setup, block_mint API
│   ├── automation/          # Autotest config & runner
│   ├── deploy/              # Genesis funding, base transfer
│   ├── minter/              # Testnet block packing, genesis init
│   ├── testing/             # Test framework
│   │   ├── types.rs         # TestStep, TestMetadata, ContractSource, Assertion
│   │   ├── local_gas.rs     # Local unbounded-gas helpers (no fullnode/API cap)
│   │   ├── registry.rs      # TestRegistry, SimpleTestCase
│   │   ├── runner.rs        # TestRunner, step execution, deploy/submit/mint/sandbox
│   │   ├── contracts.rs     # Contract helpers (arithmetic, storage, etc.)
│   │   └── contracts/       # .fitsh files (amm.fitsh, map_compo.fitsh)
│   ├── tests/               # Test case definitions
│   │   ├── mod.rs           # create_registry(), register_all_tests()
│   │   ├── opcodes/         # arithmetic, bitwise, control, container, ...
│   │   ├── permissions/     # exec_mode, state_access, abstract_call
│   │   ├── contracts/       # deploy, update, call
│   │   ├── transfers/       # hac, sat, hacd, asset
│   │   ├── edge_cases/      # overflow, limits, errors
│   │   ├── amm/             # AMM contract flow
│   │   └── hacd_frac/       # HACD fractionalization
│   └── web/                 # Web UI, API routes
├── fullnodetest.config.ini   # Config (copy to target/debug/ when running)
└── doc/
```

### 1.2 Test Framework Overview

- **TestRegistry**: Holds all test cases; filtered by config (category, priority, test_ids).
- **TestCase**: Trait with `metadata()`, `contracts()`, `steps()`.
- **SimpleTestCase**: Common impl: metadata + contracts + steps.
- **TestStep**: Enum of step types (see below).
- **TestRunner**: Executes steps via HTTP against the fullnode API.

### 1.3 Step Types

| Step | Purpose |
|------|---------|
| `DeployContract` | Compile Fitsh, create ContractDeploy action, submit to txpool. Does NOT mint. |
| `MintBlock` | Call `operate/block/mint`. Fails if pool empty (ok:false). |
| `MintBlockDrain` | Same as MintBlock but **accepts ok:false** when pool is empty. Use after MintBlock when deploy may not have been packed. |
| `SubmitTransaction` | Submit custom tx (ActionData). |
| `CallContract` / `CallContractFitsh` | Submit ContractMainCall tx. |
| `SandboxCall` | Query `query/contract/sandboxcall` (no tx, view-only). |
| `SandboxCallHighGas` | Call local high-gas sandbox endpoint; now supports optional `gas_max` override. |
| `Verify` | Assert return value, balance, tx success/failure. |
| `TransferHACD` | Submit DiaSingleTrs to trigger PayableHACD. |
| `Wait` | Sleep (ms). |

### 1.4 Adding a New Test

1. Choose a file under `src/tests/` (e.g. `opcodes/arithmetic.rs`).
2. Create `SimpleTestCase` with `metadata`, `contracts`, `steps`.
3. Call `registry.register(Box::new(SimpleTestCase { ... }))`.
4. For deploy → sandbox call flows, include `MintBlockDrain` between `MintBlock` and `SandboxCall` if the deploy might not be packed in the first block (see §6.3).

Example:

```rust
registry.register(Box::new(SimpleTestCase {
    metadata: TestMetadata::new(
        "1.x.y",
        "Test name",
        "Description",
        TestCategory::Opcode,
        ExpectedOutcome::Success,
        TestPriority::P1,
    ),
    contracts: vec![
        make_contract_source("MyContract", &my_contract_code()),
    ],
    steps: vec![
        TestStep::DeployContract {
            contract_name: "MyContract".to_string(),
            description: "Deploy".to_string(),
            gas_max: None,
        },
        TestStep::MintBlock { description: "Mint".to_string() },
        TestStep::MintBlockDrain { description: "Drain pool".to_string() },
        TestStep::SandboxCall {
            description: "Call foo".to_string(),
            contract_key: "MyContract".to_string(),
            function: "foo".to_string(),
            params: "1:u64".to_string(),
        },
        TestStep::Verify {
            description: "Check result".to_string(),
            assertion: Assertion::ReturnEquals { expected: "42".to_string() },
        },
    ],
}));
```

### 1.5 Local Unbounded Gas Profiling

When a contract is too large or too expensive for the current fullnode-side test API gas cap, use the local helper in `src/testing/local_gas.rs` instead of the HTTP runner.

Server-side bounded sandbox config:

- `fullnodetest.config.ini` → `[server] sandbox_gas_max = 64`
- External `/tests/api/deploy/sandbox` and `/tests/api/deploy/sandbox_high_gas` requests may now pass `gas_max: u8`.
- The request is rejected if `gas_max > sandbox_gas_max`.
- Use this first for ordinary contract gas estimation to avoid always paying the cost of a huge fixed budget.
- Use the local unbounded helper only when the bounded server cap is still too small for the contract you are profiling.

Available helpers:

- `sandbox_call_local_unbounded(ctx, spec)`
  - Runs a local cloned-state contract call with a very large gas budget.
  - Returns raw `SandboxResult { gas_used, return_value }`.
  - Best for pure/read-only functions that can return maps/tuples/bytes directly.
- `maincall_bytecode_local_unbounded(ctx, codeconf, codes, gas_budget)`
  - Runs local `ContractMainCall` bytecode with a very large gas budget.
  - Best for wrapper scripts that need CALL semantics or need to normalize object returns to scalar `0`.

Default behavior:

- Gas budget defaults to `decode_gas_budget(255)` locally, not the current fullnode API cap.
- Caller funding is injected locally with a large HAC balance, so profiling is not blocked by normal autotest account limits.
- State is cloned from the current test context, so contract state seeding can stay entirely local.

Minimal example:

```rust
use fullnodetest::testing::{local_unbounded_gas_budget, sandbox_call_local_unbounded};
use vm::machine::SandboxSpec;
use vm::value::Value;

let result = sandbox_call_local_unbounded(
    &mut ctx,
    SandboxSpec::new(contract_addr, "parse_protocol")
        .gas_budget(local_unbounded_gas_budget())
        .args(vec![Value::Bytes(inscription.as_bytes().to_vec())]),
)?;

println!("gas_used={}", result.gas_used);
println!("return={}", result.return_value.to_json());
```

Autotest step example with bounded server-side override:

```rust
TestStep::SandboxCallHighGas {
    description: "Profile parser".to_string(),
    contract_key: "HacdProtocolParser".to_string(),
    function: "parse_protocol".to_string(),
    params: "0x7b703a686e66742c693a6161612c6f703a6d696e747d:bytes".to_string(),
    gas_max: Some(96),
}
```

If the target function relies on CALL-only syscalls or returns a complex object that `main call` would reject directly, compile a tiny wrapper script and run it through `maincall_bytecode_local_unbounded(...)`.

---

## 2. Fullnode and Hacash Test Characteristics

### 2.1 Startup Order

1. Load config from `FULLNODETEST_CONFIG` → `exe_dir/fullnodetest.config.ini` → `cwd/fullnodetest.config.ini`.
2. If `clear_data = true`, delete `testnet_data` (relative to executable).
3. Run `deploy::run()`: push base transfer tx, spawn thread to wait for server and submit + mint.
4. Spawn autotest thread: sleep 1s, then run tests.
5. Start fullnode (engine, txpool, HTTP server).

### 2.2 Data Directory

- **Path**: `{exec_dir}/testnet_data` (often `./target/debug/testnet_data`).
- **Config**: `[default] data_dir = testnet_data`.
- **Note**: Config lookup order is `FULLNODETEST_CONFIG` → executable directory → current working directory. Copy `fullnodetest.config.ini` to `target/debug/` when running `./target/debug/fullnodetest`.

### 2.3 Hacash Testnet Traits

- **Single node**: No P2P; `not_find_nodes = true`.
- **Immediate mint**: `operate/block/mint` packs from txpool and submits.
- **Deterministic**: Same seed/state yields same results.
- **No real mining**: Difficulty is low; blocks are minted on demand.

---

## 3. Test Coin Funding and Accounts

### 3.1 Genesis Funding (minter/initialize.rs)

On first init, the chain credits:

- **Address**: `18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K` (password `123457`).
- **Amounts**: 10,000,000 HAC + 50,000 BTC + 3,600 HACD (3870 diamond names).

### 3.2 Deploy Base Transfer (deploy/trs.rs)

Before tests, one tx sends from `123457` to `1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9` (password `123456`):

- 2000 HAC.
- 100,000,000 satoshi (1 BTC).

### 3.3 Test Accounts

| Password | Address | Role |
|----------|---------|------|
| `123457` | `18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K` | Genesis fund recipient; used by deploy base transfer and tests |
| `123456` | `1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9` | Miner reward; receives base transfer |

### 3.4 Test Runner Account

- **MAIN_ACCOUNT_PASSWORD**: `123457` (runner.rs).
- All deploys and calls use this account.

### 3.5 Transferring Test Coins

- Tests use `SubmitTransaction` with `HacToTrs` / `SatToTrs` / `DiaSingleTrs` actions.
- Deploy uses `only_insert_txpool=true`; no broadcast.

---

## 4. Fitsh Contract Language

### 4.1 Documentation

- **Manual (EN)**: `../../hacash/rust/fullnodedev/vm/doc/fitsh-manual.md`
- **Manual (CN)**: `../../hacash/rust/fullnodedev/vm/doc/fitsh-manual.cn.md`
- **Example**: `../../hacash/rust/fullnodedev/vm/doc/example.fitsh`
- **Design notes**: `vm/doc/design-note.md`, `fitsh-note.md`, `value-cast.md`, `gas-cost.md`

### 4.2 Compiler

- **Rust API**: `vm::fitshc::compile(&fitsh_code)` → `(ContractObj, DeployInfo, SourceMaps, Name)`.
- **CLI**: `fitshc` binary in fullnodedev.
- **Contract deploy**: `vm::action::ContractDeploy` with `contract_obj.into_sto()`.

### 4.3 Language Highlights

- **Integer types**: `u8`, `u16`, `u32`, `u64`, `u128`.
- **No overloading**: 4-byte name hash; same name = same selector.
- **Modifiers**: `callview` / `callpure` for read-only.
- **Flow**: `if`/`else`, `choose(cond, yes, no)`, `while`, `assert`, `throw`, `abort`.
- **Contract layout**: `use pragma 0.1.0`, `contract Name { deploy { ... } function ... }`.

---

## 5. Running Tests

### 5.1 Prerequisites

1. **Stop old process**: Kill any running `fullnodetest` to free port 8088.
2. **Clean data** (optional): Delete `testnet_data` for a fresh chain.
3. **Config**: Ensure `fullnodetest.config.ini` is in the working dir or `target/debug/`.

### 5.2 Run Full Automation

```bash
# Build
cargo build

# Copy config to exe dir (if needed)
cp fullnodetest.config.ini target/debug/

# Run (starts fullnode + autotest in background)
./target/debug/fullnodetest
```

Tests run in a background thread. Output includes `[PASS]`/`[FAIL]` per test. Report: `./target/test_reports/test_report.html`.

### 5.3 Run Partial Tests (Filter by ID, Category, Priority)

To avoid running the full suite every time, edit `fullnodetest.config.ini` under `[autotest]`:

| Option | Example | Effect |
|--------|---------|--------|
| `test_ids` | `1.11.1,1.11.2,AMM.1` | Run only these tests (comma-separated, case-insensitive) |
| `categories` | `Opcode,Contract` | Run only tests in these categories |
| `priorities` | `P0,P1` | Run only tests with these priorities |
| `expected` | `Success` or `Failure` | Run only tests expecting success or failure |

**Example: run only arithmetic opcode tests**

```ini
[autotest]
enabled = true
clear_data = false
test_ids = 1.11.1,1.11.2,1.11.3,1.11.4,1.11.5
categories =
priorities =
```

**Example: run only Opcode + Contract category**

```ini
[autotest]
enabled = true
clear_data = false
test_ids =
categories = Opcode, Contract
priorities =
```

*Category values* (use Debug/variant names): `Opcode`, `CallLogic`, `Permission`, `Contract`, `Transfer`, `EdgeCase`, `Resource`, `Language`.

**Example: run only high-priority tests**

```ini
[autotest]
enabled = true
clear_data = false
test_ids =
categories =
priorities = P0, P1
```

**Filter combinations**: All set filters are ANDed. A test runs only if it matches every non-empty filter.

**Suggested workflow for quick iteration**:
1. Set `clear_data = false` to keep chain state (or `true` for a clean run).
2. Set `test_ids = 1.11.21,1.10.5` (or the IDs you are debugging).
3. Run `./target/debug/fullnodetest`.
4. Restore `test_ids =` (empty) when done for full runs.

**Common test ID prefixes**:
- `1.x.x` – Opcode tests (arithmetic, bitwise, control, etc.)
- `2.x.x` – Call logic, permissions
- `3.x.x` – Abstract call, exec mode, state access
- `4.x.x` – Resource limits
- `5.x.x` – Contract lifecycle
- `6.x.x` – Transfers (HAC, SAT, HACD, asset)
- `10.x.x` – Edge cases (overflow, errors)
- `AMM.x` – AMM contract flow
- `P2SH.x` – Script hash (P2SH) address generation and unlock scenarios

### 5.4 Config Options (fullnodetest.config.ini)

```ini
[autotest]
enabled = true
clear_data = true
categories =          # empty = all
priorities =         # empty = all
test_ids =           # e.g. 1.11.1,AMM.1
only_failed = false  # (reserved; not yet implemented)
api_base = http://127.0.0.1:8088/
delay_ms = 0
generate_report = true
report_path = target/test_reports/test_report.html
```

### 5.5 Timeout

Tests call the API with a 30s timeout. Full suite (~187 tests) typically finishes in 2–3 minutes.

---

## 6. Chain Simulation and Transaction Flow

### 6.1 Transaction Submission

- **Endpoint**: `POST submit/transaction?hexbody=false&only_insert_txpool=true`
- **Effect**: Tx is inserted into the mempool; no broadcast.
- **Order**: Txpool iteration order determines which txs are packed first.

### 6.2 Block Minting

- **Endpoint**: `GET operate/block/mint`
- **Logic** (fullnode.rs `block_mint`):
  1. Minter packs next block from txpool (coinbase + normal txs).
  2. If `trs.len() <= 1` (only coinbase) → return `"ok":false`, **no block submitted**.
  3. Otherwise submit block → return `"ok":true`.

### 6.3 NotFindContract and MintBlockDrain

**Cause**: When multiple tests run quickly, the first `MintBlock` may pack other txs (e.g. from a previous test). Your deploy tx can stay in the pool.

**Symptom**: `SandboxCall` fails with `NotFindContract` because the contract was never mined.

**Fix**: Add `MintBlockDrain` after `MintBlock` and before `SandboxCall`:

- If deploy was packed in the first block: pool is empty → drain returns `ok:false` but step succeeds.
- If deploy was not packed: drain mints again and packs it → contract exists before `SandboxCall`.

### 6.4 Sandbox Call

- **Endpoint**: `GET query/contract/sandboxcall?contract={addr}&function={name}&params={hex}&height={block}`
- **Behavior**: Read-only execution at given block height; no tx submitted.
- **Height**: Use `context.current_block` (updated by MintBlock / MintBlockDrain).

### 6.5 Contract Address

- **Formula**: `ContractAddress::calculate(&sender_addr, &nonce)`.
- **Nonce**: `TestRunner` uses `next_nonce()` (atomic counter) per deploy.
- **Sender**: `MAIN_ACCOUNT_PASSWORD` (123457).

---

## 7. Gotchas and Pitfalls

### 7.1 Deploy Not in Block

- **Symptom**: `NotFindContract` on SandboxCall.
- **Fix**: Add `MintBlockDrain` between `MintBlock` and `SandboxCall`.

### 7.2 block_mint Returns ok:false

- **When**: Pool has no normal txs (only coinbase).
- **MintBlock**: Treats as failure, retries 5 times.
- **MintBlockDrain**: Treats as success (no block minted).

### 7.3 Config Path

- Config lookup order is `FULLNODETEST_CONFIG` → executable directory → current working directory.
- For `./target/debug/fullnodetest`, prefer placing `fullnodetest.config.ini` in `target/debug/`, or set `FULLNODETEST_CONFIG` explicitly.

### 7.4 Port 8088

- Server binds to `0.0.0.0:8088`. Ensure no other process uses it.

### 7.5 Fitsh Gotchas

- **choose(cond, yes, no)**: cond true → yes, false → no (not reversed).
- **No return value**: Some functions return nothing; SandboxCall may need special handling.
- **Compound ops**: Some `+=` / `-=` patterns can trigger `CompoOpNotMatch`; use explicit `a + 1` etc.

### 7.6 submit_transaction Benchmark

- The benchmark uses empty actions, which the server rejects (`tx actions cannot empty`). This is expected; the benchmark is skipped.

---

## 8. Key Files Quick Reference

| File | Purpose |
|------|---------|
| `src/main.rs` | Entry, clear data, deploy, autotest, fullnode |
| `src/fullnode.rs` | block_mint API, `trs.len()<=1` → ok:false |
| `src/automation/runner.rs` | AutoTestRunner, test loop, report |
| `src/automation/config.rs` | AutoTestConfig from INI |
| `src/testing/runner.rs` | TestRunner, deploy_contract, mint_block, sandbox_call |
| `src/testing/types.rs` | TestStep, TestMetadata, ContractSource |
| `src/deploy/trs.rs` | deploy_base_transfer (HAC+SAT to miner) |
| `src/minter/initialize.rs` | Genesis balance for 18dek... |
| `src/minter/packing.rs` | Block packing from txpool |
| `fullnodetest.config.ini` | Fullnode + autotest config |

---

## 9. Dependency Paths

This project depends on `fullnodedev`:

```
hacash   = { path = "../../hacash/rust/fullnodedev", package = "hacash", ... }
vm       = { path = "../../hacash/rust/fullnodedev/vm", ... }
protocol = { path = "../../hacash/rust/fullnodedev/protocol", ... }
# ... etc
```

Paths are relative to the fullnodetest crate. Adjust if your layout differs.
