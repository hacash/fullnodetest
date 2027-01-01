# Round 3 · What can a later observer prove?

Begin with the [416 new primary histories](../catalog/round3.tsv). They add 30 rules and 55 families across six topics. There are 209 predicted acceptances and 207 rejections. Of the new rows, 276 use MAIN premises and 140 are MODEL. The 46 DERIVED and 370 ASSUMED rows all require their premises. None is based on a node result. All documents and tables are in English.

For later qualifications and changes to the third-round projection see [round 4](ROUND4.md) and [the change log](changes-04.tsv).

## Six useful comparisons

| Question | Read | What to preserve |
|---|---|---|
| Did a receipt cover all earlier services? | [LIF](../topics/LIF.md), 60 cases | LIF-001 and LIF-003 end at A=4, B=2 HAC. The receipt reads 32 versus 2. In the latter history an older callback is pending. LIF-035–037 distinguish two independently approved edits from a compatible pair. LIF-051–052 move the same failed final assertion across confirmations. |
| Does code replacement keep the right to pay? | [RLY](../topics/RLY.md), 82 cases, [110 placements](../hvm/relay.tsv) | RELAY-004/011 switch SEND from success to denial. RELAY-007/014 switch Use.Edit in the other direction. RELAY-037/061/085 reject the same nested Ext.Edit request for three different first causes. Record entry, effect, depth, code and state addresses. |
| What fixes an upgrade's minimum price? | [BUD](../topics/BUD.md), 58 cases, [384 histories](../hvm/budget.tsv) | PRICE-161/289 move the previous edit from 2000 to 2001 bytes. LOW ceases to suffice. PRICE-353/369 hold that edit at 2001 and insert a block boundary after T. Confirming T alone restores the lower minimum. Record old approval, active revision, unconsumed bytes and the next quote separately. |
| Can a transfer authorizer edit an inscription? | [HLD](../topics/HLD.md), 64 cases, [100 histories](../hvm/custody.tsv) | HOLD-016/036/056 vary the edit site with both signatures. Only contract custody prevents the edit. HOLD-071/091 both lack B. The latter preserves the already confirmed transfer. Record i,o,z and owner, content and height at each operation. |
| Can an equal-value bill change acceptance? | [FRC](../topics/FRC.md), 72 cases, [192 histories](../hvm/fractions.tsv) | FRAC-041/137 swap precision. Adding 9 ticks in FRAC-057/153 reverses which immediate reader falls back. FRAC-130/134/138/142 fix the residue and vary only the reader. Keep signed bill bytes, post-debit ticks, first conversion, caller and publication boundary. |
| Who owns a deletion rebate after retry? | [RBT](../topics/RBT.md), 80 cases, [216 histories](../hvm/rebates.tsv) | CREDIT-021/075 differ by one block and 500 zhu. CREDIT-181/199 keep the same ledger balances and next Nil, yet differ in physical key presence. CREDIT-037/038 pass the final action and differ at the fee. CREDIT-041 stops earlier at the asset surcharge. |

The five new matrices have **1002 coordinates**, 522 acceptances and 480 rejections. The first six LIF histories exhaust the six orders of one three-letter itinerary. That topic also includes different retry trees, contract edits and later readers. Keep the matrices and LIF permutations distinct when counting. See [matrix checks](MATRICES.md) for the independent partitions of this round and the preceding seven products.

## What changed in the older cases?

The [membership index](assumption-index.tsv) freezes all **687 edition 02 ASSUMED IDs**. The two reviews considered competing readings for each of their 148 primary rules. They worked from the written premises and local definitions. A group result applies only to the challenge described. Other fields, dependencies and byte-level feasibility may still need review.

| Review | IDs | Rules | KEEP | QUALIFY | CORRECT |
|---|---:|---:|---:|---:|---:|
| [VM notes](VM-CHALLENGE.md) and [rule table](vm-challenge.tsv) | 416 | 85 | 60 | 22 | 3 |
| [Ledger notes](LEDGER-CHALLENGE.md) and [rule table](ledger-challenge.tsv) | 271 | 63 | 31 | 30 | 2 |
| **Combined** | **687** | **148** | **91** | **52** | **5** |

KEEP retains a conditional prediction. QUALIFY requires an additional premise, narrower claim or separating observation. CORRECT means at least one specific field in the group needed revision. None grants normative approval. In particular the 20 IDs in the five CORRECT groups include **six edited cases**. The [13 field changes](revisions.tsv) preserve the earlier and current strings, including the old follow-up. Each record is keyed by case and field.

- INT-013 and INT-043 now explicitly bind a live intent in the frame that needs it. Without the second binding INT-043 would fault before the intended Revert and never pay the alternative. INT-016 preserves the U32 cursor tag.
- CODE-031 gives a two-revision follow-up that the existing Change authority can actually approve. GAS-002 removes an impossible attempted transfer. TEX-014 funds the payment after the predicate so that a competing reading can finish.

No earlier decision changed. Two sequences now require additional steps to support the intended decision. All earlier rows can be recovered by applying the edition 02 fields to the first 1459 rows. The new [assumption projection](assumptions.tsv) includes 370 additional rows **outside** those two reviews.

## Which policies still need a choice?

The [73 paired alternatives](ALTERNATIVES.md) project both readings of D01, D02 and D09. Twenty-three change the block decision, 25 change only the local resource comparison and 25 agree on recorded results. They leave the [four OPEN cases](open.tsv) open. See [decision record](DECISIONS.md) for policy questions and [the baseline](BASELINE.md) for source scope.

To evaluate the designs, first identify what the parties intended to authorize. A completed callback can attest only to work it actually inspected. A valid pair of upgrades may leave a window in which receipts are incompatible. An amount displayed as whole zhu need not admit an exact whole-zhu read. The [design review](DESIGN.md) distinguishes such choices from an error implementing an agreed rule.

## Boundary of this edition

The catalogue now contains 1875 primary cases. The new coordinates cover fixed program shapes, quantities and block partitions. Missing are arbitrary longer chains, unrestricted program composition, exact gas for unbound bodies and independent ratification of provisional rules. A symbolic row remains useful if a deployment witness later proves unreachable. Record that earlier failure separately and preserve the intended inner claim as conditional. No node was changed or run. No test, block replay or comparison between implementations was performed.
