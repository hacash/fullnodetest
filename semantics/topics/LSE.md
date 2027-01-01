# LSE · Rent, rollback and publication over time

[Comparisons](LSE.tsv) isolate changes of order and scope. The [complete pair table](../catalog/leases.tsv) covers 7×7 operation pairs, five ages and four publication boundaries. These are conditional derivations built from [STORE-R01–05](STORE.md), [GAS-R06–08](GAS.md) and [AST-R03–07](AST.md).

## LSE-R01 · A reproducible fractional credit

Set H=900000. At H create A's slot k=Bytes(01) with four bytes 41 42 43 44 and one live period, then add one recovery period. At h₀=H+1 resize to Y, twelve bytes 5a, using SEDIT. These blocks are established history. At 24 per block the first elapsed block consumed 24 live credits. The stored parent P is Y@0(2376,2400). Height suffixes throughout this topic count from h₀. The parent remains physically unchanged in untouched blocks.

A and L are distinct deployed contracts without other relevant state. Payer M is an ordinary signer with 100 HAC, the miner and F are distinct ordinary accounts, F has no HAC. Use strict mainnet type 3, gas_max=99, 10000 zhu fee, floor pricing, valid signatures, funded fresh identities and ample gas. Assume deployment before H and no unrelated state changes beyond ordinary block settlement. Use one MainCall, Ext Edit to A's external wrapper, no callbacks by default. Consume intermediate returns as data and give the entry Nil unless specified. All reads are consensus instructions unless expressly described as projected follow-up observations.

For payload length n set u=20+n. A slot v@d(l,r) stores the actual charge height h₀+d, live l and recovery r. ∅ denotes no slot. Compute after e elapsed blocks

    l′ = max(0, l−eu)
    r′ = max(0, r−max(0,eu−l))

Both zero means absent when touched. If only recovery remains, the slot is occupied but not readable by SLOAD. On successful touch persist settled credits with the current charge height, even for View, or delete an exhausted slot. Restore the literal pre-scope record on rollback. A projected status at a future height is a mathematical observation without a write.

| Age d | Credit of P after settlement | SSTAT | SLOAD | Reason for inclusion |
|---:|---|---|---|---|
| 1 | 2344,2400 | 74,75 | Y | Ordinary read with elapsed time |
| 74 | 8,2400 | 1,75 | Y | Last live fraction |
| 75 | 0,2376 | 0,75 | Fault 559 | Partial draw on recovery |
| 149 | 0,8 | 0,1 | Fault 559 | Last occupied fraction |
| 150 | absent | Nil | Nil | Initial absence after expiry |

## LSE-R02 · Operation table

Apply after settlement in the current state. Z is six bytes 62, W is six bytes 63. Both have u=26, giving different payloads at equal price. Live and recovery are far below caps. In this domain SEDIT has no trimming. s counts dynamic storage and b a potential rebate in gas units. Omitted increments are zero.

| Symbol | Meaning | Success | Fault |
|---|---|---|---|
| K | SSTAT | Nil if absent, otherwise (⌈l/u⌉,⌈r/u⌉) as U64s | None |
| V | SLOAD | Nil if absent, live value costs s=u | Recovery only 559 |
| L | SRENT(1) | Add 100u live, s=u | Absent 553 |
| R | SRECV(1) | Add 100u recovery, s=⌊u/3⌋ | Absent 553 |
| E | SEDIT(Z) | Keep credits, replace value, s=104 | Absent 553, recovery only 559 |
| D | SDEL | Delete occupied slot for b=1024+⌊l/100⌋, absent gives b=0 | None |
| N | SNEW(W,1) | Create W with l=2600, r=0, s=1050 | Any occupied state 560 |

The letter L in an operation sequence means renewal. A library identified as contract L in prose is a different symbol. Consecutive operations at the same height charge no additional elapsed rent. New storage and rebates still apply.

## LSE-R03 · Which state publishes?

Both operations use the same A.k. If any storage instruction faults, terminate immediately. It cannot select a payment alternative. Apply each boundary independently to the same parent.

| Boundary | Program | Publication |
|---|---|---|
| KEEP | Both operations in one Main at h=h₀+d | Both succeed or recover P on rejection |
| DROP | S11[Main running both then returning Bool(true), ordinary M→F 1 zhu] | Only two successful operations reach the deliberate refusal. Restore P including its old charge height, discard the rebate and pay F instead |
| LATE | Main running both returns Nil, followed by top-level BalanceFloor requiring 1 zhu at F | If both succeed, miss the guard and discard the entire block. F starts empty |
| SPLIT | First operation in Main alone at h. Only after confirmation submit the second in another Main at h+1 | Apply one more block of rent at the stored size. A second failure restores the first result. Failure of the first ends the history at h |

In SPLIT, judge the final attempted block and retain the confirmed prefix. This convention also covers an invalid first operation. The pair table records `after_first` and `after_second` as provisional successful results, a dash where there was none. `out1` and `out2` distinguish reads, successful mutations and the first fault. `final_slot` is the physical record at the surviving head. `probe_age` is the age immediately after that head, so an unsuccessful candidate is probed again at its rejected height. Read the projected `probe_stat` without modifying state. `confirmed_txs` counts new transactions including surviving earlier blocks.

## LSE-R04 · Gross usage versus retained credits

Record dynamic storage per successful operation and the corresponding candidate rebate. A faulting instruction has no successful storage increment in this model. Charge its attempted instruction work separately. Retained rebates are scoped to their transactions. With gross U and retained b, net gas = max(0,U−b), charged at 500 zhu per unit. Keep each accepted transaction's net and 10000 zhu fee separate. For DROP add 40 per attempted child, including a failed first attempt. Main costs 48 per entry and operation base costs are K and V 32, D 28 and L,R,E,N 64. Include additional bytecode, argument, code activation and resource costs under BASE. The programs here constrain semantics without fixing compiler bytes. A numeric dynamic subtotal alone never specifies a full transaction fee.

A successful DROP retains gross work before restoration but no rebate. LATE commits zero new charges. SPLIT can consume a rebate only against its originating transaction. A refund cannot subsidize a later transaction. Keep state observation independent of receipt settings.

## Design review

- **Read visibility.** K on the last occupied fraction exposes a recoverable value's lifetime. V faults there. One block later both return Nil. A committed read can remove an expired record, while DROP leaves the old physical record with the same projected Nil. A next-height query alone cannot distinguish those outcomes.
- **Order and identity.** E then L purchases 2600 live credits. L then E purchases 3200 at the old size. The new value and current height can be equal while the future entitlement differs. A replacement W of the same size also has a different lifetime from Z because creation discards the previous rental rights.
- **Rounding.** The two rounded durations cannot be added to infer lifetime. At age 74 the indicators sum to 76, while total remaining time to absence is ⌈2408/32⌉=76. After one more block only 2376 credit remains. At age zero and the original size, 75+75=150 and ⌈4776/32⌉=150, while after changing to u=26, 92+93=185 but ⌈4776/26⌉=184. Require credit units and payload size in evidence.
- **Settlement.** A useful definition of View is a ban on discretionary business writes. Deterministic rent collection changes physical state during reads. Specify this exception explicitly, particularly for execution inside a failed branch or a different height.

Relevant definitions include `hvm/src/state/storage/{mod,read,rent,renew,write}.rs`, `hvm/src/backend/services/storage.rs`, `hvm/src/gas/schedule.rs` and `protocol/base/src/action_runtime.rs`. Arithmetic and fault classes inherit their authority from the cited premises. Confirm current profiles before freezing.

