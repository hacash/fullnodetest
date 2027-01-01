# Comparing two capture schedules

[The primary findings](findings.md) concern the current execution engine. A second schedule asks whether fresh processes, changed test concurrency and different file partitions change the result for a given input. Both schedules must use the same frozen digest. The comparison does not exercise a legacy binary.

## Observed comparison

**All 5,212 primary history digests and every corresponding opening and closing digest agree.** Both runs preserve the [IR-015 precedence discrepancy and all 71 qualifications](exceptions.tsv). There are 5,157 changes of physical line position in the [primary crosswalk](repeat-primary.tsv). No primary endpoint changed.

| Core inventory | [First](categories.tsv) | [Second](repeat-categories.tsv) |
| --- | ---: | ---: |
| Physical journals | 118 | 118 |
| Journal records | 5,967,515 | 5,967,677 |
| Recorded block attempts including rechecks | 11,266,898 | 11,267,141 |
| Accepted | 7,650,471 | 7,650,531 |
| Refused or stopped | 3,616,427 | 3,616,610 |
| Admission stops within the total | 41 | 41 |
| Model packets within the total | 10 | 10 |
| Receipt and header rechecks within the total | 3,251,985 | 3,252,147 |

The 243 additional attempts comprise 81 lock siblings and 162 rechecks. Of the [5,967,677 second-schedule records](repeat.tsv), 5,958,896 matched the original bytes. This leaves [8,781 records for review](residuals.tsv). They comprise 541 lock label updates, 81 expanded histories, 162 rechecks, 5,153 relocated portfolio references and 2,844 changes to the order of distinct-key writes. The 59 other portfolio anchors have the same source position. The anchor and primary counts differ because some probes refer to controls. The [separate controls](repeat-controls.tsv) matched on all 6,696 records across 21 jobs. These comparisons count histories by ID, so a different order of independent histories in a file is immaterial.

The [write comparison](write-order.tsv) isolated 13,004 segments of at most 12 operations each, covering 33,341 operations including 122 deletions. Of these, 31,604 operations moved. The [31 ordered trace comparisons](ordered-traces.tsv) cover 2,483,513 rows. Position adjustments affect 31,092 rows in the emitted write ledger and 25,190 linked balance rows. Some raw observer segments occur outside the typed write ledger. No frame, transaction, checkpoint, posting, event or final state row required a change of position within its history. All 11 deliberately inconsistent mutations were detected.

The [25 report comparisons](reports.tsv) cover 134,396 rows per schedule, including all 64,350 core redb observations. After the explicit position and representation checks below, no unmatched rows remained. The raw histories and both original digests remain available for each reviewed difference. This agreement only addresses reproducibility on these inputs. It does not increase the authority of any frozen premise.

### Execution provenance

The first development collection has direct stamps for 85 captures and 33 independently recorded, repacked streams. In the [fresh collection](repeat-campaign.tsv) all 118 captures have a binary digest and exit status. Two interrupted capture processes resumed after checking 19 and then 26 completed jobs. The last invocation produced the remaining 92. Only complete streams entered the evidence checks. The 91 early readers used 116 closed streams with checked digests. Three readers awaited both remaining inputs. Six ran after the physical and dependent evidence was available. The [first](audits.tsv) and [second](repeat-audits.tsv) logs both show 99 successes and the single nonzero `results` check.

[The Rust execution ledger](executed-tests.tsv) verifies all 310 core assignments, including the expected failure in `semantic_contracts::ir::structured`. All 40 assignments in the separate control run passed. [The auxiliary and guard ledger](auxiliary-tests.tsv) adds 16 successful assignments. These ledgers cover 254 distinct target and test-name pairs in 38 integration targets. Separate redb and reentry logs accompany their data. Assignments repeat some compiled tests with different inputs.

In the archive, `repeat/staged_proof.py` and its phase files record the local overlapping schedule. Use the regular runner below to reproduce the checks. `comparison/diagnostic` retains two preliminary classifications for review. The first left 141 observer tails and 5,153 portfolio references unresolved. The next checked the tails. The final comparison separately validated all portfolio references against their original target histories. Neither pass altered a saved capture.

## Capture and restart

Use the [complete command](README.md) twice with distinct output directories. With `--split-pairs` the R11 sweep uses the disjoint line residues 0 through 18 modulo 19. The partitioned form uses 118 physical capture jobs for the same 100 logical jobs. The compiled inventory has 310 test assignments in that layout and 292 in the unsplit layout. Every one of the 233 compiled tests still has to be assigned. Supplemental controls have a separate inventory in both layouts.

```sh
python3 -B scripts/semantic-campaign.py --split-pairs --with-controls \
  --parallel 5 --threads 2 --build-jobs 2 --out target/second
```

If the capture processes are interrupted, wait until the writers have exited. Preserve the interrupted files outside `journals`. Each unfinished capture has the same basename for its command metadata, log, FIFO and compressed output. No partially written record qualifies as a completed job. After setting the same source paths, toolchain and thread count, use `--resume` on the original command during the capture phase. An already completed redb, audit or control run has its own output directory and requires a fresh destination if rerun.

The runner rebuilds or locates the binaries. It checks the frozen manifest, executable digest, command arguments, recorded variables, exit information, compressed bytes, digest, Zstandard integrity and input dependencies before reusing a completed capture. Failed tests retain their exit status. A split R11 capture requires the same split setting on restart. Only an unstarted or entirely set-aside R11 job can change between layouts.

## Verification order

1. Complete the evidence readers for each schedule. Keep the expected nonzero contract assertion and the nonzero `results` check visible. Inspect any extra failure independently. The raw comparison requires completed captures and the final report comparison requires their derived tables.
2. Compare raw histories, then the seven additional groups. The following uses `first` and `second` as complete report roots. Each contains `journals`, `checks` and `controls`.
3. Cross-check the primary table and supporting evidence. Write the outputs into new directories so a residual from an older run cannot be mistaken for a current result.
4. For a fresh run with a per-job stamp, verify the names actually executed by the Rust test runner. This last command checks the assigned inventory, logs, test results, metadata and compressed output digests. The first development collection includes earlier repacked journals and cannot supply every original stamp.

```sh
e=tests/semantic/evidence
python3 -B "$e/reproduction.py" first/journals second/journals comparison/core --workers 4
python3 -B "$e/reproduction.py" first/controls/journals second/controls/journals \
  comparison/controls --controls
python3 -B scripts/semantic-traces.py first second comparison/core/residuals.tsv \
  comparison/traces --with-controls
python3 -B "$e/schedule_audit.py" first second comparison/core comparison/schedules \
  --controls comparison/controls
python3 -B "$e/test_runs.py" second comparison/executed-tests.tsv --controls second/controls \
  --supplement auxiliary guards comparison/auxiliary-tests.tsv
```

Use `--supplement` when the [separate observations and assertions](auxiliary.md) have completed. Its last argument is a separate output file.

The raw comparison uses the logical job and record ID. It preserves order inside a history. The first comparison hashes the entire JSON line, including the newline. `repeat.tsv` counts equality classes and `residuals.tsv` retains the coordinates and digests of residuals. Unknown differences in decisions, errors, notes, state, packet content, missing records or additional records produce a failure.

- `ENCODING` requires equality after canonical JSON encoding. `DELTA_ORDER` compares the complete state changes after sorting distinct keys in a publication batch.
- `WRITE_ORDER` requires equality of all observation data after sorting adjacent writes to distinct keys. Reads, duplicate-key writes, snapshots and other operations interrupt the group. Interchanging a read and a write fails.
- `PORTFOLIO_LINE` requires the same ID, source journal and exact source history at the two positions recorded in the leading `GUARD` note. [The anchor index](portfolio-links.tsv) retains the observed line numbers and both hashes for each ID. Removing only the decimal digits of that single line reference must give identical bytes. The signed blocks, submitted checks and notes outside that coordinate are unchanged. The report reader verifies both raw lengths, both probe positions and hashes, and the corresponding source and ID before using the normalized digest.
- The development lock grid predated 541 parameter labels and 81 additional sibling candidates. `LOCK_LABELS` reconstructs each added label from the frozen interval and requires exact bytes on removing the labels. `LOCK_SIBLING` requires the longer history to match the first schedule's full primary, then projects back to the shorter grid and checks the original bytes. `LOCK_RECHECK` binds the two extra header and receipt checks for each sibling to their existing primary checks. These historical adjustments apply only to those streams. Both source files remain available.
- [The report comparison](../tests/semantic/evidence/schedule_audit.py) compares row multisets, including duplicate counts. Source line references can move between schedules. The omitted position fields and hashes of both normalized reports are explicit. Physical results are compared using the original journal, ID, ordinal, decision, head, generation, row count and receipt presence. The primary table additionally requires each original history hash and both state digests to agree exactly.

### Which writes may change position

The [second comparison](../tests/semantic/evidence/write_order.py) checks the raw observer data without the sorting rule used in the initial comparison. Starting at the first difference, it stops at the shortest segment with the same complete sets of operations, keys and values on both sides. Every key inside a segment must be distinct. A read, fault, checkpoint, restoration or any other operation cannot participate. The entry at each original position, including each tombstone, must be recovered exactly by applying the recorded permutation. The checker also exercises eleven non-equivalent mutations. A successful run rejects all eleven.

The [typed comparison](../scripts/semantic-traces.py) applies only these proved permutations to the emitted writes and the balance observations linked to their sequence numbers. It requires each mapped write to occur exactly once with its original key. It compares all fields, including presence indicators, old and new values, transaction, checkpoint path, publication and undo cause. It retains order inside each observation and compares each transaction, frame, host site, posting, event, checkpoint and focal state row. The table digests include the header, unmodified row endings, ID, row counts and ordered per-ID byte digests. Only the order of separate histories may vary freely.

The observed permutations have a plausible implementation explanation. [Scope publication](../../kit/engine/src/context/layers.rs) flushes a key/value batch. [The in-memory implementation](../../protocol/base/src/state/memory.rs) uses a hash map without a fixed iteration order. [The state delta](../../kit/engine/src/state/delta.rs) orders keys for the resulting image. This explanation does not authorize a blanket sort of a history. The two compressed journals remain unchanged.


## Reading the supplied archives

Use the original verification directory for the first schedule. The compressed files can be inspected directly, without compiling a node. All case IDs are relative paths in the two ZIPs. The verdict in `review.json` remains authoritative for the tested input even when all files are internally consistent.

| File | Contents |
| --- | --- |
| `index.html` | A self-contained searchable view of all 5,212 observations. |
| `all-cases.zip` | 43,192 entries in 5,212 directories. Includes 24,592 unmodified journal lines, 5,197 block encodings, 2,994 receipt encodings, 5,197 state tables and 5,212 reviews. |
| `repeat/all-cases.zip` | The same inventory, independently extracted from the second schedule. Positions and filenames of indexed histories may move. |
| `exceptions.zip` | A subset of 720 entries for the 72 cases that need a decision or more evidence. Includes 495 journal lines, 64 block encodings, 25 receipt encodings, 64 state tables and 72 reviews. |
| `journals` and `checks` | First schedule captures and derived tables, including grids, ordered database writes and detailed check logs. |
| `controls` | Seven supplementary groups. Their identities and assumptions stay separate from the originals. |
| `additional-heads` | The expanded storage run, its 61 partitions and per-stream checks. |
| `auxiliary` and `guards` | [Non-catalog observations and additional signed guards](auxiliary.md), with original record references, frame, overlay, transaction settlement and assertion evidence. |
| `guard-heads` and `reentry` | Reopened guard states and the separate 420-combination reentry checks, including signed quota assertions and their database readback. |
| `repeat` and `comparison` | Freshly stamped second schedule and both levels of comparison, including the raw discrepancies and the position maps. |
| `fullnodetest-verification.zip` | The added tests, scripts, assertion readers and English reports, relative to the repository root. It requires the matching frozen tables and the sibling source workspaces. |
| `SHA256SUMS` | File digests relative to the verification directory. Verify with `sha256sum --check --quiet SHA256SUMS` in that directory. |

The [case extractor](../scripts/semantic-case.py) accepts one or more IDs or `--all`. It validates the edition and the exact primary, frame, overlay and probe coordinates before selecting the endpoint. Each review includes the frozen row, observed disposition, evidence class, authority, domain comparison, cost and publication data, relevant refusal, control and alternative evidence, and direct source references. A history entry records its original file, line, length and SHA-256. The `execution_path` section identifies the receipt-free, alternate-header and database checks where available. The 15 cases without a focal packet retain their histories and qualifications. The two alternate storage models have packets and receipts but no ordinary redb check.

### Comparing the exported cases

The [export comparison](../scripts/semantic-artifacts.py) reads each archive member, binds all 24,592 histories to their ID, recorded length and digest, then compares the two case directories by role, journal and record. Physical line positions and history filename numbers can differ. A changed history requires the exact pair of hashes and positions in the raw comparison. All 7,851 such references in these exports are portfolios or observer records covered by the comparisons above. The checker compares the business fields of the two reviews, including the domain evidence. It checks the exceptions archive as an exact subset of the first export. ZIP timestamps and compression are outside the comparison.

The [per-case file index](artifacts.tsv) records byte equality of the 5,197 submitted encodings, 2,994 receipt sets and 5,197 state tables, with both state digests. For the 25 admission refusals without a block hash it checks the stage and the submitted bytes separately. A file SHA-256 identifies the exported bytes. It is distinct from the consensus block hash.

An independent reader processes the state tables in key order. It hashes the two images directly from the presence bits and length-prefixed binary keys and values. In parallel it matches each original key, replacement and deletion to the packet. Its 136,260 key rows include 29,604 puts, 6,247 deletes and 100,409 retained keys. Rejected candidates and local aborts must leave the identical image without any published mutation. An absent key and a present key with an empty value have different encodings.

From `fullnodetest`, set `report` to the supplied archive directory. This comparison can read the two ZIPs directly. To reproduce either export from the journals instead, substitute the directory produced by `semantic-case.py --all`. Each unpacked export takes about 1.2 GiB.

```sh
report=../outputs/consensus-semantics-verification
python3 -B scripts/semantic-artifacts.py "$report/all-cases.zip" "$report/repeat/all-cases.zip" \
  "$report/comparison" target/verified-cases.tsv --exceptions "$report/exceptions.zip"
cmp verification/artifacts.tsv target/verified-cases.tsv
python3 -B "$report/comparison/artifact-sensitivity.py" "$report" "$report/repeat/all-cases.zip"
```

The last command changes copies in memory across six representative cases. It checks the refusal of altered evidence, including a missing packet, an edited primary or portfolio, a falsified status, missing receipts and changed key sets with a recomputed table digest. The 72 deliberate changes were all detected. This is a separate count from the number of frozen exceptions.

### Existing regression checks

The extra regression runs below are outside the 5,212 primary cases. Their logs are kept in `logs`. Feature profiles can execute overlapping tests, so their counts must remain separate.

| Group | Observations |
| --- | --- |
| Existing application simulator | The monitor recorded 2,012 completed tests, zero failures and exit status zero. |
| Root tests | 500 regular library tests passed. The existing chain runner, height advancement and mainnet action suites passed a further 5, 6 and 2 tests respectively. The two ignored library checks passed when requested explicitly, including the full 32-bit decoding sweep. |
| Engine and testkit | 153 passed. Five [compiler versus runtime examples](../testkit-tests/tests/dict_digest_three_paths.rs) with distinct capability assumptions and the RV64 size measurement stayed excluded by their existing ignore annotations. |
| HVM workspace with default features | 241 passed across the selected HVM, execution, wire, code generation and addressing packages. |
| HVM workspace with the built-in executor | 348 passed across the same packages with `--features hvm/builtin`. |
| Protocol workspace with default features | 276 passed across the selected protocol, chain policy, field and base packages. |
| Protocol workspace with all features | 383 passed across the same packages with `--all-features`. |

The [pre-existing two-backend regression](../src/tests/calc_conformance/three_way/g17_tier2.rs) requires an out-of-range byte read to return trap 42 via HVM and 71 via native RV64IM. Both values were observed. This is an explicit backend distinction in an additional comparison. It does not establish a conflicting decision on any signed candidate. IR-015 concerns a separate, pre-execution admission order.

