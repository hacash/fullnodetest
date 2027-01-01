# Reconstructing live balances, paired orders and published state

[Round 11](ROUND11.md) separates three questions. What can an entry read while the transaction is running? What did it promise to deliver? Which effects are still present at the confirmed head? Derive the business obligation from each topic before using a row's verdict.

## Input and units

Use full checks on chain 0 at H=900000, valid ancestors and time, ample block capacity, an ordinary reward to a distinct miner M opening at zero and the funded parent from the chosen topic. Use fresh type 3 bodies, IDs and signatures with fee 10000 zhu, zero marks, no unrelated activity, extra9, rebate or special burn. P is the ordinary main signer. Apply the other signer and code requirements in each guide. Rebind identities when any signed field changes. These are conditional constructions. Valid prior deployments, byte commitments, parents and signed wire images still require independent evidence.

One HAC is 100000000 zhu. Use exact whole zhu for the modeled cash positions and arithmetic. All billing sizes here exceed 20 bytes, so the 500 zhu floor binds. Let x be the opening of P, E the reserve and y=x−E. The fee comes out after the refund. For the sequencing and pricing assumptions see `protocol/protocol/src/exec/{standard,gas}.rs` and `protocol/base/src/types/transaction/billing.rs` in the workspace. Negative y stops at reserve with zero VM work. The single-program interval domain is **0≤y≤10000000000**. Its largest x exceeds 100 HAC. The fixed-opening comparisons below use a separate bound on x.

| Gas byte m | Budget B | Reserve E in zhu |
|---|---:|---:|
| 57 | 6527 | 3263500 |
| 58 | 6984 | 3492000 |
| 99 | 111911 | 55955500 |

Each live read uses a 22-byte literal comprising the 21 raw bytes of P and Fold64 serial 1, followed by ACTVIEW 03 for BalanceFungible, kind 0603. Expect U64 whole zhu. PBUF costs 1C and 1R. The operation adds 32C, 2R for the request and 1R for the response. No extra9 applies. The read costs **33C and 4R** every time it executes. Using a value that was already on the stack makes a different prediction. An attempt can see a tentative transfer before that transfer is restored. A later fresh read sees the restored funds. An already paid instruction stays in the bill within that transaction.

For local work U=C+R+S+J, the largest gross among all 286 intervals is 2796. Each dimension fits. Even at m=57 every successful action path refunds at least 1865500, enough for the ordinary fee. Hence the program outcome at a given y applies to all three budgets. These programs have no gas-dependent instruction or identity-sensitive branch apart from the fixed roles. A byte change at a fixed **x** changes the input y.

## Recover one execution

| Guide | Trace source | External obligation |
|---|---|---|
| [LIV](../topics/LIV.md) | [LIVER](../hvm/live-reads.tsv) | Deliver the largest affordable booking with delivery paid and at least 60 spendable before refund |
| [PIV](../topics/PIV.md) | [LOCKR](../hvm/script-reads.tsv) | Reimburse 2000, pay the merchant 8000 and confirm that receipt |
| [RDR](../topics/RDR.md) | [BACKR](../hvm/resume-reads.tsv) | Dispatch two passes as counted by the surviving instruction |
| [TIL](../topics/TIL.md) | [MSGR](../hvm/message-reads.tsv) | Deliver one stamped purchase at exactly 2 HAC paid by I |

For a topic and profile, take the unique inclusive [lo,hi] containing y. Each table covers every integer exactly once per profile. Substitute y in all reads and receipts. The constant part of the trace includes the order, branches, charges and formulas for amounts. The stored value itself can vary. Start with the complete set of comparison thresholds including shifted tentative credits, debits and the independent agreement. For each possible affine read y+c split at l−c for a lower limit l and h+1−c for an inclusive upper limit h. Split also at any direct affordability or obligation boundary. Within a remaining band the first branch is fixed. Induction on the reached instructions fixes all later offsets, restoration points and decisions. The guides supply the concrete predicates and exceptions such as an absent message. Keep a changed read path even when it costs the same.

The common first 16 fields give ID, profile, endpoints, decision, earliest decisive stop, C/R/S/J, signed business change of P, effect label, goal, read path, retained record and losses. A caught refusal can precede the decisive stop. Fields after lost belong to the topic. A rejecting row has zero retained delta and MISS. An effect code on such a row can describe the failed attempt. Only retained deliveries count. `MET` is an application judgment under the named promise. `MISS` alone gives no reason to reject a block.

On local acceptance let **cost=10000+500U−delta**. P closes at x−cost. On rejection of a single candidate P keeps x. The [335 bindings](examples-11.tsv) link every [primary case](../catalog/round11.tsv) to a source row and give exact gross work, published refund, burn, ordinary fee and final P and M in zhu. The binding uses m=57. For a rejected block every published charge and refund is zero, regardless of work attempted. Apply [BASE](../ACCEPTANCE.md) only to retained transactions.

### Reading the comparisons

- [Profiles](profiles-11.tsv) merge adjacent integers by verdict, by fulfillment and by accepted misses separately. A dash denotes the empty set. `sample_y` is the first rejected integer immediately following a success. Otherwise use the end of the first trace, or zero for a constant profile. `witness` points to that trace.
- [Turns](turns-11.tsv) compare the two integers straddling each internal boundary. Both openings include E(57). The signed cash change includes the extra opening zhu. U is attempted work, including on rejection. A fresh candidate starts from its own parent on each side.
- [Reserve changes](reserves-11.tsv) intersect the two shifted trace partitions at identical **x from 0 through 10000000000**, including the initial reserve shortfall. Each profile and increasing byte pair covers that domain once. `close_change` is high-byte closing P minus low-byte closing P. For either failure use cost zero. The result holds throughout the row.
- For both tables classify in order. BOTH_REJECT has no success, OPEN gains acceptance and CLOSE loses it. For two successes use ACTION for a different effect code, GOAL for a different obligation result, COST for a different net bill, TRACE otherwise. Compare the trace IDs even in TRACE, which also permits the very same trace under both budgets. Equality of effect codes leaves exact receipts and read evidence to check separately.

### Recount from the threshold sets

The following arithmetic check starts with the declared cut points, independently of the interval endpoints. Include zero and 10000000000 in every profile. For each listed cut b take b−1 and b, keep in-domain points only and remove duplicates within a profile.

| Topic | Candidate cuts across the profiles | Distinct profile and y points |
|---|---|---:|
| LIV | 12, 68, 80, 120, 132 and each of 20, 48, 80, 100, 120, 132 shifted by either 0 or 12 | 336 |
| PIV | For every K, Y and D window of that profile, shift the low and one above the high by subtracting each of 0, 2000 and 6000 | 222 |
| RDR | 10000, 100000, 250000, 3500000, 4000000, 56000000 | 154 |
| TIL | 1, 1000000, 6000000, 6000001, 5000000000 | 120 |

These 832 points include both ends of every trace. For each, re-evaluate the agreement separately from acceptance. In LIV use the first eligible size in the program and then the final floor. In PIV calculate candidate eligibility by intersecting the party windows and subtract earlier wins before the audit. In RDR count the tariff thresholds passed and apply the vote to the actual operand. In TIL reconstruct the top-level list and stop at the first failing check. Cross-foot the four charge components from the fragment prices and reached work. All decisions, goal flags and sums agreed with the interval tables. This checks arithmetic against the same assumptions about instructions and pricing. It cannot establish those assumptions or the existence of the parents.

## Compose two independently funded orders

Choose an ordered pair from the 48 profiles with repetition and independent bytes m1,m2. Share only P and M. All other business roles and state are fresh for each order, even for repeated profiles. Rebind contract addresses, literals and dependencies at identical lengths. In particular each PIV clone has its own V literal in the lock and its own derived X with a fresh opening and the same empty proof path. Use distinct valid transaction times or other fixed-width signed fields if needed for uniqueness. Recreate the transaction-local proof registry, caches, meter, callback queue and snapshots at each new transaction. Ignore the optional observation transactions in the standalone cases. Neither order reads height, coinbase, previous IDs or the other order's contracts. A second order at H+1 can therefore reuse its source prediction with a different sponsor balance.

Let r=y1 range over **0..9000000000** and the intervening credit g over **0..100000000**. The first opening is x=E1+r. A separate ordinary donor starts with 200000000 zhu. For positive g include G, one fresh transaction of the donor as main and signer paying P exactly g by one direct kind 1 transfer with canonical amount. It uses byte 57 and the same fee, fits its reserve and transfer, calls no hook and uses no VM work or selection edges. It refunds the reserve and costs the donor g+10000. For g=0 omit G entirely. No zero transfer is needed.

A failure of the first order ends the itinerary. After first acceptance compute

    p = E1 + r − cost1
    d = E1 − E2 − cost1
    y2 = p + g − E2 = r + g + d

A negative y2 is the second reserve failure. Otherwise the source contains it, since y2≤9000000000+100000000+55955500−3263500=9152692000. On second acceptance the final P is p+g−cost2. Earlier successful work in the same candidate can still be lost on second failure.

### Count every input without sampling

Each [pair row](pairs-11.tsv) fixes two profiles and bytes. Intersect each first trace with [0,9000000000] to obtain [l,h]. First rejection consumes its whole rectangle with g in [0,Gmax] as one cell. On success intersect with the strip **lo2−d ≤ r+g ≤ hi2−d** for each second trace, plus r+g≤−1−d for reserve failure. A cell is a nonempty intersection with integer coordinates. A translated strip can cut a rectangle diagonally. The counts are exact integers. Keep decimal strings or arbitrary precision when importing them.

Let T(z)=0 for negative z, otherwise (z+1)(z+2)/2. For Gmax=100000000 the number of points with r+g≤z in a first rectangle is

    F(z) = T(z−l) − T(z−h−1) − T(z−l−Gmax−1) + T(z−h−Gmax−2)

Subtract F(lower−1) from F(upper). Independently, sum min(Gmax+1,max(0,z−r+1)) for r=l..h by splitting into the full part, descending arithmetic progression and zero. These agree for every counted cell. The five counts `fail_first, fail_escrow, fail_body, accepted_miss, both_met` sum to (9000000001)(100000001) per row. The fourth means both transactions accept and **at least one** promise fails. `no_credit_cells` counts cells meeting g=0. The two no-credit unions give r where both accept or both fulfill. All counts describe inputs, without multiplying them by possible block placements.

### Find the exact credits for two deliveries

In [funding](funding-11.tsv) fix only the ordered profiles. For every pair of MET intervals and byte assignment the permitted grant is the intersection of **[lo2−h−d, hi2−l−d]** with [0,Gmax]. Every integer in it works for r=max(l,lo2−d−g), which also satisfies r≤min(h,hi2−d−g). Merge touching intervals across all choices. `grants` is the union. Each g may require a different opening or budget assignment. `min_g` is its minimum. Larger grants can fail. Choose the smallest m1, then m2, then x at that minimum. The linked pair and traces give a concrete witness.

| Class | Meaning |
|---|---|
| NO_CREDIT | g=0 works for some opening and byte pair |
| CREDIT | Both can fulfill but require positive g |
| NO_FIRST, NO_SECOND | The indicated order cannot fulfill individually, giving NO_FIRST priority if both are impossible |
| SHORT | Every attainable y2 after a first fulfillment lies below the needed intervals. Use g=100000000 at the closest approach |
| EXCESS | Every attainable y2 after a first fulfillment is too large. Use g=0 at the closest approach |

For SHORT and EXCESS record the smallest absolute distance to any second MET interval as signed `gap`, target minus actual y2. Break ties by bytes and opening. `trace2` describes the actual outcome at the closest approach. The one-sided claim was checked across all pairs of qualifying intervals and budgets for each such row. It need not hold in a different family. The other missing coordinates use a dash.

### Lose a second acceptance after one extra zhu

[Loss](loss-11.tsv) takes every COST turn and every second profile at **equal bytes** m1=m2. Here the reserves cancel, so each comparison holds for any of the three common byte choices. Both first effects, their signed business changes and goals match. For each side translate all second trace endpoints into g using y2=r+g−cost1, including the reserve failure. Intersect the partitions, retaining exactly the bands where the left second order accepts and the right does not. Left and right y2 are evaluated at credit_lo. Add the same g−credit_lo to both. The change in availability equals 1−paid_change. This table targets that one direction, excluding changes of first delivery and unequal budgets.

## Confirmed state

Use [the 63 worked ledgers](settlements-11.tsv). `source` names a loss or funding comparison. Neighboring inputs deliberately extend beyond its matching interval. `link` gives the precise pair. `after_first` is provisional, and `published` lists the transactions actually retained in order. The letter G denotes the donor credit. The final goals always refer to confirmed deliveries. The ledger labels are local to this section.

| Placement | If both orders succeed | If only the second fails |
|---|---|---|
| JOIN | 1,G,2 at H | Nothing publishes |
| AFTER_1 | 1 at H, then G,2 at H+1 | Retain 1 at H |
| AFTER_G | 1,G at H, then 2 at H+1 | Retain 1 and G at H |

Omit the third placement if G is absent. Stop at first failure. A first rejection retains nothing in all placements. The placements span one block or one cut, excluding three separate blocks. At the original head 899999 all business records retain their initial values. For each retained order apply the topic's kept record with actual y substituted and its correct inclusion height. Every other order retains its parent state. Restore all unconfirmed events, status, balances, totals, registrations and IDs. Record each retained ID at its actual height and apply BASE. Credit M with 800000000 per confirmed block plus 10000 per retained non-coinbase transaction. Gas burn is 500 times retained U. In u238 multiply the zhu totals by 100 for fees paid, fees credited, gas burn and the corresponding loss. Require exact agreement of the two P positions, donor, miner, all counterparties and stored bytes. An independent conservation check is

    P_close + donor_close + M_close + burn
      = x + 200000000 + 800000000 × confirmed_blocks + sum(retained order deltas)

For local evidence capture each balance request and reply, saved operand, tentative credit, selected bitmap, owner and value of each status write, restored snapshot, retained charge, final callback and the earliest decisive failure. Compare those with the promised quantity derived from the opening. A final balance alone cannot establish the read path. Consult [the evidence boundary](BASELINE.md) and [acceptance requirements](../ACCEPTANCE.md) before using a predicted result as an oracle.
