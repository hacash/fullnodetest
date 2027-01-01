# LIF · What does a settled booking prove?

A buyer pays two venues from one script. The first venue A sells a reservation for 1 HAC and an optional service for 3. B supplies a standard connection for 2 or an express one for 4. The booking coordinator wants one receipt covering both venues. It tries several itineraries under one spending limit. Later the venues change their receipt format in separate transactions. A reader compares the posted receipts with both balances.

The [60 predictions](LIF.tsv) ask which pieces of this agreement the programs actually enforce. For example, a payment authorized **before** the reservation can finish **after** its receipt is written. Two bookings with equal amounts, signers, editions and transaction counts can leave different valid receipts. No execution result was used.

## Fixture and notation

Each row starts independently at height H=900000 on chain 0 using the current mainnet parameters. Supply a valid confirmed H−1, ancestors, proof of work, quotas and other independent admission data. Use increasing valid timestamps (300 seconds between blocks, transaction timestamps in order before the block), fresh identities and one correct reward to miner M per block. P, M, C and F are distinct ordinary accounts. P starts with 1000 HAC. M, C and F start empty. All ordinary transactions are signed by main P, type 3, fee 1:244, gas_max 99, zero marks, raw bytecode. P covers gas, fees and edits. No other signature is needed. Use the address table [P,A,B] and matching Ext slots for reader transactions. Other transactions need only P. All transfers use inline addresses.

Before H, deploy these six version 1 addresses at revision 0 with kind 40 from P using four-byte nonces 1 through 6 in the order shown. Empty constructor data, no constructor. Use fixed, distinct four-byte ordinary selectors 1 through 4, big endian, for cap, mark, book, read. Use the same selector in each override. All ordinary functions are external. Use U8 results except for book with undeclared output, Bytes input for read, U8 for n and no input for cap. Supply Nil for no argument. Numbers in program calculations, including status values, are U8 unless qualified. All named keys are single ASCII bytes. Absent counters read as zero. All status tables start absent.

| Address | Direct parents | Libraries | Initial code |
|---|---|---|---|
| Q | none | none | cap() returns 6 |
| L | Q | none | mark(n) returns n+4. Change accepts P |
| N | none | none | book(n) opens and registers one ticket |
| R | none | N | PayableHAC and Deferred below |
| A | R,N | L | read(k) returns its own SGET(k), mapping Nil to 0. Change as below |
| B | R,N | L | Same reader, its own Change |

Only the listed reserved selectors exist. R, N and Q are immutable providers without update hooks or parents. R lists N, so N must also be a direct parent of each venue. Only R supplies parent hooks. This arrangement keeps the changeable L outside the inheritance closure of A and B. There is no Ext call in a reserved entry. Contracts A and B start at zero HAC. Their addresses depend on P and nonce, so the script can name both before R's exact bytes are fixed.

Fund S with 32 HAC from a separate setup signer before H. S is the version 5 root for the lock below, table [L], empty path and codeconf 0. Determine the root before inserting S into Payable. Receiving these funds runs no lock. Bind any changed lock to its own valid funded root. No setup transaction belongs to the candidate. No earlier booking or pending work exists.

A slash separates transactions. A double slash confirms the block to its left and advances one height. Spaces between actions keep them in the **same** transaction. Judge the last attempted block. On rejection retain only the prefix through the last completed double slash. Follow-ups are independent operations on the surviving head unless explicitly comparing siblings.

## LIF-R01 · Authorizing and recording one itinerary

- W registers the kind 46 proof with one-byte witness aa. M(letters) is one kind 44 Main in Edit mode. Each letter is a separate root ACTION kind 14 from S. In order, **a** pays A 1, **b** pays B 2, **c** pays A 3, **d** pays B 4, all HAC. A suffix ! on M makes it return Bool(true) after all its ACTIONs. Otherwise end with Nil. The 45-byte body is the two addresses followed by f80101, f80102, f80103 or f80104. ACTION consumes the body and leaves no status operand.
- Book the tentative debit and credit. The lock checks TxMainAddr=P and (Bytes aa, U16 14, Address of the named venue, exact amount Bytes, Nil). Decode n by matching these four possibilities. Read S's MGET(s), add n, store the new subtotal with MPUT, then call Ext.View slot 0 cap(). Return Bool(subtotal exceeds cap). A refusal ends this Main before the next letter. A witness authorizes no future amount automatically. The script's subtotal is independent of S's balance.
- On approval invoke PayableHAC with Address S and the same Bytes. R checks these inputs and invokes Use.Edit slot 0 book(n) on N. As the receiving venue, open kind Bytes 01, 02, 03 or 04 corresponding to n, use the returned handle, put n at key k and defer_current. Return Nil, leaving the binding local to the helper. The registration captures the venue and current ID. R and N acquire neither the intent nor its payment. All four routes are distinct live kinds. A second b with the first still live fails at new, before a second registration.
- The script and Payable each run under Main in turn with one prior active entry. Both return before the next ACTION. The next Main starts with an empty binding. S's subtotal, the live records and the registration queue survive within the transaction. Each new transaction starts the ID sequence over at 1 and has no pending calls, bindings, memory or globals. A new spend from S needs a fresh W.

## LIF-R02 · Reverse settlement and coverage

At the end of all actions drain surviving registrations exactly once, newest first. Each D (Deferred, selector 50) receives Nil as its argument with the captured ID as its base binding. Require k on that ID. As its venue, SGET(x) and SPUT(x,old+n). These are cumulative sales. No Payable writes x. The initial D on both venues comes from R.

- For b, c and d append digit n to a transaction global g using GPUT(g,10×GGET(g)+n). Later revisions can change the B digit. This is the order of completed callbacks.
- For a read g once, **write A.r=g**, then return Bool(g outside {2,4,32,23}). No change to g. Thus 32 records callback order c then b before a. Only the reservation checks the itinerary. All other callbacks end with Nil. No other status writes. A refused D faults after its writes, before older callbacks or fee settlement. Selecting another itinerary is then impossible.
- This is an application agreement. A.r reports the intervening work completed when a runs. With a first in the queue it covers all later reservations of services in this transaction. It says nothing about older pending registrations, another transaction, or whether an a existed at all. The absence of r is written Ø. A previous r remains when a later transaction omits a. Distinguish Ø from a tentative U8(0).
- For example W M(abc) has queue a1,b2,c3, where the trailing number is an analytical ID. D(c3) writes A.x=3 and g=3. D(b2) writes B.x=2 and g=32. D(a1) reads the live 1, sees A.x=3, writes 4 then r=32 and approves. W M(cab) instead drains b3,a2,c1. At a, A.x was still absent and g=2. The last callback raises A.x from 1 to 4 and g to 23, leaving r=2.

## LIF-R03 · A retry inside a retry

K is AstSelect(1,1). All requires all listed children. Hh is kind 1043 BalanceFloor for the current HAC at A, minimum h HAC with other components zero. These are the exact default transaction and two shorthands.

    T[h] = W M(a) K[All[K[M(cb)!,M(bc)],Hh],M(d),M(b)]
    T    = T[4]
    T+   = T with the ! removed

A successful child merges into its parent. On a Revert restore that child's entry balances, memory, globals, IDs, creation count, live records, queue, seen keys, authorization and conditional events. Preserve W, loads and paid work. When the inner K fails, Hh is still attempted in All. It cannot repair the missing success. A Fault terminates the whole transaction. Top-level K below its minimum escapes and rejects. Count all attempted edges, including group edges. Read selection bitmaps with child zero in the low bit.

For initially empty venues with their original D and L at the indicated cap, the lock paths below follow by adding the current amount to the restored subtotal. A crossed limit stops that Main. Use ↑ for a refusal and ! for the distinct voluntary Main Revert. The final columns use the cost notation below.

| Cap | First inner Main after a | Second inner Main | H4 | Outer result | D order | E |
|---|---|---|---|---|---|---|
| 6 | 4,6! | 3,6 | passes | 01 | c,b,a | 3,5,5,3,5 |
| 5 | 4,6↑ | 3,6↑ | misses | 02, d at 5 | d,a | 4,6,4,2,6 |
| 4 | 4,6↑ | 3,6↑ | misses | d at 5↑ then 04 | b,a | 5,7,4,2,7 |
| 3 | 4↑ | 3,6↑ | misses | d at 5↑ then 04 | b,a | 5,6,3,2,7 |
| 2 | 4↑ | 3↑ | misses | 5↑ then 3↑, no success | none | 5,5,1,0,7 |

At cap 6 the first pair installs A.c2,B.b3 and loses them. The second pair installs B.b2,A.c3. H5 now misses on a fresh parent. All loses that **merged** pair and M(d) reuses ID 2 as B.d. The original A.a1 survives every mark. H5 would pass after just one earlier A sale of 1 HAC on this same route. Keep the amount on the ledger separate from the subtotal at S. Hh includes the opening balance.

## LIF-R04 · Migrating two receipt formats

Each of the following is an independent kind 41 transaction with a single edit at old revision plus one. Apply old Change only after validating the merged candidate and provisionally paying for the edit. The first cap override on L changes a previously inherited selector. The venue changes install local reserved bodies. All updates require TxMainAddr=P. A.Change also requires SGET(r)=32 and B.Change requires SGET(x)≥2, treating absence as zero. A failed requirement returns Bool(true) and faults. No Change writes. The edit cannot run concurrently with a booking.

| Edit | Exact replacement or addition |
|---|---|
| Uv | L installs local cap() returning v. The inherited Q body remains 6 |
| X | A installs local D. Keep the c rule and replace a's accepted set with {6,8,36,63} |
| Y | B installs local D. After adding the payment to B.x, use the digit from Use.View slot 0 mark(n) on L |
| Z | L replaces its local mark(n) with n |
| Z+ | L restores mark(n)=n+4 |

Thus X changes the accepted codes. Y changes who generates B's digits. An independent Z changes those digits again without touching either venue’s revision. The mark function always has a local body on L. The script's Ext lookup of cap can reach Q, whereas a stored Use of inherited-only cap would already present a static admission problem. A, B and L retain all other fields and status. In a new transaction resolve the currently published or provisionally updated edition afresh. The static edit scan does not charge a runtime load.

For a successful standard pair ab, an express pair ad and the accepted three payments abc the old digits give r=2,4,32 and the new digits give 6,8,36. An old checker seeing 36 faults just as a new one seeing 32 does. A bill for the same HAC amount can therefore be accepted in the original pair and after **both** updates, yet be impossible between them. The agreement is checked at a, after the lock and all synchronous approvals have already succeeded.

## LIF-R05 · Readers and publication

V(u,v,r) is a further Main. In sequence read A.x, B.x, A.r through Ext.View read(Bytes key). Then read BalanceFungible (ACTVIEW 0603) on A and B with Fold64 serial 1. Compare all five results to U8(u), U8(v), U8(r) and U64(10⁸u), U64(10⁸v) respectively. Zero in the third input expects the reader's missing-value projection. Verify absence separately. All five reads happen even if the first differs.

- On a match, ACTION kind 1 P→C 1 zhu, denoted **C**. Otherwise P→F 2 zhu, denoted **F**. Use a 24-byte body with amount f00101 or f00102. End with Nil. A strict reader V! performs no payment and returns Bool(any mismatch). A mismatch at top level therefore rejects the entire focal block.
- An adjacent V without a slash is another Main **before** D. It can see a current balance paired with old x and r. A slash followed by V sees completed D even within the block. A double slash also protects the earlier state from a later failure. Reading an account directly at the surviving tip, or using a separate reader as a probe, never inserts work into the candidate.
- In commit cells **[u,v,r]** gives absolute A and B balances in HAC, their respective x values, A.r and S=32−u−v HAC. x=0 denotes absence. C and F add the business payments above, with explicit multiplicities. No C or F means no such payments. A string of edits is the **entire surviving edit history** in order, starting at revision 0. Publish each retained record and edition (revision, raw size and digest) together. Absence of an edit means its initial record remains. All other business keys are unchanged. Include BASE for each retained transaction and one reward per surviving block. A retained prefix in a REJECT row is already in the parent.
- Compare the whole path independently of this final notation. In particular the balances, digits, attempted writes, receipt absence, authorization history and published identities answer different questions. Number every creation in its own transaction and rollback epoch. Number blocks, coinbase, action paths and observations as in [acceptance](../ACCEPTANCE.md). A row's observe cell adds to the [HVM evidence](../hvm/evidence.tsv), including typed values, selector provider, code table, owner, scoped undo, mandatory writes and forbidden writes. Collect receipts only where enabled.

## LIF-R06 · Reach, charges and earlier stops

Each E(m,w,p,d,j) lists entered booking Mains, locks, Payables, Deferred calls and attempted AST edges. Include reverted and failing bodies. There are w dispatched kind 14 ACTIONs unless stated. V, V! and edits are separate terms. A plus joins work in one meter and a slash starts a fresh meter. In costs use T6, T5, T4, T3, T2 for the five E vectors in LIF-R03 (the number gives the **cap** while brackets in T[h] specify the balance guard). G denotes one attempted edit with its old Change, successful or refused. Distinguish each edit's actual byte length. An exclamation before a parenthesized cost group marks the entire rejected block, with zero published debit. Positive groups include BASE once.

- Add 48m+64w+80(p+d) entry compute and 40j direct gas. Each letter adds 49 compute and 6 resource for PBUF and ACTION. V adds one Main base, three Ext.View, three SGET, two ACTVIEW, one PBUF and kind 1 ACTION. V! omits the last two operations. G has an 80 base, TxMainAddr and, on A or B, one SGET. W has no entry base.
- Add actual body, argument extraction, native pricing, branches, return, read and copy charges. Each complete booking helper executes four NTCTL (new, use, put, defer_current), each D one require. These add 16 compute per control. Catalog resource prices are 24,8,12,8 and 6 plus returned-size charges. A failure before pricing omits the failed control's native charge. Add MGET/MPUT at 5/10 compute per lock, GGET at 5 per D and GPUT at 10 per non-a D, with their copy and new-key prices. SGET and SPUT add 64 and 128 compute. Each D writes x and each a also writes r. Storage is 64 per U8 write and 8 per U8 read hit. Misses cost zero dynamic storage. No rent, rebates, extra9, IR, logs or TEX.
- A cold contract adds 32+ceil(encoded size/64) resource exactly once per edition per transaction, including first access in a lost arm. For T at L0 on its standard route the order is L,Q,A,R,N,B. Count a venue only if reached. A local cap removes Q. Neither reader nor D repeats a load already paid. Do not sum a nested delta twice. For T6 on the initial parent the entry subtotal is 1104, five letter pairs add 245 compute and 30 resource, edges cost 200 direct, four writes and one hit cost 264 storage. Sum these components with the remaining charges to obtain the gas bill.
- Use compact straight-line raw branches with no loops. Restrict a binding to ≤1024 bytes per function or lock, ≤4096 per contract and ≤2048 per edit, ≤8 KiB per transaction, ≤16 live operands and locals per frame and no heap. Use one-byte lookups or comparisons against the four literal amounts, fixed indices for the five lock fields and the two Payable fields, and a two-value tuple for put. Depth at most two ordinary levels beyond the entry root suffices. At most three live one-key tickets, a single local push, six distinct cold records, one proof, one script memory cell and one global cell suffice. A has at most four bytes of status payload including keys. All intermediate digits and counts fit U8. A reader explicitly compares U64 zhu. T uses three AST layers. The deepest admissible example uses four of six.
- For MAIN constructions require the following conservative per-activation ceilings (compute, resource), including bases and ordinary descendants, excluding any nested entry. A booking Main costs ≤(70,8) plus (49,6) per dispatched letter. A lock with cap, matching four literal routes and keeping one subtotal fits (600,180). Payable including the four controls fits (600,200). D including its two possible writes and digit call fits (750,140). A reader or approval fits (1300,300). These bounds allow simple equality branches, a few tuple operations and loads of short literals. Cold loads, storage and AST charges are separate. Bind the actual bytes, verify each bound and recompute costs independently before use. A longer binding exceeding these ceilings needs its own reach analysis.
- Even combining six Mains, seven attempted letters, seven lock and Payable pairs, three D and one reader, compute ≤12713 and resource ≤4046 including six loads at 96 each. Four status writes plus seven read hits cost ≤312 storage. Ten attempts add ≤400. All fit the compute, resource, storage and total limits 18009, 6100, 111911 and 111911. The business paths never depend on an unbounded program finishing within the budget. At budget byte 1 in LIF-058, three edges leave 147−3×40=27. The fourth costs 40 and cannot be charged.
- For each successful type 3 prepay 500×budget zhu, refund 500×(budget−gross gas) and then pay 10000 zhu. Budget 111911 at byte 99. M receives 8 HAC per confirmed block and aggregate fees at the block's final posting. P loses fees, net gas, reader transfers and edit prices. At the floor, each successful edit of b bytes burns 500000000b u238 and adds one update and b billed bytes. Use full pricing, no discount, opening and closing allowance 1000000. Preserve each individual gas burn, edit burn, reward, fee, identity height, statistics and reconciliation. Rejected blocks leave none of these new effects. Preserve the attempted precharge, tentative price, work through first failure and any later entry settlement as local evidence.

### Worked history for LIF-046

| Height | Ordinary transactions | Closing A, B, S in HAC | A.r | Digits in D order | Dynamic status gas |
|---|---|---|---|---|---|
| H | T | 4, 2, 26 | 32 | 3,2 | 264 |
| H+1 | X then Y | 4, 2, 26 | 32 | none | 8+8 |
| H+2 | U4 then T | 5, 4, 23 | 6 | 6 | 208 |
| H+3 | U6 then T | 9, 6, 17 | 36 | 3,6 | 280 |
| H+4 | V(9,6,36) | 9, 6, 17 | 36 | none | 24 |

The three bookings attempt 17 letters across 11 Mains with 17 locks, 14 Payables and eight D. Add four Change entries and one reader Main. Entry bases total 3744 compute. There are 17 AST edges at 40 each. The 22 cold loads come from 6,1,1,1,5,1,5,2 addresses in transaction order. Status costs 792 storage in all. The H+3 cap value returns to 6 but there is no Q load at H+3. A discrepancy in provider choice can leave both booked quantities and every reader result unchanged.

For the eight accepted transactions let u be the sum of their individually bound gross gas usages and e the sum of the four serialized edit lengths. In zhu, M closes at 4000000000+80000, P at 100000000000−80000−1−500u−5000000e, C at 1 and F at zero. Add the individual gas burns, four edit burns and the five scheduled rewards to reconciliation. P can fund all four maximum-length edits (409.6 HAC) plus all eight maximum precharges and fees. The price is paid only once per edit.

### Basis and scope

The business programs are explicit inputs. For the execution model use the transaction, entry and function boundaries in `hvm/README.md`, `docs/CONTRACTS.md` §§18.1–18.3, `docs/VM-ARCHITECTURE.md` items 18–19, 25–26, 40–41 and 47, and `docs/CORE-TYPES-SPEC.md` §§4.3–4.4 and 8.3–8.7. Selection uses `protocol/action-derive/README.md`. Wire scopes and fields use `hvm/wire/src/{action_sets,contract/mod,envfunc/requests,catalog/standard}.rs`. Selector numbers, control arities, capacity and base prices use `hvm/wire/src/rt/{contract/record,native,cap,gas}.rs`. Chain, height, reward and budget parameters use `mainnet/{params,exec-params}/src/lib.rs`.

Apply [AST](AST.md), [CODE](CODE.md), [CALL](CALL.md), [ENV](ENV.md), [GAS](GAS.md) and [STORE](STORE.md) to these local names. Treat provider closure, exact caller permissions, live-kind failure precedence, script table resolution, static call review, gas surcharges and approval classification as provisional wherever they depend on current declarations. DERIVED rows inherit those qualifications. MAIN gives a construction under the stated profile. To bind one, record exact keys, amounts, bodies, deployment bytes, fee and identity inputs, and independent meter calculations. No historic occurrence or byte-for-byte fixture is asserted.

The [entry review](../review/ENTRY-REACH.md) binds individual debits and the restoring selection in LIF-008 and LIF-021. [Changes](../review/changes-04.tsv) retain earlier wording.

## Prior prediction challenges

- **What exactly can run under inheritance?** [INT-031](INT.tsv) describes A inheriting B's Payable with B listing L. For that row identify its B with R here and its L with N. A binding with only B as parent fails closure before registration. Include L as an immutable direct parent too, with disjoint hooks, as in [HOOK-047](HOOK.tsv). LIF-010 uses this stronger premise. The positive prediction survives with that qualification. A separately upgradeable L used by one venue must occupy a different role.
- **Can a lock use the same code as a stored helper?** [LNK-056](LNK.tsv) lets Ext reach an inherited selector, while LNK-058 predicts a script Use miss. In LIF-060 moving Use into the proposed stored D changes the first failure to candidate admission. Neither a runtime missing call nor an attempted old approval should be inferred. Installing a local cap first changes the outcome. LIF-046 also separates identical cap values from identical load paths.
- **What did rollback restore?** [CBK-033 and CBK-037](CBK.tsv) reuse discarded IDs. LIF-013 adds two reversals around the same numeric ID. Freeing the queue without restoring seen membership could reject B.d2 after B.b2. Restoring only the seen set could instead leave extra callbacks. Observe the two earlier epochs and the one surviving B callback independently. [HOOK-031](HOOK.tsv) requires W and paid warmth to survive throughout.
- **Does registration bind an object automatically?** [INT-033–034](INT.tsv) use the shorthand “destroy” after defer(i). The control catalog gives destroy zero arguments and new returns a handle. Bind i explicitly in the destroying frame before that operation. Otherwise the unbound destroy is an earlier failure and the proposed stale callback is unreachable. LIF-020 checks the complementary case where a still-live kind stops new before defer_current can collide. These are input qualifications under the current profile.
- **Which approval does the last receipt prove?** [SET-005–006](SET.tsv) distinguish stored and live quotes after a completed deposit. That single-deposit premise does real work. LIF-003 and LIF-008 give the identical reader tuple (4,2,2) with distinct coverage histories. LIF-030 retains a passing old receipt alongside another unmatched sale. The extension “matching totals and a valid code certify every payment” fails even without an edit. LIF-049 also isolates the masked cleanup problem of SET-014 with a live prefix registration. This time an uncaught minimum prevents any D.
- [HOOK-043](HOOK.tsv) describes SPUT under a script's context. Read its storage restriction narrowly as contract **status**. Applying it to all script writes would incorrectly rule out the memory here or the rented slot in [CBK-047](CBK.tsv) and [STORE-012](STORE.tsv). None of these qualifications reverses an earlier verdict under its fully supplied premises.

## Design review

1. **Specify the unit of agreement.** The first six rows exhaust the orders of a,b,c. Three accept. Of those, only two record both services. If the venues intend the receipt to certify every leg, record a booking identifier and the expected members, require a reservation before taking a service, and check the complete set for that identifier. These are proposed program changes. The table predicts the original rules.
2. **Choose where refusal belongs.** LIF-024 can choose the express alternative because the strict check occurs inside All. LIF-026 fails after that selection closes. LIF-035 reaches the checker even later, during D. Preserve the first difference in timing even when the same block would be rejected.
3. **Plan for the intermediate pair of revisions.** In LIF-035 and LIF-036 either isolated migration faults at a. Both upgrades can be approved before the next sale in LIF-037. A later independent change of mark can invalidate the arrangement while leaving cap and both venue editions alone. Where uninterrupted booking matters, a checker temporarily accepting both formats would allow migration in stages.
4. **Locate the last confirmation.** In LIF-051 and LIF-052 the final reader fails on the same five values. The surviving states differ by two bookings, three edits, five identities, two rewards and their corresponding costs. Inspect those records on the surviving head before deciding whether another attempt should start from the original or migrated format.
