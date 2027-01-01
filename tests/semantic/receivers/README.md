# Receiver and payment tests

`semantic_receivers` binds 2,060 frozen primary predictions in 26 topics. It also runs the 132 CHAIN histories, 176 ABST cases and 63 worked ledgers from `review/settlements-11.tsv` (BOOKY). The test reads the frozen TSV files in place. The raw programs, accounts, addresses, signatures, block order and follow-ups are constructed in Rust. Each result comes from a signed block decoded and executed through the strict Mainnet engine on a detached parent. The checks for rejected blocks and confirmed prefixes use the same execution path.

## Reproduce the comparison

Run from the `fullnodetest` directory. The result file is replaced on each invocation. Use a separate output directory for filtered or expanded runs.

```sh
cargo test --release --locked -p fullnodetest --test semantic_receivers -j 3
python3 tests/semantic/receivers/audit.py target/semantic/results/semantic_receivers.jsonl
```

The default run includes every primary, every auxiliary row in the HVM tables below and all of the named edges. A row representing a range is checked at both ends. For drain bounds the default additionally checks each in-range admission transition and the next unpaid END. Set the indicated environment variables to include all integer points of the bounded gas grids or all the HFL cash schedule endpoints.

```sh
SEMANTIC_OUT=target/receivers_grid SEMANTIC_FULL_LMR=1 SEMANTIC_FULL_DMC=1 SEMANTIC_FULL_HFL=1 \
  cargo test --release --locked -p fullnodetest --test semantic_receivers -j 3 -- \
  lmr_retry_meter dmc_shipment_costs hfl_cash_and_cuts
SEMANTIC_OUT=target/receivers_drn_grid SEMANTIC_FULL_DRN=1 \
  cargo test --release --locked -p fullnodetest --test semantic_receivers -j 3 -- drn_boundaries
python3 -B tests/semantic/receivers/grid.py target/receivers_grid/semantic_receivers.jsonl \
  target/receivers_drn_grid/semantic_receivers.jsonl
```

LMR covers 146,424 integer points, DMC covers 329,454 and DRN covers 404,262 route and pad combinations. The named 432 DRAIN placements are a subset of the DRN combinations. The HFL option checks 37,248 endpoints across the 5,184 HFL schedules in `review/cash-10.tsv`. The default HFL run includes the full 496-step table via the 192 fully funded schedules and the 89 selected cases. Cash and live-balance ranges can represent billions of individual zhu balances. Endpoint results establish only the sampled points. The expanded gas runs need substantial additional time and disk space.

## Mapping to the frozen inputs

The JSONL `id` is either a primary ID or a standalone auxiliary ID. Some primaries share equivalent setups with multiple auxiliary rows. In those cases `notes` records the individual auxiliary IDs in execution order before their corresponding measurements. The audit script indexes these references against the original tables. It requires a successful assertion group and strict block evidence for each listed result. A reference may occur in more than one group when a probe repeats an edge. An edge includes checks of its source and destination nodes.

| Topic | Primary count | Auxiliary table under `semantics/hvm` | Rows |
| --- | ---: | --- | ---: |
| TIL | 74 | message-reads | 38 |
| RID | 83 | ticket-reuse | 108 |
| LIV | 100 | live-reads | 96 |
| PIV | 83 | script-reads | 83 |
| RSP | 82 | grant-reuse | 154 |
| OBS | 64 | Primary rows only | |
| LMR | 81 | lock-meter | 541 |
| SGX | 74 | grant-sequence | 404 |
| DRN | 108 | drain and drain-bounds | 432 and 444 |
| HFL | 89 | float-sequence | 496 |
| LCK | 112 | stamps | 1,152 |
| CBK | 65 | Primary rows only | |
| RLY | 82 | relay | 110 |
| SIG | 52 | consent | 384 |
| LIF | 60 | Primary rows only | |
| SET | 60 | settlement | 384 |
| GRT | 90 | grant-edges | 90 |
| PEN | 80 | pending-edges | 448 |
| TRI | 101 | triple-edges | 1,164 |
| ORD | 94 | order-edges | 7,938 |
| TAG | 88 | tickets | 484 |
| DMC | 84 | drain-meter | 660 |
| HOOK | 52 | Primary rows only | |
| INT | 46 | Primary rows only | |
| BND | 72 | bindings | 470 |
| MND | 84 | mandates | 960 |
| CHAIN | | chains and checkpoints | 132 and 14 |
| ABST | | abst | 176 |

## What the evidence establishes

- The detached parent is a conditional fixture. Signed deployments and prior transfers establish program state where specified. Some models seed opening balances, contract images, SAT or diamond indices directly on a fork. These cases give no historical reachability guarantee. No public network is contacted.
- Ledger checks cover transaction inclusion height, reward, payer and miner movements, protocol costs, gas fee records and accounting counters. Destructive probes run on independent continuations of the surviving head. A prior rejection leaves the original parent available at the same candidate height.
- A disposable native HVM replay observes typed operands, handler results, callback order, temporary writes, gas and failed attempts. The observer forwards execution to the built-in executor. Mainnet validation, block receipts and detached publication remain separate checks. Where only a subtotal is specified, the remaining gas is a measurement for the bound program. Reconciliation with that measurement does not independently derive every instruction price.
- CHAIN checkpoints use composite IDs such as `CHAIN-044.checkpoint.5`. A disposable ledger observer reads the exact balances, revision and four status slots between actions and at AST completion. It infers the pending list from actual registrations, callback order and restoration. The separate strict run checks the surviving head.
- BOOKY signs deployments for both orders with independent images and rebinding, then signs the donor credit when positive. It checks the live read and retained state separately for both orders and requires the exact ledger totals, inclusion heights and goal pair for each placement.
- The public frame executor exposes host yields, values and code. Hidden queue keys, owner scopes and internal bindings are sometimes distinguished by their consequences, such as an exact write, a named fault, a returned marker or the order of callbacks. The evidence is limited to the observables checked by each case. It is not a complete dump of every internal field in `hvm/evidence.tsv`.
- The HOOK continuations include independent tries with a fresh script proof, corrected signature set, reversed parents or a follow-up transfer. Where the specified next step calls for a contract to spend, the setup supplies the required passive Permit hook unless a different hook is specified. Continuation balances and fees are excluded from the primary ledger.
- HOOK-037 deliberately specifies a host allowing a callback to initiate another kind 14 payment. The strict Mainnet block rejects it earlier at `ActDisabled`. A separate model replay binds the same production handlers with just kind 14 set to `EditOnly`. It checks `OutOfCallDepth` at depth two, unchanged entry compute and absence of a third frame. The model result is conditional. No block from that replay is published.
- Agreement with an ASSUMED row is evidence for this concrete program and rule set. An unresolved policy, a different activation window or a different parent requires a fresh comparison.

## Round 10 and 11 balance sweeps

These tests are opt-in because the full grids contain over a million signed candidates. Run each command once in a separate output directory. `SEMANTIC_LANES` sets the number of parallel workers per test. The separate runs preserve the default evidence. Successful expanded rows use compact evidence with the candidate hash, parent, publication check, observed gas when available, outcome and local observations. Mismatches retain full wire bytes.

```sh
SEMANTIC_OUT=target/receivers_r10 SEMANTIC_LANES=4 \
  cargo test --release --locked -p fullnodetest --test semantic_receivers -j 3 -- \
    r10_cash_boundaries --ignored
SEMANTIC_OUT=target/receivers_r11_details SEMANTIC_LANES=4 \
  cargo test --release --locked -p fullnodetest --test semantic_receivers -j 3 -- \
    r11_individual_boundaries r11_loss_endpoints r11_funding_endpoints --ignored --test-threads=1
SEMANTIC_OUT=target/receivers_r11_pairs SEMANTIC_LANES=4 \
  cargo test --release --locked -p fullnodetest --test semantic_receivers -j 3 -- \
    r11_all_pair_cells --ignored
```

The pair test also accepts `SEMANTIC_R11_SHARD=i/n` for a zero-based shard i out of n. The row at zero-based table position j belongs to shard j modulo n. Use a separate `SEMANTIC_OUT` for each shard. Rerunning one shard leaves the others untouched.

To audit the expanded files, run the following command. With sharded pairs, substitute all the shard files for the last path.

```sh
python3 -B tests/semantic/receivers/review.py --index target/receivers-review.tsv \
  target/receivers_r10/semantic_receivers.jsonl \
  target/receivers_r11_details/semantic_receivers.jsonl \
  target/receivers_r11_pairs/semantic_receivers.jsonl
```

### Locating evidence

- `R10.CASHX-*` maps to the identically numbered row of `review/cash-10.tsv` for HFL and SGX. Each row tests both endpoints of every cash range and both ends of every nonempty budget box for its schedule. A row can have extra probes for examples, changes across cuts and minimum funding. Each point starts on its own parent.
- `examples-10` links a primary to the cash ID and the focal step. `boxes-10` joins on topic, profile, order and cuts. `plans-10` joins all 24 schedules on topic, profile and gas assignment. Each `cuts-10` comparison joins the two complete sets of 27 assignments using the two cuts. Each `twins-10` row joins the two explicit cash IDs. The signed sweep checks the underlying ledgers and budget membership. The aggregate classifications and extremum calculations depend on a separate arithmetic comparison.
- `R11.BINDY-*`, `R11.READX-*`, `R11.JUMPX-*` and `R11.LOCKX-*` map directly to `examples-11`, `profiles-11`, `turns-11` and `reserves-11` for LIV, PIV and TIL. The primary ID is the second column of the example. The standalone RDR cases belong to the contract suite.
- `R11.LINKY-*` maps to `pairs-11` for all 48 × 48 ordered profiles, including RDR as either order. Each row fixes both gas bytes. The sweep intersects the first read interval with the opening range and intersects the second with the shifted sum of opening and donor credit. The vertices are every feasible intersection of two boundary lines for the opening, the credit and their sum. Each vertex executes as a joined signed block. The test compares both local traces, decision, charges and surviving business state. For the first rejection there is no second attempt. The five integer population counts are computed from the cell shapes and compared with the table. Vertex executions do not establish every point in the interior.
- `R11.NEEDY-*` checks the supplied minimum or closest approach and finds a valid pair of orders at each further endpoint of every feasible funding band. Where a single profile cannot fulfill, its own interval endpoints are checked independently. Unavailable adjacent credits and minimum choices are checked arithmetically. `R11.FALLX-*` runs each side of a loss at both credit endpoints and all three equal gas assignments. The 63 `BOOKY-*` examples in the default suite separately check the specified joins and cuts.

## Two-sided control checks

Each control in `review/controls.tsv` for these four topics has a LEFT and a RIGHT marker in the execution notes. The markers precede the relevant observations. The control changes an instruction, owner, call context, cut or quantity. A different program gets a new signed deployment on its own parent. These probes have their own charges and are excluded from the primary ledger. To extract and verify the mapping, add `--controls-index target/receivers-controls.tsv` to the `audit.py` command.

| Control | Anchor and left evidence | Right evidence | Observable distinction |
| --- | --- | --- | --- |
| HOOK-R01 | HOOK-010, lock returns false | HOOK-010, lock returns true | Both lone payments fail. The lock that approves incurs 80 additional compute for the missing receiver. Only the refusal permits the fallback. Each lock has its own funded S. |
| HOOK-R05 | HOOK-034, inside Payable | HOOK-034, after returning to Main | No second Permit on rejection. The resumed Main triggers a Permit for 1 HAC. |
| HOOK-R06 | HOOK-043, SPUT | HOOK-043, MPUT | Use.Edit has script context. Each fresh transaction sees Nil then 7 in memory. |
| HOOK-R07 | HOOK-048, take | HOOK-048, consume | B sees the inherited binding in both. After the payment A tests ownership of the saved handle and then looks up its kind. |
| INT-R01 | INT-004, B creates x | INT-004, no B creation | Successful handles run from 1 to 128. Destroying 1 and popping its binding never refunds the creation. |
| INT-R02 | INT-007, ten empty bindings | INT-007, nine empty bindings | The child retains its saved argument. The count of use operations excludes the inherited slot. A separate probe pops the tenth binding. |
| INT-R06 | INT-033, bound only | INT-034, then kind | The old handle alone is registered. ID 2 replaces ID 1 before the callback. |
| CBK-R04 | CBK-028, inherited slot | CBK-029, explicit lookup | Both A counters reach 2. Consumption destroys x. Creating x with new_flat_kv returns 4, without another registration. |
| CBK-R08 | CBK-059, Batch | CBK-060, Direct | Both enter 144 END bodies. Batch lacks the last 80 compute. Direct settles all. |
| SET-R01 | SET-055 via SETTLE-028 | SET-020 via SETTLE-020 | The right observation is the **auxiliary** IUTW history grouped with SET-020. The limits change the lock address. Each side issues to its own S and charges the exact update bytes. |
| SET-R04 | SET-022 via SETTLE-132 | SET-023 via SETTLE-148 | Both attempt r=2 in Permit. The cut determines which issue, revision, IDs and balances survive. |

Live record counts are inferred from actual successful creation IDs, deletions and lookups. The public observer cannot directly read the hidden registry or a callback's inherited slot. In the INT-R02 subtotal the recorded use attempts and successful returns are priced using the active opcode and host tables. Full transaction gas is measured separately. CBK-R08 identifies the unpaid base from the reached END, the literal instruction demand and the observed compute. These checks concern concrete programs under the active rule set.

## Locating the primary block

`focal.py` returns the zero-based index of the last attempted block in the primary history. For a multi-block history, a rejected candidate still has an index. Use `--focal-index target/receivers-focal.tsv` with `audit.py` to check the selected candidates against the frozen predictions and save the indices, heights, hashes and observed outcomes. The selector uses the schedule, ordered auxiliary IDs, observed candidate heights and head markers. It never searches for a matching verdict. Setup deployments are at 899999 and primary candidates start at 900000 or later. Cached graph paths can start later. Repeated edges and alternative sibling histories follow the named primary.

The HOOK-037 model has no focal block. The same record contains an independent strict rejection under Mainnet rules. Static SIG refusals still have a real candidate and may lack a local transaction trace. The selector applies to the default campaign. Recheck its ordering assumptions when changing schedules, auxiliary placements or the journal schema. Expanded grid records have separate lookup rules.

In the Round 11 pair audit, signed vertices are also grouped by their observed cells. The auditor derives integer populations from the convex hulls with Pick's theorem, including the degenerate one-point and segment cases. It checks the five populations and unions of zero-credit bands against the table. This comparison does not exercise the unsampled interior.

To check the pair ledgers independently, run `python3 -B tests/semantic/receivers/pair_ledger.py --index target/pair-ledger.tsv target/receivers_r11_pairs/semantic_receivers.jsonl`. Supply all shard files instead of the last argument when using shards. For each observed opening and donor credit, this check selects the HVM trace by its actual read interval without consulting the cell label. It compares the local four gas components and terminal error to the strict outcome and recalculates the payer, miner and burned amount. The index gives the journal directory and one-based line number of each LINKY row. Counts in this index describe signed vertices only. Attempted gas includes rejected transactions and earlier work rolled back in the same block. Burn is the confirmed cost in zhu across accepted vertices. The counts exclude deployment blocks and do not represent one accumulating balance history.
