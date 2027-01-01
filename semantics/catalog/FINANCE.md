# Rounding, predicates and payment selection

[finance.tsv](finance.tsv) binds one distinguishing example to each of 65 FIN family/sub-ID combinations. The kernel definitions and failure mapping are current assumptions. The amount and branch calculations below are independent implications of those assumptions. Treat all rows as ASSUMED, MODEL.

## Construction

At height 810001, ordinary P holds 10 HAC and can pay all charges, B and F are distinct unfunded ordinary addresses. In one type 3 transaction P pays B 7 zhu, then executes Select(1,1). The first candidate is MainCall. It evaluates the row and compares a numeric result with the inclusive cap or a predicate with the required boolean. Return Bool(false) if satisfied and Bool(true) otherwise. The second candidate pays P→F 11 zhu. No other storage, calls or logs. All structural and resource conditions hold.

Arguments are in mathematical parameter order, U8 except for U64 in u64_mad. Use a cap of the same type. A required true means the predicate must hold. Convert to entry status only after comparing. R denotes rounding by the row policy. A dash means no separately selected policy.

| Path | Cause | Committed business delta |
|---|---|---|
| PRIMARY, 31 | Satisfied, skip fallback | P−7, B+7 zhu |
| FALLBACK, 27 | Boolean true, recover first child, select second | P−18, B+7, F+11 zhu |
| FAULT, 7 | Non-integral Exact division before comparison | Reject entire candidate including B's earlier credit |

Add BASE once on success. `ast_try_gas` covers attempts only, excluding entry, operations and settlement. Rejection charges nothing on chain. Record input widths, intermediate value or remainder, typed result, status, attempts and final entitlements. In the next block use independently sponsored reads or positive floors to distinguish B and F. On rejection submit just the initial payment from the original parent. B should receive exactly 7 once.

## Distinguishing values

- 5/2 gives quotient 2 and remainder 1. Floor and half-even give 2, ceiling and half-up give 3. Exact fails. For weighted average (1+4)/2, translating by 1 leaves a difference term of 3/2. Half-even must account for the parity of the final value after restoring the base.
- scaled_sub starts at 5 with a deduction of 5/2. Floor of the deduction leaves 3, ceiling leaves 2. Rounding the net 2.5 would reverse both directions. Quantize converts the step count back into amount units.
- For (15,3,10) use scale 10. Half-up gives 23 from 22.5, then 35 from 34.5. One terminal rounding would produce 34 from 33.75. With cap 34 only the stepwise interpretation pays F.
- Compare predicates as exact integers, including equality on tolerance boundaries. Cross-products need no division. A false predicate may become a true entry refusal through the explicit adapter.

See [NUM](../topics/NUM.md), `hvm/wire/src/rt/fin.rs`, `hvm/exec/src/finance/{scalar,compound}.rs`, `hvm/README.md` and `protocol/README.md`.
