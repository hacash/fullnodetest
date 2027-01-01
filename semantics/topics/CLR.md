# CLR · When is a delivery paid for?

In [CLR-033 and CLR-035](CLR.tsv), A pays 3 HAC, then B tries to deliver six atoms. At the agreed price B would be owed 6 more HAC. B refuses that much credit. Both candidates fail at the same Deferred check. With one block, nobody owes anything. With a confirmation between transactions, **B still owes A two atoms**. Trying to collect the last attempted receivable would even identify the wrong creditor.

The [80 primary cases](CLR.tsv) are drawn from [864 histories](../hvm/clearing.tsv). All are ASSUMED and MODEL. These predictions use two ordinary transfers between contracts, with separate authorization and receipt on each leg. There is no TEX ledger, escrow, price oracle or third-party delivery. See [MIX](MIX.md) for a different settlement mechanism and [SET](SET.md) for a deposit and release.

## CLR-R01 · Promise, parties and price

The agreement sells up to three lots. A owes B **3 HAC per lot**, B owes A **two atoms of serial 1025 per lot**. Partial fills are allowed. The advertised protection requires equal cumulative paid and delivered lots at **every published block**. Matching zero is a cancellation. A later cure can extinguish a claim but cannot undo a period of published exposure. Keep this promise separate from the program below, which grants credit, and from the consensus verdict. A receivable is a business obligation. It creates no new spendable asset or unilateral debit authority.

Start independently at height 900000 on chain 0 under the strict current mainnet assumptions. Use distinct ordinary sponsor P with 100 HAC, fallback recipient F and miner M with zero, and previously deployed version 1 contract addresses A and B. In (whole HAC, atoms), A has (9,0) and B (0,6). These are all six registered atoms, previously issued without burns. Other parties hold none. Before the parent, fund each contract from an independent ordinary account through an inert setup branch of the corresponding Payable. Neither branch runs here. The books start absent. No other assets, rights, fees or pending work participate.

Use unchanged local raw programs with matching prior deployments, no inheritance, libraries, intents, logs, rents or rebates. Keep valid timestamps, fresh identities and enough instruction, status, activation and meter capacity. Bind the two credit limits as program constants per history. Type 3, single-address main P, exact signer set {P}, gas_max=99 and fee 10000 zhu apply throughout. Only signing addresses enter the outer signer set. Both contract debits still require Permit.

| Leg | Direct AST action, endpoints inline | Hook sequence after booking both balances |
|---|---|---|
| Hn | Kind 14, A→B 3n HAC | A55 PermitHAC then B65 PayableHAC |
| Xn | Kind 19, B→A 2n atoms | B58 PermitAsset then A68 PayableAsset |
| F | Kind 1, P→F one zhu | Neither party is a contract |

Use h and x independently in 1,2,3 as the requested **lot counts** for H and X. Require the other contract as Address, then Bytes f80103, f80106 or f80109 for H, or U64(1025) and U64(2), U64(4) or U64(6) for X. Thus H2 alone leaves A(3,0) B(6,6) already at A55. X1 next leaves A(3,2) B(6,4) already at B58. These are tentative positions. Preserve the actual booking before each hook independently of status writes.

Order HX or XH supplies legs L1 and L2. Sij is AstSelect with success bounds i and j. Each transaction starts with one top-level kind 1025 Message before the selection. No Main or host payment instruction is used.

| Layout | Sequence | First time the two legs can be compared by Deferred |
|---|---|---|
| JOIN | `S11[S22[L1,L2],F]` | After the pair wins |
| SAME | `S11[L1,F] / S11[L2,F]` | First audit sees only L1. T2 runs in the same block |
| CUT | `S11[L1,F] // S11[L2,F]` | First audit sees only L1. Confirm T1 before attempting T2 at 900001 |

## CLR-R02 · What each contract remembers

Each entered hook verifies the typed parameters and TxMainAddr=P, then fetches TxMessageSingle with Nil input. One-byte ASCII status keys h and x track cumulative lots on **each** contract. Read the key for this leg once by SGET, taking absence as zero. Add n for this transfer, require the result at most three and SPUT it as U8. These checks pass throughout this domain. A Permit may therefore have updated its own book before Payable updates the other.

Next MGET local memory key m. On a miss MPUT U8(1), then register defer(Nil) once under this contract and the explicit empty slot. A hit skips both. Apply the vote in R03 only after this work. For a normal HX pair the first two hooks register AB. B58 and A68 see their respective markers. Reversing the pair registers BA. A fresh transaction starts with no memory marker, registration, uniqueness entry, global or warm edition, even after a successful T1 in that block.

After selection, run the surviving Deferred entries in reverse registration order, with Nil arguments. Each SGETs h then x from its own book. For those observed cumulative counts p and q, treating missing keys as zero, compute

    a = max(p−q, 0)     lots still owed to A in atoms
    b = max(q−p, 0)     lots still owed to B in HAC

Compare before subtracting in U8. A uses own=a, peer=b. B uses own=b, peer=a. Each GGETs the same transaction global g. On a miss GPUT U8(1+own) and use prior=0. On a hit require the U8 value to equal 1+peer and use that value as prior. The first auditor thus reports whether it had a claim, including an explicit 1 when it had none. The second checks that report against its **own** two counters. Both SPUT U8 w=10×own+prior before testing the limit. One-byte m and g are volatile. Only h,x,w are durable.

For CLR-019, HX with (h,x)=(2,1), B writes w=0 and g=1. A reads 1 and writes 11. In CLR-020, the separate H2 first gives B0>A21. X1 then registers BA in a new transaction. A sees g absent, records 10 and reports 2. B records 2. Both runs leave identical balances and an identical two-atom obligation. The final ordered pair of receipts differs, (11,0) versus (10,2). The tens digit is the claim. A low digit is evidence of an earlier audit, never a second claim.

## CLR-R03 · A refusal with time to choose again

Both transactions, if present, carry the same two Message bytes. Byte one targets L2, hex 0e for H or 13 for X. Byte two is 00 for ok, 01 for permit, 02 for payable or 03 for number. Only the targeted leg changes its exit. The first leg always finishes its synchronous hooks. A first settlement can prevent reaching the second leg entirely.

| Vote | First changed return on L2 | Consequence |
|---|---|---|
| ok | None, Nil from both sides | Proceed to the queued work |
| permit | Bool(true) from sender | Skip receiver and restore L2 |
| payable | Bool(true) from receiver | Restore L2 after both writes |
| number | U8(1) from receiver | Fault before fallback or this transaction's drain |

In JOIN a recoverable refusal leaves S22 with only one success. Its missed minimum also restores L1. Erase both movements, both books' provisional writes, memory, registrations, seen keys and provisional transfer events. The outer selection pays F. In SAME or CUT only T2's attempted leg is lost. F still receives one zhu, T1 keeps its settlement, and no callback from T2 remains. The zhu comes from P and never reduces either receivable. Reverted work retains spent gas and same-transaction load warmth.

In CLR-043 and CLR-044 the first different entry exit is B58. Only CLR-044 calls A68. In CLR-045 that receiver returns a number instead, losing F too. In CLR-052 the first X already passed both hooks before H was refused. Its asset surcharge remains in the bill even though all six atoms end up back with B.

## CLR-R04 · Which side can refuse credit?

Each contract grants its counterparty a line of one or two lots. A_limit caps a, B_limit caps b. Each Deferred returns Nil within its own line and Bool(true) above it. A false peer report would fault independently before w, but both books agree whenever both audits run here. A refusal after w faults the transaction, ends the drain and cannot select F. Record the failed write as attempted and any unentered audit as absent.

- In JOIN both lines apply to the final difference. For H1X3 with limits (1,1), registration AB leads to B first. B writes 20 and faults, leaving A unentered. With limits (1,2) B reports 3 and A records 3. B is owed 6 HAC. See CLR-031–032.
- In a separate T1 the sender has extended the **entire** first leg on credit. Its receiver audits zero first. The sender must tolerate the gross number of lots before T2 can run. A three-lot debit therefore fails even when a planned three-lot offset would eliminate the debt. Compare CLR-013–018. CLR-075–076 prevent the planned Permit refusal too.
- In a separate T2 that wins its selection, recompute from both durable counters. A partial offset can leave the first creditor, remove the claim or change which party is owed. Only the new creditor can breach its line. An earlier valid creditor cannot become more exposed through an opposite payment.

## CLR-R05 · Which block still owns the payments?

Judge the last attempted block. On acceptance retain all attempted transactions and one reward per block. On failure discard the entire failed block, including earlier successful transactions there, all attempted keys and receipts, identities, fees, gas debits, counters and rewards. Only CUT with T1 completed and T2 failed retains T1. Stop on the first fault. A planned cut after a failed T1 creates no head.

| History | First decisive point | Published result |
|---|---|---|
| CLR-033, SAME | B writes 21 on T2 and exceeds one | Parent only, both books absent |
| CLR-035, CUT | Same B refusal | T1 remains with A(6,0) B(3,6), w=(11,0). B owes A two atoms |
| CLR-036, CUT | B allows two | Both publish. A(6,6) B(3,0), w=(0,21). A owes B 6 HAC |
| CLR-049, CUT | T2 B58 returns true | T1 remains, T2 pays F, two identities |
| CLR-051, CUT | T2 A68 returns U8(1) | T1 remains alone, no F, one identity |

Reconstruct the surviving lots p,q from transfers before inspecting the keys. Require A(9−3p,2q), B(3p,6−2q), p and q in both books with absent keys for unmoved legs, and the actual last pair of w writes. No surviving leg means all three keys absent. Zero w is present when written. A and B conserve exactly 9 HAC and six atoms. Remove a zero atom slot, preserve the registry and leave every other business key unchanged. Matched lots equal min(p,q). B owes A 2a atoms and A owes B 3b HAC. These are gross obligations in their own units. Check each direction even if the total value balances.

## CLR-R06 · Recovery from the surviving books

Use an independent next-block probe from the last published state, a sibling of any rejected candidate. First read both books and both positions. Supply fresh authority, identity, budget and a normal vote. For a>0 try Xa alone, otherwise for b>0 try Hb alone, each in S11 with F. Supply the corresponding target byte and 00. These amounts fit because the lagging count rises to max(p,q)≤3. Both new audits accept with zero exposure. A repair by X writes (A.w,B.w)=(0,1), one by H writes (1,0). No F is paid. A cure requires the debtor's successful Permit and the creditor's Payable just like any other transfer.

If p=q<3, HX1 denotes a fresh JOIN of H1 then X1 with Message 1300. Both counters rise by one and w becomes (1,0). At p=q=3 simply inspect exhausted A cash and B atoms, the zero-slot deletion and the actual receipt order. All probes leave the original evidence untouched. For any probe ending at z matched lots, require A(9−3z,2z) B(3z,6−2z). A successful probe transaction gets its own charges outside the matrix totals.

## Reading the evidence and costs

The seven [matrix](../hvm/clearing.tsv) inputs following id are `order`, `layout`, `h`, `x`, `A_limit`, `B_limit` and `vote`. Axis order follows the declarations above with vote fastest. In computed columns a slash separates attempted transactions and `>` orders events. A dash means absent or unreached. `staged` includes transfers before authorization, `registered` includes discarded requests and `selection` is local. A paired success shows inner 03 and outer 01. A fallback shows 02. A numeric fault leaves no completed selection for that transaction. Hook suffix t means Bool(true), ! means the numeric fault. On a D write ! means the subsequent late Bool(true) fault. `first_stop` includes caught refusals.

`D_books` lists the h,x inputs shared by reached auditors. `D_writes` gives w in actual execution order. In the primary cases k is the shared h,x pair and w is always in A,B order. `retained` lists the surviving winning legs or F per transaction. `published_gap` records A or B and the number of lots owed to that party **per published block**, or 0 for parity. `promise` distinguishes no head (unpublished), cancellation (empty), parity throughout a nonempty trade (even), later parity after exposure (cured) and a remaining debt (open). Only even and empty meet the advertised protection on a published history.

Apply [BASE](../ACCEPTANCE.md) once per retained transaction and one reward per retained block. For t transactions, k blocks, retained gas sum U and fallback f zhu, P ends with 10000000000−10000t−500U−f zhu, F with f, M with 800000000k+10000t. Each transaction precharges 55955500 zhu and refunds the unused part before the fee. No fee burn or rebate. The gas burn is 500U zhu. Convert to u238 at 100 per zhu. Credit identities at 900000 except CUT T2 at 900001. On rejection bill only any previously confirmed T1.

For each attempted transaction let n count synchronous hooks (`sync_count`), u registrations (`defer_count`), d reached Deferred entries (`D_count`), j=1 if d>0 else 0, and r the number of SGET hits. Each hook reads the counter for a previously untouched leg in this matrix. Thus r counts the present h,x keys across reached auditors. The two counters can both hit in T2. For a probe also count any prior counter hit in a hook.

    partial_C = 337n + 26u + 341d + 10j
    partial_R = 3n + (n−u) + 30u + 34j + (d−j)
    S         = 64(n+d) + 8r

Each hook includes 80 entry, 28 TxMainAddr, 32 TxMessageSingle, 64 SGET, 128 SPUT and 5 MGET compute. The two query results add 2+1 resource. MPUT and defer cost 10+16 compute and 22+8 resource. Each D includes 80 entry, two SGET, one SPUT and 5 GGET. The first adds 10 compute and 34 resource on GPUT. Each MGET or GGET hit copies one byte. Charge each cold contract 32+ceil(encoded size/64) resource once per transaction, using the distinct registered owners here. Add remaining actual instructions, argument and branch costs, copies and returns before pricing actual use. Verify the 18009 compute, 6100 resource, 111911 storage and 111911 gross limits separately.

AST charges 40 per attempted edge, three in JOIN or one per separate selection, plus one if F is attempted. X uses 2+21+21+2+1=47 bytes. Charge X9=423 after both X hooks succeed, including a later lost X. Neither H nor F has a surcharge. AST and X9 are outside the VM buckets. In CLR-043 the lost X incurs zero. In CLR-052 the earlier accepted X adds 423. `kept_S` and `kept_X9` sum the charged components across retained transactions, including their discarded branches. The primary cost vectors are local, with “Bill” selecting the retained prefix. No local subtotal substitutes for total gas.

## Independent partition

The product has 2 orders × 3 layouts × 3 cash quantities × 3 delivery quantities × 2 A limits × 2 B limits × 4 votes. Each layout has 2×9×4×4=288 coordinates.

For JOIN the two soft votes contribute 144 cancellations and the number vote 72 faults. Of 72 normal pairs, 24 are equal, 32 differ by one and 16 differ by two. Exactly eight of the last group exceed the creditor's line. Four fail in the first audit and four in the second.

For each split layout, three of the six combinations of first quantity and sender line survive T1, namely (1,1), (1,2), (2,2). Thus 144 stop before L2. Of the other 144, 72 pay F and 36 fault on the number. Among 36 normal completions attempted, only first quantity one, second three and second sender line one can fail. Two orders and two first lines give four such failures. The equal pairs number 2 orders × 3 admissible first choices × 2 other lines = 12. Twenty more accept with a difference. CUT retains the first claim on all 40 T2 failures.

| Layout | ACCEPT | REJECT | Unpublished | Empty | Even | Cured | Open |
|---|---:|---:|---:|---:|---:|---:|---:|
| JOIN | 208 | 80 | 80 | 144 | 24 | 0 | 40 |
| SAME | 104 | 184 | 184 | 0 | 12 | 0 | 92 |
| CUT | 104 | 184 | 144 | 0 | 0 | 12 | 132 |
| Total | 416 | 448 | 408 | 144 | 36 | 12 | 264 |
| Primary subset | 56 | 24 | 20 | 6 | 10 | 4 | 40 |

Of 416 accepted histories, 224 end with debt and 12 more had an earlier published imbalance. Among 448 rejections, 40 leave a debt from a confirmed block. Swapping the roles, leg order, quantities and lines exchanges the two claim directions. Each has 132 open histories.

## Design review

The two local credit checks can agree while the advertised exchange protection fails. CLR-003 and CLR-002 deliver the same final fill and receipts. Only the former publishes an interim claim. CLR-061 and CLR-063 show why checking the same limit at each transaction also changes admission. For delivery against payment, require equality at a boundary covering both transfers. If interim credit is intended, specify which party takes the exposure, its cap, when a claim becomes visible and who must authorize a cure.

For a later verdict bind the parent, editions, signed bytes and complete meter independently. Require the first divergent booking, hook result, restored branch, queue, shared marker, reads, typed writes and drain boundary. Compare identities, fees, optional events when enabled, both assets, claims at every head and a separate probe. A matching last balance cannot establish a skipped callback, a restored key or the historical absence of credit. Apply [acceptance](../ACCEPTANCE.md) and [HVM evidence](../hvm/evidence.tsv). Missing evidence or unapproved assumptions block a normative pass.

Local anchors include [HOOK](HOOK.md), [CBK](CBK.md), [GAT](GAT.md), [CLM](CLM.md), [AST](AST.md), [GAS](GAS.md), `protocol/base/src/{action_runtime,corestate/balances,types/transaction/signing}.rs`, `protocol/protocol/src/actions/transfer/{hac,asset,execute}.rs`, `hvm/src/machine/{transaction,hooks/mod,runtime/deferred,instance,entry/returns}.rs`, `hvm/src/{backend/services/volatile,backend/services/status,native/control/defer,envfunc/siblings,gas/schedule}.rs` and `hvm/wire/src/rt/gas.rs`.
