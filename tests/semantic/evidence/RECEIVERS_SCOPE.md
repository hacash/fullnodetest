# Scope of the receiver histories

Run the original campaign separately from the ten `signed_origin_` tests. The full follow-up stream is required. A one-record smoke test does not supply it. Use separate output directories because each test process replaces its own journal.

~~~sh
cd fullnodetest
J=../outputs/consensus-semantics-verification/journals
SEMANTIC_OUT="$J/origin" cargo test --release --locked -p fullnodetest --test semantic_receivers -- signed_origin_
python3 -B tests/semantic/evidence/receivers_scope.py "$J" target/receivers-scope.tsv
~~~

The reader requires Python 3.10 or newer with assertions enabled. It reads `semantic_receivers`, `semantic_receivers_next`, `semantic_witnesses` and `origin/semantic_receivers` as JSONL or JSONL compressed with Zstandard. If both forms of a file exist, the compressed file takes precedence. Use a fresh origin directory for a new run. The primary journal, follow-up stream and passive ledger observations must belong to the same campaign.

The output covers all 2,060 frozen IDs in catalog order. It complements [case checks](RECEIVER_CASES.md) and [signed continuations](RECEIVERS_NEXT.md). Each scope flag qualifies an observation. Multiple flags can apply to one row. A value of `bound` indicates no additional qualification identified here. All observations retain the original reach, basis, version, programs and conditional opening. A signed construction on a detached Mainnet snapshot does not establish policy approval, historical occurrence, a chain from genesis or coverage of an unsampled parameter.

## Which opening was used

The reader starts at the first selected business block. For 317 cases a prior signed path is needed to reach the graph or drain source. Each step must have the correct block hash, accepted height, child identifier and post-state digest. The checker follows these predecessors back to H = 900000 and then verifies the origin of the opening. Duplicate observations of one setup must agree on the full published state. It prefers the current case when several contain the identical deployment.

| Origin | Cases | Evidence |
| --- | ---: | --- |
| recorded-setup | 904 | The primary journal already contains the matching accepted setup at H−1. Its record may be shared by many IDs. |
| shared-deployment | 514 | The original suite built these roots outside the per-case recorder. Eighteen new records capture the same signed constructors and initial operations for LIF, HFL, ORD, GRT, PEN and TRI. |
| deployment-replay | 577 | The original detached opening supplied its code directly. Each additional record deploys that exact image and pays the opening allocations by signed transfers, then replays the full primary schedule up to the first refusal. |
| title-fixture | 65 | OBS and HOOK-021 require no deployed contract. They use supplied title records. |

For the first two groups the setup parent has no program, status, serial, SAT or diamond holdings. The accepted setup establishes the code and editions, any initial writes and any issued assets. The script checks image bytes in the candidate, recomputes the edition digest and checks each deterministic contract address. The `supplied_zhu` column lists HAC balances assigned directly **after** the setup and before H, as address and final quantity in zhu. All such openings replace the fee payer's balance. HFL also assigns the wage source, SIG assigns V and INT funds the other five roles. This is a funding boundary. The `prefunded` flag highlights the 46 INT cases with three supplied contract balances of 100 HAC each. No signed credit to those contracts is inferred from their deployment.

For the 577 replayed openings the setup signer and donor have supplied funds before H−1. Signed transactions deploy the contract, move the unused 1 HAC reserve back to the donor and grant any required opening balances. No balances are patched after this deployment. The script compares the original and new block bytes apart from the previous block hash. It compares gas, receipt payloads after the block hash, strict outcomes, error records and every preimage and closing row of the business state. The only allowed differences concern the setup author, donor, setup transaction markers, cumulative accounting, reconciliation and storage budget. This establishes another signed construction of the same business result. The original and the deployed histories do not have identical headers or identical complete parent states.

## Asset evidence

* All 84 DMC and five HOOK openings containing issued assets trace to accepted setup transactions. The verifier checks serial metadata, supply, holdings, issuer presence and the absence of those serials before issue. HOOK-007 includes both 1025 and 1026. SET issues inside its business schedule.
* The 64 OBS cases and HOOK-005, HOOK-006, HOOK-015 and HOOK-021 use supplied historical inventory. The checker binds the stored names, serials, recorded birth heights, current owners, ordered reverse indexes, title counts and OBS inscription bytes. Mint proofs, acquisition history and inscription history remain outside these tests. HOOK-004 and HOOK-014 use supplied endowments of 70,000 and 9 SAT respectively.
* Metered refusal in the earlier strict HOOK-037 control establishes ActDisabled. The hypothetical host policy needed for OutOfCallDepth remains a separate model.

## Additional signed continuations

The 811 origin records contain 2,981 candidate submissions. The counts include setups, replays and deliberately failing controls. None add new frozen predictions. Each of the following 216 records uses the exact original focal history, including its raw block bytes and opening, before testing new branches.

* All 60 LIF predictions have additional operations on a surviving tip or an independent sibling from the original root. The 67 branches exercise alternative itineraries, edits, duplicate registrations, failures after revision changes, strict reads and payments to C or F. LIF-028 checks the reader both after the retained H block and after T inside H. LIF-060 checks U6 and Ycap with and without X. The reader checks the submitted request groups, chain linkage, refusal classes, surviving sales, script funds, receipt value or absence, and C/F payments. The Rust tests also compare every retained edition.
* The 72 BND cases read five typed keys on each of the original contracts. Each true assertion has ten independent siblings, one with each predicate inverted. No getter is added. The 84 MND cases use the two YZ-signed beneficiary views on the original contract. Each true assertion has two siblings that change a single expected tag. The script rebuilds the complete unsigned guard body, verifies its placement and checks success or refusal on the same tip. These probes add 888 negative controls. No guard's effects are included in another guard or in the primary balances.
* The 195 earlier RNEXT records remain independent. A `getter` flag identifies 171 histories where supplemental private reads require a separate deployment with a getter. A `transient` flag identifies observations repeated in a fresh transaction with new temporary state. `alternate-setup` denotes a control on its own signed deployment. `alternate-opening` denotes a requested comparison that varies the opening balance or receiver program. Such a comparison cannot establish a same-parent effect in isolation.

## Dispatch and failure boundaries

The reader derives the planned counts from the frozen transaction and cut syntax, including the failed block's entire suffix. Every submitted block has the planned transaction count. The ledger witness independently checks each raw transaction boundary, byte range, action membership, parent hash, inclusion ID, read, savepoint and surviving write set. A failed regular transaction still opens an outer checkpoint. Its refusal may precede the VM. This comparison establishes the complete submitted transaction envelope. It does not inventory every unentered nested instruction.

* The `unreached` flag covers 66 final refusals with a total of 79 unentered regular transactions later in the submitted block. These entries have no execution verdict. The `later-blocks` flag covers 40 histories that end before the last scheduled block. Neither situation demonstrates a refusal by a later operation.
* The `static` flag identifies SIG-001 through SIG-010. Each reaches the first regular checkpoint and is refused at static admission, without VM metering. The `topology` flag indicates four cases in which a signed tree is ineligible before business execution.
* Charges and effects of discarded work remain distinct from publication. Across the selected primary blocks the passive overlay records 33,828 frozen, 4,432 reverted and 3,685 unpublished write or delete operations. This includes protocol bookkeeping.

## Index fields

Each result begins with `id`, `scope` and `reason`. `status` is the original packet status. `decision` is the frozen prediction and `actual` is the observed strict block result. HOOK-037 points to the strict control. Its model claim needs separate evidence.

* `line`, `setup_line`, `additional_line` and `witness_line` are one-based. Source and witness SHA-256 values include the line's final newline. The focal, positions and setup offsets are zero-based. The last selected position is the final attempted business block.
* `setup_id` beginning with ORIGIN refers to the supplemental stream. Other setup IDs refer to the original stream. A dash means the opening requires no signed deployment. `prior` lists earlier evidence as packet ID and zero-based block position. `contracts`, `issued`, `diamonds` and `sat` describe holdings and code at the first business height.
* `planned`, `submitted`, `attempted` and `metered` use slash-separated regular transaction counts in block order. Coinbase is excluded. `unentered` refers only to the failed block's submitted tail. `frozen`, `reverted` and `unpublished` count overlay operations across all selected business blocks, excluding setups and additional branches.
* `additional_id` and `additional_checks` identify the supplemental LIF operations, BND guard and named independent comparison, or MND guard. In LIF results the three numbers are sales in A and B and A's projected receipt, with zero used for absence. The accompanying typed state check distinguishes missing keys. C and F identify the two possible payees.

