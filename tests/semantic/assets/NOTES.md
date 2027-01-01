# Asset and storage verification

The frozen catalog has 1,260 primary predictions across these 20 topics. The tests pin the ordered contents of all 17 fields for each topic and keep rule, basis, reach, cost and continuation with each primary observation. The catalog assigns MAIN to 598, HIST to nine, MODEL to 652 and LOCAL to one. Scope is inherited even when the evidence includes a signed block and a durable readback. A passing Rust test can still carry INCOMPLETE observations.

Run from the fullnodetest directory.

```sh
cargo test --release --locked -p fullnodetest --test semantic_assets -j 3
python3 tests/semantic/assets/review.py
```

The default test profile executes all primary and auxiliary rows including both endpoints of every redemption interval. Use `--rows-only` with the journal checker for that profile. Release also executes each individual filler value. The checker reads `target/semantic/results/semantic_assets.jsonl` and writes `target/semantic/assets-review.tsv`. The TSV contains the original line digest, reach, prediction, status, publication counts and evidence digest. The checker accepts multiple journal paths for partitioned runs.

## Coverage and evidence

Every auxiliary row has its own ID, including rows selected again by a primary example.

| Primary topics | Additional table | IDs | Count |
|---|---|---|---:|
| ATM | hvm/atomic-nodes.tsv | AN | 47 |
| ATM | hvm/atomic-edges.tsv | ATOMIC | 376 |
| BUD | hvm/budget.tsv | PRICE | 384 |
| CLR | hvm/clearing.tsv | CLEAR | 864 |
| DUE | hvm/due.tsv | OWE | 720 |
| FRC | hvm/fractions.tsv | FRAC | 192 |
| GAT | catalog/gates.tsv | GATE | 729 |
| HLD | hvm/custody.tsv | HOLD | 100 |
| LSE | catalog/leases.tsv | RENT | 980 |
| NET | hvm/rounding.tsv | ROUND | 1,440 |
| RBT | hvm/rebates.tsv | CREDIT | 216 |
| RDM | hvm/redemption.tsv | REDEEM | 136 |
| RXP | hvm/rent-sequence.tsv | LEASEX | 338 |
| TTL | hvm/titles.tsv | TITLE | 960 |
| VST | hvm/vintage.tsv | VINT | 1,536 |

Together the tables add 9,018 observations. Each LEASEX observation executes the full prefix through its own step. A complete release run adds 128,121 signed redemption points, 7 profiles × 3 gas tiers × 6,101 integer values. Each point has the interval ID followed by a dot and four decimal digits. All counts exclude setup blocks, failed variants, diagnostic drafts and continuation probes.

Strict execution uses local mainnet rules and signed, encoded candidates on detached parents. The fixture commits each successful transition to a fresh SplitStorage branch and reopens it. A rejected candidate leaves the original head and keyspace unchanged. For DIA-008 and DIA-009 the strict execution product is staged, then rejected by the actual post-execution admission hook before publication. The positive sibling uses the same parent. The journal includes both candidate and follow-up outcomes. A rejection of the focal candidate can therefore appear beside an accepted control.

The per-transaction checks reconstruct ordinary fees, the legacy discount, u232 gas pricing, u238 escrow, refund, net burn, reward and aggregate miner credit from the supplied transactions and the measured gas counts. Independent row checks cover the specified work, rights, typed storage and counter changes. Meter and trace observations use a separate disposable execution. Synthetic heights select rules. These tests establish neither a connected public chain nor historical block production at the modeled heights. The storage adapter tests commit and reopen behavior in memory. It does not test machine crash durability.

## Missing or conditional evidence

| ID | Actual observation | Remaining premise |
|---|---|---|
| DIA-001 | A zero predecessor reaches the proof check and fails with the archived nonce. The genuine first birth bound to genesis passes at height 100 with a two-HAC opening balance. Number two rejects that fresh block ID as a predecessor and passes on a separate historical branch. | A first proof bound to zero and its matching successor remain unavailable. |
| DIA-002 | The 72-byte and 104-byte actions execute, with the required message boundary. The second proof fails against the first fresh block ID. | A second proof bound to the fresh 250000 block is missing. |
| DIA-003 | The full fee and reduced fee legs execute. The conditional third birth reaches 18 HAC cumulative burn. | Both later proofs require their historical predecessors. The first two archived recipients differ. |
| DIA-004 | The post-burn average and both gene windows execute. The second branch carries over the preceding balances and accumulated burn. | The original 40001 proof binds a different 40000 block ID. |
| DIA-006 | The two fixed inputs exercise block-only and block-plus-bid gene binding. Substituting the miner share changes the second gene. | The historical successor binds another predecessor and recipient. The specified consecutive births and subsequent transfer cannot be authenticated as one history. |
| DIA-010 | The exact eight-HAC bid passes. A real kind 6 payment signed by the historical recipient also passes in the mint block on a separate branch with eleven other names. Its fee is 48,000 zhu. Separately, the production singleton ownership transition from A(abz) to B(cz) is checked and B signs the next spend. | The historical recipient's signed kind 5 transaction paying one HAC is missing. The batch and the conditional state transition do not establish the requested full transaction pair. |
| DIA-019 | Distinct signed declarations reach the expected second-number failure. Two distinct signed bidders can each win alone with the one archived proof. | A second independently valid proof naming a different diamond and recipient for the same number is missing. |
| DIA-022 | A signed mint naming O reaches proof validation. Rebinding the available proof fails. Reward policy separately permits O. The production HACD credit operation clears the seeded list and balance, preserves the primary and increments the burn count once. | The archive has no O-bound birth. A full mint to O, including the kind 4 Burn receipt, remains unobserved. |
| INS-032 | The five-byte 65537 edit rejects with unchanged state. A four-byte 65535 sibling succeeds and the five-byte 65536 sibling rejects. A normal edit remains possible at H+1. | OPEN permits two interpretations. A whole-encoding limit rejects while a mantissa-only limit would charge 655.37 HAC and publish an edit. The policy choice remains unresolved. |

The primary observations above remain INCOMPLETE. No replacement input upgrades them to MATCH.

Other bounded observations have these limits.

- DIA-005 verifies the exact requested 40001 birth. The descriptive next average of nine uses a separate sibling with the archived prior birth after testing the mismatched predecessor.
- DIA-011 through DIA-017 and DIA-020 through DIA-021 test the named earliest failure. DIA-017 uses the specified signer as recipient and stops at TOP_ONLY before examining the proof. Splitting the actions with that exact reward signer would require another proof. The DIA setup explicitly permits an unreachable proof input. The separate authenticated two-transaction batch is recorded only under DIA-010.
- DIA-015 uses the frozen MODEL assumption of an earlier primary with the same name. The old owner can sign a transfer after the rejected candidate.
- DIA-032 introduces only the specified local read failure. The generic failed-block journal entry is accompanied by the fatal error classification. Restoring reads makes the same candidate reject for the unminted name.
- CHN-031 and CHN-032 begin with the stipulated synthetic SAT and attribution records. Other historical rounds are opened by signed transactions. The earlier miner differs from the focal miner.
- INS cases begin with normal synthetic diamond rights. Historical inscription entries are written by dated signed pushes. INS-016 includes a second empty diamond for its transfer probe. Opening balances include funds for the historical pushes.
- STORE-041 and STORE-042 use explicit model configurations. The changed schedule or free-byte allowance is isolated in a separate strict engine. Model wire bytes, parameter digest, receipts and commit/reopen evidence are retained in notes.
- Where a topic supplies compiled behavior or prior ownership as an assumption, fixtures may seed those parent entries. The prospective candidate is still strictly signed and executed. A VM observation of a later state is separate from local failure diagnostics.

## Archival provenance

The source is the local read-only archive under `outputs/consensus-exec-20261229/work/archive` through height 809922. The oldblocks exporter used snapshot mode and a private scratch directory. The action and sealed transaction bytes are in `proofs.tsv` and `transfer-632120.hex`. The previous and resulting smelts are from the corresponding verified legacy state dump. All eight added mint actions are decoded and round-tripped. The suite also uses `fullnode-tests/tests/fixtures/diamond_windows.tsv` for the earlier windows. No nonce is searched or generated.

| Archive height | Item | SHA-256 of the exported block |
|---:|---|---|
| 35135 | 1 NHMYYM | bda4270995b3753a94e9504a055dc2e701ac0aebf2d8320eab76429c6b45bc4a |
| 35145 | 2 HNUMMY | 2dc471993692697dcb6883d4b0b8583ed093db5d0673f3c0452571969efc310b |
| 232695 | 30002 XHEXHZ | e2a7f6bafa9fd7f61e11b09f14fcc707eadcd2b5afa8a15b27f447f5e9687c2e |
| 283835 | 40002 EWVNTK | 29bd128669465ea0c143ed0dc2f79969c355e6c9efbec012cc38471dd79da4df |
| 630500 | 107000 XNAVNN | 8139e17d8dac8b2b2447679e52d030d862115ef0a29d311b1f3f0f5ca16a940a |
| 630505 | 107001 VVSBUV | 22809907060e6daaedaa2917a3953d36957e30294a115eb199d8d4c59255969c |
| 632120 | VVSBUV batch | b97f02f006df785a7f91e2b313004565ac5bf4e8fa7608f032969191831f70f1 |
| 646300 | 110001 VMTSYV | 6d920f024d3dae292fa318543cfad316eb12f641cab00eb02602034ca126599b |
| 646305 | 110002 EUVZZI | 7accd15d05566776ab57b52d34a0798f9a2b197c1c0f4ba6e7481845bf7f0d9d |

## Diagnostic corrections

- ASSET-015 specifies sufficient funding with an ample gas budget. The first legal control used gas byte 99 with a one-HAC fee. Its escrow alone exceeded 646 HAC on a 100-HAC parent. Both branches now use byte 57 so that only topology changes.
- ATM records each initial deferred registration in its current transaction scope. A second successful write can retain the first registration. The trace check compares the surviving and discarded registration sequence with the frozen field.
- RDM bitmap and H-attempt credit are neighboring columns. The comparison uses the bitmap field, with both interval endpoints checked independently.
- RBT tracks live credits. SSTAT returns remaining blocks. The U8 probe converts 1,995 and 1,974 credits to 95 and 94 blocks respectively at 21 credits per block.
- STORE-008 requires L in the inheriting instance's parent list because P links L. STORE-027's patch resource increment is 26. Its two input buffer copies each add one resource unit outside that increment. The next live count rounds 2350/26 up to 91 blocks, confirmed by a signed SSTAT read.
- DUE's closed-claim probe reaches the one-zhu fallback after both asset transfers fail. The paid claim remains closed and no atoms move.
- MIX uses the stated validation clock 1900000000 for prefix trials and block timestamp 1899999998 for the focal block. The shared diagnostic clock predates these transaction timestamps. MIX-057 spends 2,340 gas on the first transaction. Missing consent stops the second at signature verification before its first paid cell, leaving the block unpublished.

These corrections concern harness construction and observations. They leave the frozen predictions and production code unchanged.

## Additional RXP funding observations

The cash checks reuse the 134-byte V deployment, original construction ages, storage probes and signed actions of the RXP suite. They assign the gas bytes by request letter even when the requests are permuted. Every candidate starts at the supplied opening. The opening tests measure the first failing transaction, the tentative successes lost in that block and the confirmed prefix separately. A prepayment failure must have zero paid work and zero VM frames. The tests reconcile retained IDs and heights, gas and rebate, payer and miner balances, actual physical records and the following height's load and credit projections. The agreement after a successful prefix is reconstructed from order, receipt generation and the original proposal vote. It has no extra ledger key.

The RXP portion of cash-10 contains 7 profiles × 6 orders × 4 cut patterns × 27 budget assignments. The 4,536 schedule records use R10.CASHX IDs and cover both endpoints of each of 12,106 inclusive intervals, for 24,212 signed probes. Each R10.BINDX record independently executes one of 72 primary cash bindings. The integer interior of each interval is covered by the cash inequalities in the separate projection calculation. The signed probes establish the endpoints only.

Use the following commands for the RXP partition. The common compact journal retains block identifiers, gas, publication results and diagnostics. Full wire bytes and encoded receipts are omitted on successful observations in this extension. A fresh test run builds and authenticates the transactions and checks the full receipts before compaction. The original assets checker handles the 20 primary topics and 15 projection tables independently of the extension.

```sh
SEMANTIC_OUT=target/assets-cash cargo test --release --locked -p fullnodetest --test semantic_assets -j 3 -- rent::cash_rxp
python3 -B tests/semantic/assets/review_cash.py target/assets-cash/semantic_assets.jsonl
```

The separate projection modules meter.py and early.py calculate the eight review tables without consulting their output columns. They use the nominal instruction programs and arithmetic, ordered evidence fields, and the product rows. A RECALC record describes a mathematical comparison. Signed execution evidence is kept under the corresponding product and primary IDs.

## Independent primary audit

Run the following from fullnodetest. The output folder must be new for each run because the journal appends observations. These commands omit the integer interior sweep and the separate layout and cash partitions.

```sh
out=target/assets-audited
SEMANTIC_OUT="$out" cargo test --release --locked -p fullnodetest --test semantic_assets -j 3 -- --skip cash_rxp --skip redemption_integer_domain --skip sample_atomic --skip signed_atomic --skip full_atomic --test-threads=3
python3 -B tests/semantic/assets/review.py --rows-only "$out/semantic_assets.jsonl" --output "$out/review.tsv"
python3 -B tests/semantic/assets/blind.py "$out/semantic_assets.jsonl" --output "$out/blind.tsv"
python3 -B tests/semantic/assets/controls.py "$out/semantic_assets.jsonl" --output "$out/controls.tsv"
```

The independent reader discards the Rust pass or failure designation, its block outcome labels, and all commentary except raw parameter-model evidence. It reads the request extent from the scenario inputs, identifies the first focal block, follows its attempted history, and derives acceptance from publication or refusal from an unchanged branch. It checks each header's height and transaction count. It reconstructs the before and after SHA-256 digests in sorted key order, applies each delta, and requires precisely one newly recorded height per accepted non-coinbase identity. It independently decodes gas, ordinary fees, credit, reward, escrow, refund and destruction from the encoded receipts and reconciles those quantities with the selected primary and auxiliary fields. The checked quantities column identifies the cross-checks for each row. Original wire authentication, control flow, typed ownership, eligibility clocks and contract values remain Rust assertions. The Python comparison does not rerun the VM or reinterpret every word in the 17 fields.

The resulting 1,260 rows comprise 734 full signed acceptances under the ordinary parameter table, 514 refusals, one local storage abort, two signed acceptances under explicit alternative parameters, eight incomplete histories or proofs, and one open rule. These counts refer to observations. The frozen MAIN, HIST, MODEL and LOCAL reach labels still govern what each result establishes.

The function `focal(identifier, row, result)` in focal.py returns a one-element list containing the zero-based last attempted focal index for 1,250 primary IDs. Setup, continuation and sibling controls do not enter that list. A rejection ends the request immediately. For DIA-032 the unchanged branch plus read fault 581 from origin 20 is the frozen ABORT. The eight incomplete DIA IDs and both custom STORE models return an empty list. For STORE-041 and STORE-042 use `model_blocks(result)[0]` for the signed focal block. The second STORE-041 model block is the refill check. Each model packet has its own parameter digest, opening, delta, wire image, gas, encoded receipts and publication result. The ordinary STORE-042 sequence also exercises the zero-free-byte rule.

## Paired anchors from review/controls.tsv

Indices refer to the corresponding primary ID in the current journal. The two columns in controls.tsv describe distinct inputs and can agree on the decision.

| Anchor | Left and right locations | Distinguishing check |
|---|---|---|
| ASSET-001 | 0 and 1 | Same signed issuance at 765431 and 765432. Record, 100 credited and 8 HAC burned only after activation. |
| ASSET-010 | 0 and 1 | F7 01 50 and F8 01 08 represent the same value. Only the second yields the record, 100 atoms and 8 HAC burn. |
| CHN-009 | 0 and 1 | Hold the 1@229 right bill fixed. Change the left bill from 2@248 to 1@248 and inspect the retained tiny right amount. |
| CHN-024 | 1 and 3 | At age 30000 compare the physical bill encodings, payouts and 60060010 versus 60060000 u238 interest. |
| DIA-011 | 0 and 1 | A valid number and proof fail at 900001, then pass at 900005. |
| DIA-016 | 0 and 3 | Raw type 3 gas byte 1 fails the mint type restriction. A fresh type 2 signature passes. Indices 1 and 2 bracket the 620253165 zhu escrow threshold for the 237-byte candidate. |
| INS-013 | 6 and 7 | Signed deletion at 5 shifts the old third entry. At H+200 the former index fails and the current one succeeds. Indices 8 and 9 check the new cooldown. |
| NET-002 | 0 and 1 | One or two separately signed reads of the same 3-zhu quote. Check returned values, 3 or 6 zhu received and the retained quote. |
| MIX-004 | 0 and 1 | Restore only the five-zhu leg. The first failure changes from coin to asset 1025 settlement. Both branches leave titles unchanged. The solvent control at 2 has both directed 3-SAT receipts. The failed candidates cannot publish those temporary movements. |
| MIX-011 | 0 and 1 | Remove both Y movements. Both end Y2,X3. Costs fall from 2376 to 2304. A further signed in-flight guard at 2 observes Y4 with supply 2. |
| MIX-015 | 0 and 1 | The original condition observes X2 before paying two. Omitting the extra credit gives the same positions with 2322 versus 2394 gas. |
| MIX-027 | 0 and 1 | Move issuance ahead of both bundles. First-cell lookup fails on the left, while the right publishes X6 to B, title c to A and an 8 HAC issue burn. |
| STORE-042 | model 0 and ordinary 1 | Identical candidate bytes and identical opening. Free allowances bill 0 and 64 bytes. Under zero allowances the first deployment fails before the update. Ordinary 2 and 3 bracket the 96000000 u238 minimum. |

## Additional evidence and limits

- FORK-013 through FORK-033 run the seven frozen D02 amounts in E, E T and T E order. Each packet has a new signature and signed setup. The test independently calculates the whole-encoding and magnitude-only caps, applicable owner, debit, burn and eligibility. Both models accept nine sequences covering the three one- or two-byte amounts. The other twelve observations reject under the running whole-encoding implementation. Magnitude-only acceptance there is a mathematical prediction. No alternative consensus engine implements that branch. INS-032 remains OPEN. The controls do not decide or approve the policy.
- For each ATM primary the named next edge now runs from the actual observed tip with a fresh identity. The test checks the secondary node, cash, assets, rights and fees. VST insolvency cases check the minimum top-up equation and try both claims after applying the correction when needed. The overpaid account cannot be debited by these calls. No hypothetical top-up is posted.
- GAT signed siblings cover the recovery gas byte, cash and floor boundaries, D readings and withheld consent. GAT-045 with one zhu less exhausts the reserve available for Z's payment. The fallback then runs out of gas. The frozen refusal holds. BUD executes the next 128-byte amendment at its price boundary, distinguishing a prior code veto. RDM compares retained and projected records at the subsequent height. This extra probe is outside the integer-interior lane. The 60 MIX rows include their continuation checks and sibling requests.
- The local read-only provenance check in provenance.py found 142,049 sealed births, no zero-address reward, no zero predecessor and one historical row per supplied number. Sixteen fixed actions matched the corresponding smelts. The derived diamond-1.hex is a copy of the genesis-bound first action. The nine exported block digests and exact payloads match the table above. Of 19 cached hexadecimal VVSBUV hits in the prior archive export, 15 were byte-aligned. None contained the kind-5 prefix and that name. The reusable packet at 632120 is a kind-6 batch. These observations apply to this archive only. A sealed historical state cannot supply a losing alternative proof or the historical recipient's signature on a different transaction. No nonce generation or historical replay is involved.

```sh
python3 -B tests/semantic/assets/provenance.py ../outputs/consensus-exec-20261229/work/verified-legacy.tsv --exported target/assets-diamond/blocks --matches target/assets-diamond/transfer_matches.tsv
```

## Archived sweep checks

The 10,299-row release run covers the primary suite, projection rows and D02. The two exhaustive partitions use the previously completed signed release captures. Neither partition was rerun for this audit. Their signed inputs are unchanged. The newer redemption continuation observations are confined to runs outside the integer lane. Each Zstandard stream was decompressed and compared byte-for-byte with its source, with separate compressed and uncompressed SHA-256 records under checks/assets.

The cash_rxp journal contains 4,536 schedules and 72 frozen case bindings. Its 24,284 probes comprise 15,140 reservation refusals, 5,587 execution refusals and 3,557 successful sequences. Each may span multiple blocks. The redemption journal contains 128,121 distinct signed points with 97,556 acceptances and 30,565 rejections. The separate audit assigns each exact point to a single one of 136 intervals. It selects the block at height 900000, reconstructs publication and identity changes, checks the four metered components and both retained physical slots, then reconciles the settlement gas and burned amount with the receipt. The reported rebate column counts only retained rebates. Diagnostic rebates from failed requests never reach chain settlement.

The audit scripts read the decoded journals sequentially. Run from fullnodetest with the archive folder as shown below.

```sh
archive=../outputs/consensus-semantics-verification
out=target/assets-audited
zstd -dc "$archive/journals/cash_rxp/semantic_assets.jsonl.zst" | python3 -B tests/semantic/assets/review_cash.py /dev/stdin --output "$out/cash_rxp-recheck.tsv"
zstd -dc "$archive/journals/redemption/semantic_assets.jsonl.zst" | python3 -B tests/semantic/assets/review_redemption.py /dev/stdin --output "$out/redemption-recheck.tsv"
```
