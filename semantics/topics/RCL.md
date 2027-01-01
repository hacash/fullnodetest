# RCL · How much of a nested call survives a retry?

A confirmed booking owes two increments at the selected account, one for the local service and one for work via a library. A refused booking owes zero. The opening value is 4. Record both the published counter and whether the promise was met. An accepted transaction can report 5. Two distinct call histories produce that shortfall.

[84 primary cases](RCL.tsv) sample [2430 inclusive intervals](../hvm/recall-meter.tsv). See the [meter assumptions](../review/METER9.md). Start each point after setup. These are conditional raw programs and cost predictions. No execution or successful deployment is asserted.

## RCL-R01 · Restore a counter, reuse the code

Use distinct ordinary P with 100 HAC and miner M. P signs. Deploy separate local contracts L, K, U, A, B, C, D and E in that order with no balances. Each of A through E has a local Construct that sets status key 01 to U8(4) before H. U, L and K have no status. No rentals, IR, balances in transit, logs or pending work. All editions have encoded length 449…512 except L in the new parent described below. Conditional size classes include unused private routines. All focal code uses the current mainnet declarations.

`Pad(n), S11[M(X,true),M(Y,false)]` attempts X then, on a settled refusal, Y. Use the first occurrences of X and Y after P in the transaction address list. Each kind 44 Main calls the corresponding Ext slot. Use three distinct four-byte selectors for work, bridge and tick, respectively 00000001, 00000002 and 00000003. All ordinary functions take a single U8 and return U8. Only work is external. Calls are Edit Invoke. Main pushes U8(1). A callee receives a single argument on its own stack. The result of RET is the top value, other local slots are released. Each Main ignores the returned zero and casts its own fixed vote.

| Frame | Exact instruction sequence | C | S |
|---|---|---:|---:|
| Main | P1 CALLEXT(slot,work) POP PTRUE or PFALSE, RET, then base | 76 | 0 |
| work, hold | P1 P1 SGET P1 CALL(Use 0,bridge) POP P1 ADD SPUT P0 RET | 225 | 72 |
| work, read | Insert POP P1 SGET just after the POP in hold | 291 | 80 |
| bridge at L0 or K | CALLTHIS(tick) RET | 17 | 0 |
| tick at A…E | P1 P1 SGET P1 ADD SPUT P0 RET | 199 | 72 |
| bridge at L1 | CALLSELF(tick) RET | 11 | 0 |
| tick at L0, L1 or K | PU8(9) RET | 2 | 0 |

C and S exclude callees and cold loads. Each work retains a key and the earlier 4 below its bridge argument. The bridge passes its argument to tick. Upon resumption work pops the returned zero or nine. In hold it adds one to the earlier value. In read it drops that value, fetches the counter again and adds one. Each SGET hit costs (64C,8S), each SPUT (128C,64S), ADD costs 2C. Values remain U8. The stack has only small scalars. No ordinary call incurs an entry base. The settled Main includes its 48C base before interpreting the vote.

On old AA, X=Y=A. Ext A.work uses L.bridge, which calls back into A.tick. This nested activation observes the same tentative counter and sets 5. On resumption read sets 6 and hold sets 5. Main true undoes every write in attempt one. The next call must read **4**, including on the warm route. Its own tick sets 5 and its outer write is the only last write retained. Full charges include both attempts. A fault ends the entire tree. A successful second attempt gives bitmap 02 and the [standard final bill](../ACCEPTANCE.md).

## RCL-R02 · Share only a library

A and B implement work locally with libraries [L]. C also implements it locally with [K]. AB changes the recipient of the retry, keeping the warmed bridge. AC needs both C and K cold. All five target contracts declare their local tick independently. A bridge's own compatible tick allows prior admission of its This site. At run time This searches the retained target, even though the immediate code is in L or K.

On old read AA, each attempt needs 76+291+17+199=583C and 80+72=152S. Two edges cost 80J. Counting Pad gives C1216 and S304. Add 40R once per distinct loaded record and n for Pad. With m=99 the last success is n=6020,5980,5940 respectively for AA, AB, AC. No target can donate its counter or a library's warmth to a different edition.

A simultaneous limit matters in [RCL-083 and 084](RCL.tsv). At m=58, read-old-AB arrives at cold B having paid (658,n+80,152)+80. At n=5980, 34 units remain in the transaction and the 40R load fits the R cap exactly. At 5981 the R check wins. Both leave the same earlier paid work excluding Pad, with neither load nor second base paid.

## RCL-R03 · Share a parent

U supplies work with [L]. D and E have parent U, local tick, no work and libraries [K]. Ext D or E must resolve the child before U. Inherited work selects the **code owner's** slot 0, so it visits L. Its nested This still finds the child's local tick. This distinguishes the selected library, effective target and key owner. U can never receive a booking stamp. U and L are warm on a DE retry. E alone is cold. No parent of U exists.

| XY | AA | AB | AC | AD | DA | DD | DE | DC |
|---|---|---|---|---|---|---|---|---|
| Successful load order | AL | ALB | ALCK | ALDU | DULA | DUL | DULE | DULCK |
| Old R excluding n | 80 | 120 | 160 | 160 | 160 | 120 | 160 | 200 |

For old hold remove (66C,8S) per work. DD and AB cost the same in this family. The equal total cannot establish which owner was used or whether the first tentative value was restored.

## RCL-R04 · Change a dependency before the booking

The new parent includes a previously confirmed, fully priced revision 1 Change on L alone, approved by L0's local hook. Replace bridge with the Self form and add an unused export that brings the serialized record to 513…576 bytes. Keep the ABI and all five opening counters fixed. K is unchanged. A cold visit to L now costs 41R. An invocation of its bridge saves 203C and 72S because 17+199 becomes 11+2. The nested activation returns nine as data. The outer POP ignores it. No tick increments the target on this route. This edit is prior history. There is no in-flight edition switch, setup burn or cache reuse across transactions in the focal bill.

With new read AA the total before n is (810,81,160)+80=1131. Hold gives (678,81,144)+80=983. Both report 5. On new read DC, D uses L1 on the discarded attempt and C uses K on the winning one. The bill is (1013,201,232)+80=1526 before n and C reports 6. A charge per call based only on the transaction's first library would disagree even though the first write is undone.

For every regular profile, let V be the distinct visited records in the load table, h=1 for hold and 0 for read, and t the count of L1 activations among the two attempts. Full demand is

    C  = 1216 − 132h − 203t
    R0 = 40|V| + [L1 in V]
    S  = 304 − 16h − 72t
    J  = 80

The last affordable n is min(6100−R0, B−C−R0−S−80). This is also sufficient since all required increments are nonnegative, both edges are included and the selection is designed to catch the first paid vote. The independent business requirement is satisfied exactly on read with a surviving This.

## RCL-R05 · Which settlement still fits?

The nine w profiles specialize old read DE at m=99. Add a separate unwrapped kind 44 between Pad and selection. W(w) consists of floor(w/16) copies of `P1 P1 P1 MULDIV POP`, w mod 16 NOPs, then PFALSE RET as in [DRN](DRN.md). It costs w+50C and no R or S. The largest w is 17000. These additional points deliberately hold the budget high so the prefix always completes. Their domain contains no m=57 or 58.

Completion requires 1216+w+50≤18009 and n≤5940. At w=16743 equality holds. At 16744 through 16791 the second base fails with the last write and vote already paid. At 16792 RET also misses. After the outer SPUT the remaining work is P0 RET POP PFALSE RET and the base, 53C. At 16797 the SPUT itself is one unit too expensive. Its 128C is absent, so the separate base fits again. Compare these failures at n=5940 with n=5941. The latter always stops at E's cold load before the last four data operations. Change only the indicated pad. A failed write handler can have touched child state before the charge check.

## Interval evidence

Sites are numbered 1 or 2 by attempt. `arg ext` and `pop vote exit` surround the ordinary call. `key peek get pass use` opens work. `this` or `self` enters tick, `ikey iread iget ione iadd iput izero iret` identifies the updating tick, `nine iret` the local constant. `bridge` returns to work. `drop` consumes that value. Optional `forget seek reread` refreshes the counter. `one add put zero ret` finishes work. Cold loads follow a paid call opcode. A failed lookup charges no cold increment. Each entered Main attempts its own base, marked + for paid or ~ for unpaid. `misses` orders unpaid steps. `settled` lists the Main votes that reached classification, including the restored true. `loaded` lists charged cold editions. `records` uses attempt then r or w and the U8 value for each paid data step. skip marks a paid constant nine, omitting any storage access. Results such as E6 mean only E changed to 6. NONE leaves every opening byte and counter intact.

## Design review

The promise of two increments comes from the booking agreement. Library upgrades and resumed reads affect it independently. A check of the final value alone cannot distinguish the repeated write of 5 in old hold from one actual increment in new read. Capture the target, code owner, library table, nested write, resumed operand, outer write, both returns and the second attempt's initial read. Under a two-part agreement a client can require both the applicable library revision and evidence for each part before accepting a confirmation.

See [CALL](CALL.md), [UPR](UPR.md), `hvm/src/contract/{resolve,loader,policy}.rs`, `hvm/src/frame/{prepare,exec}.rs`, `hvm/src/backend/{driver,contract_calls,services/status}.rs`, `hvm/src/action/update.rs`, `hvm/src/gas/{schedule,settlement}.rs`, `hvm/wire/src/rt/gas.rs` and `hvm/exec/src/builtin/control.rs`.
