# UPR · Can approval spend a visit and leave it available?

A three-visit pass has one place left, already reserved. An upgrade must honor that reservation before opening the new register. In [UPR-001](UPR.tsv) the approval **uses the last visit and still copies one**. The next Visit succeeds. In UPR-002 another edit of the same contract calls the same inner code and copies zero. In UPR-004 the first edit on a different deployment writes one, discovers the discrepancy and faults. The reservation remains open.

The [73 primary predictions](UPR.tsv) select 56 ACCEPT and 17 REJECT choices from [768 transaction edges](../hvm/upgrade-edges.tsv) on [96 reachable positions](../hvm/upgrade-nodes.tsv). All are ASSUMED and MODEL. The nested debit extends [RQA](RQA.md). Here a real kind 41 starts the call chain and the current code approves the replacement as in [CODE](CODE.md) and [EVO](EVO.md). Each successful transaction must leave the offer accurate, including a transaction followed by a correction in the same successful block.

## UPR-R01 · Reserve within the remaining allowance

P sponsors three prepaid visits for B. One can be earmarked for automatic exercise at migration. P signs every request, including that standing instruction. Either approved edit must deliver the reserved visit if it is still open. A direct claim delivers it earlier. Dropping it releases the earmark without a delivery. The program closes reservations on migration. There are no HAC payments for individual visits. Delivery means a binding booking in this agreement.

Start LIVE, CHECK and SAVE independently under chain 0 rules at H=900000. Use strictly checked, fresh type 3 transactions, zero marks, gas_max=99 and fee 10000 zhu. P, B and miner W are distinct ordinary accounts. P has 1000 HAC after setup. Deploy immutable L then A by P using prior kind 40 transactions with four-byte nonces 1 and 2, revision zero, empty constructor input, no parents and zero contract balances. L has no libraries. A has [L]. A.Construct writes k=3 and h=0 and returns Nil. The only possible status keys are one-byte Bytes k, h and m (6b,68,6d) at A with U8 values. Absence of m means the old service is active. A present zero is exhausted. The old k **includes** the held visit indicated by h. After migration m counts remaining visits and k is frozen.

Every edge is one transaction. For each primary row, use the witness as prior confirmed requests, then one focal transaction after coinbase in a fresh candidate. A sibling after rejection uses the unchanged parent. For compositions, evaluate edges in transaction order on the tentative state and stop at the first rejection. Restore the entire block opening, including the independent booking history, on block failure.

| Request | Entry | Program decision and writes on success |
|---|---|---|
| Visit, Pair | Main → service(1), service(2) | Require at least one or two free units respectively. Subtract that number from k before migration or m afterwards. |
| Hold | Main → service(3) | Require old service and k positive. Set h=1 only if clear. |
| Drop | Main → service(4) | Always accept. Write h=0 only if held. |
| Claim | Main → service(5) | Require an old hold. Write k−1 to k then h=0. |
| Change | Kind 41 packet C | Replace roll and add clamp. Request revision 1. |
| Append | Kind 41 packet J | Add only clamp. Request revision 1. |
| Clamp | Main → clamp() | Require the new export. Read k then m. If m exceeds k, write m=k. |

Each Main is a single kind 44 calling Ext.Edit at slot 1 of [P,A]. Use raw bytecode throughout. Ordinary selectors 00000001 through 00000004 denote service, roll, bridge and clamp in order. Each has U8 input and U8 output except clamp, which takes no arguments packed as Nil and returns U8. A0 has external service and internal roll. L0 has bridge and a local roll returning U8(9) so that bridge's This site passes static review. Only service and the new clamp are external at A. Use [CALL](CALL.md) for access and argument checks.

Both external functions and both old approval hooks first check ACTENV 0702 TxMainAddr against P. All supplied transactions pass. Service reads m once. On absence read k then h and use k−h as the free balance. On a hit use m with no hold and skip both old reads. A failed service condition returns U8(1) without a write. Successful external calls return U8(0). Main returns the Bool comparison with one. True rejects without an alternative. For example [UPR-011 and 012](UPR.tsv) have two remaining including a hold. Pair fails while Visit leaves the held place intact.

## UPR-R02 · Select the vote before switching editions

C replaces A.roll with a body returning U8(9) and adds external clamp. J adds the identical clamp with no other edits. Nothing in the old domain is displaced by J. The structural replacement in C selects Change even though both packets add the same selector. The resulting editions AC and AJ both have revision one and differ in code. Preserve size and digest separately for each deployment.

Require kind 41 alone. Check the requested revision, merge in memory, recheck the candidate and its stored call sites, then price the packet. Tentatively book the burn, bytes and update count. Only now call the corresponding **old local** A0 hook with Nil. Success installs the merged edition and invalidates A's old cache entry after the hook returns. No transaction performs an edit from inside a running function. A repeat of either packet on AC or AJ requests one when two is required. It stops before pricing and entry.

Clamp at A0 instead reaches Main and faults on external resolution. There is no ordinary result, caller check in a callee or status read. A later transaction after either successful edit resolves the export, even within the same block. Compare [UPR-021 through 027](UPR.tsv).

## UPR-R03 · Exercise the hold through the old selector

Both approval hooks enter at logical depth 1. Use ordinary Edit Invoke throughout with these bindings.

| Depth | Execution | This and context | Library table |
|---:|---|---|---|
| 1 | A0.Change or A0.Append | A | [L] |
| 2 | This.roll(1) for Change or This.roll(2) for Append, A0 code | A | [L] |
| 3 | Use slot 0, L0.bridge(9) | A | Empty |
| 4 | This.roll(9), A0 code again | A | [L] |

The outer roll saves SGET k in a private local, then invokes bridge. Bridge passes its argument to This.roll and forwards the result. This reaches the already active A selector. Neither L's local 9 result nor C's proposed 9 result participates. The ordinary frames share A's ledger and run within one Abst entry. No Ext, ACTION, recursive update, extra VM entry, deferred registration or transfer is involved.

On argument 9, read h. Return U8(0) when clear. Otherwise read k, put k−1, put h=0 and return U8(1). All reachable holds have k≥1. There is no recursive branch from this argument. The one here means that a visit was provisionally exercised. It is data through bridge. The outer code requires a result in {0,1}, returning a failure code on any other value. A substituted body returning nine would therefore change the vote.

## UPR-R04 · Decide what to copy on resumption

| Approval | Outer copy into m | Check after the PUT |
|---|---|---|
| Append in every deployment | Read k again | None |
| Change in LIVE | Read k again | None |
| Change in CHECK | Saved k | Read k and veto on disagreement with the copied value |
| Change in SAVE | Saved k | None |

The outer roll returns U8(0) on success, U8(1) on veto. The hook returns Nil only on zero and Bool(true) otherwise. True from Change faults. Discard the price, counters, all status writes, the attempted booking and all candidate effects. This differs from a normal service refusal at Main. Neither has an enclosing selection.

For [UPR-035](UPR.tsv) the reads in order are 3,1,3,2. The PUTs are k=2, h=0 and m=3. The inner one records a provisional delivery. The outer one reports a veto. UN-031 survives with the original hold. Its sibling Append reads the same four values, but places the last read before the copy and installs AJ with m=2. With Claim first, CHECK can approve Change because both the saved and live amounts are two.

## UPR-R05 · Calculate a successor from the request

Use program data (edition,k,h,m). Independently maintain x = delivered and y = reserved from the signed booking orders, initially (0,0). These are evidence columns outside the contracts. Reconstruct them from the accepted requests and the agreement, without reading a status key or inferring a booking from a tentative PUT. Keep all unmentioned fields unchanged. Rejection is the identity on the entire source.

1. At A0 a direct purchase of n succeeds iff k≥n+h. At AC or AJ it needs m≥n. Reduce the active register by n and add n to x. Hold requires A0 and k>0 and sets both h and y to one. Drop sets both to zero. Claim requires A0 and h=1. Reduce k by one, clear h and y and add one to x.
2. For either edit require A0. Set b=k−h using the opening values. Reject precisely the CHECK Change with h=1 among those admissible offers. Otherwise freeze k'=b, clear h and install AC for Change or AJ for Append. Set m'=b except for SAVE Change, which sets m'=k. Separately add the **opening y** to x and clear y.
3. Clamp requires AC or AJ. Set m'=min(k,m). No service is delivered or canceled. A correction leaves all earlier transactions in the history.
4. With a' the new active amount, evaluate both bits after each accepted transaction, including accepted repeats.

        valid' = valid AND y'=h' AND 0≤y'≤a' AND x'+a'=3
        goal'  = edition' in {AC,AJ} AND m'=0 AND h'=y'=0 AND x'=3

Initially valid=1 and goal=0. The invariant protects the entire remaining offer, including a hold. A violation is remembered even if the excess unit never sells. Goal records current completion independently. Neither bit affects execution. Every rejection preserves both bits. In a larger successful candidate a later Clamp cannot rescind an intermediate violation. In a failed candidate no accepted prefix of that block survives.

## UPR-R06 · Separate the last offer from the last delivery

[UPR-001 through 008](UPR.tsv) start with the last reservation or compare its consequences. In SAVE after Pair,Hold the opening k and y are both one. Change honors the reservation, installs AC and leaves m=1 at UN-080. The transaction itself breaks the promise before anyone tries to use that unit. Visit reaches UN-091 with four deliveries. Clamp instead reaches UN-092 with three deliveries, goal=1 and valid=0. Claim before Change would have cleared the discrepancy before it arose, reaching UN-073 with goal=valid=1.

The program can even give identical answers to all later requests from three different histories. Compare [UPR-060 through 065](UPR.tsv). Each opening is SAVE with AC, k=2, h=0 and m=2.

| Position | Confirmed prefix | Delivered | Valid | After Pair |
|---|---|---:|---:|---|
| UN-063 | Visit,Change | 1 | 1 | Three delivered, valid goal |
| UN-083 | Hold,Change,Visit | 2 | 0 | Four delivered, no goal |
| UN-085 | Hold,Change,Clamp | 1 | 0 | Three delivered, invalid history |

A second Clamp leaves every row unchanged. Neither a present balance nor even a delivery total distinguishes the first and third histories on its own.

## UPR-R07 · Bound the opportunity for correction

An independent count uses the following disjoint families. Within each family every listed position has a construction.

- Before migration there are seven choices per profile. Use Visit to reach k=0 through 3 and Hold optionally at positive k. Then x=3−k and y=h.
- Without a breach each edition AC and AJ contributes ten choices, with 0≤m≤k≤3 and x=3−m. Spend 3−k before the edit, with no hold, and k−m afterwards.
- SAVE adds nine positions with AC, k=0 through 2, 0≤m≤k+1 and x=4−m. Spend 2−k first, then Hold,Change and spend k+1−m more. They include the three immediate discrepancies where m=k+1.
- SAVE also has six corrected positions with AC, k=0 through 2, 0≤m≤k and x=3−m, valid=0. Insert Clamp immediately after the stale Change, then spend k−m. After even one direct exercise m≤k forever, so a late Clamp cannot produce any further family.

The six uncorrected states with m≤k and x=4−m have no path to goal. Purchases preserve that sum and a second upgrade is unavailable. Every other state can complete by promptly clamping an excess if present, appending if needed and exercising the remaining units. Only three edges first break validity, UPGRADE-0462, 0494 and 0518. All are accepted SAVE Change transactions on a hold.

| Profile | Nodes | Valid | Goal | Valid goal | ACCEPT | Unchanged ACCEPT | REJECT |
|---|---:|---:|---:|---:|---:|---:|---:|
| LIVE | 27 | 27 | 8 | 8 | 96 | 47 | 120 |
| CHECK | 27 | 27 | 8 | 8 | 93 | 47 | 123 |
| SAVE | 42 | 27 | 11 | 8 | 139 | 74 | 197 |
| Total | 96 | 81 | 27 | 24 | 328 | 168 | 440 |

Visit and Pair have 60 and 31 successes by the free-unit inequalities. Hold, Drop and Claim have 18, 96 and 9. Change and Append accept 18 and 21 among the 21 old positions, and Clamp accepts at all 75 migrated positions. Rejections comprise 101 short purchases, 75 retired and 3 empty holds, 87 missing reservations, 21 absent exports, 150 revision errors and 3 vetoes. Every node has all eight choices, including the goals. Witnesses use commas, with a dash at the unique opening of each profile.

## Costs and evidence

Use [BASE](../ACCEPTANCE.md) and [GAS](GAS.md) once per surviving transaction and reward W once per block. At the fixed floor P reserves 55955500 zhu. Refund unused gas before the fee. P ultimately pays 10000 zhu to W plus 500 zhu per gas unit burned, without rebates. The reward is 8 HAC in the sample window. Each priced packet also burns 500000000 u238 per encoded ContractEdit byte, full price, no discount consumption. Record the submitted packet size separately for C and J. A retained edit adds one update, its billed bytes, its contract burn and the full edition. Keep transaction heights, IDs, totals, settlement and optional burn receipts distinct. Rejection publishes none of the candidate effects.

In the edge table, a dash means absent or inapplicable. A question mark in trace denotes a read, m?- a Nil miss, equals a PUT and > the next event. P is the main-address check. Slashes in frame mark nested calls in one entry. The saved value, inner result, copy, comparison read, outer result and entry status refer to attempted work. For Main, outer_U8 is the direct ordinary return. The tried_put list and priced column include discarded work. Installed edition, added visits, reservation delta and first breach apply on acceptance subject to block publication.

- Main contributes 48 compute plus CALLEXT 24, including lookup failure. A reached vote contributes 80 plus CALLTHIS, generic CALL for Use.Edit and CALLTHIS at 16+24+16. Revision rejection reaches neither. Add 28 for each actual ACTENV, 64 per SGET including a miss and 128 per SPUT for partial_C.
- partial_R counts two resource units for each returned Address. Add 32+ceil(raw bytes/64) per cold edition in order, once per transaction. Static checks do not warm code. Add all remaining local instructions, preparation, copies, comparisons, returns and other charges at binding. The S column is 8 per U8 hit and 64 per PUT. A miss adds zero storage.
- For UPR-001, C=80+56+28+192+384=740 before locals, R=2 before loads and locals, S=24+192=216. UPR-004 reaches the maximum listed subtotals C804, R2 and S224 even though the entire vote is discarded. Neither the cold loads nor the packet price survive as a charge.

Assume valid short images and packets at most 2048 bytes each, full prices, fresh identities, ordinary admissible headers, ample space, representable balances and total gas at most 111911 including all work. Respect compute, resource and storage limits 18009, 6100 and 111911. At most six status payload bytes and two warm contracts are needed. The longest listed witness takes five transactions. Even seven full precharges with fees and one priced edit cost at most 106.317585 HAC. Arbitrary walks concern the projected state only, conditional on funding and unchanged rules. The program never queries height, transaction uniqueness, fee history or block layout.

## Design review

A migration can use a post-call read or veto the discrepancy before approving. The latter needs a documented recovery order. Here Claim, Drop or the alternate Append releases the veto for the intended transition. An archive that freezes only the balance at migration cannot identify a later overstatement after one sale. Retain the booking sequence and compare the live offer with the independent remaining grant before every new sale.

Check the original packet, old hook owner, context and library table at each activation, ordinary returns, retained local, exact read and write order, attempted credit, entry status, publication of both edition records and a cold subsequent lookup. Compare discarded writes separately from the surviving state. No deployed code, execution result or real booking is assumed. Local anchors include `hvm/codegen/src/contract/edit.rs`, `hvm/src/action/{update,fees}.rs`, `hvm/src/contract/{admission,static_calls,resolve,policy,loader}.rs`, `hvm/src/frame/exec.rs`, `hvm/src/backend/{driver,contract_calls,host_actions,services/status}.rs`, `hvm/src/machine/entry/{scope,reserved_call,returns}.rs`, `hvm/src/state/status/operations.rs`, `hvm/wire/src/rt/gas.rs` and `hvm/src/gas/schedule.rs`.
