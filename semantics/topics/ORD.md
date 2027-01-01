# ORD · Who is paid first after the callbacks finish?

The [94 primary cases](ORD.tsv) select from [7938 operations](../hvm/order-edges.tsv) on [294 reachable states](../hvm/order-nodes.tsv). Use ORD-001 through 005, then ORD-006 through 010. If 1 and 2 join in that order, the callbacks can run 2 then 1. Prepending each restores 12 on an empty queue. If 3 has already joined, the same rule produces 123. The correct queue is **312**. The oldest person can lose priority even when every amount, recipient and callback is correct in isolation.

## ORD-R01 · A place in line

The agreement allows three named reservations. P pays A exactly i HAC on behalf of person i, with X=1, Y=2, Z=3. A person can have one open reservation. A completed payment retires that number permanently. A refund to P removes an open reservation and allows another booking at the end of the line. P can request any of these actions. Only the oldest surviving reservation may be paid. Publication of a wrong order is an early warning. Paying out of order is a permanent breach. Completing all three payments is a separate goal.

Use the current full-validation profile at H=900000 on chain 0. P signs as the only main, F receives alternatives and B mines. All are distinct ordinary addresses separate from X,Y,Z and a predeployed immutable contract A. P has 100 HAC at the initial head. Other focal balances start at zero. A has no parents or libraries. Its only status keys m and q are initialized to U8(0) in a prior confirmed setup. Supply fresh admissions, valid short programs and adequate resources throughout. Each edge is one candidate block with one fresh type 3 transaction, gas_max=99 and ordinary fee 10000 zhu. One top-level kind 1025 Message specifies the operation before the selection. All measurements are conditional on the exact bindings in [acceptance](../ACCEPTANCE.md).

- m is the sum of bits 1,2,4 for numbers 1,2,3 already booked or paid. q is the word of pending numbers, encoded base four with the oldest digit first. Empty is zero. The largest word 321 is 57. Check capacity before any shift. Paid numbers are m minus the set represented in q.
- The independent word `owed` appends bookings in the order of the **winning** actions. Remove the named item after either refund or actual payment, wherever found. Never reconstruct this word from q. Mark valid=0 on any payment of a non-head of owed. Thereafter keep zero even after full settlement.
- `Ji` uses S11[Ti,F]. `Jij` uses S11[S22[Ti,Tj],F] for distinct digits. Ti is a direct kind 1 P→A i HAC. F is a direct kind 1 P→F one zhu. Use [AST](AST.md) selection bounds. A.PayableHAC checks P and amount Bytes f801 followed by digit i. Read m. On a hit return Bool(true) immediately. Otherwise set the bit, write m and continue under the profile. Return Nil on success. S22 still tries j even when i refused. A missed minimum restores the entire group before F.

## ORD-R02 · Which end receives a new booking?

For SUFFIX, APPEND and FRONT, create a fresh A-owned intent of one-byte kind i in each successful Payable and register defer with that explicit handle. Deferred receives Nil with the captured slot, obtains its own kind, then reads and writes q. Each kind is distinct within a live group. No later transaction inherits any binding. The active callbacks run in reverse order. Let the older word be u and the successful batch be ij.

| Profile | Program | Result after both callbacks |
|---|---|---|
| SUFFIX | In each callback get n from A's temporary memory, missing means zero. Insert the digit just before the last n digits of q. Put n+1. | uij |
| APPEND | Append to the entire word at each callback. | uji |
| FRONT | Prepend to the entire word at each callback. | iju |
| MERGE | Append synchronously in Payable. On first registration set a temporary marker using A's memory and defer(Nil). Skip registration on a hit. | uij |
| SHARED | Append synchronously in Payable. Always defer(Nil). | The second registration faults |

MERGE and SHARED read q after writing m, write q before attempting to register and read m and q once each in the sole Deferred. Check consistent membership. That check passes. In the three handle profiles the single-booking rule inserts just one digit. FRONT still prepends to the older word. Shared Nil is a single registration scope per contract. The fault on a second request cannot select F. Distinguish ORD-004 and 005 even though both provisionally wrote the same two digits.

## ORD-R03 · Retry in the opposite order

`Rij` is S11[S33[Ti,Tj,Vote],S22[Tj,Ti],F]. Vote is a separate zero-mark Main returning Bool(true). Unless a fault stops selection first, Vote is always attempted, even after a refusal. The first child cannot reach three successes. Restore provisional balances, m, q, volatile memory, intent records, cursor, registrations, uniqueness tracking and events. Preserve paid work and warm loads. The second child then has the original opportunities, with j first. The expected suffix is ji. Reusing the same intent kinds or the same Nil scope is legitimate after restoration.

ORD-011 through 015 start empty. SUFFIX captures 12 then loses them, captures 21 then drains 12 and publishes 21. MERGE loses a shared registration and a marker, then registers once in the second group. SHARED faults before Vote. With 1 already reserved, R12 cannot book 2 alone. Both partial successes disappear before F.

## ORD-R04 · A late refusal

`Lij` follows Jij. Use TxMessageSingle to recognize L and its first digit. Return Bool(true) from Deferred after processing i or the sole Nil callback. With two handles this lets the callback for j finish first. All other callbacks return Nil. A late refusal discards the whole block. A closed selection cannot change its choice. An earlier SHARED collision masks that vote. If either number was already unavailable, the group fails synchronously, F wins and there is no remaining callback. Compare ORD-021 through 025 with ORD-036 through 040.

## ORD-R05 · Serve the oldest person

`Pi` uses S11[Main,F]. A zero-mark kind 44 Main checks A's whole balance via BalanceFungible(1) in zhu as in [RNT](RNT.md). If below i HAC return Bool(true) before any debit. Otherwise use one Edit ACTION at depth zero, kind 14 A→person i for i HAC. A.PermitHAC sees both provisional balances, checks main P, the operation, the destination and the exact three amount bytes, then reads m and q. Return Bool(true) unless q starts with i. On a match remove its head, write q once, leave m unchanged and return Nil. No recipient hook, intent or callback is needed. The resumed Main returns Nil. See [CBK](CBK.md) for encoding and entry depth.

When q and owed differ, try both heads on independent continuations. After APPEND J12, P1 selects F in ORD-082. P2 succeeds in ORD-083. Both executions follow the same declared program. Only the actual release of 2 breaks the service promise. A refund of 2 in ORD-084 can instead restore alignment.

## ORD-R06 · Recall and rebook

`Ci` uses the same sequence as Pi with P as recipient. Permit checks membership anywhere in q. On success remove i without permuting the rest, write q and clear its bit by a write to m. Pay P exactly i HAC. A refund is allowed even when another person is older. No participant receives the refunded amount as an award. After J1,J2,C1,J1 the correct order is 21. After J1,P1 a fresh J1 fails at Payable even with an empty queue. A past overtake survives later refunds. See ORD-089 through 094.

## Evidence and accounting

A node lists profile, one witness from the start, completion and validity, m, q in digits and as a byte, paid numbers, balances in HAC, independent order and whether its head can be served now. A dash denotes an empty word, no action or initial witness. All numbers appear at most once across pending and paid. Require A to equal the sum of pending digits. X,Y,Z hold their digit in HAC if paid and zero otherwise. The cumulative net contribution by P, before fees and alternatives, equals A+X+Y+Z. Track P with that change, F credits and [BASE](../ACCEPTANCE.md) on every accepted edge. Credit B eight HAC per successful block plus fees. On rejection retain the source with no new identity, reward or bill.

The edge table lists attempted movements before votes. B followed by a digit denotes Payable, P or C denotes Permit, ~ a caught refusal and ! a fault. Low balance blocks dispatch. Registrations use digits or n for Nil, ! for a collision and / at the failed Vote group boundary. A bare / has no registrations. Ballot is the provisional outer bitmap. Drain lists entered callbacks. The q writes are chronological decimal bytes even across an undo. None of these trace columns implies survival.

Charge 40 per attempted AST child, 48 per Main entry and 80 per Payable, Permit or Deferred entry. All status reads hit one byte, each write has one-byte key and value. Thus local S is 8 times reads plus 64 times writes. A losing attempt within an acceptance remains billed. Add instruction, control, memory, load, ACTION, view and remaining prices separately using [INT](INT.md). Preserve exact typed returns and binding evidence. No local component is a full gas total.

## Closure and design review

There are three single bookings, six ordered pairs under each of J,R,L and three releases and recalls each. These 27 operations are available from every node. Enumerate from each empty start, append new states only when the tuple (profile, q, paid set, owed, valid) is new and retain every operation. A rejection stays at its source. The inputs and that tuple determine the next tuple. For any fixed pending set, all permutations, paid subsets of its complement and two validity values give a finite upper bound. With the correct order and no past breach the exact count is 8+12+12+6=38 by pending length. Every such configuration can be constructed by paying the retired numbers first and booking the others singly.

| Profile | States | Invalid | Late refusal | Duplicate | Accepted | Overtaking payments |
|---|---:|---:|---:|---:|---:|---:|
| SUFFIX | 38 | 0 | 18 | 0 | 1008 | 0 |
| APPEND | 90 | 28 | 24 | 0 | 2406 | 24 |
| FRONT | 90 | 28 | 24 | 0 | 2406 | 36 |
| MERGE | 38 | 0 | 18 | 0 | 1008 | 0 |
| SHARED | 38 | 0 | 0 | 54 | 972 | 0 |

This projection omits fees, height, transaction identity and unrelated balances. Treat every continuation as conditional on unchanged rules, adequate external funding and fresh valid inputs. A loop such as J1,C1 restores the projected state, while real fees accumulate. Even a perfect service queue gives no guarantee that P will request the next release. A program specification should state when order becomes binding, who may recall an item and whether a group must be admitted as one. A reverse callback schedule alone answers none of those questions.

Local anchors include `protocol/base/src/action_runtime.rs`, `hvm/src/machine/runtime/deferred.rs`, `hvm/src/machine/instance.rs`, `hvm/src/machine/runtime/volatile.rs`, `hvm/src/state/status/operations.rs`, `hvm/src/gas/schedule.rs`, [TAG](TAG.md) and [CLR](CLR.md).
