# Round 5 · Which checks can distinguish two plausible executions?

A payment can have the intended amount and still leave the wrong allowance. [RNT-001 and RNT-002](../topics/RNT.tsv) both deliver 6 HAC. A starts with 9 units of allowance, calls into a library that reenters A and spends 1, then spends 2 in the outer call. A fresh read leaves 6. Using the saved 9 leaves 7. A later request for 7 is the smallest whole-unit request that distinguishes these results. The difference follows from the two specified programs. It does not by itself establish any implementation error.

This edition adds [452 primary predictions](../catalog/round5.tsv) across five HVM topics. The first four examine a distinct question each. The last combines them into one history. All new predictions carry ASSUMED and MODEL. They require actual program, deployment, charge and activation bindings. No tests, node execution or implementation comparisons contributed to them.

## A short review path

| Question | Compare | What should change |
|---|---|---|
| Did a call change the active state owner? | [RNT-018/019/020](../topics/RNT.md) | Use and CODE_CALL give A.k=4, B.k=7. Ext gives A.k=7, B.k=4. The sum is 11 for all three. A.r separates all three by 133, 33 and 185. |
| Can a helper unwind its caller's intent? | [BND-009/010 and 017/018](../topics/BND.md) | With one local push, replacement exposes X on pop while ordinary Use faults. With ten pushes, ordinary Use can push another and replacement faults. No route always gives greater capacity. |
| Did the receiver run before fallback? | [LCK-057 and LCK-074](../topics/LCK.md) | S=8, Z=9, A=1 HAC and F=2 zhu in both. One lock refuses. The other discards the helper's result and reaches a receiver that refuses. The second attempted write and charged work distinguish them. |
| Who supplies the quote? | [PRV-041/048/049](../topics/PRV.md) | Script sees 1. Payable resolved at R expects 1 or 2. Q supplies 3. Immediate refusal leaves a later approval on 3 possible. Deferred refusal prevents that approval. Only a preceding confirmation preserves the library edit. |
| Can agreement between two recorded numbers conceal an incomplete debit? | [FUS-001/004/005/029](../topics/FUS.md) | The intended debit is 3. A cached outer write leaves 8, so a receipt calculated from the remaining 8 records 1. Comparing with the independently supplied rate catches the shortfall. A prior confirmation changes what survives. |

## Results by domain

| Topic | Primary | Explicit coordinates | Accept | Reject |
|---|---:|---:|---:|---:|
| [RNT](../topics/RNT.tsv) · recursion and effects | 88 | [420](../hvm/reentrance.tsv) | 204 | 216 |
| [BND](../topics/BND.tsv) · binding and registration | 72 | [470](../hvm/bindings.tsv) | 200 | 270 |
| [LCK](../topics/LCK.tsv) · payer scope | 112 | [1152](../hvm/stamps.tsv) | 586 | 566 |
| [PRV](../topics/PRV.tsv) · providers and admission | 100 | [384](../hvm/provider-switch.tsv) | 272 | 112 |
| [FUS](../topics/FUS.tsv) · payment through cleanup | 80 | [328](../hvm/weave.tsv) | 216 | 112 |
| **Total** | **452** | **2754** | **1478** | **1276** |

The last two columns refer to explicit coordinates. The selected primary subset has 299 acceptances and 153 rejections. The combined [catalogue](../catalog/cases.tsv) has 2657 primary cases, 45 topics, 296 rules and 546 families. Prior primary fields are unchanged from edition 04. [Matrix scope](MATRICES.md) lists the overlapping domains. [Profile 04](BASELINE.md) still matches all 787 inventoried paths at review.

## Separate three kinds of claims

1. **Protocol result.** Derive first refusal or fault, attempted work, selection, captures, cleanup and the prefix actually confirmed. A later refusal cannot cancel an earlier confirmed block. A failed block cannot keep earlier provisional transactions.
2. **Application obligation.** State the promise before inspecting a result. RNT requires accounting for both debits. LCK asks for one retained debit per payer per transaction and a refusal at the lock on repetition. FUS requires the handling debit plus the historical internal quote. These promises need not be enforced by generic block admission. The rows deliberately include programs that implement different promises.
3. **Observable evidence.** A transaction after confirmation can observe surviving allowances, receipts and balances where a reader exists. A missing callback in a discarded attempt, an earlier failed instruction and a never-entered body can all leave the same parent. Bind those claims to the actual attempt or use a control whose retained outcome changes. Do not infer a full trace from a receipt.

The [separation analysis](SEPARATION.md) considers every comparable single-axis change inside these five domains. It identifies which kinds of evidence first distinguish outcomes. Start with [the grouped comparisons](separation.tsv) to find specific pairs. The comparisons reuse the same histories. Each row describes a family of pairs and gives one example.

## Remaining scope

The [decision register](DECISIONS.md) distinguishes earlier unresolved decisions from the new application questions. The exact five domains are finite. They do not cover arbitrary code, all argument types, longer sequences of edits, multiple simultaneous policy changes, unbounded payment histories or every reachable combination of budgets. In particular, a declaration accepted at one entry does not establish that the chosen enclosing history can reach it. Use [the acceptance criteria](../ACCEPTANCE.md) before relying on these predictions.
