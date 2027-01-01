# From a shared record to the confirmed ledger

The [shared-state cases](../catalog/shared.tsv) carry one business state through a sequence of signed transactions. Use the [numeric bindings](examples-12.tsv) to join individual predictions to the complete partitions.

| Topic | Local source | Profiles | Steps | Intervals | Independent check |
|---|---|---:|---:|---:|---|
| [DBL](../topics/DBL.md) | [TALLY](../hvm/double-reuse.tsv) | 8 | 3 | 106 | Recover the named allocations before seal clears both slots |
| [RSP](../topics/RSP.md) | [GRANTY](../hvm/grant-reuse.tsv) | 10 | 2 | 154 | Track which order received each payment under the same grant |
| [HND](../topics/HND.md) | [HANDY](../hvm/owner-reuse.tsv) | 9 | 3 | 363 | Keep the original quote through the approval and owner change |
| [RID](../topics/RID.md) | [TICKY](../hvm/ticket-reuse.tsv) | 9 | 2 | 108 | Attribute each price and approval to the correct buyer |

Every profile starts at ROOT. Its state labels include the history needed to assess the promise. Two labels can have identical physical records. The 731 intervals partition 226 combinations of profile, step and incoming state. Each set spans every integer y from 0 through 10000000000 where y is P's spendable balance after reserve. Every accepted nonfinal successor has the complete next partition. Every rejection retains the prior state, including its prior goal before block rollback.

- `decision` describes the itinerary through the first decisive failure. A caught refusal is internal to a local trace.
- `goal` in a local table assesses the accumulated agreement immediately after that attempt, before any rollback of the containing block. An allowed fallback can fail the customer's order.
- At the confirmed head use the goal of the last retained business state, with MISS at ROOT. Of the 327 primary histories, 86 accept and fulfill, 112 accept and miss, 7 reject with a fulfilled prefix and 122 reject and miss. These counts describe selected examples.

## Cash and context

Use strict chain 0, H=900000 on a valid parent 899999, valid blocks with room, fresh identities and all required signatures. All business bodies are type 3. The full signed forms bind the 500 zhu floor, 10000 ordinary fee and no rebate. Use [the live-read conventions](READS11.md) for reserve E, respectively 3263500, 3492000 and 55955500 at bytes 57, 58 and 99. All work fits the smallest budget. Negative y means RESERVE with no business instructions.

For U=C+R+S+J an accepted step consumes **cost = 10000 + 500U − delta** from P. Refund E−500U before fee collection. RSP may credit 2000. The HND edit burns another 550000000 on success and has negative delta. Include the HND update totals. A rejected step has only attempted work. Expand [BASE](../ACCEPTANCE.md) once per retained transaction. Reset snapshots, meter, proof bindings, cache and callback queue each transaction. Keep contract data, account movements, links, edition and approval history from earlier successes within the candidate.

The extra transfers below explicitly extend the itineraries. Use a separate ordinary donor D, a distinct ordinary miner M opening at zero and the same P. Each transfer is a fresh type 3 with its payer as sole main and signer, a direct kind 1 payment to the other ordinary party, canonical amount, byte 57 and fee 10000. No hook, selection or VM charge. No request queries time, transaction identity, earlier fees or mining history. Assume the same rules at all reached heights through 900003. The full-price edit remains invariant under the HND premises.

## All openings and one optional credit

Take x in 0..9000000000 before the first reserve and g in 0..100000000. D starts at 200000000. When g is positive insert G, D→P for g, immediately after business step 1. A first failure prevents it. Write z=x+g. Let F be total net sponsor cost of preceding successful business steps.

    i = 1    y = x − E1
    i > 1    y = z − F − Ei

All costs here are positive, so every nonnegative y fits the source domain. For each of the 630 independent gas assignments, intersect each first interval translated by E1 with the x range. Start z between that lower x and that upper x plus the maximum credit. At each later step intersect z with [lo+F+Ei, hi+F+Ei] or z≤F+Ei−1 for RESERVE. Apply the first reserve check to x. Stop on the first refusal.

The [7214 cells](paths-12.tsv) keep inclusive x and z bounds plus **0≤z−x≤100000000**. For bounds [l,h] and [d,f] the credit range is [max(0,d−h), min(100000000,f−l)]. Given g choose any x from max(l,d−g) through min(h,f−g). Zero credit intersects 5359 cells. Prefix counts local successes before block rollback. States includes ROOT. The U and delta lists follow attempted business steps.

Count points by the triangular formula in [the balance derivation](READS11.md) using l,h for x and d,f for z. Independently sum full columns and the linearly shrinking part. Each assignment totals 9000000001 × 100000001 inputs. Zero-credit slices cover 0..9000000000 exactly once. Use arbitrary precision for large counts.

### Every block boundary

The [6534 plans](plans-12.tsv) distinguish credit 0 (absent) from 1 (all positive amounts). Order the transactions as 1,2[,3] or 1,G,2[,3]. Each gap independently joins J or confirms C. Confirm the last block on success. On rejection keep only blocks confirmed strictly before the failed block. Unreached gaps still identify the requested input. The four counts separate acceptance and fulfillment. When both are possible together choose the least credit in class, then the least opening at that credit. The [179 changes of goal](cuts-12.tsv) cover every flip of a single J to C within a cell and credit class that alters fulfillment. Only RSP can retain an already fulfilled obligation across rejection here.

For retained business steps I, retained G flag e and b confirmed blocks, the amounts in zhu are

    P = x + e × g − sum(cost_i for i in I)
    D = 200000000 − e × (g + 10000)
    fees = 10000 × (size(I) + e)
    M = 800000000 × b + fees
    gas burn = 500 × sum(U_i for i in I)
    head = 899999 + b

P+D+M+gas burn equals x+200000000 plus rewards and retained business deltas. Check counterparties, edit burn, physical keys, revisions, rights, events, IDs and BASE separately. Multiply zhu by 100 for u238. No identity, event or fee from a lost block publishes.

### Equal balances, different obligations

[Matched results](matches-12.tsv) compare the same profile and x, no credit and one joined block. Increase exactly one gas byte, leaving the other gas bytes fixed. Intersect zero-credit cells. Keep two acceptances with equal summed U, equal summed sponsor delta, identical topic-specific kept projection and opposite goals. This yields 66 intervals, 40 DBL, 4 RSP and 22 HND. Add x−x_lo to P_lo for any other opening. IDs, signed inputs, refunds and intermediate states can differ. The comparison never asserts equality of the entire database.

## Every sequence with funded reserves

[Reachability](reach-12.tsv) classifies every local interval. [Routes](routes-12.tsv) enumerate every path from ROOT to the first body rejection or final step with reserves funded. Branch over every interval and follow accepted successors. This yields 703 ID sequences. For independent y values multiply reached inclusive lengths by 10000000001 for each unvisited step. The sum for a profile of length n is exactly 10000000001 to the power n.

| Class | Complete paths | Local intervals by easiest access |
|---|---:|---:|
| NO_CREDIT | 430 | 537 |
| ONE_CREDIT | 125 | 19 |
| ADJUST | 148 | 175 |

Look for each exact ID path across all cells in the first funding model. Minimize g, then gas tuple, then x. NO_CREDIT admits zero. ONE_CREDIT needs a positive amount. ADJUST has no such cell. All 148 ADJUST paths involve HND. This limit applies to the chosen budgets, opening range and credit placement. For an individual interval use the easiest class across all paths containing it.

### Constructive funding

The right side of routes uses a **separate construction** with all bytes 57 and D initially holding 40000000000 zhu. Open P with E(57)+the first component of y_vector. Opening, gas, witness and min_credit on the left apply only to the earlier search. The y_vector takes the lower endpoint of each reached interval. The following procedure works for any integer vector in that path. Confirm each business step separately. Put the gap transfers in the next business step's block so they are lost together on rejection.

Let p be P after the previous successful step and b=E(57)+the next desired y. Each transfer charges its own sender 10000.

| Condition | Gap transfers in order |
|---|---|
| b=p | None, written = |
| b>p | D sends b−p to P |
| p−b>10000 | P sends p−b−10000 to D |
| 1≤p−b≤10000 | D sends 10001 to P. P then sends p−b+1 to D |

A plus in moves denotes payment to P, a minus payment from P, a slash separates two transfers and > separates gaps. In the last row P ends at p+10001−(p−b+1)−10000=b. Each amount is positive. At every P debit b is at least the reserve, leaving room to pay the fee after refund. Two gaps need at most two top-ups each bounded by 10003263500 plus fees. D has ample reserve. The split columns include all confirmed transfers and the surviving business prefix. Failure of the last block also restores D. Gas burn excludes the full-price edit burn included in split_delta.

[ROUTEZ-0334](routes-12.tsv) starts with y=0, books one, funds the edit with 550212000 and supplies another 700215000 before the new quote. It delivers three against one. All 703 paths have numerical constructions under the stated deployment, authorization and funding premises. No actual chain execution is inferred.
