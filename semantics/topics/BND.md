# BND · Which intent will the payment settle?

In [BND-009 and BND-010](BND.tsv), Payable has an A.x intent and its helper pushes A.y. The next function tries to pop. An ordinary call faults. A code replacement exposes x, registers it and lets the 2 HAC payment settle. With ten pushes the same replacement exposes y instead. The difference survives in the recipient's status.

The [72 primary cases](BND.tsv) select from [470 histories](../hvm/bindings.tsv). All are **ASSUMED** and **MODEL**. They join the frame rules in [CALL](CALL.md), intent rules in [INT](INT.md) and registration history in [CBK](CBK.md). The predictions use the literal operations below. Bind and independently admit the exact candidate, dependencies, encodings and meter inputs before using them as a mainnet comparison. An earlier admission failure cannot confirm a predicted execution fault.

## BND-R01 · Five ways to start a payment

Use a fresh parent at H−1, H=900000, strict mainnet, chain 0. The candidate contains the ordinary reward to miner M and one signed type 3 transaction by P with valid time and fresh identity, fee 10000 zhu, gas_max=99 and address table [P,A,L]. P has 100 HAC. M, A and L start at zero. All four addresses differ. A and L have no status keys. Use valid, independently deployed, parentless contracts, each at most 2048 encoded bytes. Deploy L with no libraries, then A with [L]. Keep both editions fixed. Rebind each independent parent to the actual program variant.

- All code uses raw bytecode, zero Main marks and Edit calls. Use distinct valid selectors for open, read, stage and step. Both contracts declare external open(Bytes) with body `NTCTL intent_new RET` and external read(Bytes) with body `SGET RET`. No declared output conversion. Only A declares PayableHAC, Deferred and stage. L supplies step. Stage and step have zero declared parameters and receive one packed Nil operand each. A selector in the code below stands for its actual bytes. No compiler wrappers, logs, TEX, witnesses or other work.
- Execute a top-level kind 44 **Warm** consisting of END, then **S11[Try2, Try3]**, an AstSelect(1,1) over two kind 44 Main entries. Warm creates an initialized machine with no records before the first mark. Try2 and Try3 differ only in the payment amount and the indicated Boolean vote. Each starts a new Main frame.
- Each Try executes three groups `PBUF kind CALLEXT index.open [NTCTL intent_use] POP` in order. Brackets denote an optional instruction. Create **X** = A.x at index 1, **Y** = A.y at index 1, **F** = L.x at index 2. Kinds, status keys and receipt letters are one-byte ASCII Bytes. Bind the returned handle immediately only for the group selected by main_scope. Ignore the other handles. New ignores the inherited slot and creates an owner-local kind without binding it. X and F deliberately have the same kind and different owners. Labels stand for real handles, never caller-supplied numbers.
- For **N**, omit all three uses and leave Main without a slot. For **E**, omit them and then execute `PNIL NTCTL intent_use POP`, pushing explicit empty. For X, Y or F, the one use has pushed a live ID. Main has no contract this. The live-handle check on use requires no ownership. On successful ACTION, Main balances its one push with `PNIL NTCTL intent_pop POP` unless N. Finish with PFALSE RET except for the first vote in Retry.
- ACTION is `PBUF body ACTION 1`. The 24-byte body is inline address A followed by f80102 or f80103. After booking P→A 2 or 3 HAC, run A.PayableHAC with the packed pair (Address P, Bytes amount) and Main's current slot. P is the signer, so there is no sender hook. Main stays suspended at depth 0. Payable starts at function depth 1 with one prior entry. Its local calls reach depths 2 and 3. Only the eventual Deferred starts without a prior entry among these callbacks.

`bound` is false for N and E, true for X, Y and F. A false observation cannot distinguish an absent base from explicit empty. BND-001 and BND-002 have identical receipts. Only the latter pays for Main's extra push and pop.

## BND-R02 · The pop boundary

Use these instruction expansions. Each line defining a helper below is an inline expansion with no added call or local variable. Lowercase names after NTCTL abbreviate intent controls except for defer and defer_current. Repeated Push groups are unrolled. A branch label costs nothing. Use short relative jumps to instruction boundaries, with distinct labels for repeated expansions.

    Mark(k)        PBUF k PNIL NTCTL intent_bound SPUT
    Push(k)        PBUF k NTCTL intent_use_kind POP
    Pop            PNIL NTCTL intent_pop POP
    Current        PNIL NTCTL defer_current POP
    Empty          PNIL NTCTL defer POP

    A.PayableHAC   POP PNIL CALLSELF stage POP Mark(r) Second END
    A.stage        POP [Push(y) repeated n times] PNIL Route

    Use            CALL Use.Edit 0.step POP Mark(u) END
    Code           CODE_CALL 0.step

    L.step         POP Mark(h) EditSlot
                   PNIL NTCTL intent_bound BRS live
                   Empty END
    live           Current END

`EditSlot` is Hold (no instruction), Pop or PushX (Push(x)). The leading POPs discard packed operands. They never pop an intent. Stage pushes Y exactly n times, with n in {0,1,10}. Let B be the incoming Main slot and V be Y if n>0, otherwise B.

| Route | Step's effective base | Local pushes before edit | Current before edit | Return after step succeeds |
|---|---|---:|---|---|
| Use | V | 0 | V | Stage on V writes u, then Payable on B writes r |
| Code | B | n | V | Directly to Payable on B, which writes r |

An ordinary invocation inherits just the current slot as its base. Pop on Use always faults **IntentEmptyStack**, even with V live. CODE_CALL preserves the actual intent stack, including its original base. A copied current slot in call metadata does not reinitialize that stack. Pop on Code faults at n=0, uncovers B at n=1 and leaves nine Y pushes at n=10. The h marker records bound before the edit even on these failures.

## BND-R03 · Ten pushes and the next one

Hold retains V. PushX in Use succeeds even when stage has ten pushes, since step starts with zero. In Code it succeeds for n=0 or 1. At n=10 it faults **IntentBindDepth** before kind lookup. A base is excluded from the ten. A successful PushX selects X. In BND-023 the child can therefore capture X, then Payable can capture Y. Its replacement in BND-024 reaches neither registration.

## BND-R04 · Whose x?

In step the code and library table belong to L. The context, this and grant to register all belong to A. The two calls of open at A and the one at L were Ext calls that switched context. Neither route into step switches it. Thus PushX searches A's live kinds and Mark(h) writes at A even when the inherited ID is F. L never receives a payment, write or callback.

Step's second bound read chooses Current on a live slot, Empty otherwise. Current requires ownership by A. F passes bound and fails this first registration with **DeferredError** (Foreign1). Empty expressly registers (A,E), even on N. A successful registration outlives the frame where it was made. Its surviving queue key carries the address and actual slot.

## BND-R05 · The caller's second request

After stage returns, Payable first records bound on B at r. Its Second expansion is one of the following.

| Second | Instructions | Requested key or first failure |
|---|---|---|
| Restore | Current | X or Y according to B. N and E fail unbound (Unbound2). F fails ownership (Foreign2) |
| ForceX | Push(x) Current | X, even over a foreign or missing slot |
| Nil | Empty | E, independent of B |

Unbound2 and Foreign2 are DeferredError before registration. The grant covers both requests through the same Payable entry. It ends before Main resumes. Neither return nor replacement changes the suspended Main stack. The first request can already be queued when the second fails.

## BND-R06 · Duplicate keys

When both requests are individually valid, compare the new (A,slot) with the first. A repeated E, X or Y is DeferredError at registration (DuplicateE, DuplicateX or DuplicateY). The seen set ignores push depth, frame identity and code owner. A fresh lookup of the same record still collides. Every synchronous fault stops Try2 before its Main vote. It rejects the candidate, skipping Try3 and all Deferred work. Record booked balances and provisional markers, including any one queued key, before discarding them.

## BND-R07 · Two receipts reveal the order

In Pay, both votes are false. Selection ends at Try2 with bitmap 01. Drain the two surviving registrations in reverse after selection and before gas settlement. Each A.Deferred receives Nil and uses its own captured base. Expand Letter twice in the code with separate labels. The false path emits the literal byte e. The true path uses intent_kind to produce x or y. FinalVote is PFALSE except in Veto.

    A.Deferred     POP PBUF a SGET TNIL BRS first
                   PBUF b Letter SPUT FinalVote RET
    first          PBUF a Letter SPUT PFALSE RET

    Letter         PNIL NTCTL intent_bound BRS named
                   PBUF e JMPS ready
    named          PNIL NTCTL intent_kind
    ready          [continue at the following SPUT]

For Q=YX, Deferred(X) finds a absent and writes a=x. Deferred(Y) sees a present and writes b=y. The pair xy identifies the execution order. In BND-049 and BND-050 the common first registration Y gives the same b even though a changes. Require both entered scopes and the SGET miss followed by a hit. The pair alone cannot prove which frame registered either slot.

## BND-R08 · Retry after both captures

In Retry use PTRUE RET at the end of Try2. The entire first payment, status writes, live records, allocation position, creation count, queue, seen set, grants and branch receipts revert to the warm mark. Spent gas and the two loaded editions remain. Try3 recreates X,Y,F in the same order in a new epoch. It may reuse their numerical positions and both keys. Its PFALSE RET selects 02. Exactly two callbacks execute, both from Try3. Only 3 HAC moves. A stale live kind would first fail at open, a stale seen key at registration. Check each independently.

## BND-R09 · Veto after the last write

In Veto both Main votes are false. The successful first selection has already skipped Try3. Deferred returns false after writing a and true after writing b. That last Boolean is a Fault at the Deferred entry boundary. No selection remains to recover. Neither receipt nor the earlier business payment, bitmap, fee, gas debit, reward or transaction identity survives. Compare BND-035, BND-061 and BND-069 for the same two captured IDs with three different publication outcomes.

## Reading and verifying a history

- The six input fields after id fix the five synchronous choices and ending. The step columns track effective base, local counts and current slot before and after EditSlot. A dash means no applicable result or no stop as appropriate. pay_back records B on return to Payable. second_slot is the source slot of the second request, including an invalid one. queue_once lists successful registrations in order for **one** attempt, with A implicit. Both attempts have identical local traces in Retry until the vote. drained is execution order. selection is the local successful bitmap before any veto.
- `hur` and `ab` concatenate separate status keys in the indicated order. t and f are Bool, x, y and e are Bytes, and a dot denotes an absent key. The local columns include discarded writes. A_h through A_b and A_HAC are published values. L's status remains empty. All other business keys stay unchanged. Every temporary record expires by transaction end.
- Independently collect the actual code owner, context, this, effect, effective base, local depth, before and after slots, owner table, attempted keys, first error, selection attempts, restorations, callback entries, typed votes, meter deltas and final head. Compare receipts only where enabled. Missing internal evidence is incomplete. Use [the evidence schema](../hvm/evidence.tsv).
- After acceptance, probe in a fresh transaction at H+1. After rejection, probe from the unchanged H−1 parent in an independent sibling at H. Use Ext.View read on A and L for h,u,r,a,b with one-byte Bytes keys, observing typed results before consuming them. A miss returns Nil. Check A's balance and transaction identity independently. Run the named comparison from its own original fixture. No probe contributes to the candidate charges.

## Costs for the literal programs

Use (C,R,S) for compute, resource and storage, plus J=40 per attempted selection child. Count the outer and nested deltas once. Add **K** once to resource for the two cold editions, the sum over A and L of 32+ceil(raw_size/64). R_plus_load and gross_plus_load contain the constants **before** adding K. Warm costs (49,0,0) once. Sum the reached rows below for each Try, stopping at the first failure. Entry bases count on failure as well.

| Portion of one attempt | C | R before loads | S |
|---|---:|---:|---:|
| Through Mark(h), including both entry bases | 483 + 8 if Use, plus 18n and the Main binding below | 89 + 9n and the Main binding below | 64 |
| Main binding increment for N / E / X,Y,F | 0 / 18 / 16 | 0 / 8 / 8 | 0 |
| EditSlot Hold / successful Pop / successful PushX | 0 / 18 / 18 | 0 / 8 / 9 | 0 |
| Failing Pop / failing PushX | 17 | 0 / 1 | 0 |
| Step bound and branch | 19 | 7 | 0 |
| First capture and END if successful / failure | 19 / 17 | 8 / 0 | 0 |
| Use continuation only, after successful step | 148 | 8 | 64 |
| Payable resumes and writes r | 147 | 8 | 64 |
| ForceX push only | 18 | 9 | 0 |
| Second capture and END if successful / failure | 19 / 17 | 8 / 0 | 0 |
| Main pop unless N | 18 | 8 | 0 |
| Main Boolean and RET | 2 | 0 | 0 |

For the first row, Main and Payable bases are 48+80. The three open groups cost 3×43 compute and 3×26 resource before the selected use. PBUF and ACTION add 49 and 3. The Payable prefix through CALLSELF costs 12 compute. Stage's POP and PNIL plus dispatch cost 18 in Code or 26 in Use before the repeated pushes. Step's leading POP and Mark(h) cost 147 compute, 8 resource and 64 storage. Each successful mark stores a one-byte Bool. NTCTL costs 16 compute even when the control fails before pricing. Successful new adds 25 resource including the handle, bound and kind 7, all other controls here 8. Include 1 resource per PBUF and 2 more for dispatching the 24-byte body.

On a completed selection, add the drain **once** even after Retry or on Veto. Each named callback costs (316,16,64), the empty callback (301,10,64). Add 8 storage for the second SGET hit. The base of 80 is included per callback. The empty Letter pays for PBUF and a jump in place of PNIL and intent_kind. BND-001 has C=49+863+617=1529, R=137+26+K, S=192+136 and J=40. BND-057 pays the extra 863+137+192+40 for the lost attempt.

The maxima before K are C=2839, R=518, S=520 and gross=3957 across the matrix. K≤128. The component limits 18009, 6100 and 111911 and gross budget 111911 have room. No rebates or extra9. Apply [BASE](../ACCEPTANCE.md) once on acceptance. With G=C+R+S+J including K, precharge 55955500 zhu and refund 500×(111911−G) zhu before the ordinary fee. P loses its surviving payment plus 10000+500G zhu, A receives exactly the payment and M gains 800010000 zhu. On rejection all meter totals describe local work only.

## Independent count

Pay covers 5 bases × 3 push counts × 2 routes × 3 edits × 3 second requests = 270. For each base there are 18 combinations before Second. Four fail Pop and one fails PushX, leaving 13. Three expose B (two zero-push Holds and the one-push Code Pop), five expose Y (four positive-push Holds and the ten-push Code Pop), five expose X (every admitted PushX). This gives 60 EmptyStack and 15 BindDepth before any capture.

| B | First captures among the 13, before varying Second | Foreign1 | Unbound2 | Foreign2 | Duplicate E / X / Y | Both registered |
|---|---|---:|---:|---:|---|---:|
| N | 3E 5Y 5X | 0 | 13 | 0 | 3 / 5 / 0 | 18 |
| E | 3E 5Y 5X | 0 | 13 | 0 | 3 / 5 / 0 | 18 |
| F | 3 fail, 5Y 5X | 9 | 0 | 10 | 0 / 5 / 0 | 15 |
| X | 5Y 8X | 0 | 0 | 0 | 0 / 16 / 0 | 23 |
| Y | 8Y 5X | 0 | 0 | 0 | 0 / 5 / 8 | 26 |

The last five columns count all three Second choices. For X, Restore and ForceX both collide with each of the eight X captures. For F only ForceX and Nil can complete. The 100 complete prefixes give Q=EX 6 times, XE 28, XY 5, YX 33 and YE 28. Add Retry and Veto only for these 100, since a synchronous fault precedes either changed vote. The 470 histories therefore give 200 acceptances and 270 rejections, including 100 late vetoes. The 72 selected cases contain 38 acceptances and 34 rejections and contribute no additional histories.

## Design review

- **Can a compiler replace a final call with CODE_CALL?** BND-009–010 and BND-017–018 reverse which route can finish. The u marker makes resumption visible, but removing it would leave both fault differences intact. Any equivalence argument must account for removable local pushes and remaining capacity as well as the current value.
- **Does bound prove a registration right?** BND-025–027 separate a foreign live slot, a successful owner lookup under delegated code and restoration of the foreign slot. A contract that treats true as authorization can reject a payment despite a usable local x. Specify how callers should select the owner and whether they intend strict current capture or explicit empty.
- **Can the final receipt prove a retry?** BND-035 and BND-061 leave identical status, although the accepted amount and work differ. A receipt format that records only the two letters loses the attempt boundary. Preserve the selected action path, charges and discarded epochs independently.

Local anchors include the function and transaction lifetimes in `hvm/README.md`, CODE_CALL and settlement in `docs/HVM-EXECUTOR-ARCHITECTURE.md`, and the following declarations.

- Frame and admission rules use `hvm/src/{backend/driver,backend/contract_calls,backend/host_actions,frame/prepare,frame/boundary,contract/policy,contract/static_calls}.rs`, `hvm/codegen/src/contract/admission.rs` and `hvm/wire/src/rt/verify/mod.rs`.
- Binding, ownership and retry use `hvm/src/intent/{mod,scope}.rs`, `hvm/src/native/control/{binding,control_args,defer}.rs`, `hvm/src/machine/{transaction,instance,hooks/mod,entry/invoke,entry/reserved_call,runtime/deferred,runtime/volatile,runtime/warm}.rs` and `protocol/base/src/action_runtime.rs`.
- Pricing uses `hvm/wire/src/rt/{gas,native,cap,value/mod}.rs`, `hvm/exec/src/builtin/{control,values}.rs`, `hvm/src/{gas/schedule,backend/services/native_calls,backend/services/status,contract/loader,machine/entry/scope}.rs` and [GAS](GAS.md).
