# From a script payment to dispatch after an inherited upgrade

A script pays two HAC for an order of two parcels. The receiver registers a callback, confirms the raw amount and records the quantity. A separate edit then changes the quote for future business. In [FLOWY-0002](continuity.tsv) a library reenters the merchant and dispatches one. In FLOWY-0050 it calls its own quote and dispatches three. In FLOWY-0098 it first proposes one, loses that write and lets the original parent supply two. All three histories retain the same transfer, receipt, booking, approval and edit.

The [288 predictions](continuity.tsv) are ASSUMED and MODEL. They cover 12 profiles × all six orders of three transactions × four block placements. The table gives 76 acceptances including 60 fulfilled orders. Two additional orders survive a later rejected block. These are conditional deductions under the following declarations. Prior deployment, wire images, authority, commitments and the parent need independent evidence. No node result is claimed.

## Agreement and state

Use strict chain 0 at 900000 on parent 899999 with valid ancestors, fresh IDs, valid times, ample capacity, full active storage allowance and a reward of 800000000 zhu to miner M in each block. Sponsor P, ordinary backup payer I and M start with 100, 1 and 0 HAC. Script S starts with 9 HAC. The merchant X and its parent contracts U and L start empty. All roles are distinct. No unrelated action, credit, lease, log or prior order exists. No program reads height. The last possible block is 900002.

| Letter | One fresh type 3 transaction |
|---|---|
| A | Register S's proof, try two direct payments and then a backup. A successful merchant payment settles its registration at transaction close |
| B | Pay to edit X, changing its effective quote or adding an unrelated selector |
| C | Invoke X's inherited dispatch function, with a second Main available only in RETRY |

The customer authorizes **one two-HAC transfer from S to X**. Payment books two parcels if no effective quote replacement has yet been approved, one if it has. The approved addition of an unrelated name leaves the offer at two. Compute this promise from the signed schedule, retained transfer and order of the approved packets. Later edits never change it. The obligation requires one surviving shipment of exactly that size and no payment by I. A receipt or status value alone establishes none of these facts. MET concerns the order only. A later edit can fail after safe delivery. Without a retained purchase the promise is zero and the goal is MISS.

## Bind the images and permissions

Use previously paid kind 40 deployments by P in order L, U, X with four-byte nonces 1, 2, 3, empty constructor arguments, revision zero and valid editions. No constructor is needed. L has no parents or libraries. U is parentless with library [L]. Both are update-locked with no reserved hooks. X inherits **[U,L]** in this order, satisfying the requirement that its parent's library also be an inherit member. X has an empty library list. U's q precedes L's q on inherited lookup. Bind S as the distinct version 5 address for the exact lock below with empty library list and proof path.

All bodies are raw bytecode. Use zero marks, reserved fields, extensions, unused lists and code configuration. Ordinary selectors are four-byte big-endian integers and ordinary inputs are U8. Use descriptor 2120 for U8 results or 1120 for Bool. Only the four U dispatches are external, flag 80 hex. Ordinary lists follow selector order. Reserved functions are local to X and appear in decimal selector order 1 Change, 2 Append, 50 Deferred, 65 PayableHAC. All arguments can remain below working operands on exit. RET returns the top value.

| Owner | Selector | Program |
|---|---|---|
| L | 1 q | `P3 RET` |
| L | 2 bridge T | `CALLTHIS(q) RET` |
| L | 3 bridge L | `CALLSELF(q) RET` |
| U | 1 q | `P2 RET` |
| U | 4 TO, 5 LO, 6 TE, 7 UE | Dispatches below |
| X1 | 1 q or 8 extra | `P1 RET` |

The four ordinary calls Ext, Use, This and Self are Edit Invokes. Main uses Ext at slot 1 of [P,X]. U executes with X as state and context but with U's library list. Use selects slot 0 of that list and keeps X as state. L then calls This to search X first, or Self to search only L. A Self call in U instead searches only U. L's own q also makes its This site statically resolvable. Depth stays within the [call permissions](../hvm/PERMISSIONS.md). No nested program, hook or script dispatches an ACTION or makes an external transfer. All money moves in direct actions, settlement or B's price burn.

X alone owns the status map. Keys 01, 02, 03, 04, 05 are r, d, Q, G, D respectively. All start absent. The first two store the exact three amount bytes, the latter three U8 quantities or tags. Absence reads Nil. No parent owns a copy.

## A · Who signed and what did the receiver confirm?

Each transaction has P as main, m=57, fee 10000 zhu, zero tail mark and otherwise valid signatures except the deliberate omission in NOSIG. Use the canonical two-address list [P,X] and inline transfer fields. Sign P on the fee-bearing hash, I on A's fee-independent identity. Both commit to the complete action tree and raw tail under [TX-R04](../topics/TX.md). I is required by the last child even when it never runs. The exact signer set is {P,I} for A and {P} for B and C. S uses a script proof. No extra signer declaration occurs. Use strict sequential transaction preparation in the order listed, including signature checking before accounting, escrow and execution for that transaction.

A is top-level W then `S11[T1,T2,F]`. W is kind 46 with witness aa, except bb in WITNESS and omission of the entire W action in OMIT. Each Ti is kind 14, S to X, for i HAC, encoded f80101 or f80102. F is kind 13 from I to implicit P for one zhu, f00101. Kind 25 S11 requires one success and stops at one. The third child is a signed payment option. Its execution misses the business agreement.

| Entry | Body | Bytes |
|---|---|---:|
| S lock K | `DUP P2 ITEMGET PBUF(X) NEQ SWAP P0 ITEMGET PBUF(aa) NEQ OR RET` | 36 |
| X.PayableHAC Y | `P1 ITEMGET P1 SWAP SPUT PNIL NTCTL(defer) POP P1 SGET PBUF(f80102) NEQ RET` | 18 |
| X.Deferred | `P2 P1 SGET SPUT P3 P1 CALLTHIS(q) SPUT P2 SGET PBUF(f80102) NEQ RET` | 21 |

PBUF(X) contains the raw 21 address bytes. The remaining PBUF payloads are hex. NTCTL(defer) is 09 01. In LATE only, replace the final Deferred literal with f80101. K gets (Bytes witness, U16 14, Address X, Bytes amount, Nil). Y gets (Address S, Bytes amount). Deferred gets Nil. Each spend books both HAC legs before W lookup and the lock recheck. The available proof lives until the end of A. It never reaches another transaction.

1. With aa, K accepts both destinations and witnesses. Y1 writes f80101 to r, registers (X, explicit empty scope), reads r and returns true. Roll back both payment legs, r, registration, uniqueness key and any tentative transfer event. Keep W, paid work and warm X.
2. T2 starts from S=9, X=0 HAC. Y2 writes f80102, registers the same key again, checks the stored bytes and returns false. Selection closes on bitmap 02. Deferred copies r to d, stores Q from the current This.q, then checks d. The old route stores two. A prior shadow edit stores one. In LATE the settled true faults at A.deferred. F cannot reopen.
3. With bb both locks refuse before Y. F succeeds on bitmap 04. I loses one zhu, P receives it and no callback runs. Without W, A.proof faults at the first lookup after the tentative debit and credit. With only P's signature, A.signature stops before W. Neither fault reaches F.

## B · Which old hook can block the edit?

Use exactly the [EDT packet](../topics/EDT.md) for one new U8-returning function, revision 1, selector 00000001 or 00000008 in ADD. The payload contains 11 fixed and list bytes plus 13 header and two body bytes. Full price at 50000000000 u232 per byte for 10000 periods is 130000000 zhu, Amount 13 at unit 247. Validate the merged record and all static calls. Burn the offer provisionally, count one update and 26 bytes and enter the **old** hook with Nil. No discounted quota is used.

| Hook | Exact program |
|---|---|
| Plain Change | `PU8(4) P1 CALLTHIS(q) SPUT PFALSE RET` |
| Guard Change | `PU8(4) P1 CALLTHIS(q) SPUT P3 SGET TNIL NOT PU8(5) SGET TNIL AND RET` |
| Freeze Change | `PU8(4) P1 CALLTHIS(q) SPUT P3 SGET TNIL NOT RET` |
| Append | `PU8(4) P1 CALLTHIS(q) P1 ADD SPUT PFALSE RET` |

Shadowing q changes first owner and requires Change. All Change forms write G=2 using U0.q. Guard vetoes exactly when Q exists and D is absent. Freeze vetoes whenever Q exists. In ADD the same Guard code has no vote because only extra was added. Append writes G=3. A true vote faults at B.veto after settlement and discards G, the price and update totals. False publishes the new record and edition provisionally, leaving prior r,d,Q,D untouched. New transactions reopen cold even when joined.

## C · Consume the receipt once

Each Main has body `P1 CALLEXT(1,dispatch) RET`. RETRY uses one S11[Main TE, Main UE] instead of the single kind 44. Each dispatch concatenates the following prefix, shipment, vote and final missing-receipt exit.

| Part | Program |
|---|---|
| Prefix | `P2 SGET TNIL BRS(+n) PU8(5) SGET TNIL AST` |
| T shipment | `PU8(5) P1 CALL(Use 0,bridge T) SPUT` |
| L shipment | `PU8(5) P1 CALL(Use 0,bridge L) SPUT` |
| U shipment | `PU8(5) P1 CALLSELF(q) SPUT` |
| O vote | `P2 SGET PBUF(f80102) NEQ RET` |
| E vote | `P3 SGET PU8(5) SGET NEQ RET` |
| Missing | `PTRUE RET` |

Use encodes `13 05 00` then the bridge selector. Relative displacements n from the end of BRS are 25, 25, 23, 21 for TO, LO, TE, UE respectively. Total lengths are 32, 32, 30, 28. A missing d takes the final exit. AST is a bytecode assertion that D is absent, including after undo. A successful shipment consumes the entitlement by leaving D present. The original receipt remains inspectable.

O checks the paid amount after writing D. E checks D against the captured Q. The ordinary Bool only becomes a decision when Main returns it and settles. An uncaught true stops at C.empty on the missing exit or C.mismatch on unequal quantities. RETRY restores a refused TE, then UE rechecks absence of D on warm X and U. A first win selects 01, a second win 02. Two missing exits stop at C.select. For an old pair followed by a shadow edit, L.This returns one, TE returns true and the direct U.Self recovers two. For an order paid after the edit, TE already fills one and UE is skipped.

### Complete input product

Unless specified, W carries aa, A has both signatures and normal Deferred, B shadows q with Plain Change and C uses TO. Enumerate rows in table order, then ABC, ACB, BAC, BCA, CAB, CBA, then JJ, JC, CJ, CC. J joins the following transaction to the current block. C in a cut confirms that block and advances one height. Stop at the first decisive failure, ignoring unused cuts. Confirm the final block on success.

| Profile | Override | First FLOWY | ACCEPT | MET on ACCEPT | MET on REJECT |
|---|---|---:|---:|---:|---:|
| LIVE | Defaults | 0001 | 12 | 8 | 0 |
| PARENT | UE | 0025 | 8 | 8 | 0 |
| LIBSELF | LO | 0049 | 12 | 0 | 0 |
| STRICT | TE | 0073 | 8 | 8 | 0 |
| RETRY | S11[TE,UE] | 0097 | 12 | 12 | 0 |
| GUARD | Guard Change | 0121 | 8 | 8 | 0 |
| ADD | Guard Change, add extra | 0145 | 12 | 12 | 0 |
| FREEZE | Freeze Change | 0169 | 4 | 4 | 2 |
| LATE | Deferred checks f80101 | 0193 | 0 | 0 | 0 |
| WITNESS | W with bb | 0217 | 0 | 0 | 0 |
| OMIT | W absent | 0241 | 0 | 0 | 0 |
| NOSIG | A omits I signature | 0265 | 0 | 0 | 0 |

C before A always lacks d, so only ABC, ACB and BAC can accept. In these three orders the promised counts for a successful ordinary shadow package are 2,2,1. L.This offers 1,2,1 respectively. U.Self offers two throughout and L.Self three. This gives LIVE one missed order per placement and LIBSELF three. PARENT loses BAC. STRICT and GUARD lose ABC at different steps. FREEZE admits only BAC. In FREEZE ACB, the refused B leaves a fulfilled order if and only if the second cut already confirmed C. Those are FLOWY-0174 and FLOWY-0176.

Across 552 attempted transactions the first stops are 144 C.empty, 12 C.select, 8 C.mismatch, 12 B.veto and 12 each at A.signature, A.proof and A.deferred. The three possible transaction counts are obtained by stopping each ordered triple immediately at that site. No later precondition is used to explain an earlier stop.

## Charge the actual route

Use [SGX](../topics/SGX.md) for K, [PIV](../topics/PIV.md) for receipt fragments and [HND](../topics/HND.md) for pricing, owner lookup and rollback. All canonical billing sizes exceed 20 bytes so the fee floor binds. Reserve 3263500 zhu for 6527 units. Each unit costs 500 zhu with no rebate, fractional remainder, extra9 or fee burn. J costs 40 per entered selection edge. Settle 64C per K, 80C per hook and 48C per Main before voting. No ordinary call adds a base.

Storage sizes use 25 fixed bytes, 21 per link, 13 per ordinary header and 7 per reserved header. L is 78 bytes, U is 235. X0 has 25+42+28+11+13+21+18=158 with Plain, 166 with Guard or 161 with Freeze. Adding 15 gives X1. With 32+ceil(size/64)R per cold edition these cost 34R, 36R and 35R respectively, unchanged by the edit. Always bind the full digest as well as revision and size.

| Route | C | R including loads | S | J | Total |
|---|---:|---:|---:|---:|---:|
| A.signature | 0 | 0 | 0 | 0 | 0 |
| A.proof | 0 | 0 | 0 | 40 | 40 |
| A via F | 158 | 28 | 0 | 120 | 306 |
| A with inherited quote | 1247 | 129 | 544 | 80 | 2000 |
| A with local quote | 1247 | 93 | 544 | 80 | 1964 |
| B Plain | 230 | 71 | 64 | 0 | 365 |
| B Guard | 365 | 71 | 64+8q+8s | 0 | 500+8q+8s |
| B Freeze | 297 | 71 | 64+8q | 0 | 432+8q |
| B Append | 233 | 71 | 64 | 0 | 368 |
| C missing, single | 144 | 71 | 0 | 0 | 215 |
| C TO | 451 | 107 | 112 | 0 | 670 |
| C LO | 445 | 107 | 112 | 0 | 664 |
| C TE | 515 | 106 | 104 | 0 | 725 |
| C UE | 484 | 72 | 104 | 0 | 660 |
| C RETRY missing twice | 288 | 71 | 0 | 80 | 439 |
| C RETRY first wins | 515 | 106 | 104 | 40 | 765 |
| C RETRY second wins | 999 | 107 | 208 | 80 | 1394 |

Here q and s indicate presence of Q and D before B. Every completed K costs 79C+14R. Y pays 150C+12R+128S to store and register, then 69C+2R+24S to verify, then 80C. Deferred pays 194C+152S for the copy, 148C+64S to store This.q, then the same 69C check with 2R+24S and the base. Load X once at Y1 even on refusal. Only the inherited Deferred quote adds U. B pays 148C to store G using the old quote, then 2, 137, 69 or 5C for Plain, Guard, Freeze or Append before its 80C base. U8 writes cost 64S. Each hit adds 8S per payload byte, zero on absence.

C pays 74C for Main, 68C through BRS and either 2C to exit or 67C for the absence assertion. With d present add 24S for the first read. T costs 1+1+24+16+2+1+128=173C, L saves six and U costs 1+1+10+2+128=142C. Every write adds 64S. O adds 69C+2R+24S and E adds 133C+1R+16S. All reached dispatches load X and U once. Only a reached Use loads L. On the second attempt subtract 71R for the already warm X and U. No charge or funding cap binds, even on the longest A route including a final veto.

## Publication and checks

A trace uses / between attempted transactions, > within a transaction and @ for height. The amount labels 1 and 2 on K, Y, T and d are HAC. I1 is one zhu. In a trace 01, 02, 04 are selection bitmaps. Undo marks a local restoration. Work follows trace order. Lost lists unconfirmed successful transactions and business writes of the terminal refusal. Earlier caught losses appear directly in the trace. On any failure restore the **opening of that block** including business obligations, editions, balances, status, counters and events. Kept lists retained identities with height. A dash for a status key means absence. No registrations, warm entries, witnesses or tentative events survive into the next transaction.

In the published columns script, merchant and issuer denote S, X and I. Amounts are zhu. Promise and shipped are parcel counts from the surviving order and shipment. Due is max(promise−shipped,0) and excess is max(shipped−promise,0). Let a indicate a retained T2, f a retained F and e a retained edit. For j retained transactions with total work V over k confirmed blocks, apply [BASE](../ACCEPTANCE.md) once.

    S = 900000000 − 200000000a       X = 200000000a
    I = 100000000 − f              M = 800000000k + 10000j
    P = 10000000000 + f − 500V − 10000j − 130000000e
    refund = 3263500j − 500V       head = 899999 + k

Record fees paid and credited each at 1000000j u238, gas burn 50000V u238, e updates, 26e charged bytes and contract burn 13000000000e u238. Reconcile both burns and the k rewards. No rejected block posts a reward, charge, refund, update, event or ID. U and L retain zero HAC and empty status.

FLOWY-0073 through FLOWY-0076 each attempt 2000+365+725 units. JJ loses everything. JC keeps the booking and edit at 900000 with P=9868797500 and M=800020000. CJ keeps only A, leaving P=9998990000 and M=800010000. CC keeps the same business state as JC, with M=1600020000. After CJ a fresh sibling or successor TE reaches U0.q and can supply the two due. After JC or CC the same request sees X1.q and refuses again. Such probes need new identities and are outside these ledgers.

## Design review

The backup signer authorizes a particular transaction tree, while the proof, receiver registration and shipping obligation each have their own lifetime. A registered leaf with the wrong witness can reach the ordinary backup. A missing leaf or a late veto cannot. At dispatch, confirming payment bytes alone leaves both short and excess shipments possible. Preserve the paid order's quantity and require equality on delivery. An upgrade policy also needs a path for old receipts. The guarded and frozen examples differ even after all goods have shipped.

These programs assume the stated principals and requests. The public witness is a branch input, and the receiver makes no general sender check. A production agreement would need evidence binding the purchase, authorized parties, amount, promised quantity and unique delivery. Review the actual P2SH tuple and witness lookup, dropped and surviving registration, typed amount bytes, old hook owner, full edition, library table, nested caller and all restoration points alongside the independent order. Relevant local declarations include `protocol/base/src/types/transaction/signing.rs`, `protocol/protocol/src/exec/standard.rs`, `hvm/src/machine/hooks/p2sh.rs`, `hvm/src/machine/entry/{reserved_call,returns}.rs`, `hvm/src/contract/{admission,static_calls,resolve,loader}.rs`, `hvm/src/action/update.rs`, `hvm/src/backend/services/status.rs` and `hvm/wire/src/rt/{gas,bytecode/mod,contract/record}.rs`.
