# Round 10 · Can the next signed transaction still deliver?

One sponsor has exactly 5547000 zhu. Wages arrive, a deposit settles, and the next request locks the maximum gas charge. The vault releases 3000000. The signed forwarding payment needs 3000001. It misses by a single zhu. What remains at the head?

| Gap after wage | Gap after deposit | Confirmed operations | P at the head | Right to draw |
|---|---|---|---:|---|
| Join | Join | None | 5547000 | Absent |
| Join | Confirm | Wage and deposit | 3263500 | Live |
| Confirm | Join | Wage | 9537000 | Absent |
| Confirm | Confirm | Wage and deposit in separate blocks | 3263500 | Live |

In all four the draw and clearance disappear. One more opening zhu lets all three requests settle. See [HFL-020 through 022, 030 and 034](../topics/HFL.tsv). A logical right described as absent here has a **present zero** status byte. Its future use also requires liquid gas escrow.

The [cash guide](CASH10.md) explains the arithmetic and publication rules. Start with [307 pinned examples](examples-10.tsv) to recover the initial cash, final height, stop and balances for each [primary case](../catalog/round10.tsv).

## What changed across the four models?

| Topic | Cases | Fully funded steps | Schedules | All three accepted | Accepted and MET | Rejected with MET retained |
|---|---:|---:|---:|---:|---:|---:|
| [HFL · wage, deposit and withdrawal](../topics/HFL.md) | [89](../topics/HFL.tsv) | [496](../hvm/float-sequence.tsv) | 192 | 144 | 96 | 0 |
| [EDT · old approval and inherited dispatch](../topics/EDT.md) | [72](../topics/EDT.tsv) | [308](../hvm/edit-sequence.tsv) | 144 | 64 | 56 | 0 |
| [RXP · rent generation and check-in](../topics/RXP.md) | [72](../topics/RXP.tsv) | [338](../hvm/rent-sequence.tsv) | 168 | 65 | 22 | 0 |
| [SGX · script grant and deadline](../topics/SGX.md) | [74](../topics/SGX.tsv) | [404](../hvm/grant-sequence.tsv) | 144 | 113 | 41 | 2 |
| Total | 307 | 1546 | 648 | 386 | 215 | 2 |

Each of 27 profiles fixes a parent and three requests. Each has six permutations and four block layouts. Fully funded means 100 HAC at the opening. Labelled schedules include unreached suffixes. Of 386 completed schedules, 171 miss the agreement. Of 262 rejections, two preserve a confirmed script payment meeting the agreement. The examples include deliberately incomplete or inconsistent programs. Their counts cannot estimate failure rates in production. The primary sample itself has 180 ACCEPT and 127 REJECT, including selected shortfalls at smaller openings.

## Three findings worth inspecting

**The cheapest completion can ship the wrong amount.** In [PLANX-0217](plans-10.tsv) the LIVE profile needs 133642500 zhu for ABC at 57-57-57. It books two, replaces the inherited quote, then dispatches one. At this opening no permutation can complete with the correct quantity. Another 500 zhu admits BAC, which books and ships one. The new record is one cold-load unit more expensive at booking. KEEP instead dispatches the stored promise. See [EDT](../topics/EDT.md). Across 729 profile and budget combinations, 468 permit a compliant completion at the minimum opening for any completion, 153 require more and 108 have no compliant completion. Those 108 include 27 with no completion at all.

**A cut can change the body itself.** In [CUTX-0346](cuts-10.tsv) the LAST lease has 21 live credits at H. Issue before renewal and check in, BAC. With JJ a restored trial deletion, receipt, renewal and use can settle on the same original lease. With CJ, the next-height renewal sees an exhausted original. The issue remains confirmed. The three-letter outcome changes under all 27 budget assignments, once enough cash is available. Out of 648 single-cut comparisons, 93 change at least one modeled step, 49 preserve the step results but change the retained prefix, 199 cannot reach a successful added cut and 307 have only layout differences under the funded comparison. The [cut table](cuts-10.tsv) also compares all opening ranges. In 384 schedule-and-budget comparisons only the joined side can complete at some opening, in 108 only the more divided side can.

**The same physical records and bills can conceal different performance.** The [five paired histories](twins-10.tsv) compare completed requests in each fixed profile. Four pairs concern original-lease renewal before check-in. In LAST, ABC and BCA with JJ leave exactly the same two rent records and a missing receipt. P pays 2154000 zhu in either order. Only ABC had renewed at check-in. In the fifth pair, LOOSE with CC pays two HAC at H+1 in ABC or H+2 in CAB. The script and receiver balances, grant key, receipt, P charge and miner income coincide. CAB misses the signed deadline. The retained transaction order or height distinguishes each pair. This is a comparison of selected records and charges. It makes no assertion that block bytes, IDs or the entire state DB coincide.

## How much has been derived?

[17496 funded paths](cash-10.tsv) combine each of the 648 schedules with all 27 assignments of gas bytes 57, 58 and 99. The opening x ranges over all whole zhu from zero to 100 HAC inclusive. The same requests and business state are held fixed when the gas bytes change. Each row contains the exact disjoint intervals for that whole range. The 56906 intervals split into 31390 reserve failures, 7696 business-funding failures, 324 final fee failures, 7074 intrinsic rejections and 10422 full completions. These are counts of intervals of unequal size.

A second derivation in [2022 budget ranges](boxes-10.tsv) starts from opening cash and derives all acceptable budget assignments independently for each request. We checked both calculations against the step records, including the failed block's opening and the retained bill at every range endpoint. [The method](CASH10.md) states the conditions that allow this inversion. No node or test was run. All new cases remain ASSUMED and MODEL.

## Limits and next priority

The profiles assume no sponsor-balance-dependent branching and no choice that can catch a mandatory P cash shortfall. The only height movement is a one-block confirmation. Each setup has one focal payer and a separate miner. This closes the listed cash domain under those assumptions. It leaves open what happens when a change in available balance deliberately selects a different business path. The next useful step is to derive the exact balance observed before a tentative payment, inside each hook, after a caught refusal and before the final refund, then use that observation to choose the outcome. In such programs extra opening cash may itself change execution. A single fully funded trace would be insufficient.

See [design review](DESIGN.md), [decision register](DECISIONS.md) and the prior [single-transaction meter study](ROUND9.md).
