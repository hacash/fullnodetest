# VST · Which obligations survive a change in price?

[92 primary predictions](VST.tsv) select from [1536 histories](../hvm/vintage.tsv). Their surviving states point into a [40-state ledger](../review/vintage-closure.tsv). Compare VST-001, VST-047 and VST-070. Each pays eight zhu, brings the reserve to zero and reaches revision 1. The original promises were **three to C and five to D**. The equal split still owes D one zhu. The reversed split still owes D two. No further ordinary claim can recover those funds from the empty reserve.

## VST-R01 · Issue two named rights

Use chain 0 and full validation. Start the comparison at H=900000 with all setup confirmed. P signs and funds the ordinary fees and gas, with at least 100 HAC at H. A, C, D and L are independently deployed, parentless contracts. P owns the update nonces of A and L. Ordinary F and miner M are separate. Use short raw programs, sufficient limits, distinct selectors and independently bound addresses for each variation. Each transaction is type 3, gas_max=99 and ordinary fee 10000 zhu. Assume adequate space and admissible configurations. The examples are MODEL pending exact binding.

1. Before setup P owns two issued atoms of serial 1025. Fund A with 8 zhu via an ordinary setup payment. Its PayableHAC accepts this funding without any reservation effect. C and D start with zero. A holds library [L]. A.PayableAsset requires P, U64(1025), U64(1). It obtains a U8 quote via Use.View L.price and stores the first quote on key c, the second on d. The first slot belongs to C and the second to D by prior agreement. Reject any later deposit. L.price returns a constant and does not read A.
2. Deposit one atom from P to A under L.price=3. Confirm an independently approved replacement of L.price by 5, then deposit the other atom. Use kind 17, as in [NET](NET.md). L has an accepting old Change. Keep both receipts and both atoms at A throughout all focal histories. At H, L remains at revision 1 and A at 0, with c=3, d=5. No order can now be booked or cancelled. Setup charges belong to the parent. The receipt owners and amounts are facts of the agreement, independent of the later pricing function.
3. All status keys have one byte. Quantities are U8 in zhu. Paid markers x,y at A belong to C,D respectively. Each receiver has cumulative provisional s and completed b. All six keys start absent. Missing cumulative values count as zero for arithmetic. Since every payment is strictly positive, zero in a paid column requires absent keys. No zero write is permitted.

A offers the same external View function plan(i) in all versions, with i=1 for C and 2 for D. Read c,d and the selected paid marker once each. Given the target below and already paid p, return max(0,target−p). Compare before subtracting. The current price is read only in LIVE. Read the agreed amounts even where the old pricing program ignores them.

| Original program | Targets C,D in zhu | Independent interpretation |
|---|---|---|
| PIN | 3,5 | Use each named receipt |
| LIVE | 5,5 | Query L.price now for either claim |
| POOL | 4,4 | Split the sum of the receipts equally |
| SWAP | 5,3 | Select the other receipt |

R is a separate kind 41 update replacing only A.plan by an implementation using PIN. Even for original PIN choose a byte-distinct body with identical arithmetic. Require old Change, no link changes, unchanged ABI and a packet of at most 2048 bytes at full price 500000000 u238 per byte. Keep fee purity below the floor. The old approval accepts unless explicitly instructed to veto. It never rewrites x or y and cannot retract a completed credit. Apply [CODE](CODE.md) for edition, charge and commitment rules.

## VST-R02 · Two attempts with separate meters

The order column inserts R before, between or after numbered transactions 1 and 2. Requests are CC, CD, DC or DD in that numbered order. Adjacent cut bits 1 confirm a block before the next transaction and advance height by one. Zero keeps the same block. All candidates and powers of approval are independently valid except for the stated signals. Use [CLM](CLM.md) for a single top-level kind 1025 Message guard per transaction. Signal zero is normal. Distinct bytes 01 through 07 mean permit1, receive1, main1, fault1, late1, late2 and veto. Only the indicated transaction contains the nonzero byte. Each consumer can use TxMessageSingle. No code observes the later schedule.

Each numbered transaction uses S11[Main, direct P→F]. The fallback on 1 costs one zhu and on 2 costs two. It never consumes a payment right. Main asks Ext.View A.plan for the selected q. A zero quote returns Bool(true) before dispatch. For q>0 inspect A's balance with [BalanceFungible](ENV.md). If below q, return Bool(true) without a partial payment. Otherwise use inline ACTION 14 A→beneficiary for q zhu, encoding Amount as f001 followed by the one-byte positive digit.

- A.PermitHAC checks P as main, the beneficiary and exact amount. It recomputes Self.View plan(i) while the transfer is booked. This call uses only receipts, paid markers and the optional L quote. It never repeats the pre-debit funds check. Read the selected paid marker once more and write p+q. A permit1 vote now returns Bool(true) and skips the receiver.
- C or D checks A and the exact quantity. It reads s, writes s+q, registers its own Deferred once with Nil and normally returns Nil. A receive1 vote returns Bool(true) here. A main1 vote returns Bool(true) from resumed Main. Either vote restores the sender marker, receiver status, provisional payment and pending callback. The fallback survives if the transaction's block survives.
- A reached Deferred reads s once and writes b=s. The transfer and both ledgers settle together. The next transaction always has a fresh witness, cache and callback lifetime where applicable. A fresh claim sees every preceding retained write, even if it shares a candidate block.

## VST-R03 · A lost attempt and a lost block

At fault1 return U8(1) from the first receiver after registration. At late1 or late2 return Bool(true) from the designated Deferred after writing b. Both reject the current block. A zero or unaffordable quote can mask a planned late2. No next action or later transaction can confirm an earlier tentative credit from the rejected block. Record the first stop even when the projection has returned to its opening node.

## VST-R04 · A repair can be refused

At veto the old A.Change returns Bool(true). Approval fails without installing the new code. R is the only non-guard top-level action in its transaction. A prior confirmation preserves an already overpaid claim even when R fails. Without a preceding cut the original parent remains exactly intact. In order 12R with cuts 11 even both prior claims can remain. Distinguish rejection of the update from an accepted update that still leaves insufficient funds.

## VST-R05 · Repeating the same name

After a POOL payment of 4 to D, a successful R makes the next D quote 1. After a POOL payment of 4 to C, R makes the next C quote zero, never a negative amount. If both were paid 4 before R, D can still be owed 1 while A cannot pay. A quote of zero and an unfunded positive quote both select the alternative, but only the latter indicates an unsatisfied target. The same-claim histories distinguish a cumulative paid value from a one-bit settled marker.

## Settlement and continuation

For paid amounts x and y, write A_zhu=8−x−y, C_zhu=x and D_zhu=y. Require A.x=C.s=C.b=x and A.y=D.s=D.b=y with the absence convention above. Let positive(z)=max(0,z).

    due_C = positive(3−x)
    due_D = positive(5−y)
    excess = positive(x−3) + positive(y−5)
    due_C + due_D = A_zhu + excess

The last line is an identity. It provides an independent reserve check because 3 and 5 are historical terms. A positive excess measures both the missing reserve and the minimum new cash required to honor gross unpaid amounts after moving to PIN. Funding alone cannot undo an overpayment. No top-up or recovery of excess cash is in the transition set.

The [continuation table](../review/vintage-closure.tsv) uses the initial program, active revision and the two cumulative credits as its key. For example POOL-144 means revision 1 with C=4 and D=4. Every node has a witness from its own opening state. C and D launch a fresh normal claim. R is available only at revision 0. A zero or unaffordable quote returns to the same node. A restored attempt also stays there. A rejected candidate returns to its last confirmed node. The shortest_settlement column gives one shortest path to the exact credits 3 and 5, with done for the target and impossible when none exists.

This is a finite proof **only for the named projection**. Absent new cash, every nontrivial payment strictly reduces A's balance. R can occur successfully once. No committed claim decreases a paid amount. Starting from the four opening nodes, close under C,D and R. PIN and LIVE each have eight reachable nodes. POOL and SWAP each have twelve. Every successor is represented and every node has a construction. If excess is positive, reaching (3,5) is impossible by monotonicity. Otherwise after R if needed both unpaid differences fit the reserve and can be paid in either order. Of 40 nodes, 10 are impossible, 5 are complete, and 25 admit a further settling sequence. Repetitions consume fees and heights. The projection forgets those, transaction IDs, fallback credits and cache details. It assumes ample external funding, valid fresh requests, unchanged rules and no independent failures at each step. It cannot establish unlimited execution on a real chain.

## Accounting and count

Retained names are the full order on acceptance or the prefix through the last confirmed cut before failure. Apply [BASE](../ACCEPTANCE.md). Credit M 8 HAC per retained block and 10000 zhu per retained ID. P pays each such fee, 500 zhu per net gas unit, any retained edit price and F's credit. A funds only the two named awards. Include retained update statistics and the two original assets at A. A bridge to a later node is a fresh observation with its own costs.

- Local entry C is 48 per reached Main and 80 per approval, Permit, Payable or Deferred. Each attempted edge costs 40. Each plan reads two present keys and one conditional hit for 16 or 24 storage. Permit repeats that and adds an optional 8 for rereading the paid amount and 64 to write it. The receiver adds the same optional 8 plus 64, then cleanup costs 72. Charge restored work in retained transactions. Include the actual body, host calls, loads, declarations and other operation costs separately. The status subtotal excludes all other prices.
- Four programs × four named pairs × three orders × four layouts × eight signals give 1536. Every first claim is funded. Three full signal classes each reject 192 histories at the first receiver, first cleanup or update. In otherwise normal runs the second claim is positive and funded for 6, 3, 6 and 6 request/order pairs across PIN, LIVE, POOL and SWAP. Each has four layouts, giving 84 more refusals at late2. Hence 876 accept and 660 reject.
- Among acceptances, 168 leave positive excess. Among rejections, 38 preserve positive excess from earlier confirmed blocks. Together the rows reach all 40 nodes. These are counts of specified histories. They are not estimates of incidence.

## Design review

Decide whether an agreement reprices earlier rights and whether one person's excess can discharge another's outstanding claim. If the promise is fixed by the deposit, the account total, current quote, successful update and recipient-local receipt are each inadequate on their own. A change that corrects all future quotes can still inherit a deficit. Keep historical receipt attribution and paid-to-date amounts together and state who can fund a shortfall or reverse an excess. See [the decision register](../review/DECISIONS.md) and [the payment evidence](../hvm/evidence.tsv).
