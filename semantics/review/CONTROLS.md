# How to separate the 52 qualified rules

Each row of [controls.tsv](controls.tsv) names one of the 52 QUALIFY rules from the [VM](vm-challenge.tsv) and [ledger](ledger-challenge.tsv) challenges. It inherits the anchor's guide, parent and units unless the common premise or a variant changes them. Use two independent valid histories. Rebuild dependent commitments, deployment addresses, funding, signatures and transaction identities for the selected side. Apply [BASE](../ACCEPTANCE.md) in each retained block and preserve the previous tip after rejection. No claim depends on the output of either implementation.

The two variants can be new controls. Their local comparison isolates one premise of a group. It does not automatically cover all other cases in that group. To find them, join by rule to the original [membership index](assumption-index.tsv). This gives 243 earlier IDs. Keep the initial verdict in that historical register. The [round 4 review](ROUND4.md) describes a separate, individual review of later cases.

| Class | Pairs | Interpretation |
|---|---:|---|
| ISOLATE | 24 | Fix the interfering premise and vary the discriminating condition. Look for the specified positive execution or different operation. |
| ORDER | 12 | A later observable result can conceal an earlier stop. Require stage-specific evidence even when both sides reject or end with the same balance. |
| MODEL | 9 | At least one side assumes an external state, a cost prefix or a binding without an ordinary construction here. The comparison is conditional. |
| POLICY | 7 | A working interpretation predicts the listed outcomes. Record what a competing policy would change before relying on that prediction. |

## Seven comparisons worth reading together

1. **HOOK-R05 and CALL-R08.** Reaching a second transfer by resuming Main can require paying a hook that never runs when called from inside a receiver. In a separate comparison reach a library read through Use while the same Ext request is forbidden. Record the first denied operation, any provider entry and whether Main resumed. Carry neither the inner diagnostic nor its entry address blindly across the outer ACTION boundary.
2. **INT-R01, INT-R02 and CBK-R04.** Creation, frame binding and registration have different lifetimes. A missing record is distinguishable from a shadowed handle. A recreated kind is distinguishable from a callback automatically selecting it. Compare an explicit later read under the old ID with a deliberate kind lookup. [DRN](../topics/DRN.md) adds whole-group rollback of both the counter and queue.
3. **ENV-R02, ENV-R06 and TEX-R05.** A transaction may expose the original top-level payload list, the current physical owner list and a projected escrow position simultaneously. The first includes later actions, the second includes earlier successful movements and the third includes promises. Record which projection supplies each predicate.
4. **AST-R02, TX-R06 and ERA-R04.** Structural admission sees a skipped leaf. Execution does not debit a skipped payer. A prohibited site and a height switch can each reject before any child. Use a legal top-level repeat and an out-of-window nested control to separate them. [D01](ALTERNATIVES.md) treats a distinct zero-leaf policy.
5. **GAS-R09, PAY-R06 and CHN-R04.** Equal displayed amounts can differ at initial storage, at accrual on a retained bill or at a miner's final precision limit. A later ordinary balance read is insufficient to locate that difference. Keep raw amount bytes, units of account and the separately reported burn or gain.
6. **MIX-R01–04.** First confirm that a normal funded launch can reach its first bundle with the serial registered. Separately compare outstanding supply with individual balance and signed liabilities while the segment remains open. Only then use the order of residual checks or specific list positions as evidence.
7. **SET-R01, SET-R04 and NET-R01.** The latest price provider, the recorded payment right and the amount already paid are independent. An old payment can be fully authorized and still leave an ambiguous later obligation. [CLM](../topics/CLM.md) follows that obligation across further deposits.

## Design review

An isolating pair should state what remains fixed, the earliest difference, which preference it tests and what a contrary outcome could actually establish. Do not promote a matching terminal result when the decisive branch is masked. A model may supply a useful specification boundary while leaving the mainnet construction unresolved. The register preserves those limits instead of counting every row as a new normative rule.
