# ATM · Which order did the payment cover?

Pay 3 HAC for serial 1025, then take one atom of serial 1026. The buyer has paid the posted price and the seller has shipped the posted quantity. **Both still owe something.** [ATM-029 and ATM-030](ATM.tsv) differ at the second Deferred vote. In one case the wrong delivery disappears. In the other, the buyer still owes 3 HAC on order 2 and can demand delivery or reimbursement on order 1.

The [68 primary cases](ATM.tsv) select from [376 transactions](../hvm/atomic-edges.tsv) over [47 reachable positions](../hvm/atomic-nodes.tsv). All are ASSUMED and MODEL. [CLR](CLR.md) allows partial fills of interchangeable lots. Here each price belongs to a particular serial. A refund is an actual reverse transfer with two approvals. The program can remember a canceled order even after both principals recover their opening balances.

## ATM-R01 · Two orders and two owners

Use chain 0 and the strict current rules starting at H=900000. Ordinary sponsor P holds 100 HAC. Ordinary alternative recipient F and miner M start empty. A and B are previously deployed version 1 contract addresses. All five differ. A starts with 9 HAC, B with 3 HAC and two atoms each of previously issued serials 1025 and 1026. These are all four atoms. Other focal holdings start empty. Use separate confirmed setups with matching programs, inert receipt branches for initial funding and all named status keys initialized to U8 zero. The spare HAC and spare atoms allow even refused transfers to reach their hooks.

Each operation is one fresh type 3 transaction, single main and exact signer P, gas_max=99 and ordinary fee 10000 zhu. Use valid times, distinct identities, no inherited code, libraries, logs, intents, edits or rebates, and adequate space, meter and external funds on every continuation. Bind immutable local raw programs and inline endpoints. The only top-level actions are one kind 1025 Message carrying the single byte 01 or 02 for order i and the selection below. No ordinary frame or Main issues a transfer.

| Leg | Direct action | Hooks in order | Required tail after the other party's Address |
|---|---|---|---|
| Hi | Kind 14, A pays B 3 HAC | A55 PermitHAC then B65 PayableHAC | Bytes f80103 |
| Xi | Kind 19, B sends A one atom | B58 PermitAsset then A68 PayableAsset | U64(1024+i), U64(1) |
| Ri | Kind 14, B refunds A 3 HAC | B55 PermitHAC then A65 PayableHAC | Bytes f80103 |
| F | Kind 1, P pays F one zhu | None | No contract endpoint |

Use i=1 or 2. Each H, X or R token uses S11[leg,F]. J1 uses S11[S22[H1,X1],R1,F]. J2 uses S11[S22[X2,H2],R2,F]. Sij is [AstSelect](AST.md) with minimum i and maximum j. There are exactly eight tokens in edge order H1,H2,X1,X2,R1,R2,J1,J2. F is never an independent token.

**Agreement.** Reconstruct each order from surviving money and atoms. A net payment is a deposit less any refund for that order. Each order permits one net payment and one shipment. Before shipment the deposit may be refunded in full and the order booked again. At the end of **each accepted transaction** every shipment must have its own net payment. Prepayment is allowed. The reverse order inside J2 is also allowed. Apply the condition after both callbacks, even between two transactions of one candidate.

| Order | Net HAC from A | Atoms from B | Outstanding claim |
|---|---:|---:|---|
| idle | 0 | 0 | None |
| paid | 3 | 0 | A is owed one matching atom or a 3 HAC refund |
| done | 3 | 1 | None |
| short | 0 | 1 | B is owed 3 HAC and the agreement has been breached |

Set goal when both orders are done. Set valid initially to 1. On any surviving short order set it permanently to 0 along that history. A later payment can repair the amount. The earlier violation remains. A rejected block restores both flags and every order to its parent. Claims grant no unilateral debit rights.

## ATM-R02 · The four status bytes

A keeps two one-byte masks p and d for payment and delivery. Order 1 uses bit value 1 and order 2 value 2. B keeps one byte per order, with value 1 for cash and 2 for shipment, summed when both are present. Use one-byte ASCII keys p,d at A and 1,2 at B. Keep zero present. A row's A(p,d) and B(first,second) are program values. For example A(1,2) and B(1,2) mean the buyer paid only for serial 1025 and received only serial 1026.

Book both tentative balances before Permit. Each reached hook checks typed arguments, TxMainAddr=P and TxMessageSingle with Nil input. All these checks pass. Then SGET the named key once, except A65 reads p then d once each. Test before writing. A failed test returns Bool(true) immediately. A passing test makes exactly one SPUT, including the unchanged value in STALE.

| Hook | Test | Write |
|---|---|---|
| A55 | i absent in p | Set i in p |
| B65 | Cash absent at i | Add cash at i |
| B58 | Shipment absent at i | Add shipment at i |
| A68 | i absent in d | Set i in d |
| B55 | Cash present at i | Clear cash at i, except STALE preserves the byte |
| A65 | i present in p and absent in d | Clear i in p |

After writing, MGET the owner's one-byte temporary key m. On a miss MPUT U8(1) then register defer(Nil) for the owner and explicit empty scope. On a hit skip both. Return Nil. No synchronous hook sees the other's memory. A Permit refusal skips Payable. A Payable refusal restores even the sender's tentative write and registration for this leg. A successful pair needs just one registration per owner.

After selection drain surviving registrations in reverse, with Nil input. A reads p then d, B reads order 1 then 2. Each uses two SGETs and no write. Each tests only its own records. A count means the number of indicated orders, never the arithmetic value of a mask.

| Profile | A.Deferred | B.Deferred |
|---|---|---|
| PAIR | p equals d | Each order has both flags or neither |
| ITEM | Delivery count ≤ payment count | Every shipped order has its cash flag |
| POOL | Delivery count ≤ payment count | Shipment count ≤ cash count |
| STALE | Same as ITEM | Same as ITEM with the refund write above |

A pass returns Nil. A failure returns Bool(true) here, which faults the transaction, skips remaining callbacks and cannot choose another child. Thus PAIR rejects H1 with B first and X2 with A first. In J1 the live registration order AB leads to BA. In J2 it is BA then AB. Both PAIR trades can finish from empty. ITEM permits a separate H1 followed by either X1 or R1. ATM-014 and ATM-015 settle the same initial deposit in different ways.

## ATM-R03 · A lost shipment and a real refund

After H1 under ITEM, J1 first tries another 3 HAC. A55 refuses. Even though two successes are now impossible, S22 still tries X1. B writes 3, A writes d=1 and both register. The shipment succeeds locally. The group misses its minimum and restores all positions, status, memory, registrations, uniqueness entries and provisional events. The earlier deposit survives. R1 sees B's 1 and A's (1,0), pays back exactly 3 HAC and writes both cash records to zero. The second BA registration is fresh and only its AB drain runs. See ATM-021.

After H2, J2 first ships and then encounters the duplicate debit. ATM-022 loses a merged first child instead. Both histories retain a refund and the cost of the discarded shipment. With a completed order the two duplicates fail at Permit. B55 can still attempt a refund, but A65 refuses it, restoring B and leaving F as the only payment. Compare ATM-026 and ATM-027.

A refund has its own booking, two hook exits and two late checks if selected. Nothing about undoing a candidate can return money paid in a confirmed earlier transaction. Any actual compensation must survive publication.

## ATM-R04 · Count the serials independently

From H1, X2 tentatively puts A at 6 HAC with one 1026 and B at 6 HAC with two 1025 and one 1026. B58 writes order 2 to 2. A68 writes d=2. A reads (1,2) first and counts one of each. B reads (1,2) next. ITEM rejects on the missing cash at order 2. POOL counts one of each and accepts. B owes A the order 1 atom or its refund, A owes B 3 HAC for order 2. Cross-canceling these claims would silently change the purchased serial.

At AN-020 the independent outcomes for order 1 are unusually restricted. X1 would make two deliveries against one payment. R1 would remove the only payment. J1 loses X1, then its selected R1 hits the same late A refusal. No F is available after either selected refund. J2 loses a successful H2 because X2 is a duplicate. The standalone H2 can still win. See ATM-034 through ATM-039.

## ATM-R05 · The same final state after different promises

Under POOL compare H1,J2,X1 with H1,X2,H2,X1. In the first history J2 provides its own price before either callback. In the second history X2 publishes a short order if its block wins. H2 pays the missing price. Just before X1, AN-021 and AN-025 have identical keys, balances and claims. X1 ends at AN-024 or AN-027 respectively. Both reach the goal. Only the first history keeps valid=1. A refund of order 1 instead would also clear all open claims and preserve the historical distinction. See ATM-039 through ATM-043.

For two transactions in the same candidate, carry the first transaction's status and agreement result forward, starting the second with empty volatile state. For POOL [H1,X2,H2] in one accepted block, the intermediate short order still counts. If that block instead continues directly from X2 to R1, the refusal erases H1 and X2 as well. With H1,X2 already confirmed, a rejected R1 leaves AN-020 and both obligations. A graph rejection returns to the source for a fresh attempt from that source. During block composition stop at the first rejection and restore the entire block's opening node and external accounts.

## ATM-R06 · A canceled order still marked paid

Under STALE start with H1,R1. A and B hold the original amounts and order 1 is idle. B nevertheless holds 1 at its first key. The stale flag alone is a program discrepancy. The agreement tracks money and delivery. No unfunded shipment has occurred yet.

- Another H1 writes A.p and registers at A. B65 refuses it. A subsequent R1 would instead stage a second refund and lose B's write and registration at A65.
- In J1, A's first registration disappears on B65's refusal. X1 registers BA, then loses the group. R1 registers B and loses that registration to A65. F wins. The trace is ABA/B. In the corresponding J2 after H2,R2, X2 first registers BA. A55 now finds its marker before B65 refuses. The restored group and attempted refund produce BA/B. Neither trace drains. See ATM-052 and ATM-053.
- X1 alone fails at A with no payment. Add H2 first. Now A sees one payment, B sees the old order 1 flag, and both allow X1. The actual order 2 deposit remains outstanding. AN-045 owes exactly the same pair of obligations as POOL's AN-022. Only POOL can collect the missing H1.

## ATM-R07 · When settlement becomes unreachable

At AN-045 every one of the eight operations returns to that position. H1 meets the stale mark. X1 and H2 are duplicates. R1 fails at the recipient. J1 loses the pair and the refund. X2, R2 and the refund selected by J2 fail during A's audit. Five transactions can pay F and three reject. The mirror AN-047 has the same counts. Both have permanent outstanding obligations in this alphabet.

Valid positions can also lose every route to completion. Once a STALE refund survives, that order is unpaid and B will refuse every new payment. From AN-041, shipping the genuinely funded order leads to AN-043. Refunding it leads to AN-046. Both are valid, have no outstanding claims and cannot complete both orders. The goal is a delivery target. Validity is a safety condition. Neither compels a customer to ask for a delivery.

## Independent successor derivation

Pick an order and call the other order its peer. Use actual transfer history, then mark idle or short orders for which B still shows cash as stale. This partition derives the successor before inspecting hook traces. Each row covers four operations.

| Chosen order | H | X | R | J |
|---|---|---|---|---|
| idle, no stale flag | Deposit, except PAIR fails at B | Apply the uncovered delivery rule below | F | Complete the pair |
| idle, stale | F | Apply the uncovered delivery rule | F | F |
| paid | F | Finish | Refund | Refund |
| done | F | F | F | F |
| short | Pay the missing price, or F if stale | F | F | F |

An uncovered delivery fails at A unless the peer is paid. With that deposit it fails at B under ITEM or under STALE without a stale flag on the chosen order. Otherwise it ships and breaks the agreement. For a paid order with a short peer, replace finish and both refunds by failure at A. Those are the only exceptions in the paid row. A refund returns the order to idle, marked stale only in STALE. A new deposit yields paid, and finishing, pairing or paying a shortfall yields done. F and rejection preserve the projected position.

Count positions using the two named orders, then distinguish identical current obligations with different validity.

- PAIR allows two local states, idle and done, in either slot. ITEM adds paid. This gives 4 and 9.
- POOL has the same nine valid combinations. A first breach produces one of two ordered short/paid pairs. Paying the shortfall creates done/paid in either order. Refunding the peer creates done/idle in either order. Completing both creates one more state. These seven invalid combinations are closed under the table.
- STALE has four independent valid choices per order, idle with or without the flag, paid and done. Each is attainable without touching the other order. Only a stale order beside a paid peer can introduce a shortfall. Neither of those two invalid positions can change.

As an arithmetic check, count each node twice, once per chosen order. The counts for unmarked idle, stale idle, paid, done and short are respectively (4,0,0,4,0), (6,0,6,6,0), (8,0,10,12,2) and (8,8,10,8,2). In both POOL and STALE exactly two paid choices have a short peer, replacing six proposed settlements by late A failures per profile. Each unmarked idle choice admits exactly one swap.

| Profile | Nodes | Invalid | Deposit | Deliver | Refund | Swap | F | Late A | Late B | ACCEPT | REJECT |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| PAIR | 4 | 0 | 0 | 0 | 0 | 4 | 20 | 4 | 4 | 24 | 8 |
| ITEM | 9 | 0 | 6 | 6 | 12 | 6 | 36 | 4 | 2 | 66 | 6 |
| POOL | 16 | 7 | 10 | 10 | 16 | 8 | 72 | 12 | 0 | 116 | 12 |
| STALE | 18 | 2 | 8 | 10 | 16 | 8 | 82 | 18 | 2 | 124 | 20 |
| Total | 47 | 9 | 24 | 26 | 44 | 26 | 210 | 38 | 8 | 330 | 46 |

There are four edges from valid to invalid, two in POOL and two in STALE. These are counts of distinct choices from reachable positions. No probability or bound on real transaction histories follows. The primary subset has 51 acceptances and 17 rejections.

## Reading the evidence

In the nodes, replay the comma-separated witness from that profile's start. A dash denotes the empty sequence, no entry or an empty set. A_p, A_d, B_1 and B_2 are the four stored bytes. Independently reconstruct order1 and order2 by matching only the retained legs by Message and serial. In due_X, due_H and stale the digits list order numbers. For example due_X=12 means one atom of each serial or the corresponding refunds, and due_H=2 means 3 HAC owed for order 2. Compare B's cash records to net payments to obtain stale.

Let c be the number of paid or done orders and x_i indicate short or done at i. Require A and B HAC balances of 9−3c and 3+3c. Serial 1024+i has x_i atoms at A and 2−x_i at B. Keep zero holdings absent, both registries intact and all unrelated positions and keys unchanged. Compare each bit of A.p and A.d to those independent payments and shipments, and each shipment bit at B to its serial. The stale column identifies all differences in B's cash bits.

In the edges, `staged` lists temporary bookings, including transfers refused before receipt. A hook suffix ~ means Bool(true) and all other synchronous returns are Nil. Writes appear chronologically even if restored. Registrations list every actual request. A slash separates a lost inner group from its alternatives. Use hook exits to locate earlier single-leg restorations inside a group. A bare side of the slash means no registrations there.

The `inner_wins` letters give the successful children before the minimum check, 0 for none, with bitmap 03 only for a successful pair. The provisional selection byte appears in `outer`. Read `D_reads` as owner followed by the two decimal status values in read order. The `drain` column lists entries reached, with ! at a late Bool(true) fault. The legs in `retained` survive if the enclosing block wins. Each primary next observation is an independent fresh transaction from the resulting position, a sibling after rejection.

## Resource and publication assumptions

For a single edge count n reached synchronous hooks, d reached Deferred entries, r SGETs and w SPUTs. Each synchronous hook reads one key plus one more for A65. Each auditor reads two. Count every write including equal values. Thus r=n+count(A65)+2d and w is the count of synchronous Nil returns. Local components are

    entry_C = 80(n+d)
    local_S = 8r + 64w
    AST     = 40 × ast_n
    X9      = 423 per successful X action

Each attempted child costs one AST attempt, including entry to S22. A single selection needs one or two and J needs three, four or five. An X with two inline addresses occupies 2+21+21+2+1=47 bytes. Its surcharge follows both successful hooks and survives group rollback. H, R and F carry no surcharge. AST and X9 are outside VM buckets. Of 120 local X surcharges, 82 are retained by accepting edges. Those include 22 refunds and eight F alternatives with no shipment. ATM-021 uses four AST attempts, five hooks, two auditors, ten reads and four writes. Entry C=560, S=336, AST=160 and X9=423. A direct R1 in ATM-015 instead has one attempt, two hooks, two auditors, seven reads, two writes and X9=0.

Add actual instruction, argument, result, query, memory and control charges before using any total. Include one MGET per write and one MPUT and defer per registration letter. Count cold loads once per distinct entered owner in each transaction at 32+ceil(encoded bytes/64) resource. Preserve same-transaction warmth and all spent work through restorations. Bind the actual encoded programs and verify compute 18009, resource 6100, storage 111911 and gross gas 111911 limits separately. The columns kept_S and kept_X9 assume publication of the edge alone. A later rejection of its block removes both.

Apply [BASE](../ACCEPTANCE.md) once per surviving transaction and one reward per published block. Precharge 55955500 zhu, refund the unused part and bill the ordinary fee separately. With t retained transactions, k blocks, f fallback zhu and U total retained gas, P ends with 10000000000−10000t−f−500U zhu. F holds f and M receives 800000000k+10000t zhu. Burn 500U zhu and no share of the fee. Convert to u238 at 100 per zhu. Record each surviving identity at its inclusion height. No discarded block contributes any identity, payment, reward, receipt, gas debit or statistic. The graph omits sponsor and miner balances, time, identities and fee totals. Its continuations assume sufficient external funding, fresh inputs and unchanged rules.

## Design review

The two audits protect different promises. Requiring parity at every transaction prevents an agreed advance. Allowing advances while checking only totals can authorize the wrong shipment. Checking the serial at B still depends on clearing its cash record when B returns money. Specify whether a failed pair should compensate a prior deposit, preserve it for a later attempt or decline the transaction. Here J can return money while the same customer's X would have completed delivery. State that choice explicitly.

For later validation bind the signed bytes, exact program editions, opening balances, status map and [HVM evidence](../hvm/evidence.tsv). Capture the first different booking or typed vote, the restored state at each retry, active registration scopes, callback order and exact meter. Independently check both serials, gross claims, every accepted transaction's agreement result and the final block boundary. Missing evidence or unapproved model assumptions preclude a normative verdict.

Local anchors include [HOOK](HOOK.md), [AST](AST.md), [GAS](GAS.md), [GAT](GAT.md), [ORD](ORD.md), `protocol/base/src/{action_runtime,types/transaction/signing,corestate/balances}.rs`, `protocol/protocol/src/actions/{transfer/execute,transfer/hac,transfer/asset,guard/payload}.rs`, `hvm/src/machine/{transaction,instance,entry/returns,runtime/deferred}.rs`, `hvm/src/{envfunc/siblings,native/control/defer,backend/services/volatile,backend/services/status,state/status/operations,gas/schedule}.rs` and `hvm/wire/src/rt/gas.rs`.
