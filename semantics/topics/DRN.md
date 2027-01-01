# DRN · How much callback work can a retry afford?

[108 primary cases](DRN.tsv) select from [432 boundary histories](../hvm/drain.tsv). The [444 interval rows](../hvm/drain-bounds.tsv) also specify an exact decision for any integer padding in the indicated range by formula. The pad changes no business state. Its purpose is to make even a one-unit charging difference observable at cleanup.

## DRN-R01 · A complete first group

Use [CBK-R08](CBK.md) at H=900000 with **new** immutable local contracts for every independent setup. There are p distinct pairs Xᵢ,Yᵢ in order, 1≤p≤6. Each X starts at 1 HAC, each Y at zero. Pre-fund from a setup signer through the separate accepting Payable of X. Each deployed record is at most 2048 encoded bytes, with no parents. Use main P, independent miner M, type 3 with fee 10000 zhu, gas_max=99 and a valid distinct identity. Sufficient prior HAC and no unrelated actions. No earlier callback or status data. No transaction witness is required for these contract senders. Use the literal mainnet bytecode forms below.

    Pad(w)
    S11[ S22[Batch, Vote], Alternative ]

- Pad(w) is [CAP-R03](CAP.md) W(w,f), unwrapped kind 44. Use floor(w/16) groups of P1 P1 P1 MULDIV POP, then w mod 16 NOPs and PFALSE RET. It costs w+50 compute, no resource or storage and empties the working stack at each group. Here w≤17186, so the pad occupies fewer than 5400 instruction bytes. Pad is top-level and creates no handle or registration.
- Batch is a kind 44 Main paying Xᵢ→Yᵢ 1 HAC each via inline PBUF and kind 14 ACTION pairs then END. Direct is the same p individual kind 14 transfers as children of S(p,p). Use [CBK's exact hooks](CBK.md). Each Permit and Payable registers a Nil item, then returns normally. In addition X₁.Permit **after** its Nil registration executes n literal distinct new-and-defer groups with one-byte kinds 01 through n. Each Deferred consists of END only. 1≤n≤74. No other code, logs, IR, state reads or return conversions.
- Vote is a separate kind 44 Main. In **keep** it runs PFALSE RET. Alternative is Direct and is skipped. First group bitmap 03 and outer 01. The whole tree must be legal before execution. In **direct** and **again** Vote runs PTRUE RET. Both votes cost 50 compute. The first Batch has already paid and registered. Its group now fails to reach two successes.
- Under a losing group restore the p business payments, all 2p+n registrations, seen membership, live kinds and cursor. The cache and paid work remain. The transaction already entered HVM at Pad. This is a warm restoration. Even when 2n exceeds 128 the proposed second attempt needs only n fresh creations, since the first group restored the creation count. A policy counting attempted creations across a restore would change the first failure for n>64.

## DRN-R02 · Repeat from the action tree

Direct retries by S(p,p) over the p direct transfers. The first group spends three edges including entry to S22, and the alternative spends 1+p more. Only the second group remains with p success bits and outer 02 when accepted. There is no second batch Main. Each direct hook starts without a suspended Main. This distinction cannot alter the chosen programs, which never attempt ACTION in a hook.

## DRN-R03 · Repeat from Main

Again retries by one fresh Batch and uses four edges total. Both retries must encounter identical payments, registration order and fresh IDs. Again adds g=49(p+1) compute and 6p resource relative to Direct, and saves p×40 transaction gas. Saving attempt gas cannot raise the compute ceiling.

Let h=198p+34n count all synchronous hooks for one pass. There are k=2p+n callbacks. First Batch costs b=h+g. Pad and Vote together contribute w+100. Let C be total compute **demand** if every Deferred settles.

    keep    C = w + 100 + b     + 81k
    direct  C = w + 100 + b + h + 81k
    again   C = w + 100 + b + b + 81k

The queue in registration order is X₁∅, X₁#1 through X₁#n, Y₁∅, then Xᵢ∅,Yᵢ∅ for i=2…p. Drain from the right. Only this last surviving series is invoked. The ∅ symbol denotes a Nil registration. In the table the integer after # is a captured ID.

## DRN-R04 · Paid END, unpaid base

Let c=C−81k be compute before cleanup. Every indicated history can pay c. Define a=18009−c, t=min(k,⌊a/81⌋). Exactly t complete. If t<k and a−81t is positive, the next END fits but its 80-unit base fails. Paid compute is c+81t+1. Do not count this callback as finished. The outer success bitmap is provisional and no pair keeps a delivery. DRAIN-410 completes 84 registrations and pays one more END at 17930. Only 79 remain for the base. The X₁ Nil callback never starts.

## DRN-R05 · Unpaid END

If t<k and a=81t, no compute remains. The next attempted END fails and the base also cannot settle. Charge neither. DRAIN-413 has 85 completions and a failed X₁ Nil END at 18009. The paid prefix can therefore be greater than in DRAIN-410 although w is one smaller.

## Resource, settlement and coverage

Let Lp be the actual first loads, summing 32+ceil(raw size/64) once per distinct contract. No second load charge follows rollback. Resource in keep is 22p+34n+Lp. Direct adds 16p+34n and again adds 22p+34n to keep. Thus R≤44×6+68×74+128×6=6064, below 6100. No space, transaction or storage limit binds first. At most twelve loaded owners, 86 surviving registrations, one-byte kinds and two nested selection levels are required. All payments are funded again after restoration. Check actual deployment bytes and code boundaries independently.

The two columns ending in `plus_load` contain the additive constant before Lp. Add Lp to paid R in every history. Add it to retained gross only on acceptance. Gross equals C+R plus 40 per attempted edge, with no rebates. Each successful X loses 1 HAC and its Y gains 1 exactly once. P pays 10000 zhu and 500 zhu per gross unit. Credit M 800010000 zhu. Apply [BASE](../ACCEPTANCE.md). A rejected candidate has no new fees, rewards, identities, surviving bitmap or payment. Record the last paid step and entry base separately even on rejection.

For each (p,n), let D=18009−C_direct(w=0). Evaluate all integer w from D−g through D+82 inclusive. These endpoints leave at least zero compute before cleanup even in again, since 81k≥g+82. Define slack s=D−w. Keep admits all g+83 values, direct admits s≥0 (g+1) and again admits s≥g (one). No other integer in this interval pays the complete demand. The interval table covers 404262 route and pad combinations by 444 triples of bounds, giving 233544 acceptances and 170718 rejections. These are analytical counts. The same table gives independent maximum w for each route, even outside the chosen interval, subject to encodability.

The explicit table samples p=1…6, n in {1,37,74}, all routes and s in {−82,−81,−80,−1,0,1,g−1,g}. Of these 432 placements, 234 accept, 180 miss a base and 18 miss END. The rows and primary comparisons are subsets of the intervals. Count none twice.

## Design review

A queue can be small enough to register and too expensive to finish. The number of live registrations has already fallen after rollback when this becomes visible. A price quote should retain paid prefix costs and reserve room for surviving callbacks under every applicable component cap. A single total or queue count cannot express the difference between a direct and a nested retry. This is a budgeting recommendation. Whether a protocol should check callback affordability earlier would require a separate rule for unknown bodies and changed failure timing.

See [INT](INT.md), [AST](AST.md), [CBK](CBK.md), [CAP](CAP.md), `hvm/src/machine/transaction.rs`, `hvm/src/machine/runtime/deferred.rs` and `protocol/base/src/action_runtime.rs`.
