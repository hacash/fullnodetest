# Receiver case evidence

Run from the fullnodetest root with Python 3.10 or newer and assertions enabled. Reading compressed input also requires `zstd` on PATH.

~~~sh
python3 -B tests/semantic/evidence/receiver_cases.py JOURNALS OUT.tsv
python3 -B tests/semantic/evidence/receiver_sensitivity.py JOURNALS
~~~

The input directory contains semantic_receivers.jsonl.zst or semantic_receivers.jsonl. The first command reads the frozen catalog and HVM tables and writes one evidence row for each of the 2,060 primary receiver IDs in catalog order. A missing or duplicated ID, malformed observation or failed comparison aborts the run. The second command checks that twelve changes to in-memory copies are detected. It changes gas, refund, status, successor, ownership, working float, admission error, parent continuity, typed callback arguments, miner balance, transfer order and selection. The original observations must pass first. Both commands leave the journals and frozen files untouched.

## What is compared

The reader selects the focal attempt using the history structure in receivers/focal.py. Setup transactions, earlier graph edges and sibling histories do not count as focal transactions. A graph prediction starts at its named source node. Multiple blocks in one primary history form a linked chain of surviving prefixes. A failed terminal block contributes local attempts and zero published work. The script reads the raw publication, state rows, receipts, local meter diagnostics and frozen expectations, independently of the Rust verdict label. It shares receipt and asset decoding primitives with the other evidence readers. The signed block execution, signature verification and state capture happened during journal creation. This command does not re-execute the node.

The archive covers 2,525 primary block attempts, with 1,238 successful and 822 rejected final attempts. It includes 2,987 metered local transactions in 2,050 histories. SIG-001 through SIG-010 fail in static admission and have no transaction meter. Each rejection is bound to the expected first refusal class. Where a meter exists, its error must occur in the strict block diagnostic. The error checks use handler or condition names when the prediction gives only a stage. For HFL-020, HFL-022, HFL-030 and HFL-034 the 3,000,000 zhu draw precedes a 3,000,001 zhu send. Subtracting the draw from both observed amounts gives the frozen working float of zero and the required one zhu.

* For 1,382 histories with published regular transactions, compare the ordered transfer lists of all 2,057 such transactions. These lists contain 2,321 individual legs. Compare each origin, recipient, asset, quantity and action kind, including empty lists and fallback payments. For example, HOOK-025 requires a 3 HAC payment followed by a 1 HAC return. The order matters even when reversing the legs leaves the same net balances. In 144 rejected histories the prefix survived in earlier blocks.
* Check receipt fees, gas precharges and refunds, surviving ID counts and heights, miner reward and balance, payer balance and charge summaries. Balance and status checks use the named roles in each topic. Integers, booleans, addresses, byte strings and missing status keys retain distinct types. Additional checks cover diamond ownership and ordered indexes, unchanged inscriptions, sequential editions and hashes, serial 1025 issuance, bookings, claims, fallback, rents and next-touch settlement.
* Compare surviving AST choices, including nested selections and the two retained CBK If conditions. Check exact typed argument lists for the 43 HOOK diagnostics that export them, including attempted calls later rolled back. The other nine HOOK cases use guards in the VM. Compare concrete live reads, captured queues, provisional writes, registration counts and quorum markers where the journal exposes them.
* Exact local C/R/S/J comparisons apply to 758 rows, including cold-load terms from the contract images. SGX and RSP supply 156 rows of transaction totals with auxiliary schedules. HFL supplies 89 focal totals and the recorded prefix costs. Remaining predictions specify components or lower bounds. The checks compare the indicated storage, AST edge, entry or operation terms only. A floor is never counted as an exact complete gas prediction.

The public role map in receivers/public_accounts.tsv contains 185 addresses. It can be checked against the deterministic Rust fixture labels using the optional Python cryptography package.

~~~sh
python3 -B tests/semantic/evidence/receiver_cases.py --public-fixtures |
    cmp - tests/semantic/receivers/public_accounts.tsv
~~~

## Reading the TSV

| Column | Interpretation |
| --- | --- |
| line, positions | One-based archive line and zero-based primary block offsets within that record. The last offset is focal. |
| scope | Strict Mainnet history. HOOK-037 has scope strict-control. It checks the earlier ActDisabled refusal and separately requires the conditional OutOfCallDepth diagnostic. No model block was published. |
| decision, failure | Final strict outcome and failing height.transaction or static admission, plus the expected failure class. |
| local_crsj | Per-attempt compute, resource, storage and AST charges. Slashes separate regular transactions, including attempts discarded with their block. |
| retained_tx, rewards | Counts of retained regular transactions and committed blocks in the selected primary history. |
| fees_zhu, gas_burn_zhu, refund_zhu | Published totals only, all in zhu. |
| payer_zhu, miner_zhu | Balances at the surviving head. |
| selections, posted_actions | Retained selection bytes in receipt order and transfer action kinds grouped by regular transaction. A dot indicates an empty transfer list, a dash indicates no retained transaction. |
| next_evidence | Evidence for the continuation or alternate, as described below. |
| observed, checks | Selected role balances, identifiers or diagnostics and the applicable comparison classes. These fields summarize checks and do not reproduce full receipts. |

## Continuations and limits

* 1,152 linked-next rows compare a signed candidate on the exact surviving head, including the unchanged parent after rejection. Some include multiple independently linked probes. Encodings identify the offset and outcome or the named party and result. Read probes check preserved business keys and permitted balance or rent changes. DRN can post an offsetting transfer and DMC can spend 21 units of live rent credit.
* 365 named-next rows compare the opening and closing graph nodes, edge outcomes, selections, fallback and successor paths. Operations on independent forks reuse the focal surviving head. The field records edge IDs and target IDs.
* 246 named-alternate rows check the specified PIV, RSP or LMR sibling using its own boundary and local costs. A sibling is a separate experiment.
* 102 control-branches rows check signed CBK, INT and HOOK branches in dispatch order. Zero means the surviving head, positive numbers refer to the corresponding one-based later candidate, P means the focal opening, S means a separate deployment and F means the following declared funded fixture. A plus means acceptance and an exclamation mark marks an expected refusal.
* 134 SIG and RLY rows use direct reads of the surviving business state. Another 61 rows (32 CBK, 15 INT and 14 HOOK) have no separate follow-up block in this record. They carry a dash. Neither group is counted as a signed follow-up.

Internal stacks, incidental reads, all transient writes and every instruction of reverted branches cannot be recovered from the archived bytes. A successful guarded read confirms the tested predicate, without exporting every VM return value. In particular LIF read probes check retained state and MND diagnostics do not expose all YZ view results. HOOK-037 cannot establish that the conditional model behavior is reachable under the strict rules. The action checks use the frozen cases, auxiliary tables and explicit expansions of the retained arms. They do not claim arbitrary schedules outside that corpus.

