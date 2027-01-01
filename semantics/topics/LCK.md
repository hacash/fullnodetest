# LCK · Whose payment counts as a repeat?

[112 primary predictions](LCK.tsv) select from [1152 histories](../hvm/stamps.tsv). The application promises **one retained debit per source script per transaction**. A repeat should return Bool(true) at the lock before the receiver runs. A lost attempt consumes no right. Different scripts and fresh transactions have independent rights. A receiver can still decline a permitted payment.

## Setup and order

Apply [CBK](CBK.md) at H=900000. P is sole main signer with 100 HAC. F and miner B are distinct ordinary accounts. A is an immutable receiver with no parents, zero HAC and no status keys. Scripts S and Z have 9 HAC each. Both use the same immutable library L at slot 0. L has no parents or further calls. Its sentinel L.q=U8(77) must survive. Use type 3, full checks, gas_max=99, fee 10000 zhu, adequate limits, short raw programs and fresh identities. Each variation binds its own proofs, funding and implementation before H. Rows are MODEL pending concrete bindings.

Register exactly one top-level kind 46 proof W for each script used in each transaction before the selections. Separate lockboxes use distinct literal tags, no siblings, witness aa and table [L]. Different witness arguments alone would not distinguish the two addresses. One W suffices for repeated spends of S within the same transaction. Verify the five [HAC fields](CBK.md), including kind 14, destination A, exact encoded 1 or 2 HAC and Nil, and check P as main. These predicates pass.

- The first operation tries 1 HAC from S via a Main root ACTION with inline addresses. The second tries 2 HAC from S or Z the same way. Each is a separate S11[first child, fallback]. The direct kind 1 fallback from P to F is **one zhu** for the first and **two zhu** for the second.
- **ONE** puts both selections in X. **TWO** puts them in I,J in the same block. **CUT** confirms I before J at H+1. W is outside selection. Both the registered proof and the temporary maps expire with the transaction.
- **KEEP** leaves the first attempt successful. **PAY** has A.PayableHAC refuse amount 1 with Bool(true) after its write and registration. **MAIN** returns Bool(true) on resumption of the first Main after successful payment. **GROUP** replaces the first child of the first selection by S22[payment Main, separate Main returning Bool(true)]. Its first child succeeds. Losing the group must undo even this merged payment. Each of the three alternatives pays F one zhu if retained.
- Unless specified, each Main and hook returns Nil. One immutable A program per profile tests amounts and the selected signal. No contract learns future history. A transaction failure stops the block.

## LCK-R01 · Stamp the attempt, commit only a retained debit

Both lockboxes supply packed Nil to L.check(), which declares zero parameters and returns a Bool. Each guard starts empty. The helper works in the script context, using U8(1) as the marker unless memory_init stores Bool(true). Test presence explicitly.

| Guard | First use | Repeat |
|---|---|---|
| GLOBAL | GGET on byte 6b misses, GPUT the marker, return false | Return true on hit, regardless of source |
| KEYED | Same operations with key Bytes(6b followed by the 21 raw context_address bytes) | Return true on hit for this address |
| LOCAL | NTCTL memory_init on byte 6b. Negate the result | Existing key yields false from memory_init, hence true from the helper |
| ONCE | MONCE on byte 6b, return false | MemoryKeyExists fault before a return |

The helper runs before A and after both legs are provisionally booked. A restored payment loses the stamp, provisional receipt, receiver memory and callback. Paid work and the registered witness remain. In the three loss modes the second stamp is always new.

## LCK-R02 · A new witness and a new right

A.PayableHAC checks payer and amount, reads U8 A.q once with absent equal to zero and writes q plus the amount in HAC. It calls memory_init on byte 6b at A and registers A.Deferred with Nil **only on creation**. Although this is the same byte as the script memory key, it is in A's context. It is also separate from G. A.Deferred reads A.q once and copies it to A.d. All status keys here are one byte with U8 values.

In ONE a second successful receipt after KEEP changes q from 1 to 3 with just one surviving registration. A second receipt after a restored attempt must instead create a new registration. In TWO or CUT, I finishes cleanup before J. Its retained q and d remain visible, but all guards and receiver memory must start fresh. A duplicate deferred registration would fault. Coalescing is the receiver program's explicit choice.

## LCK-R03 · Different payers sharing the same code

With KEEP in ONE and Z as second payer, GLOBAL alone reports a hit. Keying by code address would mimic GLOBAL even under KEYED. The context under both delegation and replacement is the script. With independent guards and a clean receiver, S=8, Z=7, A=3, F=0, A.q=A.d=3. GLOBAL with forwarded status instead gives S=8, Z=9, A=1, F=2, A.q=A.d=1. Compare [LCK-007 and LCK-031](LCK.tsv).

## LCK-R04 · Recovery depends on the entry result

**PASS** invokes Use.Edit and returns the Bool unchanged as the script status. **TAIL** finishes with CODE_CALL to the same helper, so the helper itself supplies the status. Expect the same business effects through both paths. Neither gives L the address used for memory. Replacement stays in the script entry. Distinguish a recoverable refusal from ONCE which faults and blocks fallback. No helper dispatches a transfer.

On the second operation **clean** gives no receiver refusal. **soft** returns Bool(true) from Payable after its provisional work. **hard** returns U8(1) there. **late** returns Bool(true) from Deferred after writing d when q≥2. Thus I alone cannot trigger the late signal. A lock refusal masks every second signal. Where a second soft refusal restores q=1 under KEEP, the initial callback in ONE still runs and copies 1. A hard fault stops before that callback. A late refusal has no live alternative.

## LCK-R05 · A returned Bool is ordinary data inside the lock

**DROP** executes Use.Edit, discards the returned Bool and finishes normally. It cannot discard a fault. In ONE after KEEP, compare LCK-049, LCK-056, LCK-073 and LCK-086. With S again and clean, PASS and TAIL with LOCAL skip the receiver, DROP allows both debits, and ONCE with PASS rejects the block. In a second soft refusal, DROP and PASS can keep the same amounts through different paths. Inspect whether a second Payable ran.

## Independent derivation and acceptance

There are 4 guards × 3 relays × 4 first outcomes × 2 payers × 3 layouts × 4 signals. Per signal there are 288 coordinates. The only hits are after KEEP in ONE. GLOBAL hits for two payers, the other three for one each, under all three relays. Of these 15 hits, three fault under ONCE and eight refuse at the lock. Four are ignored. Exactly 277 reach the second receiver per signal. Thus 277 clean and 277 soft outcomes plus 32 lock refusals accept. The 12 ONCE faults and 554 receiver or cleanup failures reject.

The agreement column compares the second route with a guard implementing the stated promise under the same signal. Of 32 disagreements, eight block another payer, twelve fault in place of a repeat refusal, and twelve ignore a repeated debit. Those last twelve divide into three excess payments, three refusals at the wrong site and six unexpected rejections. A matching route alone makes no claim about equal fees or behavior with unrelated writers.

- For ACCEPT keep X or IJ. For REJECT keep only I under CUT and nothing otherwise. B receives 8 HAC per retained block and 10000 zhu per retained ID. P pays corresponding fees, 500 zhu per net gas unit and F's credit. Check S+Z+A=18 HAC and q=d=A when positive, both keys absent otherwise. L.q remains 77. Compare [BASE](../ACCEPTANCE.md).
- Local counters include all reached work, even in a dropped block. There are two Main entries plus one in GROUP, two locks, one Payable per reached receiver and one Deferred per invocation. Entry C is 48, 64, 80 and 80 respectively. Edges cost 40 each, two initial edges plus two in GROUP and one for each attempted fallback. Each Payable costs 64 status S and 8 more if q was present. Each Deferred costs 72. Surviving status charges include reverted work in retained transactions. A retained I alone pays 64 plus 72 only for KEEP.
- Include other costs once as in [INT](INT.md) and [CBK](CBK.md). Each G miss adds the new-key charge on insertion, each memory_init hit omits the insertion cost. A failed MONCE detects the key before pricing a new entry. Price the two Main ACTION bodies, raw instructions, calls, cold loads per transaction and actual host operations separately.

## Design review

A transaction-global quota can be intentional. For a per-payer quota, a single key, an unhandled duplicate and a discarded result implement three different promises. KEYED agrees with LOCAL within this closed program family. Another writer of the same global key would require a separate analysis of provenance.

Boundary controls outside the product distinguish access rules. Replacing Use.Edit by Ext.Edit in the lock stops before L is resolved. Under Use.View, a missing global key can be read but the write cannot run. Under Use.Edit a script has a supported memory context, yet SGET on that same script address requires a contract and cannot serve as the persistent version of this guard. See `hvm/src/machine/hooks/p2sh.rs`, `hvm/src/backend/contract_calls.rs`, `hvm/src/contract/policy.rs`, `hvm/src/native/control/mod.rs`, `hvm/src/backend/services/volatile.rs`, `hvm/src/machine/runtime/memory.rs` and `hvm/src/state/status/operations.rs`.
