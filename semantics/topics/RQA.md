# RQA · Who used the last visit?

A club accepts bookings for one member and one named guest. The member pays for both. Four member visits and two guest visits are available for the life of the agreement. A visit counts when its booking settles. The club checks the grant from the services sold, independently of the program's remaining credits.

In [RQA-001 and RQA-002](RQA.tsv) the club has collected eight HAC. Both counters, the hold and the failure flag agree. The same contract accepts another two HAC. One customer has just booked a fifth visit. The other has booked a fourth. The difference is an evening premium in the earlier sales.

The [74 primary predictions](RQA.tsv) select 56 ACCEPT and 18 REJECT edges from [1,932 choices](../hvm/quota-edges.tsv) at [276 reachable positions](../hvm/quota-nodes.tsv). All are ASSUMED and MODEL. This extends the active selector in [RNT](RNT.md) to repeated transactions. Each invocation has bounded depth. There is no fixed bound on the number of successive requests in the model.

## RQA-R01 · Count what was sold

Use three separate deployments named FRESH, SAVE and CROSS. Each starts at A with U8 values (k,g,h,e)=(4,2,0,0) under one-byte ASCII keys. They represent free member units, free guest units, the member hold and the failure flag. A has zero HAC. Its only inflows are the retained charges below. The independent visit counts (member,guest) start at (0,0). A has no access to those counts. Every row gives one choice from the stated parent. A prefix in a primary case supplies earlier committed transactions.

| Request | Price in HAC | Member visits | Guest visits | Form |
|---|---:|---:|---:|---|
| Solo | 2 | 1 | 0 | Direct Main |
| Guest | 3 | 0 | 1 | Direct Main |
| Twin | 4 | 2 | 0 | S11 with immediate refusal |
| Night | 6 | 2 | 0 | S11 with evening premium and late refusal |
| Duo | 5 | 1 | 1 | S11 with immediate refusal |
| Hold | 0 | 0 | 0 | Set aside one member unit |
| Free | 0 | 0 | 0 | Restore that unit |

S11 is AstSelect(1,1). Its two children are distinct Main bodies for the requested offer and W, a Solo at two HAC. P authorizes both alternatives. Count only the selected service on acceptance. A replacement always adds (1,0) and two HAC. Refused sales deliver nothing. Neither a temporary reservation nor a released hold consumes a visit.

Use one strict type 3 transaction after coinbase per candidate. P is the ordinary signing member, main and fee payer. Use address table [P,A], gas_max=99 and fee 10000 zhu. The guest is a fixed beneficiary, with no signing or payment role. Use distinct ordinary miner M and distinct contracts A and L, already deployed and initialized by authorized predecessors. Use raw bytecode, kind 44 Main with zero marks, and exactly the tariff and caller checks specified here. Assume fresh admissible identities, valid parent and block context, ample funding and no other state effects apart from BASE.

Each paying Main uses a single PBUF for the 24-byte body of ACTION kind 1. Concatenate inline A with f801 and one byte equal to the price. P needs no Permit. After tentative P→A, A.PayableHAC checks the tuple (Address P, Bytes amount). A successful Main returns Nil. A Solo or Guest hook first registers D by NTCTL defer(Nil), then reads e and its respective k or g. Require e=0, including in W. A zero credit returns Bool true. Otherwise write the credit less one and return Bool false. Direct refusal has no enclosing alternative and rejects the candidate. D denotes A.Deferred.

## RQA-R02 · Two activations, one status table

Deploy L first without libraries, then A with [L]. Neither has parents. L provides external bridge and a local reserve returning U8(99) to resolve its This site at admission. A provides reserve, external park and both reserved hooks. Use distinct ordinary selectors except for the two declarations of reserve. All ordinary calls below are Edit with U8 argument and U8 result.

1. For the first child of a bundle, A.Payable at logical depth 1 calls This.reserve(price). At depth 2 A saves SGET k in a private local even when zero. It calls Use slot 0, L.bridge, with U8(10) for a member or U8(11) for a guest. The profile below selects this argument.
2. At depth 3 L's code has an empty library table and keeps A as this and context. It calls This.reserve with the received argument. This reaches **A's already active selector** at depth 4, again with [L]. The argument selects the inner branch. There is no further call into L. The only suspended VM entry is Main.
3. The inner branch registers D for (A, explicit empty) before reading k for 10 or g for 11. A zero returns U8(1) without a debit. Otherwise SPUT the read value less one and return U8(0). L forwards the number unchanged. No instruction writes to L.
4. If the inner result is one, the outer branch skips its second check and fails. Otherwise take the indicated base. If zero, fail. On success SPUT k=base−1 and return U8(0). On either failure SPUT e=1 and return U8(1). The outer activation can still see its original local after the inner write.

| Profile | Inner key for Twin and Night | Inner key for Duo | Outer base after inner success |
|---|---|---|---|
| FRESH | k | g | SGET k again |
| SAVE | k | g | Original saved k |
| CROSS | k | k | SGET k again |

When k=1, a Twin inner debit writes zero. FRESH reads zero. SAVE writes zero a second time and sells two visits. When k=1 and g=1, a Duo under FRESH or SAVE uses both units. Under CROSS it runs out of k while g remains untouched. These outcomes depend on the service route and both frame reads. A scalar return of one between ordinary functions is data.

## RQA-R03 · A hold can be restored once

Hold and Free have no ACTION, Payable or D. Main calls Ext.Edit slot 1, A.park(1) or A.park(0). Require ACTENV 0702 TxMainAddr equal to P. Read k then h. A match with the requested bit returns zero without writing. Otherwise Hold requires k>0 and writes k−1 then h=1. Free writes k+1 then h=0. Success returns zero. Insufficient free credit returns one without a write. Main returns the Bool comparison with U8(1), so an unsuccessful Hold rejects.

Thus Hold,Free is a cycle when k>0 and h=0. A second Free cannot create another unit. Repeating Hold with h=1 succeeds even at k=0. Every accepted request pays BASE, including one that leaves the position unchanged. [RQA-023 through RQA-025](RQA.tsv) distinguish an existing hold from a new request against an empty balance.

## RQA-R04 · The last chance to offer a single

On Twin or Duo the Payable converts the outer number to Bool by comparing with one. Night always returns Bool false from Payable. It leaves the failure flag for D. Under all profiles every surviving payment has exactly one registration. No intents participate. D receives Nil, reads e and returns its equality with U8(1). A true here faults after selection. Success publishes e=0 because the only write of one is confined to failed attempts.

On a catchable first refusal restore the full child snapshot before W. Undo the payment, every status write, the queue and seen membership, including a key registered at depth 4. Retain gross work and same-edition warmth. W must be able to register that key again and read e=0. A second true misses the minimum and rejects. A rejected edge returns to its exact source, even if the first selection had succeeded. Keep the previously published prefix.

| Full sale condition | Twin and Night | Duo |
|---|---|---|
| FRESH | k≥2 | k≥1 and g≥1 |
| SAVE | k≥1 | k≥1 and g≥1 |
| CROSS | k≥2 | k≥2 |

If the condition fails, Night rejects in D. Twin and Duo replace if k≥1 at the **parent**, otherwise both attempts revert. A full sale subtracts one from the inner key and one more from k, except that SAVE collapses two k writes into a net debit of one. This gives a direct calculation independent of the instruction trace.

- **QUOTA-0052** starts at QN-008 after Twin,Solo under FRESH. The club has six HAC, three member bookings and (k,g,h)=(1,2,0). The four HAC attempt writes k=0 then e=1. Payable true restores the parent. W registers successfully, reads e=0 and k=1, then writes k=0. D sees zero. QN-016 has eight HAC and bookings (4,0).
- **QUOTA-0053** starts at the same position. Night provisionally credits six HAC. The same two writes now survive to D. Selection 01 has closed, D sees one and the head stays at QN-008. W never runs.
- **RQA-035** starts at QN-016. Duo first writes g=1. The outer read finds k=0. Neither alternative can retain a payment. A subsequent Guest still has both original guest credits available.

## RQA-R05 · Close the ledger over arbitrary request strings

Move from a node by applying the one matching operation in its profile. Add only the published price and visits. For example, at QN-019 after Twin,Hold, Twin replaces and leads to QN-026, Night rejects and stays at QN-019, and Duo succeeds in full and leads to QN-038. All three preserve h=1. Free then changes their free member balances to 1, 2 and 1 respectively. The first and third still differ in guest service and revenue.

An independent count follows from f=4−k−h and r=2−g. Both begin at zero. A hold preserves f and r. Every paid success increases f+r by at least one. Hence there can be at most six paid successes even with unlimited reversals of the hold. Write x and y for actual member and guest service and n for the number of published Night sales. In every profile A_HAC=2x+3y+2n.

| Profile | Extra counts and bounds | Actual (x,y) | Choices at fixed f,r,h |
|---|---|---|---:|
| FRESH | 0≤n≤⌊f/2⌋ | (f,r) | 1+⌊f/2⌋ |
| SAVE | b counts full Twin and Night together, 0≤n≤b≤f | (f+b,r) | (f+1)(f+2)/2 |
| CROSS | d counts full Duo, d+n≤m=⌊f/2⌋ with d,n≥0 | (f−d,r+d) | (m+1)(m+2)/2 |

Each full SAVE double costs just one program unit. Each full CROSS Duo costs two member units and supplies one visit of each kind. These facts give the bounds by induction, including W as a Solo. In reverse, use n Nights and r Guests. In SAVE add b−n Twins. In CROSS add d Duos. Fill the remaining member debits with Solo and apply Hold last if h=1. These constructions all succeed at their stated prices. The counts can be recovered from the node, so no choices in the last column coincide. For each f from 0 through 4, r has three choices and h has two except at f=4 where only zero is possible.

| Profile | Positions by f from 0 to 4 | Nodes | ACCEPT | REJECT | Complete | Over grant |
|---|---|---:|---:|---:|---:|---:|
| FRESH | 6, 6, 12, 12, 9 | 45 | 219 | 96 | 3 | 0 |
| SAVE | 6, 18, 36, 60, 45 | 165 | 755 | 400 | 11 | 84 |
| CROSS | 6, 6, 18, 18, 18 | 66 | 296 | 166 | 3 | 8 |
| Total | | 276 | 1270 | 662 | 17 | 92 |

The maximum x is eight under SAVE. The maximum y is four under CROSS. No clipping or overflow state is required. The largest club balance is thirty HAC after four SAVE Nights and two Guests. The nodes include every goal and every excess state with all seven continuations. No state is treated as terminal.

## RQA-R06 · Compare publication with the agreement

The grant limits **delivered visits by beneficiary**. The bit valid means x≤4 and y≤2, equivalently every published prefix is within the limits because visits never decrease. Goal means x=4 and y=2. Neither bit controls execution. Marker errors and a lost opportunity to complete the agreement can precede an excess delivery. Across the matrix 126 SAVE edges and 14 CROSS edges first cross a limit. Each is ACCEPT. The SAVE crossings split into 39 Twin, 39 Night, 24 Solo and 24 Duo choices. CROSS has seven Guest and seven Duo crossings.

| Prefix in one deployment | k,g,h,e | A HAC | Visits | Next request and published visits |
|---|---|---:|---|---|
| SAVE Twin,Twin | 2,2,0,0 | 8 | 4+0 | Solo gives 5+0 |
| SAVE Solo,Night | 2,2,0,0 | 8 | 3+0 | Solo gives 4+0 |
| CROSS Twin,Night | 0,2,0,0 | 10 | 4+0 | Guest gives 4+1 |
| CROSS Duo,Duo | 0,2,0,0 | 10 | 2+2 | Guest gives 2+3 |

In the last row the agreement is within limits before Guest, yet the member cannot obtain the remaining two visits. Every later operation preserves k+h=0. Conversely, SAVE after Twin,Duo,Duo reaches the goal with k=1. Hold,Free can hide and restore that surplus. A subsequent Solo exceeds the grant. See [RQA-051 through RQA-066](RQA.tsv).

## Reading the evidence and costs

In the node file, start identifies one initial position per deployment. Witness gives a comma-separated history from that start, with a dash for the empty history. The four keys and A_HAC are the club's visible position. Visits in the primary cases are member+guest. Reconstruct them from published transaction bodies, retained transfers and the signed tariff, independently of the club's keys. Keep the full service order even for coincident nodes. Differences in payer fees or transaction identities are outside the club position.

In the edge file, legs_HAC and register follow attempts in time order. In trace, k?4 is a read of four, k=3 a write of three, > means next, / means restoration and D begins Deferred. Register precedes the corresponding inner or single read. first_Bool is the first Payable status or the Main status on a hold operation. W_Bool records the second Payable. Selection 01 or 02 is provisional before D. A dash marks absence. Of the accepted edges 343 are direct sales, 359 full bundles, 88 replacements and 480 hold operations including 276 unchanged. Rejections divide into 281 direct refusals, 234 missed minima and 147 late failures.

Use [BASE](../ACCEPTANCE.md) and [GAS](GAS.md) once per accepted edge. Freeze the H=900000 chain 0 rules for this abstraction. At this height M gains 800010000 zhu including reward. P reserves 55955500 zhu. Refund the unused part before the fee. At floor price with no rebate, P ultimately pays the retained HAC plus 10000 zhu and 500 zhu per gross gas unit burned. Record the surviving transaction at its actual height, fee statistics and exact burn. A rejection publishes no cost, reward, transaction, writes or callbacks. No direct payment to L or separate charge to the guest is allowed.

Let m,a,d,u,v count Main entries, Payables, Deferred entries, SGET and SPUT across all attempts. Let B indicate a bundle request and J a Hold or Free. Every attempted payment also registers successfully once, even on a refusal.

- partial_C = 48m + 80(a+d) + 49a + 16a + 64u + 128v + 56B + 52J. Each PBUF and ACTION costs 49. Each defer costs 16. The three ordinary bundle calls cost 16+24+16. Hold and Free use Ext for 24 and ACTENV for 28.
- partial_R = 11a + 2J. Each flat payment costs 1 for the buffer copy and 2 for the body. Defer adds 8. The address result costs 2. Add 32+ceil(raw size/64) per contract in cold, once per transaction. Add remaining local instructions and dynamic costs including argument preparation, copies, conditions and returns.
- S = 8u + 64v. AST = 40m on bundles and zero otherwise. Include discarded work and avoid counting nested entry deltas twice. For QUOTA-0052 six reads and three writes cost S240, including both discarded writes. QUOTA-0053 instead has four reads and two writes, S160 with no chain charge.

Before loads and remaining local work, QUOTA-0052 attains all four maxima together, C1290, R22, S240 and AST80, totalling 1632. With all terms bound require gross use ≤111911, compute ≤18009, resource ≤6100 and storage ≤111911. Require admissible code, stack, call depths, transaction size, valid identities, a solvent payer through precharge and tentative payments, and representable balances. The four status pairs occupy eight payload bytes. Assume fresh transaction-local caches and no other faults. For every finite history these are explicit side conditions. The closure projects away time, external funding, fee accumulation and other consensus state. It does not establish an indefinitely funded chain, unbounded recursion or actual deployment.

## Design review

A fresh read fixes overlapping writes only when the inner route selected the right allowance. To review an implementation, compare the selected beneficiary, both reads, each write and the service ultimately purchased. Inspect the code owner and library table at every depth, the live outer local, registration authority and seen membership on both sides of restoration, tentative balances, typed returns, meter deltas and published ledger. Compare an independent view of all four keys and A's balance before the indicated next operation. Use a sibling after rejection. Capture discarded paths separately from optional receipts.

A rule that refused every call into an active selector would also block the correctly funded mixed purchase in RQA-012. A rule that allowed late refusal to reopen selection would turn RQA-027 into RQA-026's smaller sale. A business audit based on counters and money alone would merge both pairs at the top of the primary file. Retaining the beneficiary on each settled booking distinguishes all three issues.

The business rules, tariffs and three programs are stipulated. Local anchors for the conditional protocol interpretation are [CALL](CALL.md), [RNT](RNT.md), [STORE](STORE.md), [ENV](ENV.md), `protocol/base/src/action_runtime.rs`, `protocol/action-derive/src/list/ast_select.rs`, `protocol/protocol/src/actions/transfer/{hac,execute}.rs`, `hvm/src/contract/{static_calls,resolve,loader}.rs`, `hvm/src/frame/exec.rs`, `hvm/src/backend/{contract_calls,host_actions,services/status}.rs`, `hvm/src/machine/{transaction,entry/reserved_call,entry/returns,runtime/deferred}.rs`, `hvm/src/native/control/defer.rs`, `hvm/wire/src/rt/{gas,native}.rs`, `hvm/exec/src/builtin/values.rs` and `hvm/src/gas/schedule.rs`. No node observations are used to establish the predictions.
