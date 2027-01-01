# Round 9 · Can the selected transaction finish paying?

Two parties have already stamped a delivery. Both writes were affordable. The last return has run. Is the delivery final?

With [DMC](../topics/DMC.md) direct stamp and m=57, n=5170 fills the entire 6527-unit budget. At 5171, both SPUTs and both ENDs still settle. The last 80-unit base finds 79 left. The block loses the delivery, both stamps and all charges. There is no second choice at that point. See [DRAING-0001 and 0002](../hvm/drain-meter.tsv).

This round gives an exact price and a business outcome for each point in four bounded families. [Read the meter guide](METER9.md) to reconstruct the ranges independently. Each prediction remains ASSUMED and MODEL. No node was run, no transaction executed and no generated program admitted.

## Where to look

| Guide and question | Primary | Profiles | Series | Intervals | Accept | Reject |
|---|---:|---:|---:|---:|---:|---:|
| [LMR · Can one proof still fund the retry?](../topics/LMR.md) | [81](../topics/LMR.tsv) | 8 | 24 | [541](../hvm/lock-meter.tsv) | 122074 | 24350 |
| [DMC · Who pays for the last acknowledgement?](../topics/DMC.md) | [84](../topics/DMC.tsv) | 18 | 54 | [660](../hvm/drain-meter.tsv) | 102947 | 226507 |
| [RDM · Who can pay the fee after a restored deletion?](../topics/RDM.md) | [82](../topics/RDM.tsv) | 7 | 21 | [136](../hvm/redemption.tsv) | 97556 | 30565 |
| [RCL · Which owner and library resume after rollback?](../topics/RCL.md) | [84](../topics/RCL.tsv) | 41 | 105 | [2430](../hvm/recall-meter.tsv) | 537357 | 103248 |
| Total | [331](../catalog/round9.tsv) | 74 | 204 | 3767 | 859934 | 384670 |

The final two columns count integer points. Each series includes all 6101 operands from zero through 6100. There are 65 profiles at three gas bytes plus nine compute profiles only at byte 99. That gives 1244604 labelled points. Some differ only in unreached instructions. These counts are neither independent programs nor evidence about live transaction frequencies. The 331 primary examples are included in the ranges. They add 107 ACCEPT and 224 REJECT to the primary catalogue.

## Four questions for review

1. **Can an unused callback matter?** In RESCUE and UNUSED at m=57, n=5790 the receiver refuses the second transfer. The callback never runs. Changing its label by a byte moves the raw image across a 64-byte boundary on its first visit. This leaves 40 or 39 units for the final edge. Only RESCUE pays the alternate recipient. [LMR-R06](../topics/LMR.md) gives the exact byte counts.
2. **Which ceiling did the payment reach?** The same one-atom order costs 423 units in the transaction bucket on the direct route. Its Main route includes the surcharge in R only after both hooks approve. Even with m=99, [DMC-R01](../topics/DMC.md) direct stamp can finish through 6004, host stamp through 5575. At p=5277 and 5278, two failed rent writes have identical paid vectors yet different controlling constraints.
3. **When is a refund usable?** After a restored asset refusal, compare [RDM-038, 056 and 062](../topics/RDM.tsv) at m=57 and n=4896. CASH collects a real second credit and closes with 511999 zhu. COPY has 9999 against a fee of 10000 and loses the block. TOPUP covers it exactly. A retained credit from the discarded branch would change the COPY verdict. Require the physical age, selected key, pre-fee cash and published result separately.
4. **Did an accepted booking deliver both parts?** In [RCL-001, 009 and 017](../topics/RCL.tsv) start at 4. Reading after a nested This gives 6. The new library routes through Self with a local constant, giving 5. Keeping a saved operand across the old nested write also gives 5. The first shortfall has one actual increment. The second has two writes of 5. Across the selected RCL domain, 166615 accepted points meet the stated two-increment agreement and 370742 do not. The agreement is intentionally stronger than successful VM execution. These are consequences of the example programs.

## What a larger budget changes

The [charge reconstruction](charges-09.tsv) separates the prior paid vector, the decisive increment and the later charges for every interval. Of 282455 points stopped by a gas limit, 218283 still pay additional gas while returning. See [B.defer and the two surrounding settlements](METER9.md).

The [threshold table](thresholds-09.tsv) has 156 nonempty acceptance prefixes and 48 series that cannot publish. Rejections split by first decisive constraint into 169595 transaction shortages, 31493 resource, 47528 compute, 33839 storage, 102171 business or occupied-key failures and 44 final fee failures. Each row chooses one category even when two limits would fail.

Across the common 65 profiles and matched n there are 396565 comparisons per budget pair. [Paired rows](contrasts-09.tsv) include the changing RDM opening reserve. No previously accepted point becomes a rejection when m rises under those funding premises.

| m change | Both accept | Newly accept | Both reject | Different stop or limit among joint rejections | Same stop and limit, different paid vector |
|---|---:|---:|---:|---:|---:|
| 57 → 58 | 263795 | 21877 | 110893 | 21987 | 1236 |
| 58 → 99 | 285672 | 18854 | 92039 | 1913 | 496 |
| 57 → 99 | 263795 | 40731 | 92039 | 7719 | 900 |

There are [3563 adjacent changes](boundaries-09.tsv). In 2184 the local gross actually decreases when the operand rises by one. At CUTG-0800 (direct-A5220, m=99) n=118 uses 111911 locally and loses END. At 119 the 110644S rent increment no longer fits. The base can now settle. The local bill falls to 1284. Both preserve the opening state. In the other direction at CUTG-1054 a lost 16C+8R registration permits an 80C base instead of the previous paid registration, POP and END. Including the extra unit in Pad gives a net rise of 55. Neither point publishes a burn.

## Limits and next priorities

This completes only the integer partitions for the specified layouts. The checks cover the primary joins, exact partition, step and unwind bills, price bounds and an independent full-path acceptance formula for each series. They do not prove that arbitrary bytecode, target graphs, tariffs or payment agreements are covered. The local source profile and the earlier primary rows are unchanged.

A further useful derivation would let a program observe a resource balance or a transaction field before choosing the next call, under a precisely stated observation rule. First determine which measurements are actually available to the specified entry. Another priority is an independently bounded sequence in which a successful first transaction changes the affordability of the next. Hold the opening cash fixed as m varies and include escrow before the first hook. These questions remove two assumptions responsible for prefix behavior here. See [the design decisions](DECISIONS.md) and [the previous composition studies](ROUND8.md).
