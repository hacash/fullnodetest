# FUS · Can a recovered script payment settle a nested reservation?

These [80 primary predictions](FUS.tsv) and [328 histories](../hvm/weave.tsv) put the other four round 5 claims in one candidate. A script approves a transfer under a library quote. The receiver temporarily delegates to the same library, which calls back into the receiver. Two registrations settle the result. A smaller payment is available only before selection closes.

The application promises a **one-unit handling debit plus the actual internal quote**, even if the script continues to see the original rate. A retained 2 HAC payment has internal rate 1 or 2. A replacement of 1 HAC has rate 0. In all three cases a published receipt must satisfy

    9 − A.k = A.b = 1 + A.t
    A.a = A.k

Allowance units and HAC are different quantities. The first equality is a bookkeeping identity. The second compares that bookkeeping with the amount the transaction owed. The agreement is an independent business premise. A valid return at every VM boundary does not guarantee it.

## Parties and setup

Each MODEL starts from its own confirmed setup at H−1, H=900000. Use chain 0, full checks, type 3, gas_max=99 and 10000 zhu per transaction. P is sole main signer and has 100 HAC. The miner is a separate ordinary account. Script S has 9 HAC. Contract A has zero HAC, U8 k=9 and no t,a,b. Use single-byte ASCII keys, U8 values and verified setup setters. Parent R and library L each have their own k sentinels 71 and 72, no t,a,b and no HAC. All roles differ. No rent, logs, rebates, old intents, additional callbacks or unrelated work.

Deploy L and R before A. L is independently updatable by P, with no parents or libraries. R has no parents, libraries or approval hooks. A inherits only R and uses library [L]. Each ordinary function is external with a distinct selector except for the specified matching overrides. Use raw bytecode, valid upper bounds of 2048 encoded bytes for each stored image and edit, adequate instruction and gas limits and commitments matching the row. For zero parameters pass packed Nil. Ordinary numeric returns are U8. No conversion applies to entry statuses or returned handles.

- L supplies rate()=1, sample(), bridge(), reserve(U8) and an accepting Change. L.reserve is a local admission target returning 72. R supplies PayableHAC, Deferred and reserve(U8) returning 71. Neither stub may supply a live reservation.
- A supplies rate()=2, reserve(U8), mid() and open(Bytes). Open creates an A-owned intent using the supplied kind and returns its live handle. Neither A nor R is edited.
- **U** changes L.sample alone, from Self.View.rate to This.View.rate. Use a standalone kind 41 at full price 500000000 u238 per encoded edit byte and fee purity under the floor. L's old Change returns Nil with no state writes. Approval runs once per reached U. No code changes between callbacks.
- **T** uses table [P,A], a single [W](CBK.md) with script library [L], then S11[first, W1]. Call the reduced Main W1 to distinguish it from witness W. **UT** and **TU** are the two orders. Cut 1 confirms the first transaction before the second. Cut 0 puts both in one candidate. If T fails, a subsequent U is never attempted.

## FUS-R01 · Which frame owns the live slot?

Each payment Main first calls Ext.Edit A.open with byte x, then binds its returned handle X by intent_use. Execute one inline kind 14 ACTION S→A, 2 HAC on the first attempt and 1 on W1. Pop the Main binding after a successful ACTION before returning a Main vote. A failing ACTION unwinds the Main. Both authorizations use the same registered lock. The script checks the exact [CBK fields](CBK.md), P, amount, destination and witness, calls Ext.View L.sample and requires 1. It then calls memory_init on a one-byte key in S, returning Bool(true) only on a repeat as in [LCK](LCK.md). Both reached stamps must be new, including after restoration. The Nil padding in the script arguments is independent of the captured intent scope.

R's Payable runs at A with X. For amount 2 it invokes This.Edit reserve(0). This finds A.reserve, which saves A.k=9, calls Self.Edit mid(), then continues with the returned rate. Mid enters with X. Use the following four independent paths to L.bridge. A normal invocation forwards its result unchanged. Replacement leaves no old mid continuation.

| Frame | At mid | At L.bridge | Expected result |
|---|---|---|---|
| USE | Use.Edit L.bridge | Keep the inherited base | X |
| CODE | Push explicit empty E, then CODE_CALL L.bridge | Pop one local slot | X below E |
| ISO | Push E, then Use.Edit L.bridge | Try to pop | Empty local stack, stop before the inner debit |
| EMPTY | Push E, then CODE_CALL L.bridge | Keep E | Inner debit can run, defer_current fails |

ISO and EMPTY are two early controls per order and cut. They use FRESH, XE, go and check. Their later axes are fixed. See [BND](BND.md). A pop on the ordinary child cannot reach the caller's push.

L.bridge calls Self.View sample() **before** the indicated slot edit and obtains v. Under delegation or replacement the context and this remain A. The old function therefore returns 1, the new function 2. By contrast the script's Ext call made L the instance and still returned 1. See [PRV](PRV.md). After the slot edit, L.bridge calls This.Edit reserve(v) on A. This reenters the same selector with v>0, so there is no further recursive call.

The inner activation reads A.k and writes k=9−v and t=v. It immediately requests defer_current, then returns v through the bridge. The inherited Payable grant is still active. Only X is a valid current request here. E on EMPTY is unbound. No ordinary frame executes ACTION.

## FUS-R02 · Close the synchronous part

On return the outer reserve subtracts one and writes A.k. **FRESH** uses a second SGET. **SAVED** uses the cached 9. Return the rate as ordinary data consumed by the inherited Payable. Its empty registration defer(Nil) occurs immediately **after** reserve under XE or immediately **before** it under EX. Thus X always comes from the inner activation while E always comes from the inherited entry. Both carry A. The first queue column records chronological order.

**go** completes normally. Under **number**, Payable returns U8(1) after both registrations. This stops the candidate before selection succeeds. Neither W1 nor cleanup runs. No ordinary U8 result has this entry meaning.

## FUS-R03 · Three ways to lose the full amount

- **receiver** returns Bool(true) at the same point as number. The suspended Main does not resume normally.
- **main** lets Payable return Nil, then the resumed Main pops its binding and returns Bool(true).
- **group** replaces the first selection child by S22[payment Main, separate Main returning Bool(true)]. Even the first merged child is lost.

The alternative W1 must recreate x, use the same script witness with a new memory stamp and find A.k=9. Its inherited Payable takes a separate direct path. Read k once, require 9, write k=8 and t=0, request X with defer_current then E with defer(Nil) in this fixed order and return Nil. It makes no recursive call. The first queue, script stamp, balance movement, allowance writes, record, allocation position and prior membership must all have been restored. Keep the work and warm loads. W1 ends normally. Only the replacement queue drains. FUS-006 through FUS-008 reach the same retained state through three different paths.

## FUS-R04 · Order is a dependency

After selection drain from the end. A.Deferred is provided by R. It distinguishes X by intent_bound and intent_kind=x. For E it reads k once and writes a=k. For X it reads a once. Missing a returns Bool(true) immediately. Otherwise read t, write b=9−a and apply the selected audit. Both entries receive Nil. Use one set of instructions for first and replacement settlements.

An EX registration therefore reaches X first, finds a missing and stops before E. In FUS-003 the provisional debit was correct. The ordering requirement alone prevents settlement. Selection is closed, so a failure here cannot try W1. A lost EX followed by W1's XE is valid.

## FUS-R05 · Comparing two records of the same error

**record** accepts after writing b. **check** returns Bool(true) if b differs from 1+t and otherwise accepts. In FUS-004 the inner debit leaves 7. The outer SAVED write sets 8. E records 8 and X derives 1 from it. This pair of records agrees internally, yet the quote 2 required a debit of 3. Under check, FUS-005 instead discards both transactions. FUS-029 confirms the library edit first and retains only that edit on refusal. At a retained receipt, comparing b with the original quote is essential. Computing b a second time from k would reproduce the same bookkeeping error.

## FUS-R06 · Fresh settlement and counting

For FUS-001 and FUS-002, the sequence 9→7→6 leaves (k,t,a,b)=(6,2,6,3). Reordering to TU gives 9→8→7 and (7,1,7,2). Either final ledger can contain L at revision 1. Do not infer the earlier quote from a present-day library query. Each accepted W1 leaves (8,0,8,1).

The regular product contains 2 orders × 2 cuts × 2 frames × 2 debit policies × 2 queue orders × 5 signals × 2 audits. For each order and cut, 48 of 80 histories reach W1 and all settle. The 16 numeric failures stop synchronously. Of the 16 go histories, eight fail on a missing a, two fail the independent check and six publish the full amount. Two of those six have a short debit. Add the two early controls per layout. The 328 histories therefore include 216 accepted (192 W1 and 24 full) and 112 rejected. Exactly 8 accepted histories miss the declared obligation. This is a bounded count, not an estimate of frequency.

## Evidence and charging

A dash denotes absence or a stage never reached. In the table, quote means the rate inside L.bridge, observed even before ISO stops. The two digits in observed_ab are the local a,b, including an attempted pair rejected by the audit. Matrix selection is provisional. On rejection keep only U in UT with cut 1. A failed T leaves the original S,A balances 9,0 and k=9 with absent t,a,b. On acceptance keep both IDs, 2 or 1 HAC at A with the corresponding debit at S, L revision 1 and the four stated keys. Check the original sentinels. Pay the miner 8 HAC per confirmed block plus 10000 zhu per retained transaction. P pays those ordinary fees, gas at 500 zhu per net unit and the retained edit. Apply [BASE](../ACCEPTANCE.md).

- For each reached payment attempt charge one Main, lock and Payable for 192 compute in entry bases. Add 48 for the group vote and 80 for each entered Deferred and approval. Add 40 per AST edge, one per payment attempt plus two for group.
- The initial SGET costs 8 storage. The inner read and two writes add 136. A returning outer write costs 64 plus 8 only for FRESH. W1 adds 136. Completed E adds 72. X adds 80 on a hit including the final audit refusal, zero on a miss. Only retained transactions publish charges, including the work of lost first attempts. U has zero status cost.
- Add actual instruction, ACTION, invocation, load and native charges separately, including all repeated work on W1. Retain the original program bytes and each selection edge before promoting a cost claim. No special budget, historical deployment or activated release is asserted.

## Design review

The two independent requirements are the debit owed under the historical quote and the availability of the evidence the last callback needs. Moving the check to a final callback can prevent publication while eliminating a smaller-payment option. A product offering recovery must decide earlier or explicitly allow this late rejection. A contract that needs both claims should preserve an independently obtained quote through both callbacks. See [RNT](RNT.md), [the HVM introduction](../hvm/README.md) and [the decision register](../review/DECISIONS.md).
