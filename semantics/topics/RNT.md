# RNT · A second debit while the first call is waiting

In [RNT-001 and RNT-002](RNT.tsv), a contract with nine units left saves that number before calling a library. The library calls back into the same function on the same contract. The inner call spends one unit. The outer call then spends two. Reading again leaves six units. Reusing the saved number leaves seven. Both transactions deliver six HAC and record the same receipt. A later request for seven units separates them.

The [88 primary cases](RNT.tsv) select from [420 histories](../hvm/reentrance.tsv). All are ASSUMED and MODEL. The allowance, spending policies and receipts below are contract choices. Protocol predictions concern dispatch, visibility of writes, authority, return handling, rollback and settlement under those choices. The bytes, admission, available gas and independent parent construction still need binding. No execution results are premises.

## RNT-R01 · Three times to read the same account

Take independent mainnet candidates on chain 0 at H=900000, a separate ordinary miner M, then one strictly admitted type 3 transaction. Ordinary P starts with 100 HAC, signs as main, pays 10000 zhu with gas_max=99 and supplies the address table [P,A]. All roles are distinct. Contract A starts empty of HAC. B holds eight HAC received earlier through its own inert Payable. U and L hold zero. For each program use previously deployed, unchanged editions and prior authorized initializers. Status keys are one-byte ASCII. Initial U8 allowances k are A=9, B=7, L=6 and U=8. A also has U8 r=d=0. No other state participates.

`S11[... | W]` is AstSelect(1,1) over **two** kind 44 Main bodies, zero marks, raw bytecode. Everything before the bar runs in the first Main. A route name in the sequence locates one nested computation. The replacement W gets its own Main. D means Deferred after selection, conditional on a surviving registration.

- X, Y and Z are ACTION payments P→A of 2, 1 and 3 HAC in that order. W pays 4 HAC alone. Each pushes one 24-byte body containing inline A and the three amount bytes f801 followed by the digit, then uses kind 1. The signing payer needs no Permit. A's inherited PayableHAC checks (Address P, Bytes amount) against these cases after the balances move. Y and Z accept without registering or writing. W has separate conditions under RNT-R06.
- Each balance observation takes NTENV.context_address, builds flat Bytes from the 21-byte address and Fold64(1), then requests ACTVIEW 0603 BalanceFungible. Require exact U64 zhu and divide by 100000000 before narrowing to U8 HAC. Matrix amounts are whole HAC. Require the raw address, request and result as evidence even when a receipt survives.
- One dispatch occurs per first attempt. X arranges cleanup under RNT-R05. D gets Nil, reads A's current balance and writes it to A.d **before** any dispatch there. All other unassigned entries succeed with Nil. W never starts a second dispatch.

| Stage | Site of dispatch | A balance then | Entries already active before this entry | Registration grant during dispatch |
|---|---|---:|---:|---|
| HOOK | Inside X.Payable with Main suspended | 2 | 1 | A |
| AFTER | Resumed Main calls Ext.Edit A.route after Y, before Z | 3 | 0 | None |
| FINAL | Inside D after XYZ and closed selection | 6 | 0 | None |

AFTER names the Main entry containing the ordinary call. Y and Z open separate synchronous entries, each with just Main waiting. A call back into an ordinary function consumes logical function depth only. No route dispatches another ACTION from a contract frame.

## RNT-R02 · Calling back into an active selector

Deploy B, L with library [B], U, then A with library [L] and sole direct parent U. Only A has a parent. U has no change or append hooks and no libraries. U provides PayableHAC, Deferred and external route. B supplies external visit. U, L and A each declare visit under that same selector. Use distinct selectors for all other operations. U's local visit is an admission target returning U8(99), never selected here. L's own visit also makes its This site resolvable at storage time. No contract lists itself. Use the shortest available call forms and full CALL otherwise.

1. U's inherited entry or route runs with this/context A and U's empty table at depth 1. Route takes no declared arguments, consumes packed Nil and returns the type fixed in RNT-R04. The selected U body calls This.Edit visit(U8(0)).
2. A.visit(0) at depth 2 reads A.k=9 into a private local. It invokes Use slot 0, L.bridge(U8(1)), at depth 3 with the profile's effect. L runs with this/context A and table [B]. A.visit(0) stays live throughout.
3. L forwards U8(1) by the chosen route. All visit functions and bridge have U8 input and U8 output. A.visit branches on its input. Only 0 invokes the library. Thus THIS enters exactly one more activation of the **same A selector**. Local variables of the outer activation survive. State writes are visible on return.

| Route at L | Operation | Inner this/context and code | Inner library table | Provider digit p | Return to A.visit(0) |
|---|---|---|---|---:|---|
| THIS | This visit | A/A | [L] | 1 | L adds 100 |
| SELF | Self visit | A/L | [B] | 2 | L adds 100 |
| USE | Use 0 visit | A/B | Empty | 3 | L adds 100 |
| SPLICE | CODE_CALL 0 visit | A/B | Empty | 3 | Direct, no addition |
| EXT | Ext 0 visit | B/B if admitted | Empty | 3 | L adds 100 |

The shorthand X/Y means this and context X, code Y. Each permitted terminal operation reaches logical depth 4. SPLICE replaces L's frame and inherits its effect. L's old continuation never executes. The caller outside L still resumes. EXT is forbidden anywhere under Abst, including View and Pure. Stop at CallInAbst before resolving B. In AFTER it is legal. The denied matrix fields describe no activation. The listed cold loads exclude B on this failure.

## RNT-R03 · What can the inner code do?

The effect applies both to A's Use of L and L's terminal operation. A.visit(0) remains Edit. No profile asks for a stronger effect on return. The program uses the following order in every nonconstant inner body.

1. SGET k in the current context to obtain q. Pure stops here with InstDisabled.
2. Read the same context's HAC balance h under RNT-R01. Form U8 t = 10h + (9−q) + p. Thus B's own code under EXT in AFTER yields 80+2+3=85. Borrowing B by USE there yields 30+0+3=33.
3. If the profile requests a debit, attempt SPUT k=q−p. View stops here with InstDisabled after both reads. If requested, then register D. Return t only after every requested step succeeds.

| Profile | Effect | Inner work after route admission |
|---|---|---|
| EW | Edit | Read and debit |
| EQ | Edit | Read, debit, then request defer(Nil) |
| ER | Edit | Read only |
| VR | View | Read only |
| VW | View | Read, then attempt debit |
| PR | Pure | Attempt read |
| PC | Pure | Return constant p without either read |

A failed call has no usable result. In RNT-073 and RNT-074 the Ext gate preempts both potential instruction failures. RNT-082 and RNT-083 reach those failures after Main resumes. RNT-080 returns 3 through a Pure replacement. Edit at A subsequently records 3 and debits its own allowance.

## RNT-R04 · Which allowance determines settlement?

After normal return A.visit(0) always writes A.r with the U8 result delivered to it, including the addition when applicable. The following policy then decides its second write and U8 result. Only A.k is compared with the saved value. An inner debit of B leaves that comparison equal.

| Policy | Outer calculation | If A.k changed | U's conversion |
|---|---|---|---|
| FRESH | SGET k again, write that value less two | Same calculation | Compare result with U8(1) to yield Bool |
| CACHE | Write saved 9 less two without rereading | Same calculation | Same comparison |
| VETO | SGET k again, debit two if unchanged | Skip the debit, return U8(1) | Same comparison |
| NUMBER | Same as VETO | Skip the debit, return U8(1) | Forward the U8 |

Every completed outer debit returns U8(0). U applies the conversion exactly once at the indicated site. In AFTER the ordinary route result is data. Main forwards a refusal immediately and skips Z. Otherwise it runs Z and exits with the saved successful result. HOOK and FINAL return the converted value directly at the corresponding entry. The raw inner return, A.r and the outer decision have separate meanings.

For RNT-018, RNT-019 and RNT-020, B supplies exactly the same debit formula. USE leaves A.k=4, B.k=7 and A.r=133. SPLICE leaves those allowances and A.r=33. EXT leaves A.k=7, B.k=4 and A.r=185. Checking the sum alone gives eleven in all three.

## RNT-R05 · Who can register the receipt?

For HOOK with EQ, X delegates its only registration to the inner body. In all other histories X registers before any dispatch. A successful request is NTCTL defer with Nil, consumed normally. Its key is (A, explicit empty). There are no intents.

- HOOK preserves A's Payable authority through the inner THIS, SELF, USE and SPLICE bodies. Even code supplied by B registers A. EXT is denied before its first instruction. In HOOK EQ EXT the attempted payment therefore creates no registration.
- AFTER has already left the authorized entry. FINAL is executing an item already removed for draining. In both, any reached EQ writes k and then faults at the authority check, before consulting seen keys. RNT-040 and RNT-045 target the same instance as X. RNT-044 targets B with a different, unused key and still fails.
- D on the full payment sees 6. In FINAL only, D dispatches when it sees 6. D on the replacement sees 4 and never dispatches. D accepts with Nil when it has no dispatch. It writes exactly one marker for the surviving payment on acceptance.

## RNT-R06 · One key across two attempts

Apply entry status after settlement. Bool true from X.Payable or from Main causes a catchable Revert. Undo all first-child payments, allowance and receipt writes, pending work, seen membership and any provisional receipt. HOOK abandons X before Y. AFTER has already made both X and Y. Neither reaches Z. Spent work and same-edition load warmth remain.

Only then does W tentatively credit A with 4 HAC. Its Payable reads its balance, then SGET k, r, d and requires (4,9,0,0). It registers the same empty key again. A failed check would fault. W succeeds in all twelve replacement histories and D writes 4. In RNT-050 through RNT-053 the lost key originated four function levels deep. A leaked key would turn a replacement into a duplicate failure.

U8(1) faults at every entry. Bool true from Deferred also faults after selection closed. Neither selects W. Entry or instruction faults reject the entire block, including any earlier successful X, Y, Z, writes in D, transaction record, reward, burns and fees. The published head remains the parent.

| Settlement | Surviving debit from P to A | A.k, A.r, A.d | B.k | Selection on chain if captured |
|---|---:|---|---|---|
| full | 6 HAC | Outer write, returned marker, 6 | 4 only on AFTER EXT EW, otherwise 7 | 01 |
| replace | 4 HAC | 9, 0, 4 | 7 | 02 |
| none | 0 | 9, 0, 0 | 7 | Absent |

Always preserve B's eight HAC, L.k=6, U.k=8 and all unlisted keys. At H+1 for acceptance or in an independent sibling at H for rejection, call separate ordinary View readers on A and B. Each returns whether k≥7. Read A.r and A.d and inspect both actual balances too. Keep probes outside the candidate. The table's A_ge7 and B_ge7 are these Boolean answers encoded as 0 or 1.

## Recount and matrix notation

The domain in file order is three stages × five routes × seven profiles × four policies, with the policy varying fastest. The axis orders follow the tables above. Exactly 84 histories request recursion by THIS, including the calls that fail inside it. The other 336 isolate provider, context, permission and continuation changes.

First exclude two prohibited stage/route pairs across all 28 profile/policy choices, giving 56 Ext faults. Thirteen legal pairs remain. Each loses four PR and four VW cases, giving 52 faults at each instruction. Of those pairs nine cannot register EQ, giving another 36 faults. Of 224 completed computations, the three profiles without a debit that can return supply 13×3×4=156 full payments. AFTER EXT EW supplies four more. Twelve A debits by EW and four by EQ each meet all four policies. FRESH and CACHE yield 32 full payments. NUMBER rejects 16. VETO replaces 8 in HOOK and 4 in AFTER and rejects 4 in FINAL.

| Stage | Full | Replacement | Reject | Total |
|---|---:|---:|---:|---:|
| HOOK | 64 | 8 | 68 | 140 |
| AFTER | 72 | 4 | 64 | 140 |
| FINAL | 56 | 0 | 84 | 140 |
| Matrix | 192 | 12 | 216 | 420 |
| Selected primary subset | 43 | 12 | 33 | 88 |

The primary subset has 55 ACCEPT and 33 REJECT. Count each history once. The matrix separates activation, reads, successful intermediate writes and typed result from publication. `first_stop` includes caught refusals. `legs`, `registrations` and `writes` are local in time order. A slash marks restoration before W. X or inner identifies where registration succeeded. `chosen_before_D` is provisional even when D fails. A dash means absent or unreached. Collect both entry boundaries, provider, table and frame restoration, charged steps, optional receipt data and discarded writes independently. Final state alone cannot distinguish CACHE from a path on which the inner debit never happened.

## Cost of the reached path

Use [BASE](../ACCEPTANCE.md) and [GAS](GAS.md) once. On acceptance P pays the retained business amount, 10000 zhu and 500 zhu per gross gas unit. Prepay 55955500 zhu and refund the unused amount. No rebate applies. M receives 800010000 zhu including the reward. Record the transaction at H. Include lost work on a paid replacement. Rejection publishes zero cost.

Let m be tries, a transfers, d D_count, g and s successful SGET and SPUT, b balance queries including W and D, u successful registrations. Let i, j and v be indicators for a **reached** denial at SGET, SPUT and defer respectively. Each transfer runs one Payable, including an entered failure. One ACTION with its PBUF costs C49 R3. Each balance pair costs C48 R11 for NTENV and ACTVIEW, excluding assembly. An unsuccessful native request consumes its instruction without the success price.

- calls_C includes 24 for Ext A.route only in AFTER, 16 for This.Edit in U and 24/12/12 for Use of L under Edit/View/Pure. Then add the terminal call even when denied. Its respective three prices are THIS 16/24/24, SELF 10/10/10, USE 24/12/12, SPLICE 16/16/16, EXT 24/20/24.
- partial_C = 48m + 80(a+d) + calls_C + 49a + 64(g+i) + 128(s+j) + 48b + 16(u+v).
- partial_R = 3a + 11b + 8u. Add 32+ceil(raw size/64) once per letter in cold. Add other reached local work, including construction of query bytes, argument checks, branch logic, arithmetic, copies and returns, before pricing total use. No second charge for a nested delta.
- S = 8g + 64s. AST costs 40m separately. RNT-001 and RNT-002 differ by one SGET, C64 S8 before any differences in local instructions. RNT-003 has six reads and three writes, including the two discarded writes, giving S240 across both attempts.

Bind remaining bytes and verify the total and component caps separately. The model assumes ample resources, no other faults, one level of synchronous entry nesting and one recursive step. It makes no prediction for unbounded recursion, additional callbacks or contracts whose call sites fail admission.

## Design review

The business expectation that accepted debits consume all reserved units is stronger than a rule requiring all writes to reach the correct address. RNT-002 leaves a spendable seventh unit because the contract overwrites the inner debit. The model predicts acceptance. If every successful reservation must be honored, use a fresh read with a sufficiency check or reject a changed allowance before settlement. A guard run only at D can still stop publication, but it cannot offer the smaller payment.

The alternatives are independently visible. A blanket ban on active selectors would also block RNT-054, a read under View. A grant attached to the code provider would prevent RNT-037 from registering A. A grant surviving Payable would affect RNT-044 even though B has no earlier registration. A retry that restores balances alone can still fail when W reads r or requests the old key.

Local anchors include [CALL](CALL.md), [HOOK](HOOK.md), [ENV](ENV.md), [CBK](CBK.md), `protocol/base/src/action_runtime.rs`, `protocol/protocol/src/actions/transfer/{hac,execute}.rs`, `hvm/src/contract/{admission,static_calls,resolve,loader}.rs`, `hvm/src/frame/{exec,prepare}.rs`, `hvm/src/backend/{contract_calls,driver,host_actions,services/access,services/status}.rs`, `hvm/src/envfunc/balances.rs`, `hvm/src/machine/{transaction,instance,entry/reserved_call,entry/returns,runtime/deferred}.rs`, `hvm/src/native/control/defer.rs`, `hvm/wire/src/rt/{gas,native,callsite/codec}.rs` and `hvm/src/gas/schedule.rs`.
