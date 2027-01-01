# EDT · Which offer governs a dispatch after an edit?

A customer books two parcels. The service changes its offer to one before dispatch. [EDT-001](EDT.tsv) accepts all three transactions and ships one. Switching the dispatch call from This to Self protects that order in EDT-002. Move the edit ahead of the booking in EDT-008 and Self ships **two against a promise of one**.

The [72 primary predictions](EDT.tsv) select 46 ACCEPT and 26 REJECT histories from [308 attempted transactions](../hvm/edit-sequence.tsv) in 144 histories. Every row is ASSUMED and MODEL. The images below determine lengths and execution paths. Valid prior deployments, bindings and signatures remain premises. These are independent predictions without observed node results.

## EDT-R01 · Book the offer in force

Start each history on chain 0 at H=900000. Use contemporary strict checks, valid times, distinct fresh identities, zero marks, adequate block space and no unrelated work. Each block contains its valid reward to M followed by the specified transactions. P and M are distinct ordinary addresses. After setup P has 100 HAC, M zero. P is the sole signer and main of each type 3 transaction, paying an ordinary fee of 10000 zhu. The primary budget byte is 57 throughout, giving 6527 units, a 3263500 zhu reserve at 500 zhu per unit. Keep the storage allowance full at 1000000 bytes. See [BUD](BUD.md), [CAP](CAP.md) and the [meter conventions](../review/METER9.md).

P previously deployed U then X by kind 40 using four-byte nonces 00000001 and 00000002 and empty constructor inputs. Both have revision zero, empty libraries and zero HAC. U is locked, with no parents or hooks. X inherits only U. X owns the status map, the approval hooks and a local inspection function. U supplies the booking and dispatch code. No lease, event from application code, callback, other transfer or pending order exists. Each profile fixes its own prior images. GUARD and ADD deliberately use the same prior images and differ only in the selector carried by B.

| Operation | Sole action | Business meaning |
|---|---|---|
| A | Kind 44, Main calling X.book | Record the current parcel count in Q |
| B | Kind 41, revision 1 edit of X | Seek approval and install a new local selector |
| C | Kind 44, Main calling X.ship | Write dispatch quantity D and return a decision |

The signed agreement covers one booking and one dispatch. The offer promises two parcels until an approved replacement of the quote takes effect. A later booking then promises one. An unrelated addition preserves the two-parcel offer. Once booked, a quantity is binding. A dispatch must fill exactly that quantity in a single shipment. These are service obligations, with no parcel payment in HAC. Dispatch is a binding instruction on publication. The model makes no claim about a physical carrier.

### Images and entry points

The four-byte selectors 00000001 through 00000005 are q, book, ship, peek and extra in that order. Use raw bytecode with no inserted instructions. All ordinary functions take one U8, with descriptor 2120 for U8 output or 1120 for Bool output on ship. Only book, ship and peek are external. X status keys Q, D and G are 01, 02 and 03, each **present** with U8 value zero at opening. G is an approval tag. U has no status. Each call is an Edit Invoke. Main uses address list [P,X]. Its Ext operand is slot 1 and the selector. This and Self take just the selector.

| Code owner | Exact program | Body bytes |
|---|---|---:|
| Main A or C | `P1 CALLEXT(1,book or ship) RET` | 8 |
| U.q | `P2 RET` | 2 |
| U.book | `P1 P1 CALLTHIS(q) SPUT P0 RET` | 10 |
| U.ship | See EDT-R03 | 9, 13 or 14 |
| X.Construct | `P1 P0 SPUT P2 P0 SPUT P3 P0 SPUT END` | 10 |
| X.Change, usual | `P3 P1 CALLTHIS(q) SPUT PFALSE RET` | 10 |
| X.Change, GUARD and ADD | `P3 P1 CALLTHIS(q) SPUT P1 SGET P2 SGET GT RET` | 14 |
| X.Append | `P3 P1 CALLTHIS(q) P1 ADD SPUT PFALSE RET` | 12 |
| X.peek | `P1 CALLTHIS(q) RET` | 7 |
| X1.q or X1.extra | `P1 RET` | 2 |

Use the table order within each stored list, with the edited function last. Reserved selectors are 00, 01 and 02 in order. Zero all reserved fields, extension fields and code configuration. Ordinary function configuration is 80 hex for external, 00 otherwise. The entry argument can remain below the keys and working values. RET returns only the top value. END returns Nil. Main A forwards U8(0). An invocation of inherited book resolves X then U. Its This call searches X first, so Q can become one even though the book instructions stay identical. The PUT belongs to X in both editions.

## EDT-R02 · Distinguish changing an owner from adding a name

The common edit requests revision one, leaves all links and hooks untouched and adds one ordinary function with body `P1 RET`. The encoded ContractEdit in field order is

    0001 00 00 00 00 00 0001 00000001 000000 00 2120 00 0002 25ee 0000

For ADD change just 00000001 to 00000005. Eleven bytes are the fixed edit fields and list counts. The function contributes four selector bytes, three mark bytes, one configuration byte, two descriptor bytes, three code header bytes and two instructions. Thus **26 bytes** are billed. Check the next revision, merge the record in memory and validate all links, bodies and static calls. The new selector replaces no local record in either packet.

- In LIVE, SELF, EXACT, GUARD and KEEP the old first owner of q was U. The merged first owner is X. The move within the old selector domain requires **Change**.
- In ADD the old first owner of every existing selector remains the same. The extra selector requires **Append**. The old Change body would veto an open order. It has no vote here.

At the binding purity floor of 50000000000 u232 per byte use the full 10000 periods. The offer is exactly 26 × 50000000000 × 10000 / 1000000 = 13000000000 u238 = 130000000 zhu, representable as 13 at unit 247. The active budget snapshot exists. Full payment consumes zero discounted bytes, so the rate, refill and cuts never alter this price. At the post-reserve balance check P must have the entire offer. A shortfall stops before approval and before the update totals. There is no alternate payer, branch or enclosing selection.

Burn the price provisionally, book one update and 26 bytes, and record the kind 41 burn if enabled. Enter the chosen **old** local hook with Nil. It calls This.q against X0 and reaches U.q returning two. Change writes G=2. Its guarded form then reads Q and D and returns true iff Q>D. Append adds one to the old result and writes G=3. The tag distinguishes the hook, independent of the new quote. Both unguarded votes and Append return false.

Settle the 80C base before status classification. True from Change faults the edit at `Change.open`, losing the tentative price, counters and G. False installs the merged record and matching edition and invalidates the previous cache entry. Approval never executes q from the proposed image. A later transaction starts cold even within the same block. Compare EDT-004 with EDT-006 on the same booked pair, then EDT-016 where the pair shipped before guarded approval.

## EDT-R03 · Follow the inherited dispatch

Each ship uses one of the following exact bodies in U. The default lookup selects X1.q when the edit shadows q and U.q otherwise. Self searches only U. In every case X remains the context for each read and write.

| Profiles | U.ship | Bytes |
|---|---|---:|
| LIVE, GUARD, ADD | `P2 P1 CALLTHIS(q) SPUT P1 SGET P0 LE RET` | 13 |
| SELF | `P2 P1 CALLSELF(q) SPUT P1 SGET P0 LE RET` | 13 |
| EXACT | `P2 P1 CALLTHIS(q) SPUT P1 SGET P2 SGET NEQ RET` | 14 |
| KEEP | `P2 P1 SGET SPUT P1 SGET P0 LE RET` | 9 |

All forms write D before voting. LIVE, SELF, GUARD and ADD reject only if Q≤0. KEEP reads Q twice, first for the dispatch and then for the same condition. EXACT compares Q against the provisional D. On these inputs its D is always positive, so an empty order always fails. A fresh C before A thus attempts D=0 in KEEP, two in SELF, and the live quote in the other profiles. A zero PUT still pays the complete write tariff.

The ordinary Bool is data until Main returns it and pays its 48C base. True is an uncaught Main refusal. Use `Main.empty` for Q=0 and `Main.mismatch` for EXACT on Q=2,D=1. Neither publishes the write or a dispatch. In particular, EDT-003 reaches a different failure from EDT-004, though the same opening survives. False confirms a tentative dispatch of the amount selected before the PUT.

### Exact load and instruction costs

Each ContractSto has 25 bytes before list elements. Add 13 per ordinary header, seven per hook header, 21 for the one inherited address in X and the listed body lengths. U0 has 89 bytes in the default and SELF forms, 90 for EXACT and 85 for KEEP. X0 has 119 normally and 123 with the guarded body. Adding 15 bytes gives X1 sizes 134 and 138 respectively. Bind each edition to its revision, entire size and content digest of the serialized record, including its parent address. Identical lengths do not establish equal code. The same-size GUARD and ADD successors have different digests and owners of q.

Charge 32+ceil(bytes/64)R for a cold record. A and C load X then U for the inherited body. B loads X0 for the hook then U for q. All subsequent visits to those editions inside the transaction are warm. No admission read warms code. Thus each old route costs 34+34=68R in loads. The new route costs 35+34=69R even in ADD. Only EXACT C adds a further 1R for comparing two U8 payloads, ceil(2/24). GT and LE have no such charge.

| Transaction | C | R at X0 | R at X1 | S | Gross at X0 | Gross at X1 |
|---|---:|---:|---:|---:|---:|---:|
| A | 224 | 68 | 69 | 64 | 356 | 357 |
| B usual Change | 230 | 68 | — | 64 | 362 | — |
| B guarded Change | 361 | 68 | — | 80 | 509 | — |
| B Append | 233 | 68 | — | 64 | 365 | — |
| C LIVE, GUARD, ADD | 291 | 68 | 69 | 72 | 431 | 432 |
| C SELF | 285 | 68 | 69 | 72 | 425 | 426 |
| C EXACT | 355 | 69 | 70 | 80 | 504 | 505 |
| C KEEP | 337 | 68 | 69 | 80 | 485 | 486 |

The Main wrapper costs 1+24+1+48=74C. The key, argument, This, two-instruction q and PUT cost 1+1+16+2+128=148C. Add two for book's zero and return. The usual Change adds the same two for false and return and takes the 80 base in place of Main. Append inserts 1+2 for the increment. Guard substitutes 65+65+2+1 for the two-instruction suffix. Default dispatch adds 65+1+2+1 after the PUT. Self saves six. EXACT replaces a one-unit constant with a 65-unit read. KEEP replaces 16+2 with 64. Every read adds 8S and every PUT adds 64S. These vectors include complete settlement even on a refusal. No J charges or rebates arise. The largest gross bill is 509 and every component fits the limits (18009,6100,111911). Varying the gas budget above these demands never changes lookup or a vote. Programs read neither P's balance nor transaction metadata.

## EDT-R04 · Reconstruct the promise independently

A state such as `LIVE.X1.Q2.D1.G2.O2.S1` fixes the profile, edition of X, all three U8 status values and two agreement facts. The profile fixes U0, both candidate images of X and every other constant. O is the ordered quantity. S is the quantity actually dispatched, distinct from the storage column S in a bill. Start at X0 with every quantity zero. Maintain the agreement from the signed schedule and accepted instructions.

1. On A record O=1 if a quote replacement has already taken effect, otherwise O=2. The schedule uses the identity of the approved packet and the relative order. It requires no read of Q, G or q.
2. B never alters O or S. Its new offer applies prospectively. G=3 from Append supplies no additional entitlement.
3. On a surviving C record S from the dispatch instruction. For LIVE, GUARD, ADD and EXACT this is the current offer by the time of C. For SELF it is always two. For KEEP it is the amount captured at booking. A refusal leaves the agreement untouched. Compare the amount independently against O as well as the observed D.
4. Mark MET exactly when X1 is installed and S=O>0. Otherwise mark MISS. This goal covers both the requested edit and exact fulfillment. For instance ACB has the pair fully dispatched immediately before B and reaches MET only after approval.

Recompute the possibilities from order alone. The entries below give O/S after all three succeed, or the first decisive stop. There are four cut strings per cell.

| Profile | ABC | ACB | BAC | BCA, CAB, CBA |
|---|---|---|---|---|
| LIVE | 2/1 | 2/2 | 1/1 | Main.empty |
| SELF | 2/2 | 2/2 | 1/2 | Main.empty |
| EXACT | Main.mismatch | 2/2 | 1/1 | Main.empty |
| GUARD | Change.open | 2/2 | 1/1 | Main.empty |
| KEEP | 2/2 | 2/2 | 1/1 | Main.empty |
| ADD | 2/2 | 2/2 | 2/2 | Main.empty |

C precedes A in three orders, yielding 72 refusals. EXACT and GUARD supply four more each. The other 64 histories accept. Among them 56 meet the agreement. Four short shipments and four excess shipments miss it. Counting actual attempts per profile before replication gives 3+3+3+2+1+1=13, except GUARD with 12. Thus 4×(5×13+12)=308 attempts, of which 228 are locally successful. An accepted prefix of a rejected block can be among those 228.

## EDT-R05 · Settle the last attempted block

Each [sequence row](../hvm/edit-sequence.tsv) represents one transaction through the first rejection. The two cut characters apply between transactions, with J continuing the current block and C confirming it and advancing exactly one height. Unreached cuts have no effect. The operation C means dispatch in the order field. The cut C never dispatches anything. Each accepted step hands its after token to the next attempt, across either kind of boundary. A failed step has after equal to before and preserves the incoming goal. Its local trace shows discarded work. To publish a failed history, restore the **opening of the failed block**, including the agreement, P, miner, edition and statistics.

In trace, a question mark is a read, an equals sign reports a result or PUT, and greater-than orders events. X0 and U0 identify loaded owners. The base follows the result and precedes classification. `count26` includes one update with 26 billed bytes. `delta` is P's retained business movement on local acceptance, −130000000 zhu only for approved B. `peak` is the cash needed after escrow to reach the modeled path. It is 130000000 on every B, including the veto, and zero on A and C. A later block rejection can discard an accepted B's movement. The local gas columns retain actual work regardless of publication.

Apply [BASE](../ACCEPTANCE.md) once on survivors. Each locally successful transaction with gross u refunds 500×(6527−u) zhu before the fee. For k confirmed blocks and j retained transactions let V be their sum of gross units and e the retained revision. In zhu,

    P = 10000000000 − 130000000e − 500V − 10000j
    M = 800000000k + 10000j

Retain the listed IDs at their execution heights. Fee paid and credited each rise by 1000000j u238 with no fee burn. Gas burn is 50000V u238. Separately add e updates, 26e billed bytes and 13000000000e u238 of contract burn. Reconcile both losses and the k rewards. X and U stay at zero HAC. No rejected block contributes an ID, price, charge, reward, event or refill. The last confirmed height is 899999+k. No cache, snapshot key or deferred work crosses the applicable boundary.

[EDT-001](EDT.tsv) uses 356+362+432=1150 units. P closes at 9869395000 zhu and M at 800030000. This accepted payment and edit leave a short shipment. In EXACT instead, C pays 505 locally before returning its refusal. Compare the four ABC histories below. The attempted total is always 1223.

| Case | Cuts | Retained | X and Q/D/G | Retained units | P zhu | M zhu |
|---|---|---|---|---:|---:|---:|
| EDT-003 | JJ | None | X0 0/0/0 | 0 | 10000000000 | 0 |
| EDT-021 | JC | AB | X1 2/0/2 | 718 | 9869621000 | 800020000 |
| EDT-027 | CJ | A | X0 2/0/0 | 356 | 9999812000 | 800010000 |
| EDT-033 | CC | AB | X1 2/0/2 | 718 | 9869621000 | 1600020000 |

EDT-021 and EDT-033 have equal closing P, offer and agreement. B has a different confirmation height and the miner received one extra reward in EDT-033. In EDT-028 guarded refusal stops one step earlier and leaves A confirmed. For BCA the first cut alone determines whether X1 survives, as in EDT-037 and EDT-043. Across all 144 histories the retained transaction counts 0, 1, 2 and 3 occur 63, 15, 2 and 64 times.

At the surviving head plus one, inspect a fresh independent Main `P1 CALLEXT(1,peek) POP END`. This sibling or successor is outside the candidate. Observe the ordinary return before POP. The probe costs 95C. At X0 expect U.q=2 and 68R. At X1 expect local q=1 and 35R, except ADD where U.q=2 costs 69R. Compare physical Q, D, G and both editions separately. In particular U must have no status writes. An empty receipt cannot establish the attempted PUT, old approval or a discarded price.

## Design review

A fixed implementation for dispatch happens to preserve a pre-edit order and overfills a later one. Tracking the live implementation reverses the exposure. KEEP isolates the quantity by storing the obligation when it is made. GUARD can delay an edit until the old pair ships. EXACT can strand an earlier order after B is confirmed. In EDT-021 a retry of C still compares one against two. Neither changing the block nor increasing the budget supplies a recovery path. A service using that policy needs a way to fulfill an outstanding order under its original terms.

Compare selector ownership before and after the merge, old hook and result, physical status owner, ordinary return, classification, cold load bytes and attempted price separately. A binding also needs the signed order schedule and delivery evidence, the precise edition records and hashes, and the confirmed transaction order. The toy programs assume the three signed requests only. They implement no general caller authorization or duplicate-dispatch protection.

See [CODE](CODE.md), [CALL](CALL.md), [UPR](UPR.md) and [RCL](RCL.md). Local anchors include `hvm/wire/src/rt/{contract/record,func_argv,code,bytecode/mod,gas}.rs`, `hvm/codegen/src/contract/edit.rs`, `hvm/src/action/{update,fees}.rs`, `hvm/src/contract_vm/discount.rs`, `hvm/src/contract/{admission,static_calls,resolve,loader,policy}.rs`, `hvm/src/frame/prepare.rs`, `hvm/src/machine/entry/{reserved_call,scope,returns}.rs`, `hvm/src/backend/services/status.rs`, `hvm/src/state/status/operations.rs`, `hvm/src/gas/schedule.rs` and `hvm/exec/src/{builtin/logic,comparison,prices}.rs`.
