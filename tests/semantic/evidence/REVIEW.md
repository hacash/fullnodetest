# Independent review of the challenge tables and finite histories

Run from the repository root with Python assertions enabled. The primary result index must belong to the supplied journals.

```sh
python3 -B tests/semantic/evidence/review.py \
  ../outputs/consensus-semantics-verification/journals \
  verification/results.tsv target/review-evidence.tsv
```

The output has one data record per frozen source row. The combination of `table` and `line` locates the row in `semantics/review`, counting the header as line 1. The SHA-256 input is the UTF-8 row joined with tabs without its line terminator. The program checks uniqueness, primary index completeness, all named journal references and equality of recomputed fields before writing the table.

| Frozen tables | Rows | Evidence |
| --- | ---: | --- |
| ledger-challenge and vm-challenge | 63 + 85 | Assumption membership, rule, review board, group disposition and named primary results |
| ledger-reach, cost-reach and entry-reach | 136 + 138 + 142 | Complete subject sets, prerequisite and alternative, case results, first-observation text and linked projection where present |
| hvm-map and ledger-map | 45 + 62 | All pairs among ten dimensions and all catalog action kinds, including both positive and refusal anchors for each action |
| contrasts | 19 | Ordered case results, difference claimed and bounds |
| continuity | 288 | Signed FLOWY block histories, transaction identities, charges and published state |
| obstructions-final and profiles-final | 228 + 30 | Finite graph recomputation using the observed decision for every edge |
| Total | 1,236 | 690 rows of links, 288 histories and 258 derived graph rows |

## Interpreting the result

The first 690 rows reference 1,255 distinct primary IDs. For each, the checker reopens the journal and repeats the focal extraction from `results.py`, requiring equality with every stored primary result field. These links reuse the primary interpretation. They do not establish each natural-language hypothesis as a separate signed experiment. `refs`, `expected`, `observed`, `cost`, `reach` and `evidence` preserve case order. Journal references use one-based lines and a zero-based block ordinal after `#` when available. The hash covers the journal record bytes supplied by the streaming reader. Each cost entry places the recorded non-coinbase gas used and charged before the frozen cost text. A refusal publishes no gas bill. Work observed before refusal is a separate measurement.

* 672 rows have `ANCHORS_LINKED`. The named observations have strict execution or header evidence. Historical and assumed prerequisites still apply.
* 14 rows have `QUALIFIED_ANCHORS`. Read their basis and scope before using a configuration, admission or injected failure as evidence.
* Four rows have `ANCHOR_EXCEPTION`. Ledger challenge DIA-R02 lacks the zero-predecessor proof for DIA-001. DIA-R04 lacks the zero-reward proof for DIA-022. The ledger action map PAIRL-004 lacks the specified singleton payment for DIA-010. VM challenge IR-R02 includes the IR-015 first-error discrepancy. The expected and actual outcomes both reject, while the expected CodeNotWithEnd 205 and observed JumpOverflow 206 differ.
* The 288 `HISTORY_CHECKED` rows cover each profile, order and partition. The checker reconstructs every committed delta, checks opening continuity, retained transaction heights, absent refused markers, the miner address from the block, the prefunded payer, issuer and script, the merchant edition and decoded status values. It compares the terminal error with the stated stop and separates the two identical return-error messages using the attempted prefix. Attempted work comes from the execution diagnostics. Retained work is tied to gas receipts. Fees, prices, refunds, lost suffixes and balances are recomputed. Promise fulfillment, shortfall and excess interpret these states under the frozen merchant model. The frame-level checks are in `contracts/continuity.rs`.
* The 258 `RECOMPUTED` rows use 13,340 distinct transition IDs across 14,322 signed observations. Repeated receiver steps are paired with the ordered execution labels. Atomic steps select the candidate following the source witness. All occurrences must agree on acceptance or refusal. The graph is rebuilt with the frozen source, destination, validity and goal predicates. The checker tests reachability, closure under accepted moves, forward layers of predecessors and the effect of each extra permitted intervention. It checks the entire obstruction and profile fields. These continuation claims apply to the enumerated graph and its predicates. A finite run alone cannot demonstrate a universal liveness claim.

For graph rows, `refs` gives edge order. `evidence` hashes the first reference for each listed edge, joined by newline without a final newline. Each reference has the form `edge packet filename:line record_sha256#ordinal` with single spaces. A row's cost adds one accepted sample per listed edge. The sum is an inventory of observations. It does not describe the cost of one route.

## Supplemental provisional observations

`semantic_provisional` reuses the opening key/value pairs and exact signed bytes of candidates 0 and 1 from five paired primary records. A passive wrapper records balance, diamond title and asset registry accesses in order. Production code performs all authentication, state operations, rollback, publication and reopen checks. The journal IDs use `PROVISIONAL.<ID>.left` and `PROVISIONAL.<ID>.right`. They are additional diagnostics outside the 1,236 rows above.

| Control | Primary | Observations on both sides |
| --- | --- | --- |
| CHN-R02 | CHN-009 | A then B are debited before the first branch refuses. At unit 229 the debits are 20000000000000000000 and 1 on the left, 10000000000000000000 and 1 on the right. The successful bills retain both principals and the published deposit is 10000000000 at unit 238. |
| MIX-R01 | MIX-004 | M writes 0, 3 and 0 SAT on both sides. No name is delivered. The observed first errors identify coin and serial 1025 respectively. Account movements imply residuals (Z,X,Y) of (1,1,0) and (0,1,0). |
| MIX-R02 | MIX-011 | The shared account reaches Y4 against supply 2 on the left and stays at Y2 on the right. Both remove X and append X after Y. Gas is 2376 and 2304. |
| MIX-R03 | MIX-015 | The first branch reads X2 at the predicate. The shorter one never stores X2. The inferred X clearing sequence is −1,1,0 or 1,0. Holdings end at A Y1 and B X1. Gas is 2394 and 2322. |
| MIX-R04 | MIX-027 | The first branch reads an absent X with no registry write. The other registers X before debit, writes X6 to A, delivers X6 to B and changes the owner of c before the final balance read of A. The published issue burn is 80000000000 at unit 238. |

The preliminary ten observations reproduced the primary wire, opening, decision, error or receipt, changes and publication digests. Parent and child snapshot IDs differ when the same opening is reconstructed through a separate fork. The observer sees actual overlay accesses. Temporary TEX clearing liabilities are calculated from measured balances and registered supply because the internal clearing table is outside that interface. None of these temporary writes is treated as a published receipt.
