# Design review · What must remain true across features?

These judgments are independent of execution results. A requirement describes a property that users, contracts or block producers need. A prediction depends on a stated profile. A recommendation is a proposal for review. Neither a prediction nor a recommendation authorizes changing history. See the [decision register](DECISIONS.md) for alternatives.

## 1. Authorization must follow the operation

A debit needs authority for the actual payer. The receiver may impose an additional condition on taking custody. Invoking code supplies neither consent on its own. Assign independent evidence to the admission signer, dynamic payer or script lock, receiver and decision to finalize.

[HOOK-R01–05](../topics/HOOK.md) gives a useful ordering. A credit is provisional when the receiver evaluates it. The receiver can require a post-transfer balance, and its refusal must unwind the sender's earlier writes too. A valid P2SH registration establishes which predicate applies. Running it once per spend matters when it reads a changing balance or amount. Preserve payload types and counterparties. Holding a valid witness for one transfer cannot by itself justify a second, different amount.

[Permission sites](../hvm/PERMISSIONS.md) separate the authority of Main at depth zero from its code, frame and number of live VM entries. CODE_CALL may reuse Main's workspace, yet M6 lacks the original ACTION permission. S0 has depth zero and lacks that permission as well. A callback running while Main is suspended must not borrow Main's privilege. This restriction is coherent if the transaction author intends a single site to originate host actions. It constrains composition, so any proposal to widen it needs an explicit delegation rule for payer, operation, amount and lifetime. A blanket grant to all Edit code would erase the boundary.

## 2. A stable address does not imply stable behavior

[Library L02–L08](../hvm/LIBRARY.md) isolate a dependency change behind a fixed script. Inherited f returns 1 before an override. With identical script bytes, the new local f returns 2 and directs the payment to fallback. Adding unrelated g leaves delivery intact. The distinction is observable even when signatures and return types match.

An authority approving additions should not silently approve replacement of an effective inherited method. Evaluate the resolved provider under both versions, and authorize replacement under the old policy before publication. Check revision and loaded code as a pair. A verified update of L can still change an outside script's decision. A protocol promising live dependencies must make that exposure explicit. A protocol promising stable quotes would need immutable dependencies or a checked revision or output condition. Record which guarantee the particular witness relies on.

Storage ownership is separate again. In [CHAIN-044](../hvm/CHAINS.md) L writes B.k and parent Q writes B.done. Their own sentinels remain 77 and 88. Paying the right account while writing to the provider's storage violates custody even when final ledger balances agree.

## 3. Failure must have a precise owner and deadline

A value can be useful ordinary data and an invalid entry status. The contract receiving U8(1) can compare it, while forwarding it unchanged as a lock status faults in L09. [HOOK-R04](../topics/HOOK.md) treats Bool(true) as a recoverable refusal only while a live recovery context exists. Preserve the type until the entry interprets the value. Treating every nonzero value as a refusal would make execution errors select a different payment.

| Case | First decisive event | Economic result | What it establishes |
|---|---|---|---|
| [CHAIN-038](../hvm/chains.tsv) | Main refuses while its AST attempt is live | F receives 11 zhu. No payment to B or deferred writes. Revision 1. | Cancel provisional effects and registrations together. Charge the attempted path. |
| CHAIN-043 | A refuses in cleanup after B cleanup | No F or B credit. No cleanup writes. Revision 0. | A completed selection cannot be reopened. Discard the same-block update too. |
| CHAIN-131 | Same late refusal, U already in parent | No F or B credit. Revision 1. | The focal candidate cannot undo a confirmed predecessor. |

Giving a failed child its work budget back can make repeated computation free. Keeping its business effects would allow a rejected transfer to influence a later branch. Preserve consumed resources under the stated rules, restore business state and reversible credits, and compare the next branch's budget. Charge zero on chain for the rejected candidate. A warm access must refer to the same valid version, independent of process cache history.

[INT-033/034](../topics/INT.tsv) expose another distinction. A deferred registration can retain an identifier after destruction. Reopening the same kind creates a different object. The old binding can exist while a live lookup fails. Reattaching it by kind would transfer authority to an object the original registration never named. Specify whether a query asks about binding or liveness.

## 4. Equal economic inputs deserve an explicit equivalence rule

[CHN-024](../topics/CHN.tsv) gives each side 1 HAC encoded differently. After three 0.1% periods, exact compounding gives 1.003003001. With six decimal places the last three digits disappear, while the finer side keeps them. The difference is 10 units of 10⁻¹⁰ HAC. No conservation check alone decides whether different interest for equal principal is fair.

[PAY-038/039](../topics/PAY.tsv) predict that the same long representation of 1 HAC can fail on first receipt and succeed with a preexisting 1 HAC balance. The latter permits normalization after addition. Both examples warrant a decision about which operations may observe representation. Exact wire bytes can matter for size limits, commitments and script arguments. Economic entitlements should depend on value unless a representation-dependent rule is intentional, bounded and documented. Specify the pricing grid, rounding point and beneficiary for new rules. Preserve historical grids under their own profiles. Avoid silently rewriting signed inputs.

## 5. Boundaries are economically observable

[CHN-028/029](../topics/CHN.tsv) start with exactly the channel deposit. Opening and closing inside one transaction restores the funds before the fee falls due. Separating them in the same block causes the first settlement to fail. In [Y1, Y3 and Y4](CROSS.md) an empty inscription list may still carry cooldown. Ownership counts cannot identify the next permitted edit. A batch is equivalent only if it preserves authorization, intermediate visibility, recovery, settlement and the next permitted operation.

[Hand accounting](ACCOUNTING.md) requires per-recipient conservation as well as the supply equation. Reconcile actual rights, liabilities, fee splits and recorded statistics separately. A known difference in a diagnostic total can be classified after deriving the business effects. Any total that affects a later decision remains part of the required state.

## 6. What does a function declaration guarantee to its caller?

Three different commitments need names. A call can be allowed to enter a function, restricted in what it can read or write, and still able to change a shared argument. Those promises have distinct observable consequences.

| Question | Controlled comparison | Prediction and implication |
|---|---|---|
| Does internal mean inaccessible from other contracts? | [CALL-012/013](../topics/CALL.tsv) and [CODE-045/048](../topics/CODE.tsv). Keep a read-only body returning 4 and remove its external flag. | Under CALL-R02, Ext.Edit fails at the first internal match. Ext.View can still call the body and obtain 4 if its other gates pass. A protocol promising full call isolation would reject both. |
| Can an upgrade remove a caller's future options? | [CODE-047/048](../topics/CODE.tsv). Confirm the library change first. Try a caller append retaining the old Ext.Edit site, then independently consider a caller with Change replacing that site by Ext.View. | The unchanged site prevents the unrelated append before the approval hook. With a valid replacement and old Change approval the caller can reach revision 1. The library stays at revision 1 in both histories. |
| Is Pure sufficient to remove a copy? | [CALL-036–038](../topics/CALL.tsv). Give an ordinary Pure callee a list by DUP or by CLONE and append one member. Have its Edit caller persist the original length. | DUP predicts U32(2), CLONE U32(1). A shared list passed inside a tuple across contracts can also change without a write to the callee's storage. Omitting the copy can change consensus state. |

The visibility rule is reasonable for a system whose external flag protects state-changing calls. It is inadequate for a promise that only a contract's own code can invoke internal functions. Pure is reasonable as a restriction on host effects if the language and compiler preserve reference identity. An optimizer needs a separate immutability or non-aliasing guarantee. None of these examples requires changing historical bytecode. Decide which promises the protocol actually makes and apply them consistently to admission, invocation and upgrades.

## 7. Cross-check the promises against changed histories

[Round 2](ROUND2.md) applies these questions to twelve additional topics. The [comparisons](contrasts.tsv) identify the narrowest observation that separates two interpretations. Focus on three commitments when writing a protocol or contract specification.

- **Custody.** A transaction-level signature, satisfaction of a script threshold and an authorized debit are three independently visible events. In [SIG](../topics/SIG.md) moving a check from Main to the receiver can remove an entire fallback path. In [SET](../topics/SET.md) a later price change can preserve custody while withholding release. Record the actual person or program that must approve each stage.
- **Persistence.** A successful read can settle rent. Requiring equal next-height reads without checking the underlying record would miss [LSE-008 versus LSE-009](../topics/LSE.tsv). Specify which state changes are part of reading and how a lost scope restores them.
- **Aggregation.** Supply during open exchange requires a liability term. The period used to calculate a fee or entitlement also matters. The six-atom [rounding table](../hvm/rounding.tsv) is a finite example of why settlement times and grouping rules belong in the economic specification.

## Evidence from a later observation

A scalar receipt records a particular read. For [LIF-003](../topics/LIF.tsv), an older service callback runs after the reservation checks the subtotal. Its final sales agree with LIF-001. For [HLD](../topics/HLD.md), an edit in another transaction changes the inscription while the former holder retains the old observation. Specify whether a receipt certifies a prefix, a completed transaction or the current asset. For a complete itinerary, bind expected participants and finalization order in the application agreement.

The first two cases involve incomplete evidence. [FRC](../topics/FRC.md) and [RBT](../topics/RBT.md) also expose precision loss. Keep signed amount bytes and projected rent separate from the displayed value. When a policy changes a charge, ask whether it affects the first unaffordable operation or final settlement. [BUD](../topics/BUD.md) gives a distinct inter-block case where the earlier confirmed block changes the next quote.

[The assumption reviews](ROUND3.md) identify where a plausible case cannot reach its stated observation without extra prerequisites. The same question applies to newly added histories. Rule-level review does not by itself establish executable reachability.

## Agreement over several accepted settlements

[ENT](../topics/ENT.md) identifies a missing premise even before a transfer can run. A form that needs a supplied argument can satisfy a check for some valid input while failing the actual Main entry. Record which entry admitted the function and whether it could be stored. Only a reached return can discriminate between Bool(true) and U8(1).

[CLM](../topics/CLM.md) compares three programs under the same award promise. Choose the agreement before comparing execution traces. If two deposits of three units justify a cumulative award of three, the amount paid must be bounded by the earned amount after every accepted prefix. A final successful opportunity after the second deposit should clear the remaining balance. The two requirements distinguish an extra payment from an unpaid balance. A terminal acceptance count verifies neither.

A migration in [MAP](../topics/MAP.md) also has a prefix condition. Each intermediate status save must fit even when the final result would be smaller. A recovery in [DRN](../topics/DRN.md) has its own condition. All remaining callbacks must fit after the previous group lost its payments. Preserve separate evidence for each of these three claims. The [paired controls](CONTROLS.md) illustrate how to identify an earlier refusal that would invalidate a comparison.

## A receipt needs an independent quantity

[FUS-004](../topics/FUS.tsv) records both a remaining allowance of 8 and a derived debit of 1. Together they recover the opening allowance of 9. They cannot establish how much should have been charged. The earlier provider supplied 2 and the handling charge was 1. Keep that quote and require a debit of 3. An approval check performed after callback selection can reject a mismatched result. It cannot recover the alternative payment at that point.

In [RNT](../topics/RNT.md) a new read gives the outer writer the current value after recursion. In [BND](../topics/BND.md) a helper has to know whether it owns local intent slots. In [LCK](../topics/LCK.md) the caller chooses whether to consume a refusal as ordinary data or pass it to the lock. In [PRV](../topics/PRV.md) the library address alone cannot determine the state instance used by a nested lookup. These are separate reasons to record the actor, input scope, historical terms and final consumer before deriving a business result. See [paired observations](SEPARATION.md).

## What did the parties agree to at the last confirmed head?

In [round 6](ROUND6.md), determine three things at the time a right is created. Record its beneficiary, quantity and the event that makes it payable. For each later operation ask separately whether it changes future terms, amends existing rights, or authorizes a release. A storage renewal can preserve evidence while the filing deadline stays fixed. Accepting a new price can leave old deliveries payable at their original price. Crediting the original party can still lack the necessary approval.

Apply that distinction to the [76 paired histories](SEPARATION6.md). They require either the trustee set on the specific release or ownership at the earlier close. Keep the evidence in the later review even if an application chooses to store no permanent record. A review that reconstructs both the promise and its performance from a single paid marker cannot distinguish a wrong payment from a correct one.

## Can every outstanding commitment still be honored?

At [QN-216](../hvm/quota-nodes.tsv) the customer has received one member visit and one guest visit. Neither limit was exceeded. Two member credits remain against three member visits due. Include the remaining capacity to perform the promise in the acceptance review. A check that fires only on an excess visit first notices the problem later, if ever.

Also distinguish an attainable goal from a stable one. At QN-104 both grants have been met exactly. Another Solo is still permitted. Seek evidence for completion, a further request and the first operation that made correct completion impossible. [Same-record histories](histories-07.tsv) explain when even an arbitrary continuation under the stated observables cannot replace earlier evidence.

## Who received what under a different ordering?

[AB-05120](orders-08.tsv) ends in the same business position in both orders. Keeping only net changes loses which request caused the refund. In [TRIAD-0043](triples-08.tsv) every ordering agrees even on the receipt amounts, but together they exceed the promised capacity. Preserve the per-request outcome, check the cumulative limit independently and verify the last publication point on failure. A correction in a later transaction may repair a counter while leaving the earlier obligation unresolved. See [order and grouping](ORDER8.md).

## Which obligations can still be settled?

A paid registration creates a future obligation without reserving the price of its fulfillment. In [DMC](../topics/DMC.md) the last base can fail after two paid receipts. In [RDM](../topics/RDM.md) both cleanup and refund can complete while the ordinary fee is still short. Establish the economic promise before selecting a meter bound. For a guaranteed fallback, budget for all earlier paid work and the surviving path. For an optional fallback, state which rejections remain terminal. Track the transaction reserve, the posted rebate, any later restore, the actual refund and the final collectible balance. [Round 9](ROUND9.md) gives independent numerical boundaries for those distinctions.

## Can a funded execution miss the promise?

[PLANX-0217](plans-10.tsv) separates the least opening that can complete from the least that can deliver the agreed parcel count. A budget estimator needs the offer in force at booking if it is to claim service feasibility. The [five matched pairs](twins-10.tsv) show how the same physical records, payer bill and miner credit can hide a different renewal order or a late payment. Freeze the applicable deadline, generation and obligation at the point where they arise. Check a confirmed prefix separately if a later block fails.

## At what instant should a balance determine eligibility?

In [round 11](ROUND11.md) the sponsor can pass a balance check by locking more funds. Another program approves the correct ticket at exactly one spendable balance. If the offer concerns wealth before prepayment, the balance observed in a callback can be the wrong evidence. Record the intended measurement instant, who owns each debit, which work is paid after restoration and who bears a later failure. [BOOKY-0001 through 0004](settlements-11.tsv) preserve an identical first receipt yet change the second delivery.

## When do the records stop proving the obligation?

[DBL-001 and DBL-002](../topics/DBL.md) erase both named allocations on confirmation. Check the votes that actually assigned places. In [RID](../topics/RID.md) two receipts can conceal one copied approval. In [RSP](../topics/RSP.md) a rival proof pays the same amount. In [HND](../topics/HND.md) an old order can acquire a new price through migration. In [OBS](../topics/OBS.md) a valid host response can still send a sale to a no-delivery fallback. Keep each entitlement through its lifetime and check [future stability](STABILITY.md).

## Review priority

Resolve the hypotheses affecting dispatch, authority and rollback first (D04–D06), including the declaration guarantees in D11 and D12. Then decide economic equivalence and ordering (D07–D08). D01, D02 and D09 block their respective OPEN predictions in parallel. D03 and D10 need explicit source reconciliation. Record decisions with height and chain scope. The [baseline](BASELINE.md) adds a byte-profile requirement for IR. No verdict about a node follows from this analysis alone.

