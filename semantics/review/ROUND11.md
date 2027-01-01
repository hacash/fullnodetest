# Round 11 · Can one extra zhu stop the next order?

**Yes, under the proposed programs.** A sponsor starts with one more zhu. The first order makes exactly the same payment and leaves the same merchant receipt. Its failed discount attempt takes one more branch. The extra gas pushes the second order below the quantity threshold. The effect reaches across two transactions without a transfer between them.

Start with [four concrete ledgers](settlements-11.tsv) BOOKY-0001 through 0004. [Reconstruct the inputs and charges](READS11.md) or inspect [the 335 primary predictions](../catalog/round11.tsv). All new rows have ASSUMED authority and MODEL reach. They describe expected behavior. No node ran, no test was added and no execution result or implementation comparison is claimed.

## The same ticket, a different second order

Use [TIL-010 and TIL-011](../topics/TIL.md), then [RDR.DIRECT](../topics/RDR.md). Both gas bytes are 57. The buyer pays the seller from a separate account I. The shared sponsor P pays both gas bills. The ticket offer asks for 2 HAC. Both executions fall back to a 3 HAC payment and publish the same price and audit stamp if the first transaction is retained. In the second order the customer separately asks for two passes.

| Observation | Lower opening | One zhu more |
|---|---:|---:|
| P before first reserve | 4263499 | 4263500 |
| Available to first program | 999999 | 1000000 |
| Discount fails on | Lower limit | Message count |
| First gross units | 1446 | 1481 |
| P after first local settlement | 3530499 | 3513000 |
| Available to second program | 266999 | 249500 |
| Second result | Dispatch two | Both attempts offer one and revert |
| Joined head, P | 900000, 2989499 | 899999, 4263500 |
| Head and P after separate attempts | 900001, 2989499 | 900000, 3513000 |

In the right column 35 extra units consume 17500 zhu. Both second reserves fit. At y2=249500, [BACKR-0007](../hvm/resume-reads.tsv) loses two provisional D writes and leaves Q1,D0. At 266999, BACKR-0008 retains Q2,D2. Separating blocks preserves the first ticket even on second failure. Under JOIN the failed second order removes that ticket and all charges with the candidate. [FALLX-03071](loss-11.tsv) gives the entire first range of intervening credits producing this reversal, 0..499. At 500 the right order reaches 250000 and dispatches two. This repairs only the second promise.

## Which HVM choices affect the order?

| Topic | Primary | Profiles | Traces | Accept / reject | Accepted and fulfilled | Question |
|---|---:|---:|---:|---:|---:|---|
| [LIV](../topics/LIV.md) | 100 | 12 | 96 | 51 / 49 | 40 | Which balance survives a payment, return to Main and later delivery charge? |
| [PIV](../topics/PIV.md) | 83 | 13 | 83 | 44 / 39 | 15 | Does a P2SH lock, merchant hook or late audit see the compensation? |
| [RDR](../topics/RDR.md) | 78 | 11 | 69 | 33 / 45 | 17 | Does the caller dispatch a saved operand or read the library's new quote? |
| [TIL](../topics/TIL.md) | 74 | 12 | 38 | 56 / 18 | 12 | Which signed limits are visible and which does the hook actually use? |
| Total | 335 | 48 | 286 | 184 / 151 | 84 | 100 accepted examples miss an independent business promise |

Every trace has [at least one numeric binding](examples-11.tsv). Trace counts and case counts answer different questions. Of the 286 traces, 75 fulfill, 77 accept and miss, 134 reject. No frequency here estimates real-world risk.

- **A late refusal can close an otherwise affordable order.** In [LIV.LAST-NOW-60](../hvm/live-reads.tsv), 119 buys the small booking. At 120 the large one wins but Deferred sees only 48. Nothing publishes. At 132 it sees 60 and passes. At 99 and 100 both payments are identical but the receipt changes from 79 to 80. The resumed check costs 41 extra units. At g=708540, BOOKY-0041 and 0044 show how this sends the next request from y2=20619 into the failure band at 120.
- **A larger reserve can restore a split payment.** [LOCKX-00621](reserves-11.tsv) holds x fixed anywhere from 3507001 to 3511000. PIV.OFFER at 57 is above the window. At 58 the lock can accept the 2000 reimbursement and 8000 merchant payment. Both budgets cover every instruction. In [PIV.REVIEW](../hvm/script-reads.tsv) acceptance occupies three disjoint bands. Only the middle 15001..17500 fulfills.
- **Two observations can agree while dispatch differs.** At y=4000000 in [RDR](../topics/RDR.md), follow the nested calls and compare RDR-010, 049, 077 and 078. The observed tariffs alone do not establish the retained dispatch. Save the operand actually consumed and distinguish a recoverable Boolean refusal from the numeric exit that ends selection.

## How much credit is enough?

[NEEDY-2157](funding-11.tsv) pairs two independent TIL.POINT vendors. Each requires y=6000000 to honor the advertised price. The first consumes 539500 including fee. Hence g=539500+E2−E1. Across all nine byte assignments the complete nonnegative set within one HAC is **311000, 539500, 768000, 53003000, 53231500**. The chosen minimum uses bytes 58 then 57 with x=9492000.

| Credit | Second y | Local second result | Retained prices in JOIN | P at head |
|---:|---:|---|---|---:|
| 310999 | 5999999 | Late veto | Neither | 9492000 |
| 311000 | 6000000 | Discount honored | 2 and 2 HAC | 8724000 |
| 311001 | 6000001 | Retail fallback | 2 and 3 HAC | 8552001 |

See [BOOKY-0017 through 0025](settlements-11.tsv) for all three placements. In the analogous P2SH pair NEEDY-0932, 872499 is one short of the second reserve, 872500 fulfills both orders, and 872501 reaches the merchant then fails its exact Deferred check. These three failures and successes require different evidence even when publication is empty.

## Coverage and design decisions

1. The 48 [profiles](profiles-11.tsv) each span all integer y from 0 through 10000000000. Of these profiles, 27 have one acceptance band, 19 have two and 2 have three. Of [238 internal boundaries](turns-11.tsv), 53 open and 41 close acceptance, 63 keep rejection, 44 change the effect, 11 change the fulfillment assessment with the same effect, 21 change cost alone at that level of observation and 5 remain in TRACE. The [1854 reserve comparisons](reserves-11.tsv) include 65 of 144 profile and byte pairs where more reserve restores acceptance somewhere.
2. [20736 paired assignments](pairs-11.tsv) partition into 366837 cells, including 192948 intersecting zero credit. Both promises can be kept in 13408 assignments, including 9487 with zero credit. Across [2304 ordered profile pairs](funding-11.tsv), 1495 have a zero-credit solution, 221 need a positive credit, 540 contain at least one individually unfulfillable order and 48 have incompatible balance windows. All 48 involve PIV.WIDE, split equally between insufficient and excessive second funds.
3. [3105 loss intervals](loss-11.tsv) span every one of the 21 cost boundaries and 590 ordered profile pairs. Of these intervals, 1806 stop at the second reserve and 1299 reach the second program before failure. Twelve include g=0. The analysis covers this direction of change at equal bytes. The pair table also includes unequal bytes.
4. For review, prioritize [D50 through D53](DECISIONS.md). Decide whether the sponsor's temporary liquidity is an intended eligibility input. If a customer requires an exact price or quantity, check that obligation against the final delivery even when the code permits a fallback. An extra branch can affect a subsequent order despite an identical first receipt.

These bounds rely on fresh business accounts for the second order. Sharing the sponsor isolates the cash effect. Reusing the first merchant's receipt, upgrading its dependency before the second read or letting both orders spend the same script would introduce additional state. Their combined behavior remains unproved. Earlier editions and the four OPEN cases retain their existing scope.
