# MAP · Can an approved receipt format fit?

[72 primary comparisons](MAP.tsv) come from [528 histories](../hvm/status-space.tsv). The target is a payment whose lock, payer, price and old authorization all succeed. The destination has other state. Changing the representation of a receipt can still prevent publication, even where the proposed final map fits.

## Construction

Use the [LIF](LIF.md) account and fee conventions at H=900000. Deploy immutable parentless L, then immutable parentless R with library [L], then A with direct parents [R,L]. Only R supplies inherited PayableHAC and Deferred. A has a local Change that authorizes P. Use R's Use.Edit slot 0 to invoke L.book with the paid quantity as U8. It runs with A as state owner. No other hooks or outputs. Each candidate begins with A revision 0. All keys here are one-byte ASCII Bytes. All four history variants have separately admitted code.

S is a funded script with 9 HAC before setup payments, an empty library table and the [CBK](CBK.md) witness. Its lock admits P as main, kind 14 to A with exact amount f80101, f80102 or f80103. Rebind and fund the root whenever the lock changes. Use a confirmed earlier initializer to write A.f=Bytes(5a repeated b−1 times) and A.r=U16(7). The filler including its key takes b bytes. No other initial state at A, R or L. A holds zero HAC.

When prior=1, before H confirm a fresh transaction with W and Main paying S→A 1 HAC. Payable calls L.book to write q=U8(1) and register A.Deferred once with Nil. In revision 0 the inherited Deferred copies q to d without widening. Thus S and A start the candidate with 8 and 1 HAC. At prior=0 both keys are absent. Prior fees are outside the candidate totals. Give P ample spendable funds after all setup.

- U is a standalone kind 41 update of A that installs a local Deferred overriding R's. The merged image is admissible. Use an independent valid packet no larger than 2048 bytes and pay full price 500000000 u238 per encoded edit byte. Approval runs under the old edition. No code in U attempts a transfer. T has fresh W followed by an S11 as below. The intervening boundary is either join (same block) or cut (U confirms, T at H+1). No additional activities or edits.
- X(n) is one Main performing the exact inline ACTION kind 14 S→A n HAC. The debit and credit precede the lock. The inherited receiver calls L.book, which writes q=U8(n) and then registers a single empty-binding callback. The lock and Payable each return Nil for all listed successful calls. Main now returns the specified Boolean. The new Deferred performs one SGET(q), converts U8 to U64 without changing the value and writes d. The strategy below determines any deletion.
- Each of U and T uses type 3, gas_max=99, fee 10000 zhu and independent authorization. Use sufficient meter and bind actual body sizes before promoting these MODEL rows. A failure of an earlier deployment or payment invalidates that comparison. The target profile accepts the reserved override via the old Change, with lookup of Payable still inherited.

## MAP-R01 · Status capacity is checked at every save

Use the 128-byte payload cap from [STORE](STORE.md). Sum raw key and value lengths. Exclude count and type headers. The opening size is b+3+4p for p=prior. Use b=113…125 at p=0 and 113…121 at p=1. This gives 22 constructible size and history pairs. The 13 plus 9 choices exclude four impossible earlier histories. They are not refusals of T.

| Strategy | Delete r by SPUT Nil | Largest b for q to fit, p=0 | Largest b for successful d |
|---|---|---:|---:|
| KEEP | Never | 123 | 114 |
| APPROVE | Old Change during U | 125 in this domain | 117 |
| EARLY | Local Deferred before writing d | 123 | 117 |
| LATE | Local Deferred after writing d | 123 | 114 |

Before q the size is opening size less 3 only for APPROVE. Writing q adds 2 when absent, zero on overwrite. An excess faults in Payable before registration. A planned refusal after X is unreachable. Replacing a value of the same width still costs gas. On p=1 every q fits. R and L remain unchanged.

## MAP-R02 · Refusal before migration

Divert selects between X(2) returning true and a plain P→F payment of 1 zhu. If q fits, discard the whole X including its registration. The second child succeeds. No Deferred runs. The migration of d is still pending even though U succeeded. Only APPROVE has removed r. A later successful reader must accept the original U8 or absence of d if it claims to cover this history.

## MAP-R03 · Retrying after registration

Retry first tries X(2) returning true and then X(3) returning false. Start the second payment from the state before X(2), including the original slot, balance, callback uniqueness set and queue. The first attempt's work is still charged. The second registers the same address and absent intent binding. Only one Deferred runs, seeing 3. If d fails, selection has already closed. The discarded alternative cannot pay F or recover this failure. One instead uses X(2) returning false as the sole S11 child, so the callback sees 2.

## MAP-R04 · Widening a historical value

At p=1 the old d costs 2 including its key. U64 occupies eight value bytes. Replacing d therefore adds 7. At p=0 it adds 9. In either case d attempts b+11 bytes if r is already gone and b+14 otherwise. At b=115 the same prospective final map of 126 bytes can succeed in EARLY or stop at 129 bytes in LATE. In LATE the planned deletion never executes. A cut then leaves revision 1 with d still U8(1). A joined block returns to revision 0.

## MAP-R05 · New receipts, costs and independent count

With no earlier booking, d is absent until the first successful T callback. Failure at q prevents the lock's completed authorization from becoming payment evidence. Failure at d loses a winning selection. Rejection keeps U only across a cut. The earlier setup always survives. Read d by tag and value, along with q, r and the filler bytes, then reconcile S+A=9 HAC, F and the surviving edition.

Each attempted q costs 64 storage. Each entered Deferred reads one byte for 8 and attempts d for 288. Each reached removal costs 32. These include an aggregate-size failure after the charge has been constructed, assuming ordinary paid step settlement. No later deletion is priced. Count 80 for Change, 192 per attempted X including Main and both hooks, 80 per reached Deferred and 40 per attempted child. The storage subtotals exclude execution loads, calls and remaining instructions. `registered` counts successful registrations before rollback, `rolled_back_entries` counts synchronous registrations restored before the next child. `retained_status_s` counts local status work in surviving transactions, including restored operations in a successful retry. Reconcile the actual price, net gas at 500 zhu per unit, fee, 8 HAC reward per retained block, IDs, editions and counters per [BASE](../ACCEPTANCE.md).

Of 88 size, prior and strategy tuples, q fails in six. Each is repeated for three routes and two layouts, giving 36 early faults. The remaining 82 allow 164 diversions. On the two callback routes, KEEP and LATE each permit four pairs and APPROVE and EARLY each permit ten. This gives 28×2×2=112 more acceptances and (82−28)×4=216 late faults.

## Design review

Old authorization checks the installed code under a particular map, but cannot by itself establish that all future receipt writes will fit. A change that preserves final payload size can alter the largest transient size. Document the maximum intermediate payload, the treatment of historical value tags and the scope in which old fields may be discarded. A reader observing revision 1 alone cannot prove conversion has occurred.

See `hvm/src/state/status/{mod,operations}.rs`, `hvm/src/backend/services/status.rs`, `hvm/src/gas/schedule.rs`, `hvm/wire/src/rt/cap.rs`, [INT-R06](INT.md), [CODE](CODE.md) and [the revised reach notes](../review/ROUND4.md).
