# HND · Which quantity does an inherited dispatch owe?

In [HND-059 and HND-060](HND.tsv), one extra zhu secures a second parcel at booking. The edit then rewrites the order. Both dispatches compare equal to the stored quantity, both ship one and both leave **X1.Q1.D1.G1**. Only the first delivery satisfies the agreement.

These [80 primary predictions](HND.tsv) use [363 local balance intervals](../hvm/owner-reuse.tsv) across nine profiles. Of 51 accepted histories, 33 deliver the promised order. The 29 refusals include a failure to reserve after a successful edit, an old hook veto and a failed second dispatch attempt. Every prediction is ASSUMED and MODEL. Valid deployments, identities, admissions, funding and signatures are premises. No execution result or historical chain state is claimed.

## HND-R01 · Book a quantity at the first live balance

Use chain 0 with full checks, starting at height 900000 on parent 899999. Use valid distinct identities, times and ancestors, ample block room, zero marks, a full 1000000 byte storage allowance and an ordinary reward of 800000000 zhu per block to M. P and M are distinct ordinary accounts. M starts at zero. P opens at x and is the sole signer and main of all three type 3 transactions. Each has an ordinary 10000 zhu fee, no extra9, rebate, fractional balance or fee burn. Bind the signed requests anew for every variable affecting their bytes. Nothing reads height or prior transaction identity. Either gap can advance the height by one, up to 900002. The primary cases use m=57 and no intervening credit.

| Step | Request | Meaning |
|---|---|---|
| 1 | Kind 44 Main calling X.book | Book the quantity Q promised by the old tariff |
| 2 | Kind 41 targeting X, revision 1 | Pay the full price, authorize against X0 and install X1 |
| 3 | Main calling inherited dispatch, optionally in a selection | Issue one binding shipment instruction D |

Use the [live read conventions](../review/READS11.md) and [edit assumptions](EDT.md). Before actions, reserve E=500B. For each transaction let y be P's **current opening minus its own reserve**. Each local lookup independently spans all integers 0 through 10000000000 zhu. A negative difference is RESERVE outside the local table, with zero work and no body. At fixed y all three budgets give the same local predictions. Reusing a fixed opening across budgets can change y.

| Budget byte | B | E in zhu |
|---|---:|---:|
| 57 | 6527 | 3263500 |
| 58 | 6984 | 3492000 |
| 99 | 111911 | 55955500 |

P previously deployed U then X by kind 40 with nonces 00000001 and 00000002, empty constructor arguments and valid paid setup. U is locked with no parents, libraries, status or hooks. X inherits only U, with no libraries. Both have revision zero and zero HAC. X owns three present one-byte status keys 01, 02, 03 with U8 values Q, D, G initially zero. G records the old approval quote with a hook-specific offset. No other order, lease, log, pending work, callback or application transfer exists.

### Images and live quotes

Each tariff returns one plus the number of thresholds reached, in U8. Both use P's literal raw address in every query. Values and offsets in formulas are decimal.

| Tariff | First threshold | Second threshold | Where used |
|---|---:|---:|---|
| a | 600000000 | 1200000000 | U0.q |
| b | 40000000 | 700000000 | New X1.q or the unused X1.extra |

Use the following exact 86-byte body with thresholds L and H from the same row. BAL expands to `22 16`, the raw 21 bytes of P, then `01 06 03`. This is PBUF of P plus Fold64 serial one, followed by ACTVIEW 03. The reply to kind 0603 is U64 whole zhu. T(v) expands to `22 08`, eight unsigned big-endian bytes of v, then `33` for CU64. Each test occupies 26+11+1+2=40 bytes. Branch displacements start after their operands, so the three exits begin at offsets 80, 82, 84. Values equal to a threshold take the fallthrough.

    BAL T(L) LT BRS(+44)
    BAL T(H) LT BRS(+2)
    P3 RET
    P2 RET
    P1 RET

One parcel takes one live read. Two or three take two separate live reads. Neither read deducts money. The observed cash is y in booking and dispatch, **y−550000000** in approval.

### Stored lists and transaction envelopes

Use raw bytecode in the listed order, with no inserted instructions. Zero all reserved fields, marks, metadata extensions, unused lists and code configuration. Ordinary selectors are four-byte big-endian integers. Every ordinary function takes U8, with descriptor 2120 for U8 output or 1120 for Bool output. Set function configuration 80 hex for book, all six dispatch functions and peek, 00 otherwise. Hooks have one-byte selectors and configuration zero. All calls are Edit Invokes. The one argument may remain below the working stack. RET returns the top value and END returns Nil.

| Owner | Selector | Program | Body bytes |
|---|---|---|---:|
| U | 1 q | Tariff a | 86 |
| U | 2 book | `P1 P1 CALLTHIS(q) SPUT P0 RET` | 10 |
| U | 3 TO, 4 SO, 5 KO | HND-R03, open | 18, 18, 14 |
| U | 6 TE, 7 SE, 8 KE | HND-R03, exact | 19, 19, 15 |
| X | 00 Construct | `P1 P0 SPUT P2 P0 SPUT P3 P0 SPUT END` | 10 |
| X | 01 Change | HND-R02 | 10 or 14 |
| X | 02 Append | HND-R02 | 12 |
| X | 9 peek | `P1 SGET PU8(10) MUL P2 SGET ADD RET` | 9 |
| X1 only | 1 q or 10 extra | Tariff b, added last | 86 |

For each Main use `P1 CALLEXT(1,selector) RET`, bytes `25 14 01` then the selector and `ee`. The address list [P,X] puts X at slot 1. A kind 44 action starts `002c 000000 00 0008` then this body. On booking, Ext reaches U0.book via X0. Its This searches X0 then U0 and returns a(y). SPUT writes Q in X. The zero returned to Main succeeds.

Use the same address list with marker 16 hex throughout, a five-byte timestamp, fee `f4 01 01`, one canonical signature, gas byte and trailing zero. The common billing size before action bytes is 1+5+43+3+2+99+2=155. Add 16 for a single Main, 37 for the two-child selection or 138 for the edit below. Thus 1000000000000 u232 of fee lies below the floor of 50000000000 u232 times size. One gas unit costs 50000 u238 or 500 zhu with no remainder.

## HND-R02 · Authorize the edit after the price has left P

Each profile fixes one prior image and one requested packet. Guard and Reset denote forms of the old Change hook. Only ADD installs extra. GUARD and ADD share the same prior images. Their requests differ in the new selector, which changes the hook that has authority.

| Profile | Change body | Billed selector | Dispatch | HANDY range |
|---|---|---|---|---|
| LIVE | Plain | q | TO | 0001–0042 |
| SELF | Plain | q | SO | 0043–0084 |
| STRICT | Plain | q | TE | 0085–0126 |
| GUARD | Guard | q | TO | 0127–0159 |
| ADD | Guard | extra | TO | 0160–0201 |
| HOLD | Plain | q | KO | 0202–0225 |
| REBASE | Reset | q | SE | 0226–0267 |
| RETRY | Plain | q | TE then SE | 0268–0321 |
| RESTORE | Plain | q | TE then KE | 0322–0363 |

The complete kind 41 action starts `0029 f7 01 37`, followed by X's 21 bytes and marks `0000`. The offer is 55 at unit 247. The edit payload in field order is

    0001 00 00 00 00 00 0001 00000001 000000 00 2120 00 0056
    [tariff b, 86 bytes]
    0000

For ADD replace selector 00000001 with 0000000a. Count 11 bytes of revision and list counts, 13 ordinary header bytes and 86 code bytes. The 110-byte packet charges **110 × 50000000000 × 10000 / 1000000 = 55000000000 u238 = 550000000 zhu**. Bind the active snapshot and full 10000 periods. No discounted bytes are consumed.

Merge in memory and validate the revision, links, bodies and static targets. Each edit adds a local record. Moving q's first owner from U to X changes the effective lookup of an existing selector, which calls Change. Adding extra leaves every old owner in place and calls Append. If y is below the offer, Edit.funds stops before any hook, burn or update count. Otherwise burn the offer provisionally, book one update and 110 bytes and record the kind 41 burn event if enabled. The old selected hook receives Nil. Its This resolves against X0 and calls U0.q at the reduced balance. Let g=a(y−550000000).

| Body | Exact program | Effect |
|---|---|---|
| Plain | `P3 P1 CALLTHIS(q) SPUT PFALSE RET` | G=g |
| Guard | `P3 P1 CALLTHIS(q) SPUT P1 SGET P3 SGET GT RET` | G=g, veto when Q>G |
| Reset | `P3 P1 CALLTHIS(q) SPUT P1 P3 SGET SPUT PFALSE RET` | G=g, then Q=G |
| Append | `P3 P1 CALLTHIS(q) P3 ADD SPUT PFALSE RET` | G=g+3 |

Settle the 80C base before classifying the Bool. True faults the top-level operation at Change.short. Undo G, price, totals and any event, leaving the old edition. False installs the merged record and its full edition and evicts the previous cache entry. The next transaction always starts cold. HND-044 and HND-052 begin with two booked and g=1. Change vetoes in the first case. Append writes four and approves in the second. No instruction in either approval executes tariff b.

## HND-R03 · Select the dispatch quantity and vote

Each inherited Bool body in U concatenates exactly these three fragments.

| Position | Variant | Program |
|---|---|---|
| Check | All | `P2 SGET P0 LE AST` |
| Dispatch | T | `P2 P1 CALLTHIS(q) SPUT` |
| Dispatch | S | `P2 P1 CALLSELF(q) SPUT` |
| Dispatch | K | `P2 P1 SGET SPUT` |
| Vote | O | `P1 SGET P0 LE RET` |
| Vote | E | `P1 SGET P2 SGET NEQ RET` |

AST here asserts that D is zero, including after a restored attempt. T calls X1.q at y except in ADD, where it still reaches U0.q. S always calls U0.q at y. K reads the current stored Q. All three write D in X before voting. O checks only for an open order, returning true on Q≤0. E reads back the actual D and returns true on Q≠D. The ordinary Bool is data until Main returns it and settles 48C. A false vote accepts. An unhandled true stops at Main.mismatch.

In HND-014 and HND-022 the booking promises two. The old approval sees 49766000 after the burn and quotes one. Following approval P can spend 49551000 after its next reserve. This now quotes two. Self quotes one. In HND-057 K sees the original two. Inherited instructions, effective q owner and physical X status must be identified separately.

### Meter derivation

A stored record costs 25 bytes plus 21 per inherited address, 13 per ordinary header, 7 per reserved header and each body. U has 25+104+199=328 bytes. X0 has 121 with Plain and 125 with Guard or Reset. Adding 99 gives X1 at 220 or 224. Bind each edition to revision, raw size and digest of the complete record including links. On a cold visit charge 32+ceil(size/64)R. Each reached booking and approval pays 34+38=72R for X0 then U0. Dispatch pays 36+38=74R for X1 then U0 once in the transaction. Admission reads do not warm code.

BAL costs 1C+1R for a 22-byte literal and 32C+3R for ACTVIEW with ceil(22/12) request and ceil(8/12) response. The flat request has no list work. T(v) adds 2C+1R, LT and BRS 4C. Thus **add 39C and 5R for each reached balance test** to the following constants. Add the cold loads above separately. J is zero except for the edges in HND-R05.

| Entry including base | C | R before loads | S | Live tests |
|---|---:|---:|---:|---|
| book | 224 | 0 | 64 | a(y) |
| Plain | 230 | 0 | 64 | a(y−550000000) |
| Guard | 361 | 0 | 80 | a(y−550000000) |
| Reset | 424 | 0 | 136 | a(y−550000000) |
| Append | 233 | 0 | 64 | a(y−550000000) |
| TO | 360 | 0 | 80 | b(y), or a(y) in ADD |
| SO | 354 | 0 | 80 | a(y) |
| KO | 406 | 0 | 88 | None |
| TE | 424 | 1 | 88 | b(y) |
| SE | 418 | 1 | 88 | a(y) |
| KE | 470 | 1 | 96 | None |

Each tariff entry above takes one test for result 1 and two for result 2 or 3. A short price has four zero charges. A reached Main wrapper costs 1+24+1+48=74C. Key, argument, This, tariff exit and PUT cost 1+1+16+2+128=148C. Add two for booking's zero and return. Plain replaces 74C with 80C and returns false. Guard replaces that two-unit suffix with 65+65+2+1. Reset adds 1+65+128 for the Q write. Append adds 1+2 for its increment.

Dispatch starts with 65+1+2+1=69C. T adds 148C before tests, S saves six and K uses 194C instead. O adds 65+1+2+1 and E adds 65+65+2+1. Only NEQ pays ceil(2/24)=1R for comparing the U8 payloads. Each SGET hit costs 8S and each PUT 64S, including equal writes. No ordinary call pays another base.

## HND-R04 · Preserve the customer's original order

The agreement is a signed schedule for a single booking, the designated edit and a single shipment. Compute the entitlement o independently from the first opening x and reserve E1. It is one below x=E1+600000000, two from that threshold up to x=E1+1200000000 exclusive and three thereafter. It takes effect on booking and never changes with later cash, owner, approval or a Q rewrite. Determine delivery d from the surviving dispatch instruction. A refused attempt delivers zero. No parcel payment moves HAC. MET requires the approved revision and exactly d=o>0 delivered against the original booking. Other states are MISS. This comparison never changes a consensus decision.

Each [local row](../hvm/owner-reuse.tsv) consumes a profile, step, **before** token and its own inclusive y. Within a profile these tokens fully determine the physical image and accumulated order.

* ROOT means X0 with Q=D=G=0 and no agreement. Oi means X0 with Q=o=i, D=G=0 and delivery zero.
* OiGj means X1 with original obligation i, approval quote j, D=0, delivery zero and G=j except G=j+3 in ADD. Q=i except Q=j in REBASE.
* Append Dn to the preceding token for a delivery d=D=n. Suffix A or B in a selection identifies the first or second winner. No numerical balance is carried as part of the token.

In REBASE, O1G1 and O2G1 have identical X state. The corresponding D1 states have opposite agreement verdicts. HND-059 and HND-060 arise at y1=599999999 and 600000000. Booking work rises by 44. The hook observes 49787999 and 49766000 respectively. It resets Q to one in both. Self also returns one. A matching stored receipt cannot reconstruct the original quantity.

In the trace, > orders observations, ? marks a status read, put marks a physical write, ret is a tariff result and T or F following a predicate gives its truth. Each y or y−550000000 comparison inside a tariff is a new 0603 read. The fee110 check is affordability outside the VM. Slash separates attempts. Main48 and Abst80 are paid before classification. Kept gives the local post-state, lost lists discarded business writes, and delta is P's local business movement excluding fee and gas. Count110 includes one update. A failed transaction keeps its incoming token and goal. It never passes control to a later step.

## HND-R05 · Retry on the same edition after restoration

RETRY and RESTORE wrap two kind 44 children in a single kind 25 S11, header `0019 01 01 02`. Check both children before entry. Charge 40J per attempted edge. Stop at one success. TE true restores D, and the next child rechecks D=0 on warm X1 and U0. Keep all first-attempt work. The second child in RETRY recalculates the old tariff via Self. RESTORE copies Q by KE. A successful selection gives bitmap 01 or 02. Two true votes leave no winner and reject at Select.min1.

At y1=1200000000 equal reserves leave y3=649529000. The first quote is two against three. HND-072 gets two again via Self. Work is 675+669−74+80=1350 units, including both bases. HND-079 copies three on retry, spending 675+641−74+80=1322 and fulfilling the order. At y1=590427000, HND-069 instead recovers from an excess, using a warm Self quote of one.

The largest local gross is 1350. Component maxima C=998, R=96 and S=184 fit 18009, 6100 and 111911. Even at m=57 the unused escrow on success returns at least 2588500 zhu. Fee payment fits at zero remaining spendable cash. No path has a gas shortage.

### Independent interval count

Booking splits at both a thresholds. For each original o, edit splits at 550000000, 1150000000 and 1750000000. The last two include the burn. Guard removes the three successors with o>g. Thus the table has 9×3=27 booking rows, 9×3×4=108 edit rows and 8×9+6=78 distinct incoming dispatch states. All local states are covered even if a given sequence of reserves and credits cannot reach some combinations.

Normally split dispatch at the two relevant thresholds. HOLD takes a single band. For RETRY, split the b bands at a thresholds only where TE refuses. This gives 5, 4, 4 bands for original o=1,2,3 per g. For RESTORE no further split is needed. The resulting 78×3−9×2+12=228 dispatch rows bring the total to 363. Every executed comparison and charge stays fixed inside each band. A change in the loaded owner, result, vote or restored attempt remains visible even if the total cost stays equal.

## HND-R06 · Settle each attempt and publish only confirmed blocks

Let u=C+R+S+J. For each success refund 500(B−u) before the fee. Its net cost to P is 10000+500u−delta. Carry the resulting opening into the next transaction, adjusting only for separately specified credits. Thus y_next=y+E−E_next−cost+credit. In [the primary rows](HND.tsv) the y list shows these actual differences, including negative margins at RESERVE. The two cuts apply after steps one and two. J joins the current block and C confirms it and advances one height. Stop at first failure, ignore unreached cuts and restore the opening of the entire failed block. This restores agreement, balances, editions, status, totals, events, registrations and identities together.

For a no-credit check with equal bytes set r=y1. Booking costs 212000 or 234000. Plain costs 550215000 or 550237000. Adjust the latter costs by adding 73500 for Guard, 1500 for Append or 133000 for Reset. At each tier subtract both bills from r to locate dispatch. The following inclusive intervals describe the whole local r domain 0 through 10000000000. All r below the third column fail before a shipment. Above or at that minimum, remove the fourth column to get all acceptances. Remove the fifth as well to get all fulfillments.

| Profile | Cash used by dispatch | First success r | Further rejections | Accepted misses |
|---|---|---:|---|---|
| LIVE | New tariff | 550427000 | — | L |
| SELF | Old tariff | 550427000 | — | S |
| STRICT | New tariff | 550427000 | L | — |
| GUARD | New tariff | 550500500 | G | 590500500…599999999 |
| ADD | Old tariff | 550428500 | — | A |
| HOLD | Stored Q | 550427000 | — | — |
| REBASE | Old tariff | 550560000 | R | G |
| RETRY | New then old | 550427000 | 1200000000…1250470999 | — |
| RESTORE | New then Q | 550427000 | — | — |

* L comprises 590427000…599999999 and 1200000000…1250470999. The new tariff crosses its lower boundary before booking changes and its upper boundary after booking changes.
* S comprises 600000000…1150470999 and 1200000000…1750470999. A uses the same lower endpoints, with each upper endpoint raised by 1500.
* G comprises 600000000…1150233999 and 1200000000…1750233999. These are precisely the short old approval quotes.
* R comprises 1150234000…1150603999 and 1750234000…1750603999. The Reset quote has just increased, yet the post-settlement Self quote is still one tier lower.

Apply [BASE](../ACCEPTANCE.md) once to retained transactions. For j confirmed steps in k blocks with retained work V and e approved edits retained, the no-credit ledger in zhu is

    P = x − 500V − 10000j − 550000000e
    M = 800000000k + 10000j
    head = 899999 + k

Keep each ID at its listed height. Fees paid and credited rise by 1000000j u238 each. Gas burn is 50000V u238. Record e updates, 110e charged bytes and a separate contract burn of 55000000000e u238. Reconcile both burns and rewards. Neither X nor U gains HAC. Caught attempts inside a retained transaction contribute to V. An unconfirmed transaction contributes no charge, refund, reward, event or ID.

| Case | Cuts | Rejected dispatch work | Confirmed steps | Published state | P | M |
|---|---|---:|---|---|---:|---:|
| HND-071 | JJ | 1350 | None | ROOT | 1203263500 | 0 |
| HND-072 | JC | 1350 | 1,2 | O3G2 | 652792500 | 800020000 |
| HND-073 | CJ | 1350 | 1 | O3 | 1203029500 | 800010000 |
| HND-074 | CC | 1350 | 1,2 | O3G2 | 652792500 | 1600020000 |

For an independent probe at the surviving head plus one use a fresh funded ordinary Z with 100 HAC, m=57, the same fee and [Z,X]. Main `P1 CALLEXT(1,peek) POP END` observes U8(10Q+D) before POP. The wrapper costs 75C, peek 138C and 16S and only X loads at 34R or 36R. Inspect G and the full edition separately, and verify U has no status. This probe is outside the history.

## Design review

An inherited Self call fixes the code owner while still reading a changing balance. A guard using the old tariff can veto an edit that would have filled the order, as HND-044 and HND-014 show. HND-042 also shows a permitted excess. Keeping the booking intact and comparing delivery against it lets a fallback repair both directions. REBASE illustrates the limit of that protection when the authorizer may also rewrite Q. A reviewer needs independent signed evidence of the obligation, the hook's post-price read, the original booking and the surviving instruction. The toy programs cover only the designated requests and make no general caller authorization claim.

See [EDT](EDT.md), [RDR](RDR.md), [RCL](RCL.md) and [the acceptance requirements](../ACCEPTANCE.md). Local declarations include `protocol/protocol/src/exec/{standard,gas}.rs`, `protocol/base/src/types/transaction/billing.rs`, `hvm/wire/src/{catalog/standard,contract/mod,rt/contract/record,rt/bytecode/mod,rt/gas}.rs`, `hvm/src/{action/update,action/fees,contract/loader,contract/static_calls,contract/resolve,envfunc/balances,backend/host_actions,backend/services/status,machine/entry/returns,gas/schedule}.rs` and `hvm/exec/src/{comparison,prices}.rs`.
