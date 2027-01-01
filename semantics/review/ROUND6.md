# Round 6 · Reconstruct the promise at the time it was made

Start with [two payments to O](../hvm/mandates.tsv), MANDATE-129 and MANDATE-137. Each pays O four HAC against the right bill. Both leave two HAC in custody for N. The first payment has two trustees on the release. The second has only one. A transfer, a paid marker and the correct remaining balance cannot establish the second trustee's consent. Both programs accept under CARRY. The stated agreement requires fresh consent. That distinction drives this round.

The [539 primary predictions](../catalog/round6.tsv) add 35 rules and 86 families. All are ASSUMED and MODEL. The 384 expected acceptances and 155 rejections describe execution under the given program and premises. Evaluate the underlying agreement separately, including where an intended fallback, debt or delay is allowed. These examples do not establish faults in an implementation.

## Observations to keep

| Guide and primary rows | Histories | Accept | Reject | Reject with a confirmed prefix | Preserve independently |
|---|---:|---:|---:|---:|---|
| [CLR · 80](../topics/CLR.md) | [864](../hvm/clearing.tsv) | 416 | 448 | 40 | Gross leg, direction and limit at each confirmed head |
| [MND · 84](../topics/MND.md) | [960](../hvm/mandates.tsv) | 608 | 352 | 264 | Creditor of each bill at booking and fresh signers on release |
| [DUE · 80](../topics/DUE.md) | [720](../hvm/due.tsv) | 426 | 294 | 222 | Original filing height, slot lifetime and first payment |
| [VST · 92](../topics/VST.md) | [1536](../hvm/vintage.tsv) | 876 | 660 | 201 | Accepted price on each deposit and cumulative payment to each person |
| [TTL · 115](../topics/TTL.md) | [960](../hvm/titles.tsv) | 492 | 468 | 78 | Owner of the exact name at transaction close, including any final transfer |
| [TAG · 88](../topics/TAG.md) | [484](../hvm/tickets.tsv) | 328 | 156 | 44 | Selected order, each owner's captured label and the eventual claimant |
| **Total** | **5524** | **3146** | **2378** | **849** | |

The prefix column counts histories with at least one earlier focal transaction still confirmed after the rejected candidate. The other 1529 rejections keep no focal transaction. Do not count setup or intervening rewards as a focal transaction. Separately account for every retained block, transaction identity, fee and charge per [acceptance](../ACCEPTANCE.md). A recovered branch can still contribute work to a successful transaction.

## Six review paths

1. **Reciprocal delivery.** Compare CLR-033 and CLR-035. A second failure can leave the first leg confirmed. Require both permissions, both receipts and reverse cleanup in the specified order. Count debt in the missing asset. Among acceptances, 224 end with debt and another 12 confirm a gap before curing it. A temporary credit line can be intentional. Decide when the two transfers must be atomic.
2. **Mandates.** Compare MND-004/005 and MND-029/031. Changing the payee of future business and consenting to a specific release are independent decisions. In 64 histories the tested party or quorum changes. In 32 of these the other condition masks the change. The remaining 32 split into eight diversions, eight denied claims and 16 payments without the required fresh quorum.
3. **Expiry.** Compare DUE-002/006. A timely filing can be paid after the deadline. Reconstruct filing time separately from rent, recovery, re-creation and the height of payment. Of 426 acceptances, 166 honor the promise, 213 postpone it, 35 refund in error and 12 release in error. All eight atoms can be accounted for even after a wrong release.
4. **Upgrades.** Compare VST-001/047/070. Starting with eight zhu, allocations of 3+5, 4+4 and 5+3 leave zero cash in every case. The shortfalls are zero, one and two. In 168 acceptances and 38 rejections the confirmed ledger lacks the cash needed to honor both original promises. Consult the [successor table](vintage-closure.tsv) before assuming a later update can repair a payment.
5. **Named property.** Compare TTL-049/057. A script funds the award. TEX distributes two existing names. A later transfer can put the same name in different hands after the entitlement has vested. Check the original list order, the last movement in T, Deferred and the later claim separately. No minting or proof of work is assumed for the two names.
6. **Equal payments.** Compare TAG-021/057/063/065. Two candidate orders share a recipient and amount. Only one selected payment funds a claim. Distinguish the selected order label, the two contract-owned intent slots, the transient value and the later signature. In 16 histories the wrong person is paid. Another 40 retain the funds with the wrong ticket. A synchronous refusal can still pay the fallback. A final veto cannot.

## Completeness within the model

The [comparison guide](SEPARATION6.md) enumerates 39660 pairs differing in a single input. Read [all 76 pairs](facts-06.tsv) where the decision, listed payments, selected business state and publication summary agree but the obligation or authority differs. These pairs have different signed inputs or transaction timing. Their full block data need not agree. The evidence can be reconstructed from earlier observations even if no closing key carries it.

The [VST ledger](vintage-closure.tsv) has four starting nodes. A step claims for C or D, or installs the one allowed revision R. Enumerate all three successors where defined, including no-payment loops. Follow each witness from its own start and work backwards from fulfilled nodes along the reverse edges. Five nodes are fulfilled. The shortest route takes one step from 12 nodes, two from eight nodes and three from five nodes. No ordinary continuation from the remaining ten can settle both claims. At each of these nodes outstanding debt exceeds available cash. A correction in code alone cannot add funds. The result assumes ordinary future calls, adequate external fee funding, no inflow to the reserve, no clawback, no new rights and at most one revision. A shortest path shows possibility, without promising progress under arbitrary scheduling.

The [catalogue](../catalog/cases.tsv) now has 3196 primary rows in 51 topics. All 2657 earlier primary rows retain their fields. The [27 finite domains](MATRICES.md) contain 18021 explicit coordinates. The selected primary cases overlap these domains. Comparisons, successor nodes and probes reuse evidence. Do not add these counts or extrapolate to arbitrary HVM programs. Exact executable bytes, source binding, gas totals, policy approval and execution evidence remain separate work. This round contains no node runs, replay or new tests.
