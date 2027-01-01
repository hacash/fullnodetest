# Five transactions in every order

[order.tsv](order.tsv) enumerates 480 DERIVED, MODEL candidates using CHN-R01–04, ordinary payments and a top-level floor. Bind five distinct identities, complete signatures and the same parent for sibling comparisons.

Height 810001. Ordinary B, C, P, M, E and F initially hold b, 1, 20, 10, 0 and 0 HAC, respectively. K is unused. All widths and counters have room. Each type 2 transaction has gas_max=0 and P as main payer, fee 0.01 HAC, no extra burn. M mines. O and X also carry B and C signatures. D carries B's signature. Assume valid headers, times and coinbase.

| ID | Transaction | Predicate |
|---|---|---|
| I | P→B 3 HAC | P has reserved sufficient funds |
| O | B and C lock 3 and 1 in new K, in that order | B liquid ≥3 and C liquid ≥1 |
| X | Close K by agreement and return each principal | O occurred and both authorize |
| D | P sponsors kind 14, B→E 1 HAC | B liquid ≥1 |
| G | Check B ≥3 HAC, then P→F 1 zhu | Locked value does not count |

At any reached position B has **b + 3[I earlier] − 3[O earlier and X not yet earlier] − [D earlier]**. Each bracket is an indicator. This follows by tracking where each principal sits. Test the next predicate on that prefix alone. Stop at its first failure. `visited_and_B_before` records each reached transaction and the liquid balance before it.

| b | Accept | Fail O | Fail X | Fail D | Fail G |
|---:|---:|---:|---:|---:|---:|
| 0 | 2 | 27 | 35 | 27 | 29 |
| 1 | 10 | 30 | 45 | 0 | 35 |
| 3 | 30 | 8 | 57 | 8 | 17 |
| 4 | 50 | 0 | 60 | 0 | 10 |

At b=0, I must come first. D must follow X to avoid spending the lock or blocking O. G must fall between I and O or between X and D. Only IGOXD and IOXGD survive. At b=4 the lock can still block G in ten otherwise ordered candidates.

On 92 successes each identity points to the height. M gains 8+0.05, P pays 3+0.05+0.00000001. E gains 1, F one zhu, B gains 2 and C is unchanged. K retains an agreement-closed first round, ordered allocation and equal opening and closing heights. Net locked change and interest are zero. Opens and closes each increase by one. Pay and got each increase by 5×10⁸ u238. The same ordered pair may reopen version 2. Do not compare block hashes across orders.

The other 388 candidates publish nothing, including earlier markers, K and miner income. G failure skips its marker payment. The unreached suffix has no execution trace. From the original parent IGOXD must still open round one. Check order, B visibility, first failure, parent, version and per-account changes.
