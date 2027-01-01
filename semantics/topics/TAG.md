# TAG · Two identical transfers, two different creditors

[MND](MND.md) uses bill amounts to identify distinct earnings. Here both candidates pay **2 HAC from A to B**. The selected order alone determines which creditor may collect. [88 primary comparisons](TAG.tsv) select from [484 histories](../hvm/tickets.tsv). In TAG-021 and TAG-057 the signed list starts with x, the first complete payment rolls back and the selected order is y. The first contract arrangement refuses an O claim. The second pays O even though N earned the money.

## TAG-R01 · Who can see the order?

Take independent histories on chain 0 at H=900000. P sponsors both type 3 transactions, starts with 100 HAC and pays fee 10000 zhu each with gas_max=99. F receives alternatives and the miner M is separate. O and N are distinct ordinary beneficiaries. These four accounts begin empty. Parentless immutable A and B have no libraries or prior status keys. A holds 2 HAC funded in a prior transaction through an inert receiver. B is empty. Use strict checks, fresh identifiers, adequate caps, valid short raw programs and the [CBK](CBK.md) transfer encodings. All cases are MODEL.

T has address table [P,A] and P as sole signer. A top-level kind 1025 Message contains the two distinct ASCII bytes xy or yx, the complete list of alternatives in order. Sign the entire transaction including all control choices. A second transaction J follows in the same block at cut 0 or after confirming T at cut 1. The signed alternatives are promises only if funded. **x belongs to O and y to N.** At most one right can mature. Judge it by the actual selected Main in T, independently of what B stores.

T executes S11[first, second, direct P→F 1 zhu]. Each payment Main first checks that its own literal label agrees with its list position using TxMessageSingle. It then calls Ext.Edit A.open(label) with one Bytes argument, receives the live handle without conversion and binds it using intent_use. A.open creates an A-owned record of that kind. Run inline ACTION kind 14 A→B 2 HAC. Pop the Main binding on normal return. Each leg has one prior active entry at its two hooks. No nested contract dispatches an ACTION.

1. A.PermitHAC checks P as main, B and amount f80102. It obtains the one-byte label from intent_kind on its own bound record, writes A.p and publishes the same value at GPUT g. Register defer_current. This registers (A, A's handle). The current slot passes to both hooks.
2. B.PayableHAC checks P, A and the amount. Under FOREIGN try intent_kind directly. This attempt has a live slot but the owner is A. Expect IntentNotOwner before a B write or registration. The four controls fix NOTE, O, go and cut 0, varying list order and whether the first Permit already refused.
3. In the other profiles B reads GGET g. **GLOBAL** uses that label. **HEAD** uses the first byte of the original Message even on the second attempt. B writes that selected label to B.q, creates a B-owned intent with that kind and requests defer with its explicit handle. B need not pop or inspect A's slot. Even identical kinds belong to distinct records. The global passes data within these fixed programs. It conveys no authority to use A's handle.

## TAG-R02 · One winner and two callbacks

Under keep the first branch completes, Main returns Nil, bitmap 01. Both label choices give the same result. No second payment or F payment occurs. See [BND](BND.md) for capture semantics.

The winning pair registered A then B. First B.Deferred reads its captured kind, stores B.d and publishes the same label under GPUT e. Next A.Deferred reads its own captured kind, stores A.t and compares GGET e to that kind. Each entry receives Nil. This comparison concerns independently captured labels for one payment. All named status keys and their Bytes values occupy one byte. The two globals use distinct one-byte keys and expire before J. The receiver cannot read a foreign intent in order to determine the original creditor.

## TAG-R03 · A different branch at the same price

The non-keep profiles reverse the first branch. For permit and payable, the corresponding compiled hook refuses after its registration with Bool(true) only when the actual g is the first label. For main, Main returns Bool(true) after popping the successful payment's binding. For group the first child is S22[payment Main, separate Main returning Bool(true)]. The second branch always uses a fresh Main and the other label. The payment amount and addresses do not change.

Revert removes provisional balances, both parties' attempted records, writes, global data, captures and membership at that mark. An early Permit vote removes only its own registration. The other three remove both, including a successful inner payment in group. A second HEAD creation can therefore reuse the same B kind. Local charges and warm loads remain. With GLOBAL the second pair agrees and the outer bitmap is 02. In TAG-024 N receives the entire 2 HAC. The order in the signed message never changed.

## TAG-R04 · Agreement checked during payment

Under NOW, B compares q with g from its local operands after registering. Return Bool(true) on disagreement. Under HEAD after a lost first branch, both the second attempt and its two new registrations are lost. The third selection child pays F one zhu and sets bitmap 04. Neither bill earns a right, no callbacks run, and J finds an empty B. This is TAG-063. The one zhu from P never reduces A's 2 HAC.

## TAG-R05 · Agreement checked after selection

Under FINAL, only A.Deferred votes Bool(true) on a mismatch. The receiver has already returned from its callback. The vote rejects the entire candidate, including B.d, A.t and both balances, with no third alternative. Compare TAG-065 with TAG-063. The former reached the same wrong q but can publish neither an alternative nor the subsequent J.

## TAG-R06 · Independent authorization of the later payment

Under NOTE, keep both labels even when the final comparison disagrees. Treat the compared result as ordinary data. Each program otherwise returns Nil. The selected debtor-side record A.p=A.t may now differ from B.q=B.d. For a retained T payment record the selected right from the surviving branch, independently of B.d. There is no funding obligation if no payment survived T.

J supplies a top-level RequiredSigners declaration for exactly the proposed claimant O or N, in addition to P. Supply both signatures. Use one Message 00 for go or 01 for hard. Run S11[Main, P→F 2 zhu]. Main verifies exactly 2 HAC available at B by BalanceFungible before dispatch. An empty account returns Bool(true) from Main. Otherwise ACTION 14 pays B→claimant 2 HAC.

B.PermitHAC checks the main, amount, submitted beneficiary signature and destination, reads d and the absent r, and refuses a destination other than the party named by d with Bool(true). On a match write r as one byte naming O or N and return Nil for go or U8(1) for hard. There is no destination hook or registration in J. A refusal restores the proposed payment and pays the alternative. A hard stop discards J and retains T only across cut 1. A current valid signature establishes who approved the request. It cannot determine whether T chose x or y.

## Publication and accounting

The table lists captured labels in attempt order separately at A and B. A dash indicates no capture. The discarded count covers registrations restored by caught refusals only. T_selection is provisional until T's block is confirmed. Draining BA consumes only the winning pair. For a failed J inspect the T payments and appointment of the creditor on the last confirmed head. Require A+B+O+N=2 HAC. Require both sender and receiver records to match the appropriate captured labels. All business status keys start absent. A missing right is distinct from a funded right whose holder cannot collect.

- **Open** is 2 HAC exactly when a retained funding movement has no payment to its rightful beneficiary. Excess is the delivery to a different beneficiary. Uncovered is max(open−B,0). A wrong ticket can have zero uncovered amount and still require a correction before payment. Probe a fresh claim by the actual creditor and separately by the registered one. A disclosed mismatch creates no authority to pay twice.
- Apply [BASE](../ACCEPTANCE.md). M gets 8 HAC per retained block and 10000 zhu per retained transaction. P pays those ordinary fees, gas at 500 zhu per net unit and F, including both alternatives if reached. Discard every effect of a rejected block.
- Charge each attempted selection edge 40, including the group and its two children. Entry bases are 48 per Main and 80 per Permit, Payable or Deferred. In T each entered Permit writes once, each non-FOREIGN Payable writes once and each reached Deferred writes once, at 64 storage per write. A reached J Permit incurs an 8-unit hit and a miss, plus 64 for a match. Include local charges even on restored attempts of retained transactions. Add remaining loads, host instructions, calls, buffers, queries and native controls before pricing total gas. No rebate or extra9 applies.

## Independent count

There are 2 orders × 2 relay choices × 5 first outcomes × 3 audit times × 2 claimants × 2 endings × 2 layouts, plus four FOREIGN controls. Among 480 regular histories HEAD after a lost first attempt causes 192 disagreements. Of these 64 abandon both requests in NOW, 64 reject in FINAL and 64 retain the incorrect mapping locally in NOTE. There are 352 histories reaching J with funds. Exactly half have a matching claimant and half of those use hard, giving 88 more failures. With four foreign reads there are 156 rejections and 328 acceptances.

Of the 64 mismatched NOTE histories, 16 pay the wrong person, 32 refuse the rightful creditor and 16 stop on J's matching hard signal. Eight of those last sixteen retain the wrong ticket after confirmation. Thus 40 surviving funded tickets have the wrong label and no release, in addition to the 16 diverted payments.

## Design review

Order identity must survive selection independently of amount, recipient address, original list position and later signatures. In this model G is meaningful only because the sender writes it and no other writer intervenes before B. A different call graph requires a separate premise about who can supply or overwrite that label. Distinguish proof of agreement between the two live records from proof of which branch actually won. Consult [INT](INT.md), [SIG](SIG.md) and `hvm/src/native/control/{binding,defer}.rs` for the slot and signer boundaries.
