# Round 7 · When does a promise become impossible to keep?

Consider two histories in [RQA](../topics/RQA.md). Both finish with ten HAC in the club, zero free member credits, two free guest credits and neither a hold nor an error. Each consumed two confirmed transactions. The promised totals are four member visits and two guest visits. Both histories remain within those limits.

| Position | Confirmed operations | Visits delivered | Visits still owed | Can the remaining visits be supplied? |
|---|---|---|---|---|
| QN-229 | Twin, Night | Four member | Two guest | Yes, Guest then Guest |
| QN-235 | Duo, Duo | Two member, two guest | Two member | No member credit remains |

Every future operation in the alphabet produces the same projected program responses from these two positions. The same Guest call honors the agreement on the first path and exceeds the guest grant on the second. [MATCH-046](histories-07.tsv) specifies both paths. Only the earlier booking evidence distinguishes them. Balances, stored counters and even a successful future withdrawal can leave the question unanswered.

The first irreversible choice came **one block earlier**. In CROSS, one Duo spends two member units while delivering one member and one guest visit. At QN-216 the two free member units cannot cover the three member visits still owed. A hold merely moves one of those units. The other requests cannot increase the combined free and held member supply. This proves the loss independently of enumerating successors. See [LOSS-127](loss-07.tsv).

## Four bounded models

| Guide | Primary | Profiles | Reachable states | Operations per state | Accepted edges | Rejected edges |
|---|---:|---:|---:|---:|---:|---:|
| [RQA · recursion and quota](../topics/RQA.md) | [74](../topics/RQA.tsv) | 3 | [276](../hvm/quota-nodes.tsv) | 7 | [1270](../hvm/quota-edges.tsv) | 662 |
| [GRT · renewed script authority](../topics/GRT.md) | [90](../topics/GRT.tsv) | 2 | [18](../hvm/grant-nodes.tsv) | 5 | [88](../hvm/grant-edges.tsv) | 2 |
| [EVO · inherited quotes and upgrades](../topics/EVO.md) | [72](../topics/EVO.tsv) | 5 | [78](../hvm/evolution-nodes.tsv) | 8 | [232](../hvm/evolution-edges.tsv) | 392 |
| [ORD · callback and payout order](../topics/ORD.md) | [94](../topics/ORD.tsv) | 5 | [294](../hvm/order-nodes.tsv) | 27 | [7800](../hvm/order-edges.tsv) | 138 |
| **Total** | **330** | **15** | **666** | | **9390** | **1194** |

The [new primary rows](../catalog/round7.tsv) include 275 acceptances and 55 rejections, 24 rules and 58 families. They select individual edges, each with the earlier state, conditional prediction, retained and forbidden effects, cost components and a follow-up. The [full catalogue](../catalog/cases.tsv) now contains 3526 primary rows in 55 topics. The first 3196 retain every field. Keep the 10584 graph edges separate from the [earlier finite products](MATRICES.md). A step can represent several transactions. Each of these graphs represents arbitrarily long finite words under its own assumptions.

## What to inspect first

1. **A second activation can consume the wrong right.** Compare RQA-001 through 004. The outer activation has to know which account the inner one charged as well as the value it left. In SAVE a correct service total can coexist with spare program credit. Ten positions already meet both promised totals and can still authorize excess delivery. QN-104 followed by Solo is one example.
2. **A renewed right has a specific beneficiary.** In GRT start with revoke,renew. Now try batch with both delegates signing. CURRENT refuses the old request, reaches final refusal on the fresh one and keeps the grant available. UNION spends one HAC on the old request, leaving a used marker. The fresh request never reaches its final review. Compare GRANT-0025 and GRANT-0065. [MATCH-049](histories-07.tsv) gives the harder comparison with equal final balances.
3. **Recovery of a read and preservation of history are separate.** In Lenient, DU in one block and D,U in two leave the same editions, stamp and public quote. The latter published a nine between sevens. Compare EN-017 and EN-019. DMU also stores nine in a one-time copy. The corrected live quote cannot replace it. A missing selector can instead leave an edit dependent on an old approval that can never finish. See EN-072 and EN-077 in Sealed.
4. **Reverse cleanup can change payment priority.** After J1,J2 the SUFFIX and FRONT programs have the same reserve. They disagree on who is first. P1 now distinguishes the releases. Comparing acceptance alone needs five operations, as shown in [LENS-061](observations-07.tsv). Trace J1,J2,P1,C1,L13. In SUFFIX, 1 is retired. The failed recall and the final attempted pair select alternatives. In FRONT, 1 was still pending and the recall frees it. Both bookings now succeed before the late vote rejects the block.

## How to use the results

- [Future routes](routes-07.tsv) give a shortest path from the start, the shortest remaining ways to finish, first possible breach, loss of all compliant completions, stable completion and a repeatable unfinished cycle when available. [Reconstruction](CLOSURE7.md) states every predicate and bound.
- [First loss of a compliant completion](loss-07.tsv) identifies 205 edges. All accept. Of these, 193 breach the promise immediately. The other 12 leave the current obligations within the stated limits but make full performance of the grant impossible under future ordinary operations. The 205 counts edges, including distinct ways to reach the same target.
- [Histories with the same records](histories-07.tsv) list all 211 pairs of distinct reachable nodes within a profile with identical selected program records. Under every same future sequence their Service and Records observations still agree. In 99 pairs one side has already breached the promise. In 100 pairs only one side can still complete it correctly. The extra pair is MATCH-046.
- [Shortest distinguishing sequences](observations-07.tsv) compare the initial positions of all 24 profile pairs within their own topics using four observation rules. The [comparison guide](CLOSURE7.md) explains why SUFFIX and MERGE agree on all four while their callback traces and charges still differ.

These are predictions about explicit programs and agreements. All additions remain ASSUMED and MODEL. No bytecode was executed or tested. The results give neither a protocol fault finding nor a universal proof about HVM. Exact activation, serialized candidates, current source binding, fee solvency, gas totals and independent approval remain prerequisites to an implementation verdict.
