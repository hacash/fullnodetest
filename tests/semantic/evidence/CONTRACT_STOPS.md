# First decisive contract refusals

**IR-015 is the one conflicting stop.** The frozen case asks for CodeNotWithEnd (205). The candidate rejects with JumpOverflow (206) at PC 0 before a frame starts. Its exit targets the end of the entire function. A signed sibling appends END after NOP. The target now lands on a valid instruction and the candidate accepts. Replacing NOP with END keeps the original length and still reaches 206 in the separate edition check. A second sibling without the exit reaches 205. All three start from the same parent. The [case](../../../semantics/topics/IR.tsv) and [original finding](../../../verification/findings.md) are unchanged.

The [reader](contract_stops.py) covers 1,555 primary contract IDs in 23 topics. It constructs the refusal predictions before opening any observed results. Among the 676 frozen REJECT decisions, all 676 refused under their respective execution conditions. The location, class and limits of the evidence matter.

| Comparison | IDs | Meaning |
| --- | ---: | --- |
| STOP_MATCH | 636 | Strict block execution agrees with the predicted stop. |
| DIFFERENT | 1 | IR-015 rejects at the earlier jump check. |
| SEEDED_MATCH | 37 | The [recall](../../../semantics/topics/RCL.md) runtime agrees when given D or E directly. Signed deployment remains blocked. |
| DRAFT_AND_CONTROL | 2 | IR-034 and IR-035 refuse in the original limited drafts and the separate signed headroom controls. |
| ACCEPT_CHECKED | 878 | Acceptance, scope and capture identity checked. Includes 21 seeded recall cases and the disposable CODE-052 edition experiment. |
| OPEN | 1 | IR-036 reaches both kernel calls under the observed actual-output settlement rule. Its charging question remains open. |

The original status column is preserved. It has 1,495 MATCH, 58 BLOCKED, one MISMATCH and one INCOMPLETE. The additional checks do not promote seeded or open cases. A successful reader exit means the recorded findings were reproduced, including the difference.

## How the comparison works

1. Select contract IDs by domain in the [assurance index](../../../verification/assurance.tsv). Check complete equality between the [catalog](../../../semantics/catalog/cases.tsv) and each topic row. The prediction functions use those rows, the linked [finite tables](../../../semantics/hvm/) and the program placements and operand conventions of the [signed fixtures](../contracts/). They receive no observed diagnostics.
2. Calculate the failing regular transaction and the submitted suffix from the order and cuts. Read the actual packets in their bound block. Check the wire count, offsets, signed packet digests, transaction IDs, first action and indexed top-level action sequence. All earlier attempts must finish without an outstanding error. A refusal must leave the publication digest unchanged with no committed child, changes, receipt or gas settlement.
3. Tie the primary journal, observer, witness and previous checks together by ID, hash and source digest. Compare the **first** cause separately from any secondary cause. When Main suspends for a transfer, compare the inner entry, action kind, nesting depth, inner and outer codes, and the status or instruction at failure. Recover the typed return from the actual return event even when the outer diagnostic omits it.
4. Check the relevant path evidence for the topic. Examples include a failed host input following a successful lookup, the operand at a failed conversion, the exact operation and selector for arithmetic, reads and completed writes before a failed store, both losing votes before a selection misses its minimum, and the settled work before a rejected charge. The checks retain the distinction between a yielded operation and an operation that resumed successfully.

There are 674 ordinary rejected block candidates. The failed regular transaction was later than slot 1 in 133. In 81 candidates, a total of 87 following regular transactions were present but unattempted. The two limited drafts have no primary block slot. Of the earlier refusal report's 548 DOMAIN comparisons, 511 now have matching strict stops and 37 have matching seeded stops. Among the 239 explicit status failures the reader checks 196 Bool(true), 40 U8(1) and three Bytes(01) returns. The 51 checks of nested action failures overlap those counts.

## Error precedence and scope

| Examples | Discriminating evidence |
| --- | --- |
| [CAP-022 and CAP-049–051](../../../semantics/topics/CAP.md) | A resource fault precedes a secondary compute failure. At an over-volume log, a settled 411 can survive a later base failure. A failed step charge takes priority over the log handler fault. The log input includes a one-byte topic. |
| [ENT](../../../semantics/topics/ENT.md) and [XIT](../../../semantics/topics/XIT.md) | Stored bodies face deployment before invocation. The proof action and Main have distinct preparation positions. For the same faulty POP, the packet, deployment placement and attempted edges distinguish the paths. A late cleanup vote follows a successful synchronous stage. |
| [LNK-013](../../../semantics/topics/LNK.md) | The proposed body refers to an absent library slot. Static review reports CallLibIdxOverflow inside a user-function diagnostic. Its outer code is zero and no dynamic frame starts. |
| [CLM](../../../semantics/topics/CLM.md), [FUS](../../../semantics/topics/FUS.md) and [RNT](../../../semantics/topics/RNT.md) | Wrong integer status, late Boolean refusal, missing binding and a forbidden registration have different eligible stages, even with the same final balances. |
| [IR-032 through IR-035](../../../semantics/topics/IR.md) | The two 801 paths differ in request length and paid work. The two 401 paths fail at the resource reservation and the startup compute charge respectively. The [signed controls](../contracts/KERNEL.md) establish the available margins. Isolated guest cycle counts come from local replay. |

Many rows specify a condition and its order without fixing a transport number, error string, PC or diagnostic format. For example XIT-R01 gives structural rules and individual rejection reasons. The more specific StackError and InstInvalid checks bind this reviewed implementation to those rules. The [error declarations](../../../../hvm/wire/src/rt/error.rs) and fixture encodings supply the transport interpretation. The extra specificity is a reproducibility check for this profile. It imposes no protocol obligation to repeat the diagnostic wording. An entry or selector lookup without a trace of the internal search cannot establish every search visit. The reader checks observable calls, operands, values, action order and publication. The primary [contract trace review](contract_traces.py) retains the broader business and ledger checks.

## Changed evidence controls

Each run must reject all 1,640 in-memory changes. On 674 focal blocks the controls substitute a wrong primary cause while retaining the original in secondary context, then separately add a transaction attempt after the stop. Another 239 changes exchange the final typed status, 51 remove the nested host failure and two exchange the signed kernel failure contexts. The originals are never rewritten.

## Reproduce

From the fullnodetest directory use completed compressed journals and their corresponding checks.

```sh
python3 -B tests/semantic/evidence/contract_stops.py \
  ../outputs/consensus-semantics-verification/journals \
  target/semantic/archive-proof/checks \
  target/contract-stops/results.tsv
```

The TSV is sorted by primary ID. Focal block indices start at zero. Regular transaction slots start at one after coinbase. A dash marks an inapplicable field. `comparison` describes this additional check and `prior_comparison` preserves the earlier refusal classification. `row_sha256` identifies the catalog row and `sha256` identifies the complete primary journal record. Physical source lines are checked on input and excluded from the report to keep the result independent of capture order.
