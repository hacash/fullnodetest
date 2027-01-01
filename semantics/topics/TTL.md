# TTL · Who held the named diamond when the sale closed?

[115 primary cases](TTL.tsv) select from [960 histories](../hvm/titles.tsv). The promotion promises C a **2 HAC credit if C owns name a when transaction T closes**. The closing point follows TEX settlement and all remaining actions of T. A later transfer cannot change the award. The program can reserve the funds before knowing the final owner. The model distinguishes a missing reservation, a return to the sponsor and a still-open liability.

## TTL-R01 · A transfer, an exchange segment and a later claim

Use chain 0 at H=900000 under full validation. Bind a,b to two distinct existing normal diamonds with consistent counts, names, holding lists and owners. Seller D holds [a,b], buyers C,V hold none. No mint is involved. D starts with zero HAC, C,V with 9 zhu each. P is a separate ordinary main with 100 HAC, F the empty fallback and M the independent miner. Script S holds 9 HAC. Predeployed A has no balance, keys, libraries or parents. W is the short [CBK](CBK.md) proof for S. Use raw code, fresh valid identities, sufficient limits, type 3, gas_max=99, fee 10000 zhu for each transaction. The switched programs and signed maker lists have independent valid bindings. These are MODEL predictions.

T includes W first, one booking selection B and one contiguous three-bundle exchange E. **early** means W,B,E. **late** means W,E,B. A final movement Handoff may follow them. J is a separate claim transaction, in the same block for cut=0 or a fresh block after confirming T at cut=1. J contains a single Message, an optional Handoff, then a claim selection. No TEX cell calls a hook.

- **E** follows [TEX](TEX.md). In kind 22, D pays the two named diamonds as one ordered list ab or ba and draws 7 zhu. C requests one diamond and pays 3 zhu. V requests one diamond and pays 4 zhu. The D bundle runs first. The other two follow the buyers column. Use escrow operations, complete maker authorizations and no repeats. Seller withdrawal may precede escrow deposits. On settlement the zhu and diamond count residuals must both be zero. Flatten the paid list and give the first name to the first requester and the second to the other.
- **gap** changes only the seller draw to 8 zhu, rebinding its authorization. The zhu residual is −1 and stops settlement before title delivery. With early booking a receiver may already have registered. No Deferred or later claim can then run. With late booking there is no entry into B. Settlement closes before the next non-TEX action or at list end.
- **Handoff** is an ordinary inline kind 6 transfer of a alone by its actual exchange recipient to the other buyer. It is absent in stay, last in T for inT or before claim selection in J for inJ. The named source is fixed when signing. The exact outer signers are P plus that source in the transaction containing the transfer, P alone otherwise. Maker authorizations alone do not add outer signatures. If delivery failed, Handoff is never reached. After a successful Handoff the recipient holds [b,a] and the sender holds nothing. Check the holding index, both name records and balances. The rejected suffix may discard the transfer.

## TTL-R02 · A count alone

B is S11[Main, P→F 1 zhu]. Main dispatches kind 14 ACTION S→A 2 HAC. The script checks P, W, kind, A and the amount as in CBK. It accepts. A.PayableHAC checks S and amount, then reads the count n of C's diamonds via BalanceFungible(3) and the current owner of a via HacdOwnerAddrs([a]). Compare the address to C. Write k=U8(n+2×isOwner) and register A.Deferred once with Nil. Here k is 0 before E, 1 after E when C holds b, or 3 after E when C holds a. The reading precedes any Handoff. No pending escrow is visible to a Main between two bundles.

COUNT returns Bool(true) from Payable when n=0, removing the staged payment, k and registration and paying F instead. Otherwise normal Nil. A retained reservation under COUNT always pays C on a normal claim. In TTL-076 V receives a and C receives b. COUNT still pays C, contrary to this promotion. The balance movement and ownership records can each be internally consistent.

## TTL-R03 · The right name at the wrong stage

NAME uses the same actions as COUNT but returns Bool(true) when isOwner is false. It also pays C for any retained reservation. TTL-077 has no award and selects both alternatives. A late booking can find a at C even though Handoff moves it to V before T closes. An early booking always sees the seller, even in a sale that will make C eligible. The first selection can finish before the final evidence exists.

## TTL-R04 · Record the closing fact or veto the sale

CLOSE, VETO and LIVE all accept the initial booking without a vote. Every surviving Deferred reads the owner of a and writes d=U8(1) for C or U8(0) otherwise. Only VETO returns Bool(true) for d=0. That late result rejects all of T, including its successful exchange. It cannot use F. CLOSE retains the sale in both cases and makes d the basis for release. A stored zero requires a refund. A missing d means there is no reserve.

## TTL-R05 · An entitlement outlives the title

J asks Ext.View A.choose() with packed Nil for a U8 code. Read d and the release marker r exactly once each. A missing d or present r yields 0. A zero quote returns Bool(true) from Main before any transfer. Otherwise choose 1 for C or 2 for S. COUNT, NAME and surviving VETO choose 1. CLOSE uses d. LIVE uses the current owner, including Handoff in J if present. J uses S11[Main, P→F 2 zhu]. Code 1 or 2 dispatches one inline kind 14 ACTION funded by A for exactly 2 HAC. S as recipient needs no new lock.

A.PermitHAC checks P, the recipient and amount, recomputes Self.View choose and writes r equal to the chosen nonzero code. The staged debit does not affect that lookup. No receiver hook is needed. Under ok, J commits this transfer or the specified fallback. TTL-049 and TTL-057 differ only in this timing rule. T ends with C holding a. J sends a to V. CLOSE pays C whereas LIVE returns the reserve to S.

## TTL-R06 · Claim failure versus an unmade sale

Use Message byte 00 for an ordinary J, 01 for soft, 02 for hard. Consult TxMessageSingle in J only. Soft returns Bool(true) from resumed Main after the transfer. Restore r, A's balance and the provisional credit. Pay F two zhu. An earlier Handoff in J remains. Hard returns U8(1) at Permit after the write, discards J including Handoff and gives no fallback. Both signals are masked on code 0. For an open reserve require a fresh, independently signed ordinary claim from the surviving state. Do not repeat Handoff. In particular LIVE can observe a different owner after soft and after hard with cut 1.

## Accounting and independent partition

- A confirmed sale gives D 7 zhu, C 6 and V 5 before any award. C_zhu includes the award. S and A are measured in HAC. Require S+A+the amount of C's award=9 HAC. F holds only the two possible alternative payments in zhu. No sale means all original holdings and balances. A failed J preserves T only after an actual cut. Require each retained transaction identity at its own height, 8 HAC per retained block and 10000 zhu per retained ID to M. P pays those ordinary fees, F and 500 zhu per net gas unit under [BASE](../ACCEPTANCE.md).
- Classify by retained results. No sale gives no award promise. A reserve open means A still holds 2. Otherwise compare C's actual award with the promise at T close. Unpaid and excess describe closed or unfunded cases only. The two numeric due and excess columns include unpaid awards with an open reserve. A retained decision of no award still requires zero excess.
- Count 192 entry compute when booking is attempted (48 Main, 64 lock, 80 Payable), 80 per entered Deferred, 48 per reached J Main and 80 per Permit. Edges cost 40 including each alternative. Status costs 64 each for k and d when written. J without d reads two misses for zero. A reached Permit means two reads of a present d across both calls and one write, 80 storage in total. Retained charges include restored branches in surviving transactions. Price all surrounding calls, views, action bodies and loads separately. The kind 22 bundles have no fungible asset transfer cell and no extra transfer-tier gas.
- Four delivery arrangements × two booking positions × three movement times × five policies × two cuts × four signals give 960 histories. Gap rejects all 240. In each other signal 24 VETO placements lose T. Hard reaches Permit in 24 COUNT, 12 NAME, 48 CLOSE, 24 VETO and 48 LIVE histories. Thus 468 reject, including 78 keeping T, and 492 accept. On ok alone, CLOSE matches 48 of 48, VETO retains 24 sales with the right award and discards the other 24. COUNT, NAME and LIVE match 24, 28 and 32 respectively. None of those three rejects a normal sale.

## Design review

A name, a count and a point in time answer independent questions. Specify the eligible owner and when title is sampled. Also decide whether a failed promotion is allowed to cancel a valid sale. A policy intended to return unused funds cannot be assessed from C's balance alone. Require the sponsor balance, reserve, marker and outstanding right. Consult [ENV](ENV.md), [SIG](SIG.md), `protocol/protocol/src/exec/{actions,standard}.rs` and `protocol/protocol/src/actions/tex/exec/settlement.rs` for the respective boundaries.
