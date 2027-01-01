# Acceptance criteria for consensus semantics

Use a row to predict a result before executing the candidate. A row with unbound variables is a conditional proposition. It still needs a concrete parent, transactions, authorities, programs, meter inputs and a versioned rule set. Nothing in this corpus constitutes an execution result.

## 1. Freeze the prediction

Fix the rule version, independently established parent, ordered business operations, candidate height, chain ID, timestamp, author, required ancestors and initial quotas. Treat preexisting mint and signature proofs as supplied fixtures with stated validity.

| Basis | Authority |
|---|---|
| SPEC | A documented rule or explicit business definition. Record the scope and version. |
| DERIVED | An implication of listed premises. It inherits any uncertainty in those premises. |
| ASSUMED | An interpretation relying on a current rule declaration, implementation choice or design assumption. Require independent approval before treating it as normative. |
| OPEN | Mutually exclusive interpretations are still plausible. Preserve both predictions until a decision is recorded. |

Keep policy, bound prediction and later observations separate. Never backfill expected fees, gas, state, path or write set from the executing node. Agreement between implementations, a self-check inside a contract, a cache entry or a reconciliation counter alone cannot establish correctness. Preserve both sides of a discrepancy and identify whether the input, rule, model, implementation or evidence needs attention. A revised expectation needs the old value, replacement, reason and activation range.

## 2. Read a case

The [field dictionary](catalog/fields.tsv) defines 17 columns. Files use UTF-8 and literal tabs, one physical line per record with a header. Quotation marks are data. Parse without CSV quoting. Resolve symbols within the topic, applying row overrides first, then topic defaults, then this document. Spell out any mapping between topics. Equal letters in two scenarios do not imply a shared account.

| Reach | Meaning |
|---|---|
| MAIN | A construction under mainnet rules. This does not assert that a matching historical block or deployment exists. |
| HIST | A historical height, era, identity exception or parameter set. Preserve its original condition. |
| MODEL | A hypothetical starting state, local condition, smaller domain, abstract quota or unproved execution site. |
| LOCAL | A local service or storage condition. Keep fault handling separate from consensus validity. |

An intentionally invalid candidate may have MAIN reach. Demonstrate that its parent and the prefix leading to failure are attainable. Make unrelated prerequisites valid. A rejection cannot establish a later failure if an earlier check prevents reaching it. For multiple blocks judge the focal block. A previously committed prefix belongs to its parent. Compare siblings from identical parent states.

| Decision | Minimum evidence |
|---|---|
| ACCEPT | Published head, surviving rights, fees and mandatory state effects. If a branch reverted, show both its discarded effects and the surviving branch. Pool admission is insufficient. |
| REJECT | Earliest decisive failure or specified precedence class, unchanged head, no persistent candidate effects. Matching a diagnostic string is insufficient. |
| ABORT | Local failure, publication stopped, last known sound state and recovery conditions. No conclusion about other nodes' consensus verdict. |
| OPEN | Both outcomes, smallest input separating them and the decision needed. Neither observation by itself settles the rule. |

## 3. Collect sufficient evidence

[Record schemas](catalog/records.tsv) define the grain, key and minimum fields. [HVM evidence](hvm/evidence.tsv) extends them for calls and rollback.

1. **Admission.** Distinguish encoding, whole-tree eligibility, signatures, business predicates, resource admission and final settlement. If equivalent errors lack a defined order, record the permitted set.
2. **Path.** Include transaction number, action path, attempts, entry kind, typed returns, selection, suspension, restoration, deferred callbacks and settlement. Separate skipped work, attempted work subsequently undone, effects merged then reverted by an ancestor, and final publication.
3. **Rights and storage.** Reconstruct the opening position, each credit and debit, authority and closing position by principal, asset and location. Check ownership and reverse indices by diamond, holdings for every serial, and each locked or escrow position. The allowed write set is an upper bound. List mandatory changes separately. Unmentioned business keys remain byte-identical.
4. **Costs and side effects.** Record payer, miner, burn category, precharge, debit, refund, quotas and rollback behavior independently. Compare receipts and events only if enabled and promised by the protocol. Never infer an unseen path from a missing receipt.
5. **Continuation.** Specify a later transaction in the same block, a next-block operation or an independent sibling. A separate probe must not alter the candidate. On-chain reads cannot replace evidence for discarded writes or hidden resource accounting.

## 4. Data conventions

- `instance` is the binding key (`suite_rev`, `case_id`, `variant`). Number the parent block 0 and later blocks in order. Number transactions from 0 including coinbase. Use zero-based action paths with branch labels and a new epoch per activation. Number observations in transaction order starting at 0.
- Store heights, counts, quantities and signed differences as decimal integers. For exact ratios use coprime integers with positive denominator. Preserve raw amount encoding, value and scale. Amount `m:e` means m × 10^(e−248) HAC. One HAC is 100,000,000 zhu. Avoid truncation to zhu or u238 except at a specified conversion or settlement. Preserve the remainder. Express SAT in satoshis, assets as serial and atomic count, HACD by name and number with explicit ordering where relevant.
- Bind account and asset symbols explicitly. When roles coincide, preserve individual legs and sum them by actual account. Keep booleans, integer widths, Nil, empty bytes, empty collections and absence distinct. Use lowercase even-length hex with separate presence bits. Record PUT, DELETE or KEEP. A key added and removed can still have been observed between operations.
- Distinguish consensus data, optional receipts, diagnostics and independent follow-up observations. Collection settings must not change business state. Internal containers and message wording may differ except where the protocol commits to their representation.

## 5. Expand BASE exactly once

Compute business effects, then consolidate by principal. Omit any term already included in a row's final value. A block has one reward regardless of transaction count.

| Component | Accounting rule |
|---|---|
| Business | For each position, closing = opening + committed inflows − committed outflows. Credit the destination of each channel lock or escrow debit. Release is a transfer between positions. |
| Transaction | Record the existence height of each surviving identity. The main account pays declared fee f. Split it into miner entitlement m and burn f−m. Do not debit the burn twice. |
| Gas | Derive price, usage, cap, refund and irreversible consumption independently. Net debit equals precharge less actual refund. Preserve work in reverted branches separately from the final chain debit. |
| Block | Apply scheduled reward and aggregate miner entitlements at their actual posting stages. Separate interest, protocol burns, black-hole transfers and precision loss. Each loss belongs to one category. |
| Statistics | Apply field availability and rounding at the correct version and stage. Check `total` and `_hac.reconcile` against the economic derivation. Reconcile budgets, counters and required indices. |

Across all positions, internal deliveries cancel. Only defined issuance, interest, burns and losses change the sum. Conservation alone cannot identify the right recipient. See [worked ledgers](review/ACCOUNTING.md).

## 6. Acceptance status

Bind every variable and specify types, version, calculations and publication boundary. Resolve assumptions and open policy questions before a normative verdict. Require independent reachability evidence to promote MODEL to mainnet coverage. Keep LOCAL conclusions local.

Classify each observation as MATCH, MISMATCH, INCOMPLETE, BLOCKED or NA. Give a reason for NA. Report every mismatch. Missing evidence or unresolved rules preclude a pass. Keep model and mainnet outcomes separate. Record construction failures without silently changing height, entry or operation order. A finite domain is fully checked only after every specified member has a verdict.
