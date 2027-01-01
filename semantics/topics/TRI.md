# TRI · Three reservations and a shared limit

[101 primary cases](TRI.tsv) select from [1164 transaction choices](../hvm/triple-edges.tsv) on [194 reachable states](../hvm/triple-nodes.tsv). After revision U each booking costs **two capacity units** and one HAC. Four units are available. Each pair of the three bookings fits in either order. Together they require six.

Compare TRI-013 through 015. In EARLY the last reservation falls back. In LATE the whole candidate fails. In SAVED all three payments succeed and the program reports three units used. Reordering all three in SAVED always gives the same ledger. Every ordering exceeds the agreed limit.

## TRI-R01 · Three scripts and two views of a library

Use strict chain 0 rules at H=900000, fresh valid type 3 candidates, ordinary fee 10000 zhu, gas_max=99 and distinct roles. P is sole main signer and updater, with 1000 HAC after setup. M mines. F receives alternative payments. A has no HAC. Scripts Sx, Sy and Sz each hold one HAC. Use independently bound deployments and witnesses, short raw programs and adequate budgets. Each graph operation is a single transaction. See [block placement](../review/ORDER8.md).

Follow [PRV](PRV.md) and [FUS](FUS.md). Deploy L then R then A. L has no parents or libraries. Its price() returns U8(1), sample() initially uses Self.View.price(), and local reserve(U8) is a stub returning 71. Define bridge() as below and a local Change returning Nil. R has no parents, library or approval entries. It declares PayableHAC, Deferred and a stub reserve(U8) returning 72. A inherits R, uses library [L] and has local price() returning U8(2), reserve(U8) and open(Bytes). Give ordinary functions distinct matching selectors, external visibility, packed Nil at zero arguments and U8 returns except for open's unconverted live handle. The stubs admit local sites. Neither should supply a reservation. A.Construct initializes U8 status keys k,x,y,z to zero. Keys are single ASCII bytes.

U requests L revision 1 by replacing sample with This.View.price(). Fix requests revision 2 with a return to the original Self.View.price(). Both are standalone kind 41 replacements at L with unchanged function signatures. They require revisions 0 and 1 respectively. A stale or premature packet fails before pricing and approval. Use [CODE](CODE.md) for admission and the old approval. Neither packet updates a receipt.

Use three [CBK](CBK.md) locks with a distinct literal tag X, Y or Z, fixed destination A, table [L], witness aa and no siblings. Bind after deploying A. Each checks P, its tag in the signed Message and the five typed fields for an inline kind 14 transfer of one HAC to A with Nil padding. Its Ext.View call to L.sample must return one. L is the state instance for this external call in every edition. Require a fresh temporary marker by memory_init in the script context.

Bookings X,Y,Z have one top-level Message with the corresponding byte, a matching top-level kind 46 proof W and S11[Main,F]. S11 is AstSelect(1,1). F transfers one zhu from P to F directly. Main first checks the corresponding script's available HAC by BalanceFungible(1). On an exhausted source Main returns Bool(true) before any dispatch. Otherwise call Ext.Edit A.open(tag) using [P,A]. It creates an A-owned intent of that kind and returns the live handle. Bind it by intent_use. Issue the sole ACTION from the resumed depth-zero Main in Edit mode. The kind 14 body uses two inline addresses and f80101. On success pop the binding and return Nil except for Retry below.

The signed calls here fix the script, tag and peer. Other combinations are outside the alphabet. Source identity and the appointment of each tag are checked separately in the review. A uses P, a script source, exact amount and matching message and owned intent kind as its booking conditions. No branch receives a future schedule as input.

## TRI-R02 · Two activations share one counter

A's inherited Payable enters after provisional transfer. Read the appropriate x, y or z key and require present zero. Call This.Edit reserve(0). The following code executes with this and context A.

1. The outer activation at depth two saves SGET k in a local. It invokes Use.Edit slot 0, L.bridge() at depth three.
2. L.bridge asks Self.View.sample(). Under delegation the original Self price supplies 1. The revised This price resolves at A and supplies 2. After Fix the rate returns to 1. Thus the script still sees one HAC while A can require two capacity units. Call This.Edit reserve(rate) at depth four, entering the same active A selector.
3. With a positive argument the inner activation reads k and writes k+rate−1, including a write at zero premium. Compute rate−1 first in U8. Register defer_current on the live A-owned intent while A's inherited Payable grant is active. Return the rate unchanged through L.
4. Add one to the selected base below and write k. Return the original rate. Payable writes that rate into the tag's receipt, checks its synchronous limit if any, then returns Nil or Bool(true). No library or approval invokes ACTION.

Only the initiating Main is a suspended entry at Payable. Ordinary recursion increments function depth. It never starts another payment. Inspect all code owners, contexts, both counter writes and the captured slot independently of surviving data.

## TRI-R03 · Which event can still refuse?

The outer activation also publishes the new k through transaction-local MPUT at A. Payable can read it with MGET without another status read. When the payment survives selection, R's Deferred at A receives Nil and the captured intent. Verify the kind. Read x,y,z,k once each. The sum is at most six. The following four programs are fixed for an entire history.

| Program | Outer base | Payable returns true | Deferred returns true |
|---|---|---|---|
| EARLY | Fresh k | Updated counter exceeds four | Never |
| LATE | Fresh k | Never | Updated counter exceeds four |
| SAVED | Saved k | Never | Updated counter exceeds four |
| AUDIT | Saved k | Never | Updated counter exceeds four or differs from receipt sum |

Otherwise return Nil from the entry. A synchronous true restores the payment, receipt, counter, memory, intent and callback, then allows the next child. A Deferred true faults after selection and discards the entire candidate. The fallback never reopens. SAVED increases k by one for every booking regardless of rate. It cannot report more than three here.

For any booking construct the agreed units independently from the L revision at the actual booking. Require each receipt to match that fact and A to hold exactly one HAC per paid tag. The discrepancy column is charge minus k. A nonzero discrepancy identifies a bookkeeping error even while usage is within the promised capacity. The valid bit asks only whether capacity four has ever been exceeded. Goal asks whether all three bookings are funded. No booking is refunded or repriced. Thus historical capacity use cannot decrease.

After U all permutations of X,Y,Z deliver the following contrasts.

- EARLY pays F once. The first two scripts are empty and the last still funded. Their identities depend on the order. All accept.
- LATE reaches a refusal at the third Deferred. Without a cut none survive. With both cuts the first two persist. No F payment survives.
- SAVED delivers all three, consumes six units and reports three. The endpoint and per-request payments agree across all permutations. No pair starting just after U exceeds the limit.
- AUDIT stops at the first discrepancy. A separate Fix after a confirmed U enables fresh attempts at rate one. This is an earlier failure and cannot witness a third-booking conflict.

## TRI-R04 · Lose the first booking and try it again

Retry is a single transaction with X's Message and proof. Replace the selection by S11[MainXVote,MainX,F]. MainXVote follows X but returns Bool(true) on normal resumption after the pop. If Payable already returned true, that earlier refusal prevents resumption. Both attempts see the same parent and L edition. An exhausted source stops each at Main. A new attempt must otherwise see the restored script marker, the original balances, the old k, a zero x, a fresh intent creation and no stale registration. The first capture can never drain. Paid work and warm editions survive restoration.

Compare Retry to X at the same source. They have identical receipt, capacity, fallback and acceptance projections. The extra attempted work changes real gas. The registration and restored counts cover successful registrations and losses to a caught refusal. A final veto removes the last callback with its block, outside restored. Attempts counts Main invocations. Inner and outer k show per-attempt writes, identical on retry. A dash means absent.

## TRI-R05 · The time of repair

TRI-021 and TRI-025 both use revision 2 to attempt Z. In the first, X and Y were booked at two units each. Even one more unit no longer fits. In the second Fix came between X and Y, leaving three units consumed and room for Z. U and Fix change future dispatch only. Accepting a repair after an excess booking can neither reverse the payment nor recreate capacity.

## Derivation, charge and design review

The node witness starts at its own profile and uses one accepted transaction per token. The empty witness is a dash. Read xyz as three separate digits. For a charge word b, each script retains one HAC exactly when its digit is zero. A holds the number of nonzero digits. The independent sum of the historical rates is charge. Compare that sum to the digits as well as to the counter. For EARLY and LATE the final counter equals the sum. For SAVED and AUDIT it equals the number of nonzero digits.

There are eight binary receipt words at L0. At L1 book all desired one-unit tags before U and two-unit tags afterwards. At L2 place Fix after that construction. SAVED therefore reaches all 27 ternary words at each of L1 and L2. EARLY and LATE exclude 222 and the three orders of 221. AUDIT retains the eight binary words at every edition. No edit can revert a digit. These constructions give all states under any repetitions.

| Program | States | Accept | Reject | First limit crossings |
|---|---:|---:|---:|---:|
| EARLY | 54 | 247 | 77 | 0 |
| LATE | 54 | 231 | 93 | 0 |
| SAVED | 62 | 283 | 89 | 16 |
| AUDIT | 24 | 116 | 28 | 0 |

Apply [BASE](../ACCEPTANCE.md) to retained transactions and each confirmed reward. P pays fees, gas, F credits and 500000000 u238 per byte of a confirmed edit at full price. Keep fee purity below the floor and all images and packets within 2048 bytes. Each attempted AST edge costs 40. Count entry compute of 48 per Main, 64 per script and 80 per Payable, approval or Deferred. Each funded attempt has three one-byte status writes and three one-byte hits, plus one hit for a fresh reread. Each reached Deferred adds four hits. Thus the attempt costs 216 or 224 storage and the drain adds 32. Include charges from lost children. Add remaining raw work, volatile operations, intent controls, host and view prices, cold loads and byte costs independently. Zero retained status on rejection concerns this transaction. An enclosing block failure can also discard earlier transactions.

The agreement must say whether the capacity limit applies per payer or across the shared receiver. Here the receiver is responsible for the common limit. A script seeing the correct cash price cannot verify the other parties' resource use. Keep a separate receipt for each claimant, the edition at booking and the timing of any refusal. A successful pair cannot establish that the third booking is affordable. The fixed programs assume fresh, eligible, funded continuations and omit height, prior gas and unrelated balances. See [the ordering guide](../review/ORDER8.md), `hvm/src/backend/contract_calls.rs`, `hvm/src/native/control/defer.rs`, `hvm/src/machine/runtime/deferred.rs` and `hvm/src/machine/instance.rs`.
