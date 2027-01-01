# Contract histories and execution evidence

From the fullnodetest package root, run both integration tests. The primary suite checks the frozen cases with revised CODE-014 and CODE-017 admission and corrected IR-015 error precedence. Each case writes its evidence before the enclosing test reports its failures. The second command has no dependency on the first.

```sh
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo test --locked -p fullnodetest --test semantic_contracts -j 3 -- --test-threads=7
cargo test --locked -p fullnodetest --test semantic_contract_examples -j 3
```

By default the output files are `target/semantic/results/semantic_contracts.jsonl` and `target/semantic/results/semantic_contract_examples.jsonl`. Use a separate `SEMANTIC_OUT` directory for filtered runs. A binary starts a new file on its first observation. Thread scheduling can reorder lines. Join by `id`, preserving leading zeroes.

## Coverage and identifiers

The primary binary executes 1,555 topic rows, 12,574 HVM table rows, 288 continuity histories and 40 D09 policy controls. The prefixes below refer to the literal IDs in the frozen TSVs. Every auxiliary row retains its own identifier even when a topic row cites it. Where `projection` is used, the two identifiers get independent signed executions. The notes record both directions of that relationship. Graph cases and interval cases have their own witness and endpoint loops.

| Module | Topic rows | Other frozen rows |
|---|---|---|
| resume | DBL 82, RDR 78 | double-reuse TALLY 106, resume-reads BACKR 69 |
| edits | HND 80, EDT 72 | owner-reuse HANDY 363, edit-sequence EDITX 308 |
| recall | RCL 84 | recall-meter RECALL 2,430 |
| evolution | EVO 72 | evolution-nodes EN 78, evolution-edges EVOLVE 624 |
| providers | PRV 100 | provider-switch PROVIDER 384 |
| quota | RQA 74 | quota-nodes QN 276, quota-edges QUOTA 1,932 |
| upgrades | UPR 73 | upgrade-nodes UN 96, upgrade-edges UPGRADE 768 |
| aliases | ALS 51 | aliases ALIAS 240 |
| capacity | MAP 72 | status-space MAPCELL 528 |
| reenter | RNT 88 | reentrance REENTER 420 |
| weave | FUS 80 | weave WEAVE 328 |
| claims | CLM 84 | claims CLAIM 3,120 |
| entry | ENT 66 | entry-stack ENTRY 168 |
| exits | XIT 66 | exits EXIT 336 |
| continuity | | review/continuity FLOWY 288 |
| code, calls, links | CODE 52, CALL 52, LNK 64 | |
| caps, numbers, environment, ir | CAP 55, NUM 32, ENV 42, IR 36 | |

The examples binary executes the 65 FIN rows in `catalog/finance.tsv` and L01 through L12 in `hvm/LIBRARY.md`. Both sets specify MODEL inputs. FIN compares the signed payment path to the stated cap or predicate. A sibling after a fault resubmits the first payment alone. A separately funded next-block transaction checks exact result width, value and applicable positive balance floors after acceptance. The library histories probe the surviving quote from an independent next block.

- TALLY and HANDY bind the specified local predecessor records and test both closed endpoints at gas byte 57. Those conditional snapshots do not demonstrate reach from every earlier booking. The primary cases execute their complete booking sequences. BACKR checks both endpoints at bytes 57, 58 and 99. RECALL checks both endpoints at the row's gas byte, once for a singleton. Interior integer points are outside this endpoint coverage.
- Each EDITX step is checked inside its complete ordered history with that step identified in the notes. The 308 steps span 144 histories. The same transaction can appear in several independently executed histories.
- EN, QN and UN replay node witnesses from the signed profile opening. Each edge starts from its own source snapshot. The 624, 1,932 and 768 edges include unsuccessful attempts. Published status, revision, code bytes, edition, gas and accounts are checked at the resulting head. The selected primary RQA and UPR cases additionally exercise their next or sibling choices.
- `env_mint.tsv` contains the encoded public diamond smelts 1 through 161 from the local strict 812542 replay. The source snapshot SHA-256 is `f1990fa963e104abec7f0af594d120ec7dd6d9e78dad21df1969d0619e0e6923`. The ENV fixture decodes, re-encodes and checks the sequence, and independently assigns its stated opening balances, holdings and inscriptions. Historical mint identities do not establish that these detached account positions appeared on the live chain.

## Evidence boundaries

`BLOCK` identifies the strict execution route. The original `reach` column still controls interpretation, including MODEL families. Mainnet parameters are bound to detached snapshots. Unless a row overrides the bindings, the payer, other signer, miner, auditor and setup miner use the fixed role labels in `Fixture::new`. Contract addresses follow each scenario's nonce order. The common fee is 10,000 zhu and the gas price is 500 zhu per unit. Each charged deploy or edit byte costs 5,000,000 zhu. Signed setup transactions, diagnostic drafts, control siblings and follow-up probes have separate accounting from the focal history. Some setups are reused across a profile and appear in the fixture code instead of each JSON line.

`run` checks the strict block result, the first failed transaction, cost buckets, rebate, signed transaction IDs, retained head, account deltas, receipt charges, contract burn events, contract statistics, discount state and HAC reconciliation. The common recorder saves the candidate, publication check, committed changes and receipts when available. The diagnostic replay uses the production frame executor and disposable state. The frame notes report activation order, code length, stopped PC, initial values, return and host sites. A site records chronological ordinal, PC, opcode and whether execution resumed. SPUT details give the attempted value then key, and SGET details give the observed return. Long values are abbreviated. Candidate bytes and executable fixture bindings supply the exact operands.

Checks of code selection rely on distinct values, cold charges, recorded calls, typed results and resulting state. Some internal candidate visits, transient cache entries and individual gas debits lack independent public events. A retained balance alone cannot establish a discarded write. The harness does not claim a complete event stream for every internal relation in `hvm/evidence.tsv`. The isolated ENV, structural and raw VM checks use their own assertions. The tests preserve conditional openings, including SAT balances in CALL-047 through CALL-052.

## Discriminating outcomes

- **RCL and RECALL.** In the stipulated D and E records the only parent U links L. L is outside the instance parent list. A signed deployment rejects that composition. Adding L would change the input and also introduce an upgradable parent. For 58 RCL cases and 1,548 RECALL intervals using D or E, `BLOCKED` records this reach limitation even though the signed focal transaction is checked against the conditional records. Each affected RCL line includes two rejected deployments with [U], two with [U,L] and the original editable L, then one signed deployment of all eight contracts using a locked L. The latter has the This or Self bridge directly at revision 0, preserves the 500 or 515 byte size, and leaves [K] as the local D/E library. The sixth block exercises the same signed focal transaction on that control. The seventh uses the original MODEL records. The control cannot demonstrate an in-place upgrade of L. The remaining 26 RCL cases and 882 intervals use signed L, K, U, A, B and C deployments without D or E.
- **CODE-052.** A disposable draft changes the ledger record and edition between Main calls while preserving the same transaction cache. The equal-revision, equal-size rollback is an explicit MODEL premise. The test checks the original warm result, a charged read after the digest change and an uncharged repeat at capacity.
- **IR-015.** The frozen rejection expects CodeNotWithEnd (205). The executable reports JumpOverflow (206) at PC 0. A complete-function exit targets the byte after the function. The graph construction in `hvm/codegen/src/exits.rs` rejects that destination before terminal-opcode validation. Sibling controls add END or remove the exit. The current test keeps the original transaction last and requires error 206 from origin 5 before any frame opens. The frozen assumption remains in the archived results.
- **IR-034 and IR-035.** Exact synthetic call-site budgets are applied in a disposable Main draft with the production executor and a separately tested RV64 kernel. These two cases do not publish signed focal blocks. **IR-036** keeps both OPEN alternatives and records `INCOMPLETE` pending the policy decision. A resource pad leaves 39 units plus 8 for the instructions between kernels. The strict signed transaction completes both invocations, with each kernel settling 19 units for the actual 16-byte output. Retaining the reservation of 20 for a declared 17-byte output would stop the second preflight. This observation does not resolve the normative choice.

## Three-kernel D09 alternatives

`ir::reservations::three_kernel_reservations` covers FORK-034 through FORK-073 in `review/alternatives.tsv`. Each MODEL record includes the deployment, the production signed candidate and a second signed candidate from the identical parent. Each call is also executed directly against its declared resource limit, with an admission control at the reservation and one unit below. Both capacities use 17 input bytes and 8 KiB of memory. Actual output is 16 bytes in 196 cycles. The limits of 16 and 17 output bytes require reservations of 19 and 20 resource units.

The second candidate inserts a one-unit resource burn after each successful call with a 17-byte cap. Each executed burn has its own 50-unit compute overhead. Subtract this overhead before comparing local kernel charges. This signed control implements the extra debit with separate instructions. It leaves the current RV64 engine unchanged and cannot settle the OPEN policy. With the 16 units of intervening wrapper work accounted for separately, eight cases change admission, 25 change only price and seven are identical controls. An aborted third kernel contributes zero cycles and zero local resource units.

See [the cash and live-read histories](HISTORIES.md) for the additional signed and arithmetic projections.

## Independent evidence check

Run `python3 tests/semantic/contracts/check_evidence.py` after both binaries finish. An optional first argument selects a different results directory. It verifies exact coverage against the frozen identifiers and replays every saved key delta against the opening rows. It separately joins the frozen decision column to the focal block, skipping graph witnesses and local EDITX steps. For RDR, HND, EDT, RNT, UPR, RQA, REENTER and FIN the final block is an independent probe or continuation. For TALLY, HANDY, BACKR and RECALL it checks all interval points. Explicit VM premises and OPEN alternatives stay outside the binary decision check. It recomputes both publication digests and checks unchanged rejected heads. It reports recorded semantic discrepancies separately. Its successful exit certifies evidence consistency only.
