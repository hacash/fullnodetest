# Round 4 · Does the candidate reach the intended decision?

This edition reviews the preceding 416 primary cases individually, supplies paired controls for all 52 earlier qualified rules and adds [330 primary histories](../catalog/round4.tsv). It distinguishes a setup that can reach its target from a result that would follow if it did. The conclusions are prospective. No node runs, test cases or implementation comparisons supplied the expected results.

## Four comparisons to start with

| Business question | Nearest comparison | First difference |
|---|---|---|
| Can a receipt upgrade finish on a populated contract? | [MAP-053 and MAP-055](../topics/MAP.tsv) | The same old value is widened. Removing a three-byte entry first gives 126 bytes. Waiting until after the write requires 129 and faults before the intended deletion. Across a confirmation, MAP-056 can leave upgraded code reading an old U8 receipt. |
| Will the last callback finish after a retry? | [DRN-104, DRN-105 and DRN-108](../topics/DRN.tsv) | The first two restore 86 registrations and create another 86. Direct retry fits. Repeating through Main costs 343 more compute and falls short of the last base by one. Reducing the prefix by one restores acceptance. |
| How much does a later withdrawal actually owe? | [CLM-025, CLM-039 and CLM-053](../topics/CLM.tsv) | Two deposits of three atoms earn three zhu. All three programs accept. The quote-only reader pays seven, the single flag pays one and the cumulative paid marker pays three. The agreement selects a result that block admission alone cannot select. |
| Can the same IR work at a lock and fail in Main? | [ENT-007, ENT-008, ENT-012 and ENT-036](../topics/ENT.tsv) | One POP can consume the script input but fails Main preparation. Two POPs could fit a shared stack, yet the target fails deployment before replacement. |

The new IR examples use [profile 04](BASELINE.md) with [16 changed source paths](profile-04.tsv) relative to the preceding review. No historical activation is assumed.

## Review of edition 03

Each row binds a prerequisite, first observation, expected result, alternative explanation and evidence. Match by the original case ID and primary rule. SUPPORTED means the claimed consequence follows under its premises. CONDITIONAL needs an additional binding such as working space or exact costs. REVISE marks a statement requiring correction. OPEN remains available for a conflict without a working reading. None of these labels is a test verdict or a change to rule authority.

| Scope | Rows | Supported | Conditional | Revise | Open |
|---|---:|---:|---:|---:|---:|
| LIF and RLY · [guide](ENTRY-REACH.md) · [rows](entry-reach.tsv) | 142 | 140 | 0 | 2 | 0 |
| BUD and RBT · [guide](COST-REACH.md) · [rows](cost-reach.tsv) | 138 | 80 | 58 | 0 | 0 |
| HLD and FRC · [guide](LEDGER-REACH.md) · [rows](ledger-reach.tsv) | 136 | 37 | 90 | 9 | 0 |
| **All six topics** | **416** | **257** | **148** | **11** | **0** |
| Of which ASSUMED | 370 | 212 | 148 | 10 | 0 |
| Of which DERIVED | 46 | 45 | 0 | 1 | 0 |

The [field history](changes-04.tsv) retains the 11 revisions and two wording clarifications. No earlier decision changed after supplying the corrected premises. The [round 3 projection](../catalog/round3.tsv) shows current fields. Restore the edition 03 columns to recover the inputs used by the reviewers.

- LIF-008 had a receipt earlier than its second debit. LIF-021 described undoing the wrong Main. LIF-029 and LIF-048 now specify callback ordinal and provider. RLY specifies a zero-argument declaration with packed Nil at invocation.
- Nine HLD follow-ups confused an elapsed cooldown with an available candidate height. [Custody](../hvm/custody.tsv) keeps the old threshold and adds the actual earliest probe. They differ in 14 of 100 coordinates. For the 99 HLD and FRC cases reaching at least one SPUT, use an empty initial status map or prove sufficient room at every reached write, including those discarded later. The nine probe revisions are part of those 99.
- In [upgrade pricing](../hvm/budget.tsv) the original storage subtotal counts writes. Two new columns separate the direct SGET charge and combined status charge. A read adds 8 in 236 of the 384 coordinates. A full-price purchase can bypass a discount lookup even when the table has an opening reference rate. RBT now supplies a separate historical creation budget. The focal byte 30 cannot pay the initial SNEW.

## Earlier rule qualifications

[52 paired comparisons](controls.tsv) cover the 22 VM and 30 ledger QUALIFY groups in the prior challenges. Read the [guide](CONTROLS.md) for the distinction between an isolated cause, a question about order, a modeled state and a policy choice. Their 243 group members are drawn from the 687 older ASSUMED cases. This is one control per group, independent of the individual reviews above. The earlier [open questions](DECISIONS.md) remain open.

## New derivations and counts

| Topic | Primary | Explicit product | Accept | Reject |
|---|---:|---:|---:|---:|
| [MAP](../topics/MAP.md) | 72 | [528](../hvm/status-space.tsv) | 276 | 252 |
| [DRN](../topics/DRN.md) | 108 | [432](../hvm/drain.tsv) | 234 | 198 |
| [CLM](../topics/CLM.md) | 84 | [3120](../hvm/claims.tsv) | 2224 | 896 |
| [ENT](../topics/ENT.md) | 66 | [168](../hvm/entry-stack.tsv) | 51 | 117 |
| **Total** | **330** | **4248** | **2785** | **1463** |

Accept and Reject above refer to the explicit products. Of the 330 selected primary cases, 178 accept and 152 reject. All carry ASSUMED status. There are 192 MAIN constructions and 138 MODEL cases. They are outside the individual review of edition 03.

[DRN's 444 interval rows](../hvm/drain-bounds.tsv) additionally describe 404262 parameter choices using inequalities. The 432 concrete boundary cases are drawn from those intervals. There are 233544 predicted acceptances and 170718 rejections by formula. These counts describe the specified padding and literal programs alone. Exclude interval counts, review rows and controls when adding the explicit products. [Matrix checks](MATRICES.md) describe the preceding seven and five domains.

## What a later observation could establish

Use the parent, confirmation cuts and candidate IDs from the same row. Preserve the first divergence as a separate observation. An unchanged tip alone cannot locate a failed action, prove a rollback point or distinguish two different refusals.

| Claim | Evidence available from a retained state | Additional evidence needed |
|---|---|---|
| An upgrade can migrate a receipt | Revision, value tags, payer and receiver balances. In MAP-056 the earlier revision change survives while the receipt stays narrow. | At the first attempted d save, record the candidate payload before any later deletion. Of 252 rejected histories, 36 stop at q and cannot establish the d limit. |
| A retry can finish its last callback | Exactly one transfer per pair, correct retained charges and selection on success | Record the restored registrations, last completed ID and the next unpaid component. DRAIN-410 and DRAIN-413 both reject. One pays END before the base fails. The other cannot pay END. |
| A settlement discharges the cumulative award | After each confirmed prefix compare outstanding award with the sum already paid. On completion 528 READ histories overpay, 576 FLAG histories underpay and all 752 completed DELTA histories pay exactly three. | Check the marker and credit on both sides of a recovered claim, even within one block. Count 1104 violations among 2224 completed histories **only under this agreement**. Exclude 896 incomplete histories from that denominator and check their retained prefixes separately. |
| The value reached a status consumer | Payment or fallback and whether a preceding deployment survived | Separate 64 deployment, 16 witness and 20 Main preparation failures from the 68 actual IR entries. Among entries, distinguish 12 ordinary returns from 12 cleanup results and 44 synchronous statuses. Record the tag before conversion. |

A later transaction can read surviving effects where the interface permits it. A discarded attempt has no such receipt in the retained state. Claims about its intermediate steps need local evidence tied to the same candidate, or a control whose retained effects discriminate between the competing explanations. Keep that evidence separate from the expected ledger.

## Limits of the result

This edition has 2205 primary predictions across 40 topics. Neither reviewing a rule nor exhausting a bounded product proves the claim for all valid programs. The most important remaining uncertainties are whether exact bindings meet deployment and charging assumptions, how prior state constrains reach, and which application agreements should be normative. Include the precise stop and a control that reaches the proposed suffix. If both alternatives are blocked earlier, the underlying question is still unanswered. See [acceptance criteria](../ACCEPTANCE.md), [design review](DESIGN.md) and [source scope](BASELINE.md).
