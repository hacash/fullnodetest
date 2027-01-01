# Auxiliary signed assertions and typed exits

The [frozen table index](tables.tsv) includes more inputs than the 5,212 primary predictions. This supplement selects every record outside those primary IDs from the four ordinary domain streams. It observes existing signed inputs again. It also signs new sibling blocks and checks the selected ABST entries against a separate reconstruction of the program and expected result. The [56 family summaries](auxiliary.tsv) keep the original status. The observer's ability to reproduce a packet gives no authority to an assumed rule.

| Source | Histories | Recorded block attempts | Accepted | Refused |
| --- | ---: | ---: | ---: | ---: |
| Receivers | 1,905 | 10,679 | 6,175 | 4,504 |
| Contracts | 12,902 | 24,336 | 16,576 | 7,760 |
| Assets | 9,039 | 56,955 | 52,229 | 4,726 |
| Ledger | 3,899 | 11,626 | 7,522 | 4,104 |
| **Total** | **27,745** | **103,596** | **82,502** | **21,094** |

The 103,596 attempts include one admission stop. The 34 TEXCELL projections have no block to submit. In the original streams 26,194 records have status MATCH, 1,548 RECALL records retain the blocked parent construction and three ledger FORK rows retain the incomplete policy premise. These counts overlap the original capture inventory. Repeated graph transitions and independently funded parents do not establish additional primary predictions. The controls are run on the first schedule. Their additional signatures and observer passes are outside the two-schedule comparison.

## Reading the observers

[The auxiliary runner](../scripts/semantic-auxiliary.py) reads the signed inputs from the completed core journals. It adds `CONTROL.AUX.` to the outer journal ID to select a control in the test harness. Each record must compare exactly after removing just that insertion from the byte stream. The ID has no role in the encoded packet or its signatures. The runner excludes catalog IDs and the local injected fault cases. It preserves the source line, digest and initial status in `inputs.tsv`. Neither the signed bytes nor the supplied opening can change.

The two recording runs use the existing `semantic_frames` and `semantic_witnesses` binaries. The script recomputes the inputs from the domain stream before reading either result. Each frame record must match its original packet hash and decision. A successful execution also checks the ordered receipts and complete closing image. A refusal must match its original error and preserve the parent.

- The frame and storage readers agree on 193,474 attempted transactions. They cover 498,783 prepared frames and 1,246,483 yields, including 1,232,257 resumptions and 14,226 interruptions. These are observations at the host boundary.
- The overlay recorded 2,498,432 reads, 1,346,177 writes and 168,016 deletes. Of 1,514,193 mutations, 1,337,134 were frozen, 90,716 reverted, and 86,343 belonged to a tentative prefix of an unpublished block. Later writes can supersede earlier ones.
- The settlement check covers 149,032 surviving transaction checkpoints, 23,349 successful transaction checkpoints inside refused blocks and 21,093 restored transactions. Another 2,861 transaction slots did not begin. This includes 57,013 charged transactions. Transaction and storage counts use different units.
- In the supplied archive, `auxiliary/checks/<domain>/observations.tsv` gives the original and control hashes and the per-record totals. Read `frames/{transactions,frames,sites}.tsv.zst` for typed host interactions, and `transactions.tsv.zst`, `checkpoints.tsv.zst`, `writes.tsv.zst`, `balances.tsv.zst`, `events.tsv.zst` and `postings.tsv.zst` for the transaction ledger.

## All 176 ABST combinations

[The independent reader](../scripts/semantic-abst.py) enumerates 12 reserved selectors, local and inherited providers where allowed, and eight typed returns. The Change and Append selectors have only the local provider in this table. The inventory is exactly 22 selector and provider choices times eight returns. The [entry ledger](abst-entries.tsv) identifies the actual signed candidate, code digest, frame index, typed result, provider, instance, state and independent controls.

| Entry result | Attempts | State and transaction result |
| --- | ---: | --- |
| OK | 88 | The instance retains `k = U8(7)`. The requested operation survives. |
| Revert | 16 | A true Boolean undoes the attempted transfer and the instance write. The fallback pays 11 zhu and the outer transaction succeeds. |
| CallExitInvalid | 50 | The typed return fails this entry. The parent survives. |
| CastBeFnRetvFail | 22 | The tuple fails conversion with 509. The parent survives. |

The reader reconstructs the selected body from the return encoding, checks the constructor, edit or transfer action, and finds the applicable hook in the signed deployment or pre-call image. It checks the bytecode prepared in the observed frame, exact entry tuple, attempted `SPUT`, typed return, terminal class, principal asset movements and surviving revisions. It also checks the inherited constructor's instance-dependent branch. The internal lookup order and hidden authorization state remain inferred where the executor exposes only their consequences.

The parent contract U keeps `k = U8(9)`. The original business follow-up uses getters. Additional signed siblings reconstruct the getter calls under a separate payer. They change the expected parent value, then independently change the instance value or invert the nil test. Eight failed constructions leave no instance. Those eight check absence in the full state, with only the U getter on chain. All 176 positive siblings passed and all 344 changed variants were refused with `ThrowAbort(652)`. A getter block is checked separately from the original transfer or deployment.

## Signed account checks on every ordinary attempt

The [guard plans](../scripts/semantic-guards.py) cover the 103,595 attempts with executable packets. Each plan reconstructs the HAC, SAT, HACD and numbered asset holdings from the supplied opening and surviving movements. It includes the named principals even if they began without balances. The forecaster adds no movement for a refused candidate. The observed closing state is used as a later consistency check. Agreement with this forecast cannot independently validate the business decision or prove that every emitted movement was authorized.

[The new integration target](../tests/auxiliary_guards.rs) executes each original packet, compares its entire resulting state, and signs sibling blocks at the resulting height plus one. Refusals use the preserved parent. As in the main portfolio campaign, the validation gate supplies a synthetic parent header and the verifier's own coinbase finances its fee. The state is retained when rebinding the header. These are signed, locally validated blocks on detached parents. They do not establish historical reachability.

Each public balance program handles up to 24 clauses. Every clause reads up to twelve quantities or an exact native encoding. Every program has a sibling that changes the last expected quantity by one bit. The audit reads the signed transaction and decodes the actual action, owner, requested assets and quantities, reconstructs the intended perturbation, and checks the receipts, fee payer, state and earliest rejection. An accepted balance program cannot change any queried balance. A changed sibling must refuse with 652 and leave no published mutation.

The [four-domain totals](guards.tsv) contain 1,806,776 account positions and 5,530,240 quantities. The 276 native encodings retain precision beyond the whole-zhu view. Across 103,595 balance plans the 133,583 valid programs passed and their 133,583 false siblings failed as predicted. Adding the separate typed probes gives **133,759 successful assertions and 133,927 expected refusals**. Each record of the form `AUX.<domain>.<source>.<ordinal>` in `guards/checks/<domain>/assertions.tsv` links to a particular attempt. A `VIEW.ABST-*` record identifies the independent hook getters. Each assertion summary includes its journal hash and the digest of the inspected state.

[The database readbacks](guard-heads.tsv) cover all 267,686 additional attempts in 14 partitions. The device closed and reopened on a memory-backed filesystem. The storage reader verified 13,775,996 rows and 133,759 receipt sets. The refused cases retained their parents. Including the [first schedule and the initial controls](evidence.md), these runs account for 2,041,878 database reopens and 64,859,957 state rows. The second schedule is excluded from this sum.

The [supplementary test logs](auxiliary-tests.tsv) contain 16 assignments across twelve captures. Two existing Rust targets run again with additional inputs. The separate guard target contributes two new target and test name pairs, including the shared validation fixture. This brings the number of distinct target and test names to 254 before the separate redb integration target. The reentry controls below reuse that same target.

## Reentry across all five call routes

The [reentry reader](../scripts/semantic-reentry.py) checks the [420 frozen combinations](../semantics/hvm/reentrance.tsv) as a complete product. The dimensions are the three entry phases HOOK, AFTER and FINAL, five call routes THIS, SELF, USE, SPLICE and EXT, seven method profiles and four outer policies FRESH, CACHE, VETO and NUMBER. These are 420 auxiliary histories, 88 of which are also represented among the primary RNT predictions. See the [ordered findings](reentry.tsv).

For each focal transaction the reader checks the inherited entry, the outer method, the library bridge and the terminal selected by the route. It decodes the relevant stored images, matches the prepared code, compares every yielded operand and every resumed stack with the typed sites and verifies the value returned to the suspended caller. A forbidden call has no terminal program. A splice does not resume the replaced bridge. The full charge must cover the stated partial compute and resource terms. Storage and AST charges are exact. Scope names and logical depth are inferred from the signed linkage and reached calls.

State observations separate successful reads and writes from stopped operations. There are 52 denied reads, 52 denied writes, 36 failed deferred registrations and 56 external calls barred at the abstract entry. The reader checks the ordered reads and writes, balance reads, transfer count, successful registrations, deferred drain count, state of all four contracts, and the result returned by both quota getters. On the 12 fallback paths, new reads must see the restored values of k, r and d before the fallback survives. Twelve deliberate changes to the evidence or prediction are detected.

The original attempts yielded 204 accepts and 216 refusals. The original next operation calls both Boolean getters and observes the results. The new sibling programs additionally assert the two frozen quota results on chain. They execute at the same state as the original follow-up and check both getters in the passing variant. In each failing variant one expected Boolean is reversed. All **420 true and 840 false** variants behaved as predicted. Their separate redb run reopened all 1,260 heads and compared 39,216 state rows. Including this last storage group brings the total outside the repeat schedule to 2,043,138 reopens and 64,899,173 state rows.

## Reproduction

Use a complete first core capture and new output directories. All commands start in `fullnodetest`. The later commands validate the archived data without compiling Rust. A single domain can be selected with `--domain` where supported.

```sh
python3 -B scripts/semantic-auxiliary.py --journals first/journals \
  --out auxiliary --parallel 3
python3 -B scripts/semantic-guards.py --auxiliary auxiliary/journals \
  --out guards --parallel 3
python3 -B scripts/semantic-abst.py auxiliary/journals/receivers \
  guards/checks/receivers/abst.tsv abst-entries.tsv
python3 -B scripts/semantic-heads.py --root guards \
  --guards receivers contracts assets ledger --out guard-heads --parallel 3
python3 -B scripts/semantic-reentry.py --auxiliary auxiliary --out reentry
python3 -B scripts/semantic-heads.py --root reentry --guards reentry --out reentry/readback

python3 -B scripts/semantic-auxiliary.py --journals first/journals \
  --audit auxiliary/journals --out auxiliary-audit --parallel 3
python3 -B scripts/semantic-guards.py --auxiliary auxiliary/journals \
  --audit guards/journals --out guards-audit --parallel 3
python3 -B scripts/semantic-heads.py --root guards --guards receivers contracts assets ledger \
  --audit guard-heads --out guard-readback --parallel 3
python3 -B scripts/semantic-reentry.py --auxiliary auxiliary \
  --audit reentry/journals --out reentry-audit
python3 -B scripts/semantic-heads.py --root reentry --guards reentry \
  --audit reentry/readback --out reentry-readback
```

