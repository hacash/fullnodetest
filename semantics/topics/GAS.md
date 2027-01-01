# Gas prepayment, settlement and miner credit

[Cases](GAS.tsv) derive available balances during execution, meter readings and rights after block commitment. They use strict mainnet execution and current workspace parameters. No transaction pool admission probability is inferred.

## Inputs and notation

- H=810000. Each row starts independently from a parent with a valid first reward transaction in the candidate. Default to one subsequent transaction in that block. Arrows join actions in one transaction. Separate transactions are explicit. Assume fresh identities, valid signatures and time, distinct ordinary signing addresses A (single-address main), B (recipient) and M (miner) without hooks. Initially A has 10 HAC, B and M each 0. For Asset rows assume prior legal issuance of 1025 and 100 atoms for A, 0 for B unless varied. After rejection retry a replacement on the same parent. Historical rows assume constructible states for those heights only.
- Default amounts are u238. One HAC equals 10¹⁰ u238, one zhu 100 u238 and one u238 10⁶ u232. Default fee F=1000000, Amount mantissa 1 and unit 244. m is the raw gas_max byte, default 0 for transaction types T1 and T2. P(n) pays n A→B via kind 1. X(n) pays n atoms A→B via kind 17. Reverse P and X use kinds 13 and 18 respectively and B also signs. Receiving addresses are inline. `S[a,b](...)` is ordered AstSelect with minimum a and maximum b successes. Z(t) and Y(t) are B-authorized kind 23 single-cell payments to main Ptr(0) repeated t times, one zhu or one atom each respectively.
- Commit gives business effects and A's net change. G is gross miner fee, L legacy fee burn, C gas burn and W block reward, 80000000000 at H and 10000000000 at 33033. Except for explicit precision loss M gains W+ΣG. Record each accepted transaction's existence height. Allow only listed changes, statistics and exact burns. E is prepaid HAC, R refunded HAC, U gross usage, Q retained gas rebate (default 0), N net charged usage. T1/T2 have no meter. Successful T3 has G=F and L=0. Rejection discards the whole block including reward and earlier transactions. Intermediate readings are candidate traces only.
- ΔT=(paid,received,90% burn,gas burn) maps to BaseTotal fields tx_fee_pay_total_238, tx_fee_got_total_238, tx_fee_burn90_238 and ast_vm_gas_burn_238. Add (floor(F),floor(G),floor(L),C) per transaction. Exact protocol_burn increases by L+C. If receipts are enabled compare gas_used=U, gas_charged=N, GasFee E/R/C, actual Burn and block FeeCredit. Receipt settings leave balances unchanged.

## Rules and arithmetic

**GAS-R01 Version boundaries.** T1 is valid through 33033. T1 and T2 require m=0. Above height 200000 fee encoding is at most six bytes including a two-byte header. Actions have independent minimum versions. Current mainnet extra9 actions require at least T2 or T3. The legacy charging formula alone cannot establish a reachable T1 90% burn. Assume a valid positive fee for ordinary acceptance.

**GAS-R02 Legacy transaction fees.** For T1/T2 with any top-level extra9 action and fee unit>1, preserve the mantissa and lower the unit by one for the miner, giving G=F/10 and L=9F/10. Otherwise G=F, L=0. Multiple matches reduce once. T2 kinds 17–19 and inscriptions 32–36 match, kind 4 only above diamond number 30000. Separate protocol fees still apply. Credit fractional G and L exactly. Their individually truncated statistics can sum to less than the paid statistic.

**GAS-R03 Budget and action charges.** Bₘ is mainnet table entry min(m,99). Zero skips the meter, allowing ordinary P but failing any positive charge for lack of initialization. Prepay a positive budget before actions. Ordinary transfers have no surcharge. A successful T3 extra9 action adds min(9 × returned usage, 2³²−1) without reducing F. Usage is normally encoded bytes. The interpreter settles the host path once. X(1) costs 2+21+2+1=26 bytes, using Fold64 for ID and quantity. Quantity 32 adds a byte. Gas 234 exceeds tier 7 and fits tier 8.

| m | 0 | 1 | 4 | 7 | 8 | 15 | 16 | 19 | 31 | 32 | 56 | 72 | 99–255 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Bₘ | 0 | 147 | 180 | 221 | 237 | 380 | 407 | 499 | 1124 | 1202 | 6100 | 18009 | 111911 |

**GAS-R04 Price and rounding.** Sₜ is full encoded size minus actual signature list plus 2+97×deterministic signer count. A single address and signature give base 1+5+21+2+99+2=130 plus fee and actions. Convert F to an integer f in u232. Set p=max(f,50000000000×Sₜ). Use c(x)=ceil(xp/(10⁶Sₜ)) with c(0)=0. Then E=c(Bₘ), N=max(U−Q,0), C=c(N) and R=E−C.

Round the exact fraction up once for net transaction usage. Independently rounding unused gas up can overrefund one unit. Two X actions at F=10000001 give Sₜ=187 and C=ceil(468×10000001/187)=25026741. Rounding per action would overcharge one. A mantissa of 81000001 with unit 237 puts one X at Sₜ=162 only 0.1 u238 above the floor numerator, enough to raise both E and C by one.

**GAS-R05 Liquidity.** For A's starting balance V and cumulative net business inflow dᵢ through action or deferred step i, require V≥E, V−E+dᵢ≥0 after every outgoing payment and V+d_final−C≥F. Refund precedes the final F debit, so F and E need not be available simultaneously. Deferred callbacks run last-in-first-out before refund. Failure leaves no settled transaction. Balances must be encodable throughout.

**GAS-R06 Failure and rollback.** Charge 40 before each attempted AST child. Containers return zero usage. Skip recoverable child failures. A reverting subtree loses writes and new rebates while spent gas and warm state survive. Stop at the success maximum. Surcharges require action success. If a single charge exceeds remaining gas, deduct none of that charge. Exhaustion prevents trying an alternative. An uncaught recoverable failure also rejects the block.

**GAS-R07 Precharged repeats.** In the eligible range at H, kind 23 precheck requires a positive budget. Let D count cell bytes with list header and t repetitions. Charge 9×(120+tD) for an Asset transfer, otherwise (t−1)D. Deduct once before execution and return zero usage. Z has D=1+1+1+1=4 and Y has D=1+1+1+2+1=6. An Asset condition alone does not transfer an Asset.

**GAS-R08 Rebates and concurrent limits.** Every charge checks gross remaining Bₘ−U. Q reduces settlement only. VM cumulative compute, resource and storage also have limits 18009, 6100 and 111911 respectively. With m=99 and all costs included, (18009,6100,1) totals 24110 and fits. Adding one to either of the first two components exceeds that bucket first. (1,0,111911) fits each bucket yet exceeds the total by one. Pure ledger surcharges are outside VM bucket limits.

For a floor-price model at m=8 begin a branch with U=50,Q=10. Charge 40 to try, spend another 25, record rebate 20, then revert. The fallback costs only its 40 attempt fee. This gives U=155,Q=10,N=145,C=7250000,R=4600000. MODEL rows stipulate meter inputs without claiming an equivalent contract or opcode sequence.

**GAS-R09 Block settlement.** Credit W to M first. After other transactions finish, aggregate exact G and credit once. For each miner credit floor the resulting balance to a storable amount. Send the loss to miner_precision_burn. The maximum mantissa K=2⁸⁰−1. For W=8 HAC and total fees 10⁻²⁴ HAC, 8×10²⁴+1 exceeds K. A coarser unit retains only 8 HAC while finer units cannot reach 8 HAC. The fee becomes precision loss in full. Ordinary transfers have no such rounding. With no other inflow or burn, net HAC balance growth equals W−Σ(L+C)−miner precision loss because internal transfers cancel.

## Local anchors and limits

- Versions and sequence use `docs/CORE-TYPES-SPEC.md` §§5.1 and 8.2–8.7. Parameters use protocol_params and BLOCK_REWARD_SCHEDULE in `mainnet/params/src/lib.rs` and GAS_BUDGET_LOOKUP_1P07_FROM_138 and calc_burn_amount_238 in `protocol/protocol/src/params/mod.rs`. Use the upper bound from fee_size_finding in `protocol/protocol/src/validation/facts/mod.rs` without inferring an additional minimum from §8.6.
- Under `protocol/base/src/types/transaction/` see `standard.rs` fee_got_view and `billing.rs` canonical_billing_size. Under `protocol/protocol/src/exec/` see `gas.rs` GasPrice and `accounting.rs` totals_of. Metering uses `protocol/base/src/execution/tx_view/gas.rs` GasMeter, `protocol/protocol/src/actions/transfer/asset.rs`, `protocol/protocol/src/actions/tex/exec/mod.rs` execute_repeat and `base/field/src/types/fold64.rs` width thresholds.
- Settlement uses Gas settlement in `hvm/README.md`, LIMITS in `mainnet/exec-params/src/lib.rs`, total_fee in `kit/engine/src/engine/block.rs`, hac_miner_credit and HacReconciliation in `protocol/base/src/corestate/{balances,reconciliation}.rs` and floor_to_store in `protocol/field/src/types/amount/arithmetic.rs`.
- No additional open case arises under these rules. Price, metering and precision boundaries depend on current declarations. Details outside explicit specifications are ASSUMED or conditional DERIVED. No miner blackhole, hypothetical signatures without a source or historic execution results establish reachability.

GAS-002 distinguishes preparation from a failed transfer. The [ledger review](../review/LEDGER-CHALLENGE.md) also gives funded histories for the precision boundary.

## Design review

GAS-R01 follows a maximum fee width while §8.6 describes a minimum. Above 200000 a three-byte fee and a seven-byte fee would swap eligibility under opposite readings of a six-byte limit. State the direction, height boundary and inclusion of header bytes explicitly in the specification. The table keeps the current maximum.

GAS-R02 and GAS-R09 also distinguish exact amounts from summary statistics. For F=11 and a T2 Asset payment, G=1.1 and L=9.9 account for all 11 units. The counters show only 1+9. Reconciliation based on those counters alone would report a missing unit. Specify exact balances and burns for conservation checks, with independent flooring only when comparing the counters.
