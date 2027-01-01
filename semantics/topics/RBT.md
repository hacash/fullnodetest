# RBT · Can a restored deletion still pay for the fallback?

[80 selected cases](RBT.tsv) isolate expiration, transaction solvency and the last affordable debit. [216 full histories](../hvm/rebates.tsv) cross four ages, three outcomes of nested selection, two liquid balances and nine BURN operands. The only differences in several pairs are one height, one byte of key identity or one resource unit. These are conditional deductions. All instruction sequences below are fixed.

## RBT-R01 · A deletion before the deciding vote

Use the parent, schedule and address conventions of [CAP](CAP.md) with H=900000 and m=30 for the candidate at H only. A has 100 atoms of issued 1025 and 525000+cash zhu. B, E, D and M start empty. A is the sole signer. Cash is 5 or 10005 zhu. The one type 3 transaction reserves 500×1050=525000 zhu, later paying 10000 zhu in fees. H−age already includes A's successful SNEW of U8 key 1, value U8(2), one live period and no recovery period. No intervening touch. The stored record is (H−age,2100,0,2). Key 2 has never existed. For the prior SNEW use a separately funded transaction with m=32 and budget 1202. Its 116 compute plus 1045 storage require 1161. Reserving 601000 zhu covers gross work before the fee. Set the historical balance to cover the net work and fee in addition to the stated candidate funds. See the [cost review](../review/COST-REACH.md). Opening funds here are after that history.

    S11[S33[D1, P, Vote], S22[Q, Dj]], F(n), X(31)

P is a kind 1 payment A→E of 3 zhu. Q pays A→D 5 zhu. X is a kind 17 transfer A→B of 31 atoms. Use inline addresses. Main bodies are unwrapped raw kind 44 entries with zero marks and codeconf 0. Di is `Pi SDEL PFALSE RET`, Vote is `v RET`, F(n) is `BURN(n) END`. All three entries are independent. Count the fourth Main only on retry. Every committed SDEL removes its physical record, including one settled to zero. Observe physical and projected presence separately.

KEEP sets v=PFALSE and j=1. The first group wins with bitmap 07, outer 01, no retry. D1 costs 79C, Vote costs 50C, F costs 50C+nR. Four edges cost 160J, X adds 234J. Total U=573+n. The surviving rebate b is 1024+⌊21(100−age)/100⌋ when age<100, zero otherwise.

## RBT-R02 · The group fails after its deletion succeeded

SAME and MISS use PTRUE. Vote itself reverts. Although D1 and P succeeded, two successes miss the minimum of three. Restore the original physical bytes, rebate and payment before Q. The restored 3 zhu are needed to pay Q at cash=5. The retry group has bitmap 03 and outer 02 if admitted. Add 120J for three edges and 79C for Dj, giving U=772+n. SAME repeats j=1 from the original slot. MISS deletes j=2. SAME gets exactly one copy of the eligible rebate. MISS gets zero, even if D1 had already accrued a rebate. Paid gross work remains on both routes.

| Age | Live credit at H | First b | SAME b | MISS b | Live at H+1 if untouched |
|---:|---:|---:|---:|---:|---:|
| 4 | 2016 | 1044 | 1044 | 0 | 1995 |
| 5 | 1995 | 1043 | 1043 | 0 | 1974 |
| 99 | 21 | 1024 | 1024 | 0 | 0 |
| 100 | 0 | 0 | 0 | 0 | 0 |

At n=272 on SAME, U=1044. Aging from 4 to 5 increases N from 0 to 1, changing A's closing balance by 500 zhu. Moving the second deletion to a different key at age 4 gives N=1044, leaving only 3000 zhu for the fee at cash=5. The entire block then fails.

## RBT-R03 · Physical cleanup can have no economic effect

At age 100 committed D1 clears an expired physical slot without rebate. MISS restores those bytes and leaves them untouched at final publication. At n=258 and equal cash both retries have U=N=1030. They agree on every balance and both subsequent SSTAT results are Nil. Their key sets differ. Inspect the raw record before any later cleanup. At age 99 an untouched key still has 21 live credits at H, reaching zero one block later.

## RBT-R04 · A provisional payment can fail its own surcharge

F always finishes. Even at n=478 the retry prefix costs 1016. All HVM buckets are in range. The transaction must still cover X in full. It fits through n=477 for KEEP and n=278 for either retry. One more unit leaves 233 available against a 234 demand. Observe B's provisional credit before that charge. The charge fails in full. No refund or fee stage follows. The 88 such failures consist of 8 KEEP and 80 retry histories. Even a deletion worth 1044 cannot move this boundary.

## RBT-R05 · Settlement and publication

On a funded path use N=max(0,U−b). The pre-fee balance is cash−payment+500(1050−N). If cash=5 the fee needs N≤1030 on either route. Cash=10005 admits all funded paths. Raising n from 258 to 259 on an unrebated retry removes 500 zhu from the refund. At cash=5 this changes the exact fee balance to an insufficient 9500 zhu. Raising cash by 10000 restores admission. At n=278 the same extra cash covers the fee exactly.

- Of the 128 paths reaching settlement, 17 fail there. With cash=5 and zero rebate, KEEP fails for two n at age 100, SAME for three at age 100 and MISS for three at each of four ages. The two KEEP values are 458 and 477. Retry failures occur at 259, 272 and 278.
- In [the matrix](../hvm/rebates.tsv) C, R and J are paid components, S is zero. `b_retained` belongs to selection exit. `N_at_settle` and `pre_fee_zhu` include failed settlement, with a dash when that stage was never reached. On success A holds 69 atoms, B 31. Charge A the committed payment, fee and 500N zhu. Add 50000N u238 gas burn. M has 800010000 zhu. Publish one ID at H and [BASE](../ACCEPTANCE.md) accounting. A rejection restores all original bytes and balances, leaves no ID or reward and burns no gas. `next_live` projects to H+1 without an intervening touch even for a rejected row, where advancing requires a separate accepted block.

## Design review

An end balance alone conflates a failed debit with a failed fee. A Nil read conflates expired and cleared slots. A zero burn conflates retained rebate, no work and total rejection. Keep the paid prefix, rebate at each selection boundary, slot bytes, transient debit and publication evidence together. The design distinction worth ratifying is whether expiry cleanup can ever earn a key rebate. Giving it the live-key rebate changes the admissibility of the age-100 cases.

See [AST-R03](AST.md), [GAS-R05](GAS.md), [CAP-R06](CAP.md), [STORE](STORE.md), `hvm/src/state/storage/write.rs` and `protocol/base/src/execution/tx_view/gas.rs`.
