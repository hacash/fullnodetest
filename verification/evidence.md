# How to read and reproduce the evidence

The [acceptance criteria](../semantics/ACCEPTANCE.md) govern the interpretation. [The findings register](findings.md) keeps the actual outcomes, missing inputs and proposed decisions separate. All command examples use the `fullnodetest` package root. The [runner](../scripts/semantic-campaign.py) creates a new output directory. Call its capture directory `JOURNALS` and its derived tables directory `CHECKS` below.

## Identity and scope

The snapshot contains 356 frozen files. The [manifest](../tests/semantic/baseline.sha256) was compared with the reference archive before execution. The runner pins the manifest digest and checks exact membership and bytes at the start and end. [All 233 tables](tables.tsv) have a digest, size in rows and treatment. The 205,471 physical data rows include repeated views, inventories, formulas, review evidence and model tables. There are 5,212 unique primary cases. The topic copies and 4,447 additional catalog references must match their primary rows. The arithmetic audit reconstructs 142,521 projections in 49 tables and compares all fields and multiplicities.

[Source versions](sources.tsv) cover the 787 files in the reviewed profile. Two input files differ from Profile 04. The installed versions are recorded separately. The results apply to this checkout. This manifest cannot identify every transitive build input.

| Primary evidence class | Count | Interpretation |
| --- | ---: | --- |
| STRICT_EXECUTION | 4,841 | Candidate execution against a detached snapshot. |
| VALIDATED_HEADER | 269 | The case also goes through its header admission path. |
| ADMISSION | 25 | Static, layout, decoding or envelope evidence. A refused packet need not enter the VM. |
| SEEDED_ONLY | 58 | Forced D/E records in RCL. Signed deployment failed. |
| PROOF_CONTROL | 8 | Related proof controls. No exact focal block for the frozen premise. |
| VM_DRAFT | 3 | Local VM state or budget premise. |
| INJECTED | 3 | Deliberately selected model, accounting or restoration condition. |
| STORAGE_MODEL | 2 | Signed executions with the stated alternate storage parameters. |
| LOCAL_IO | 2 | A stopped local operation. The executor refusal is classified as ABORT. |
| HOST_MODEL | 1 | Different host availability and the ordinary signed counterpart. |

The primary evidence class is independent of rule authority, historical reach and additional controls. The actual decision distribution is 2,996 accepts, 2,206 refusals, two local aborts and eight unbound. It includes seeded and conditional observations. It does not describe a count of naturally reachable mainnet blocks.

## Locating an observation

The primary key is the edition digest, primary ID and fixture variant. All source references start at one. Within a JSON record, the first submitted block has ordinal zero. It follows the opening parent, which is block 0 under the catalog's parent-inclusive convention. A multi-branch record can contain setup and alternate siblings, so the list index alone cannot establish ancestry. Transaction zero is the reward. Action paths and indices start at zero.

- `results.tsv` records the primary JSONL line, SHA-256 including the final newline and the selected block or special record. `model0` identifies the first model packet. A dash is unavailable or inapplicable. A history with a rejected endpoint can have a committed prefix. The `actual` column refers to the selected decision.
- `assurance.tsv` stores the SHA-256 of the 17 frozen fields joined by tabs without the terminator, review line, qualifications, origin and scope checks, passive observations, balance probes and continuation references. `claims.tsv` summarizes the entire record.
- `topics.tsv` and `dimensions.tsv` group the same 5,212 observations. The `status` in a raw control packet refers to that control. Repeated and expanded records are counted separately in `categories.tsv`.
- `campaign.tsv` locates complete captures and records stream digests, raw counts and available binary metadata. Development captures use 19 pieces for the R11 pair sweep. This gives 118 physical streams for 100 logical jobs. Of those 118 streams, 85 have direct capture metadata and 33 were recorded separately and repacked. A dash is an absent stamp. The single-command campaign records fresh stamps for all 100 jobs.
- Use the generated `index.html` to search frozen expectations, diagnostic text, a topic or a block hash. The browser presents the focal packet and its measurements. It retains limitations, including different program images or seeded alternatives. Long state values show a digest. The complete bytes are in the compressed journal.

A regular file ending in `.jsonl.zst` contains newline-separated JSON compressed with Zstandard. The temporary uncompressed name can be a live FIFO. Only read completed captures. The following reads the four signed precedence controls in a completed edition run.

```sh
zstd -qdc target/edition-controls/journals/semantic_editions.jsonl.zst \
  | python3 -c 'import json,sys
for row in map(json.loads,sys.stdin):
    if row["id"] == "EDITION.IR-015":
        for i,b in enumerate(row["blocks"]):
            print(i,b["outcome"],b.get("error","-"),b["hash"])'
```

## Block and storage boundary

[Shared Rust fixtures](../tests/semantic/support.rs) construct the transaction list, sign, encode, decode and execute through the production engine. Intentional invalid packets are allowed to fail at their actual admission stage. [Publication](../tests/semantic/publication.rs) starts from a separate state image and checks committed head, state, indexes and receipts, or an unchanged parent after refusal. A test-only change of a detached parent height supplies a rule context. It does not issue intervening rewards or validate a continuous history from genesis.

[Envelope controls](../tests/semantic_envelopes.rs) cover 32 groups. Q repeats an ordinary candidate with receipt recording off. E uses the same signed transactions with a freshly validated header and synthetic predecessor. Already admitted headers and original historical headers do not receive a second E wrapper. The [reader](../tests/semantic/evidence/replay.py) matches exact packet ordering and decisions and checks state, diagnostics and gas. A new header changes a header-derived birth identity. The birth-specific check recomputes that consequence. Read [paired.tsv](paired.tsv) for counts and exceptions. The compact sweeps outside these groups retain their own original scope.

[Physical storage](../fullnode-tests/tests/semantic_redb.rs) executes from redb-backed parents. It obtains a temporary database member through the public storage factory and partitions it into isolated state, block and receipt namespaces for production SplitStorage. Each input mounts its recorded opening. Successful execution commits the batch. Refusal must preserve the opening. The test checks isolation of the old snapshot, seals the head with a storage flush, drops the last database handle, and reopens the device. It compares the complete key set and values, head hash, height, generation, transaction indexes, body and available receipts. In this run 64,350 candidates yielded 38,069 commits and 26,281 unchanged openings. The comparisons span 1,778,485 state rows and 38,066 stored receipts. Another 39 pre-execution stops are reported separately. These are per-packet durability checks on independent parents. They do not exercise a power failure or a live synchronization service.

The [head reader](../tests/semantic/evidence/durable.py) binds `JOURNALS/physical/heads.tsv.zst` to original stream, line, ID, ordinal, block hash and outcome. [Physical totals](physical.tsv) include setup, controls and continuations. The offline report shows 5,170 ordinary focal heads. The remaining 42 rows have other forms of evidence.

## Evidence at each boundary

The frozen [record schema](../semantics/catalog/records.tsv) and [HVM requirements](../semantics/hvm/evidence.tsv) describe logical records. The implementation normalizes several fields across files. The table maps those requirements to evidence and identifies observations that remain indirect.

| Logical record | Location in CHECKS or JOURNALS | How to interpret it |
| --- | --- | --- |
| Binding | Primary JSON, `results.tsv`, `*-scope.tsv`, source fixture | Read the exact opening, ordered wire bytes, height, funding adjustments, entry program and named actors. Domain assignment and reach remain separate. |
| Candidate | `witnesses/transactions.tsv.zst` | Slot, byte range, digest, signed body identity, principal, address table, supplied and required signers, actions, fee and budget. Includes unentered suffixes. |
| Decision | `results.tsv`, `exceptions.tsv`, `blocks`, domain reader | Distinguish admission, local fault, rejection and published block. The first reported cause must be reachable on this input. |
| Steps | `frames/{frames,sites,transactions}.tsv.zst`, passive notes | Frame code, inputs, returned values, PC, yield order, pre-call stack, handler result, resumption and termination. Host interactions do not give a log of every VM instruction. |
| Rights | `witnesses/balances.tsv.zst` and `witnesses/postings.tsv.zst` | Exact holdings and legs, local fee and escrow operations, miner entitlement, external flows, locked amounts and disposition. Use domain checks for named ownership, registry and channel records. |
| KV and restoration | `witnesses/{checkpoints,writes}.tsv.zst` and raw OBSERVED notes | Ordered reads, puts, deletes, old and new bytes, checkpoint stack and undo cause. Distinguish absent and present-empty. VM-private updates may disappear before reaching this layer. |
| Resources | `cost-terms.tsv`, `frames/transactions.tsv.zst`, typed diagnostics, receipts | Attempted and successful frame buckets, charge and refund, published totals, exact terms and explicit lower bounds. See [cost comparisons](../tests/semantic/evidence/COSTS.md). |
| Events | `witnesses/events.tsv.zst` and raw receipts | Enabled profile, sequence, action path, namespace, event code, version and payload. An omitted record cannot prove an instruction was skipped. |
| Continuation | `portfolio.tsv`, `*-next.tsv`, `revision.tsv`, paired histories | Source tip, alternate sibling, signed next transaction, changed getter image or direct state projection. Select by the original ID and recorded coordinates. |
| Assertions | `assurance.tsv`, `supplements.tsv`, domain tables and `logs` | Original predictions, typed comparisons, sensitivity controls, qualification and exact case. A local model cannot promote MAIN reach. |

### Rollback and conservation

The [passive overlay](../tests/semantic/observer.rs) delegates actual storage operations. The [observer reader](../tests/semantic/evidence/witnesses.py) reconstructs the transaction-local working state and each parent restoration. A write can be reverted inside a branch, surviving locally inside an unpublished block, or frozen at publication. A later write may supersede an earlier write on the same key. The ledger compares the **resulting** published image across all keys. Of the 79,405 checkpoints observed over the primary and supplemental records, 6,817 rolled back. The same passes captured 955,118 reads. The [posting reader](../tests/semantic/evidence/postings.py) checks each committed transaction checkpoint before the miner is credited, including prefixes of failed blocks.

HAC accounting uses whole atoms of 10⁻²⁴⁸ HAC and exact fractions. The [independent accounting reader](../tests/semantic/evidence/accounting.py) checks issuance, liquid and locked HAC and SAT, serial quantities, HACD titles and reverse indexes, channel counts, burn and rounding categories, transaction markers, edition digests and block storage allowances. Do not sum related counters twice. A serial black-hole counter is an operation count. Its presence alone cannot establish the precise names, quantities or ownership.


The posting check separates 64,699 surviving checkpoints including rewards, 7,889 commits inside an unpublished candidate and 6,817 restorations. It accounts for 845 discarded fee accruals and 342 transactions that did not start. A refusal burns no settled gas on the discarded candidate. A paid successful branch can still include metered work from an abandoned leg. See [the cost method](../tests/semantic/evidence/COSTS.md) and [per-case arithmetic](cost-terms.tsv). The latter has 18,312 equality comparisons and 3,252 lower bounds across 5,170 ordinary spans. Of those spans, 467 have only the zero posting check on their last failed candidate and 119 have only an ordinary bound fee beyond any refusal check. Read the domain assertions and measured work in addition to these numerical bounds.

The [attempted charge table](attempt-costs.tsv) adds another comparison on 124 of those cases, including all 32 integer and financial operation scenarios. It checks the selector charge, height-dependent meter, mixed-asset attempt sum or numerical operation subtotal separately from the amount posted. Of the 124, 67 are refusals and one is a local abort. The [calculation notes](../tests/semantic/evidence/COSTS.md) describe the 252 negative controls, the fault injection boundary and the per-instruction arithmetic evidence.

### HVM, dispatch and rollback

The [passive frame observer](../tests/semantic_frames.rs) runs signed transactions through the executor with a recording delegate. The [frame reader](../tests/semantic/evidence/frames.py) checks the exact candidate and outcome, typed operands, frame stack, host requests and terminal route. It observes calls at the host boundary. It cannot count arbitrary internal instructions. Main observations span 35,005 blocks, 27 admission records and 79,237 transaction attempts. There were 142,424 prepared frames, 318,893 yields, 311,495 resumptions, 7,398 interruptions and 60,662 handler entries. Separately measured C/R/S vectors match 5,294 observed transactions across 1,548 contract and 2,050 receiver histories.

| Reader | Evidence and limit |
| --- | --- |
| [Contract traces](../tests/semantic/evidence/CONTRACT_TRACES.md) and [program selection](../tests/semantic/evidence/DISPATCH_TRACE.md) | 1,555 primaries, 8,858 prepared programs and 15,967 sites in the selected transactions. The reader resolves the image visible at each call. Of 697 comparisons with an earlier edition, 271 distinguish availability, program or argument handling. The remaining 426 are compatible with both images. |
| [Hooks, locks and P2SH](../tests/semantic/evidence/HOOK_TIMELINE.md) | 363 HOOK, CBK, LCK, RLY and SIG cases, 395 attempts, 3,410 frames and 6,281 sites. Follow the transfer, proof, authorization, receiving hook, deferred callbacks and unwind. Identical bodies require separate controls. |
| [Intent, ordering and grants](../tests/semantic/evidence/INTENT_TRACE.md) | 230 INT, ORD and GRT primaries with 194 accepts and 36 refusals. The reader also checks 8,028 distinct graph transitions across 8,563 edge executions. Repeated attempts retain their source history. |
| [Receiver cases](../tests/semantic/evidence/RECEIVER_CASES.md) and [links](../tests/semantic/evidence/LINKS.md) | Check the domain outcomes against the candidate, typed arguments, failure site, overlay writes and retained state. A denied inner operation must have evidence of how far execution reached. |
| [Access fixtures](../tests/semantic_access.rs) and [inventory](../tests/semantic/evidence/inventory.py) | 5,500 configurations include 880 host permissions with 508 handler entries and 372 stops before dispatch. The 418 call-site controls separate 272 successful entries and 146 other paths, including lookup and refusal. Some action pairs require an additional channel signer. The byte inventory is supplemented below. |

### Signed assertions and their counterexamples

The [portfolio planner](../tests/semantic/evidence/portfolio.py) reconstructs quantities from the opening and surviving economic movements. The [reader](../tests/semantic/evidence/portfolio_check.py) checks 51,341 account positions and 155,867 quantities across all 5,212 IDs, with native amount encodings for 106 sub-zhu quantities. The anchors comprise 5,194 focal records, 17 associated signed controls and one healthy control. The candidate carries a signed assertion and its sibling changes an expected value. All 5,220 valid assertions succeeded and all 5,220 altered siblings stopped with `ThrowAbort`. A control anchor cannot stand in for a missing historical proof. This forecast is independent of the closing balance reader, although it relies on accepted economic movements. It alone cannot validate their business semantics.

| Exercise | Accepted evidence |
| --- | --- |
| [HVM predicates](../tests/semantic/evidence/HVM_PROBES.md) | 1,552 records and 7,564 blocks. Check 4,277 predicates, a corresponding false value for each, 1,641 type controls and 94 dispatch controls. |
| [Revision visibility](../tests/semantic/evidence/REVISION.md) | 1,412 primaries, 1,589 groups, 8,540 signed blocks. Compare 818 accepted edits, 67 deployments and 704 denials. Of 1,857 read cells, 321 were changed by edits. |
| [Numeric follow-ups](../tests/semantic/evidence/REVISION_NUMERIC.md) | 32 groups, 161 candidates, 517 reads, 120 payment writes and 116 surviving cells. |
| [Receiver continuations](../tests/semantic/evidence/RECEIVERS_NEXT.md) | 195 histories and 1,832 blocks. There are 743 signed clauses and 743 altered literals. Read the scope of the 171 view variants and the setup and focal adjustments separately. |
| [Ledger and asset continuations](../tests/semantic/evidence/NEXT.md) | 140 ledger histories add 170 blocks. Another 117 asset histories add 290. A sibling, a direct child and a new opening answer different questions. |
| [Reconstructed origins](../tests/semantic/evidence/CONTRACTS_SCOPE.md) · [assets](../tests/semantic/evidence/ASSETS_SCOPE.md) · [receivers](../tests/semantic/evidence/RECEIVERS_SCOPE.md) | 135 contract records with 179 blocks, 683 asset records with 1,174 blocks, 811 receiver records with 2,981 blocks. The readers distinguish byte-preserving re-executions, funding changes, earlier setups, inferred routes and getter variants. |

The [identity controls](controls.tsv) run separately. They depend on completed ordinary captures. All 493 control records passed, with 719 accepted and 1,776 refused candidate blocks. Each of these 2,495 attempts also passed both envelope rechecks.

- [Upgrade and method selection](../tests/semantic/evidence/IDENTITY.md) distinguishes 35 equal approval bodies and 55 call sites using 86 alternate histories. The 24 published approval markers also have signed positive and false reads.
- [Cleanup and reentry](../tests/semantic/evidence/CLEANUP_IDENTITY.md) preserves eight exact original histories, then uses adjusted budgets and signed position checks. It distinguishes all 1,133 reached cleanup positions and checks 2,032 ordered owner and kind positions. Different checks can share a block sequence.
- [Byte-level execution](../tests/semantic/evidence/OPCODE_IDENTITY.md) covers 179 runtime opcodes, 11 IR encodings and 66 unassigned bytes. It checks valid control programs, lowering, effects, rejection and reached instruction boundaries. The byte inventory alone cannot quantify over every operand and subcode.


### Supplementary finite domains

The [table index](tables.tsv) distinguishes the 49 recalculated tables, the named finite domains, repeated cases and explanatory material. Recalculation of a graph or a cost interval and executing its signed examples are separate checks. The following counts overlap the [capture inventory](campaign.tsv).

| Domain | Evidence |
| --- | --- |
| [Stability](../tests/semantic/evidence/stability.py) and [joined blocks](../tests/semantic/evidence/joined.py) | Eight graphs and 30 profiles. All 13,340 edge outcomes and 1,059 business states have one projected result across 711 routes and 253,012 adjacent pairs. Replay of the same signed pairs inside a single block gave 224,330 commits, 17,956 first-leg refusals and 10,726 second-leg refusals. A failed second leg publishes no first-leg state. |
| [Block boundaries and widths](../tests/semantic/evidence/layouts.py) | L8 includes 143,792 histories at four cuts with 903,960 block attempts. W8 has 589,696 schedules and 1,171,069 attempts. The order, grouping, selected stop and publication of each leg matter. |
| [Funding](../tests/semantic/evidence/funding.py) | 246,116 shared funding rows across contract and receiver projections, 565,484 block attempts. Evaluate joint opening balances, first attempted failure and the retained prefix. |
| [Contract histories](../tests/semantic/contracts/HISTORIES.md) | 5,004 rows with 60,836 opening trials and 82,668 block attempts. |
| [Recall](../tests/semantic/evidence/recall.py) | Of 640,605 R9 points, 219,636 match and 420,969 retain a construction block, with 1,061,574 attempts. Forced records are diagnostic even where all conditional predictions agree. |
| [Receiver grids](../tests/semantic/receivers/README.md) | The two dense grids have 1,239 groups and 933,591 observations. R11 checks 20,736 pairs, 366,837 partitions and 1,450,433 vertices. The [pair ledger](../tests/semantic/receivers/pair_ledger.py) retains opening, attempted gas and published charges. |
| [Redemption](../tests/semantic/assets/review_redemption.py) | 128,121 distinct points across 136 intervals with 21 gas and profile combinations. The boundary includes 97,556 accepted and 30,565 rejected cases. |
| [Payments](../tests/semantic/evidence/payments.py) | PAY-048 and PAY-049 have 171,700 and 166,650 observations. PAY-050 has 101,978 distinct signed samples in the partitioned run and 101,980 with smoke checks. The [model](../tests/semantic/evidence/satoshi_model.py) gives a separate conditional arithmetic result. |
| [Challenge tables](../tests/semantic/evidence/REVIEW.md) and [contrast controls](../tests/semantic/evidence/CONTROLS.md) | 1,236 review rows. For 52 two-sided comparisons, inspect both sides and the 46 additional evidence items. Component evidence may leave a combined premise unobserved. The separate historical and policy controls are described in [the register](findings.md). |


### Refused candidates and independent histories

[The refusal reader](../tests/semantic/evidence/REFUSALS.md) binds [2,208 refusal and interruption records](refusals.tsv) to the stop, unattempted suffix, typed return and propagation of the last unhandled error. A VM error caught before successful completion needs the per-frame and rollback evidence above.

The seven [signed control targets](controls.tsv) include the three identity groups and the four groups below. Together they provide 564 histories, 880 accepted blocks and 1,904 refused blocks. Every one of the 2,784 candidates has a Q and an E check, including two header-dependent births. The VM capture covers 3,081 transaction attempts, 3,077 repriced attempts, 119,713 frames and 385,359 yields. These groups depend on the original signed inputs or published states. They keep alternate inputs separate from the primary claims.

| Additional target | What is tested |
| --- | --- |
| [HVM histories](../tests/semantic/evidence/HVM_HISTORY.md) | 23 histories, 78 candidates. Isolate omitted, present and missing signatures across related contract revisions. Exercise the four IR list and depth controls with fixed budgets. Compare full transaction bytes where an identity alone cannot distinguish signatures. |
| [Ledger history](../tests/semantic/evidence/LEDGER_HISTORY.md) | 24 histories, 135 candidates. Exercise four query discriminators and three combined ledgers with signed continuations. Separate a real mint, a later transfer and an independently placed title for which the signer is available. |
| [Cross-ledger history](../tests/semantic/evidence/CROSS_HISTORY.md) | Sixteen histories, 50 candidates. Bind every X and Y example to ordered work, payer identities and signed reads. Seven focal attempts succeed and nine refuse. Historical setups retain their model qualification. |
| [Canonical readbacks](../tests/semantic/evidence/READBACK_HISTORY.md) | Eight histories, 26 candidates. Exercise signed getters or transfer assertions, alternate views when necessary, expiration and recovery boundaries and 17 serialized requests through production handlers mounted on the measured snapshot. This covers response semantics without socket transport. |

Two further readers return to the first captures. [Ledger cross-checks](../tests/semantic/evidence/LEDGER_CROSSCHECK.md) cover 337 decisions, 1,396 ordinary transaction attempts and five changes to the evidence that must fail. [Asset and storage cross-checks](../tests/semantic/evidence/ASSET_CROSSCHECK.md) cover all 74 ASSET and STORE rows and six sensitivity checks. No supplementary success replaces an original refusal, resolves a policy or proves reachability of an artificial opening.

### Per-case files and final state

The [case file reader](../tests/semantic/evidence/case_files.py) resolves 24,592 references in `checks/case-files.tsv`. Each of 5,212 IDs has its own primary packet history, observations of attempted state changes, frame observations and signed portfolio probes. The other references cover two opening images for payment samples, 1,552 HVM probes, 1,589 revision histories, 32 numeric histories, 452 direct follow-ups, 32 special control histories and 85 links to 73 policy experiments. Two primaries share D01. File links are not additional tests. Run [the extractor](../scripts/semantic-case.py) as shown in [the guide](README.md) to read exact JSON lines along with the prediction and scope.

The [published states](state-effects.tsv) come from the [focal reconstruction](../tests/semantic/evidence/focal_state.py). The compressed `checks/focal-state.tsv.zst` keeps raw key and value bytes, the submitted operation and a presence bit for each side. The reader recomputes the two state digests from length-prefixed keys and values in sorted byte order. Each published delta must use a distinct key and match its opening preimage. It rejects a changed opening or closing digest for each image, giving 10,394 negative checks.

Of 5,197 images, 5,170 are executable focal packets checked on the reopened database. Another 25 were refused at admission and two used a selected storage model. For 15 records there is no focal packet. These comprise eight unbound mint premises and seven separate model, local or alternate controls. The extractor labels a model packet explicitly. For PAY-048 and PAY-049 it binds a sampled compact record to its full opening by parent, height, hash, outcome and both published-state digests.

| Published operation | Positions | Cases |
| --- | ---: | ---: |
| Created key | 13,309 | 2,994 |
| Replaced value | 13,978 | 2,993 |
| Removed key | 201 | 199 |
| Explicit PUT with equal bytes | 2,317 | 2,276 |
| Explicit DELETE with no key on either side | 6,046 | 2,994 |
| Retained key without a published operation | 100,409 | 5,197 |

These are positions across independent cases. The 116,905 opening rows plus creations less removals give 130,013 closing rows. Keys that were discarded before publication may still occur in the attempted write trace. State equality alone cannot distinguish those paths.


### Linking the same case across execution paths

[The path index](path-checks.tsv) preserves a row for each of the 5,212 primary IDs. The [reader](../tests/semantic/evidence/path_checks.py) joins the exact contributing journal and block ordinal before inspecting any verdict. PAY-048 and PAY-049 use the full opening from the signed binding for the same sweep point. There are 5,170 ordinary candidate records and 42 other evidence forms. The latter have a dash in the header column and must be read in their own scope.

| Header path | Cases | What was compared |
| --- | ---: | --- |
| ORIGINAL | 269 | The original accepted header context was retained for the receipt-free pass. Its business operations may still be refused. |
| REWRAPPED | 4,899 | With the original signed transactions inside a newly checked header, the decision, error if any, application state and gas vector agree. |
| BIRTH_RECOMPUTED | 2 | DIA-005 and DIA-007 retain the supplied mint action. The changed header requires the birth projection below. |

Every ordinary record has the original block hash, parent and state digests, the journal and row of the receipt-free pass, the row of any freshly admitted header, and the row of the reopened redb head. The reference to `physical/heads.tsv.zst` counts the header as line one. JSONL references start at the first record. Every receipt-free pass preserves the original hash, decision and closing state. The 2,992 published candidates have a stored receipt set and generation two. The other 2,178 keep generation one and the original parent, including both local aborts. The index includes 58 seeded executions. Rechecking a seed does not make the original deployment possible.

The local snapshot identifier depends on its history. All 5,170 receipt-free runs mount the same contents on a new local parent. They share the signed block and application opening with the original run while using a different local snapshot ID. For each accepted packet the reader encodes the complete ordered delta, including equal writes and tombstones. For each path it then derives the child from that path's own parent snapshot ID, block hash and encoded delta, following the [version formula](../../kit/engine/src/state/version/mod.rs) and [delta encoding](../../kit/engine/src/state/delta.rs). A rejected candidate has no child. The reopened original head must retain the correct generation, hash, snapshot, row count and receipt availability.

The two header-dependent births use fixed proof outputs checked against the [historical 40,001 record](../fullnode-tests/tests/fixtures/diamond_windows.tsv) and the [107,000 record](../tests/semantic/assets/proofs.tsv). These are reproducible with the native X16RS routine on the SHA3-256 digest of bytes 11 through 103 of the respective supplied mint actions, with five and fourteen rounds. No nonce or payout is changed. The historical and ordinary genes must both verify before deriving a third gene from the new header. Only the latter diamond also includes the gross fee bytes in the gene calculation. The reader replaces the header and gene in both the latest smelt and its named copy, leaves every other byte as projected, and requires the full state digest and version step to match. Applying the original delta to the new header must fail in these two cases.

The path reader detected 18,235 altered references or payloads. These include 5,170 generation changes, 5,170 receipt-free block hash changes, 4,901 header substitutions, 2,992 changed deltas and the two stale birth projections. Run it from `fullnodetest` after the core checks.

```sh
python3 -B tests/semantic/evidence/path_checks.py JOURNALS CHECKS target/path-checks.tsv
```


### Reopening all full-image ordinary inputs

The [additional redb runner](../scripts/semantic-heads.py) selects the remaining candidates by source and recorded ordinal. The [reader](../tests/semantic/evidence/additional_heads.py) checks every resulting record against its originating history in partition order. The 38 [streams](additional-heads.tsv) use 61 [partitions](additional-parts.tsv). Each stream has a digest of the ordered reopened results. The parts include the original journal, executable and result digests. The original physical group and these partitions are disjoint within the first schedule.

| First schedule | Candidates | Committed | Parent retained | Rows after reopening | Receipt sets |
| --- | ---: | ---: | ---: | ---: | ---: |
| Core run on disk | 64,350 | 38,069 | 26,281 | 1,778,485 | 38,066 |
| Additional redb on a memory-backed filesystem | 1,709,842 | 1,148,728 | 561,114 | 49,305,476 | 1,148,728 |
| **Combined** | **1,774,192** | **1,186,797** | **587,395** | **51,083,961** | **1,186,794** |

There are 1,771,459 recorded core openings. Removing the 41 admission stops and 10 special model packets leaves 1,771,408 ordinary full-image candidates. Add the 2,784 ordinary signed control candidates. Rows count repeated keys each time a device is reopened. The three commits without a stored receipt set are the explicit [receipt-free siblings](../tests/semantic/ledger/pay.rs) at ordinal 1 for PAY-042, PAY-043 and PAY-044. All heads, generation counters, persisted keys, values and receipt presence matched their source expectations. Compact sweeps without a full opening, observer passes and receipt-free replays have their own checks. None is silently counted as another database reopen.

The additional run used disposable redb files under `/dev/shm` to avoid repeatedly writing database pages to the primary disk. These checks use real database commit, flush, close and reopen calls. They do not test a power loss, storage hardware failure, or persistence across a system restart. The raw records remain in `additional-heads/streams`, with the output of `--audit` reproducible on an ordinary filesystem.

The [auxiliary campaign](auxiliary.md) adds an observer and independent settlement check on the original non-catalog inputs, plus 267,686 new signed assertion attempts. Its [storage results](guard-heads.tsv) bring the subtotal to 2,041,878 reopens. The [reentry checks](reentry.tsv) add 420 correct and 840 deliberately false signed quota assertions. Together the runs outside the second schedule account for **2,043,138 reopens and 64,899,173 state rows**. The [second schedule](reproduction.md) repeats the 64,350 core checks separately.

