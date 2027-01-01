# RXP · Did check-in use the renewed lease?

[RXP-001 and RXP-009](RXP.tsv) close with the same lease and archive records, an empty receipt slot, the same payer balance of 9997846000 zhu and the same miner credit. Both check-ins succeed. Only the first visitor checked in after renewal. The second renewed an already marked lease. Neither the archive nor the bill can settle the dispute.

The [338 attempted transactions](../hvm/rent-sequence.tsv) describe 168 independent histories. The [72 primary cases](RXP.tsv) sample 47 accepted and 25 rejected histories. These are ASSUMED, MODEL predictions under local declarations. The program layouts and parents are hypothetical. No deployment, admission, historical occurrence or execution is claimed.

## RXP-R01 · Renew, issue and check in

An operator promises one check-in **on the original lease, after its renewal, using the receipt issued by this booking**. A buys more time. B tries to replace the lease and issue a receipt together. If that proposal is refused, B issues only a receipt. C copies the receipt to the archive, consumes it and marks the active lease used. The agreement permits either order of renewal and issue before use. A replacement, even a renewed one, misses the promised generation. An older unused receipt misses the promised booking.

Fix chain 0 and H=900000. P is an ordinary main and sole signer with 100 HAC. M is a distinct empty ordinary miner. V is a separate contract. No instruction reads P or moves any business value. Each block starts with a valid reward. Each reached letter uses its own fresh fully checked type 3 transaction with address list [P,V], valid signatures and time, zero marks, ordinary fee 10000 zhu, m=57, B=6527 gas units and price 500 zhu per unit. Use [the meter assumptions](../review/METER9.md) without a BURN prefix. No other candidate work, callbacks, status, libraries, logs, upgrades or additional transfers.

Use all six permutations with JJ, JC, CJ and CC. At each gap J keeps the current height. C confirms the preceding block and adds one to height. In primary sequences `+` joins and `|` confirms. Ignore unused gaps after the first rejection. Confirm the last block on completion. A transaction boundary always clears code warmth and the gas and rebate counters.

### Opening records and state tokens

Use physical keys `cd || 00 || V || k`, with the 21-byte V and single-byte k in 01, 02, 03 order. The lease is 01, the receipt is 02 and the archive is 03. A physical record `h.l.r.v` gives charge height, live credit, recovery credit and U8 payload. A dash means absent. The parent lease is (H−age,2100,r,1). An old receipt, if present, is (H−age,2100,w,2). The archive is absent. The old receipt has exactly the payload of a new one.

| Profile | Age at H | r | w | B proposal vote | Steps | ACCEPT | MET | REJECT |
|---|---:|---:|---:|---|---:|---:|---:|---:|
| LAST | 99 | 0 | absent | true | 48 | 7 | 6 | 17 |
| GRACE | 99 | 2100 | absent | true | 50 | 10 | 8 | 14 |
| RESCUE | 199 | 2100 | absent | true | 46 | 6 | 6 | 18 |
| SWAP | 99 | 0 | absent | false | 52 | 12 | 0 | 12 |
| REOPEN | 100 | 0 | absent | false | 40 | 8 | 0 | 16 |
| PRIOR | 99 | 2100 | 0 | true | 52 | 12 | 2 | 12 |
| HOLD | 99 | 2100 | 2100 | true | 50 | 10 | 0 | 14 |
| Total | | | | | 338 | 65 | 22 | 103 |

Steps count attempts. The last three columns count histories. MET is a subset of ACCEPT here. In `before` and `after`, read `lease/receipt/archive~a.b.c`. The three facts after the tilde belong to the independent agreement record. They add no chain key or charge.

- A dash means the corresponding operation has yet to succeed. For a, O records renewal of the original and X renewal of the replacement. For b, O is receipt-only issue and X replacement with issue.
- In c, D means the prior receipt was consumed, O a current receipt on the original lease and X a current receipt on the replacement. Append 1 if A had already renewed the generation used at check-in, 0 otherwise. Freeze this fact at use. Later renewal cannot change it.
- Goal starts at MISS. It becomes MET exactly at O1. This measures completed performance. It stays MISS on an incomplete prefix. Ignore failed steps when determining these facts. On a rejected block restore the facts alongside the keys.

The physical part of a token stays constant across a height change until the next relevant touch. Never replace it with the projected balances. Trace record arguments to rent, load, del01, exists and edit show the settled record before the requested operation, with a dash for exhaustion or absence. A put shows the new record. A rejected step has identical before and after tokens even when its trace contains a paid write.

### Exact raw programs

Use one version 1 revision zero model with a matching edition. Use codeconf zero throughout. Each ordinary routine is local to V, external with function flag hex 80, one U8 input and U8 output (descriptor hex 2120). It ignores its argument under the working stack and returns the top U8 zero. List ordinary selectors in the order shown. The selector numbers are four-byte hex. There are no other routines except Construct.

| Selector | Body | Raw hex |
|---|---|---|
| 00000001 | P1 P1 SRENT P0 RET | 25259f24ee |
| 00000002 | P1 SDEL P1 P2 P1 SNEW P2 P2 P1 SNEW P0 RET | 259c2526259d2626259d24ee |
| 00000003 | P2 P2 P1 SNEW P0 RET | 2626259d24ee |
| 00000004 | P3 P2 SLOAD P1 SNEW P2 SDEL P1 P3 SEDIT P0 RET | 272699259d269c25279b24ee |

For a conditional setup at H−age, take Construct selector zero, zero function flags and empty Bytes input. Start with 2525259d. Append 25259e for r=2100. If 02 is present append 2626259d and, for w=2100, 26259e. Fill to 14 bytes with fe and append ef. This buys one period per present key and, where indicated, one recovery period with SRECV. The remaining instructions are NOP and END. Require independently funded, valid, confirmed setup and no intervening touch. All setup charges belong to the parent. The resulting modeled ContractSto has 25 fixed bytes, 7+15 for Construct and 4×13+5+12+6+12 for the four user records. Each user header includes 8 bytes before the two descriptor bytes, then 3 for code configuration and length. Total size is 134, so a cold load costs 32+⌈134/64⌉=35R.

Let F(i,v) denote kind 44 Main `P1 CALLEXT(1,i) POP v RET`, hex `251401` then the four selector bytes, 42, the vote byte, ee. The indexed external Edit call runs under V. Use 2a for true and 2b for false. A is F(1,false), B is AstSelect(1,1) over F(2,proposal vote) then F(3,false), C is F(4,false). A and C are direct. There are no other actions. Main interprets the vote after its base settles. True reverts that attempt. A storage fault prevents a vote.

## RXP-R02 · How long does a restored lease last?

All values here cost 21 credits per block. At a touch at height h, debit 21 times the elapsed heights from live credit, then any deficit from recovery, flooring each at zero. Charge once at a given height. Fetch writes back at h or clears an exhausted slot. No block-wide sweep occurs. One SRENT period adds 2100 live credits, including on a recovery-only record, and costs 21S. It preserves recovery. On exhaustion it fails 553 after local cleanup.

In LAST, GRACE and RESCUE, B first deletes 01 and creates both 01 and 02 as (h,2100,0,2). The proposal returns true. Restore both old records and the incoming rebate of zero. This includes the original charge height even if B found only recovery. Keep all gross charges and the loaded edition. The warm second attempt writes only 02, also (h,2100,0,2), and selects bitmap 02. That receipt can exist even while the original lease is inactive.

- Compare [RXP-007 and 008](RXP.tsv). B at H sees 21 live credits in LAST. An immediate A extends the original to 2121. With B confirmed first, A at H+1 sees zero, clears 01 and fails. The failed block leaves the physical 01 charged at 899901 and B's new receipt intact.
- In RXP-018, GRACE still has 2100 recovery credits at H+1. A adds 2100 live credits and C checks in on the original. In RXP-022, C instead reaches SEDIT before A and fails 559 after locally deleting the receipt.
- In RXP-030 and 031 the original has only 21 recovery credits at H. C after B fails at SEDIT with 559 at H or 553 at H+1. In the second case B is confirmed. Both attempts lose a paid archive and a local receipt rebate. The earlier block boundary determines whether there is still a receipt to spend.

## RXP-R03 · What did the rebate buy?

SDEL prices the settled lease or receipt at b=1024+⌊live/100⌋ if either credit remains, zero if exhausted or absent. An exhausted record is still physically removed. Each SNEW costs 1045S for the key and one period. The first B vote in SWAP and REOPEN is false. Select bitmap 01, keep both creations and the deletion rebate, and skip the second edge. This creates a new lease even when the old one had just been renewed.

In [RXP-032](RXP.tsv), A precedes B in SWAP. B deletes 2121 live credits, keeps b=1045 and costs 1361 net. In RXP-036, B goes first, deletes 21 and costs 1382 net. A then renews the replacement. C sees an active lease both times. The agreement misses for different reasons, recorded as X0 and X1. In RXP-044 the same first B on REOPEN clears an exhausted lease with zero rebate. Using the same keys and program costs 512000 zhu more than RXP-036.

C loads 02, puts its U8 value at fresh 03 for one period, deletes 02 and edits 01 to U8(3). The edit costs 84S and preserves remaining credits because the value width is unchanged. On a new receipt, same-height deletion returns 1045. One or two elapsed heights return 1044 from 2079 or 2058 live credits. A failed final edit loses that entire posting. On success the archived value alone cannot say how much time was left or which generation authorized it.

## RXP-R04 · A prior receipt can block issue or authorize the wrong use

The proposal must create both keys before it can vote. SNEW on occupied 02 faults 560 after settlement of that key. This loses the provisional replacement, old lease rebate and local write-back of 02. No fallback is possible. A spent or fully exhausted receipt frees the slot. On a later true vote, the first branch restores even an exhausted old physical record. The retry must settle it again.

| Order and gap | PRIOR | HOLD |
|---|---|---|
| A+B | Both lose the block on occupied 02 | Same |
| A then B at H+1 | B can issue and a later C can meet the promise | B finds 02 recoverable and fails 560 |
| A+C+B | C spends the old receipt. B leaves a fresh one | Same |
| A then C at H+1 | C loads Nil and SNEW at 03 faults 561 | SLOAD at 02 faults 559 before SNEW |

[RXP-049, 050, 052 and 054](RXP.tsv) give the first column. RXP-061, 062, 064 and 066 give the second. A recovery-only receipt can both block replacement and be unusable. The receipt consumed at H in RXP-052 returns only 1024. Its archived U8(2) is identical to that of the new, still unspent receipt. Compare the prior physical generation at the moment of the read.

## RXP-R05 · Which block keeps the bill?

Use C, R and S for compute, resource and storage gas, and J for charges outside those three buckets. All reached transactions pay one cold load. The normal Main costs 1+24+1+1+1+48=76C outside its callee. On a body fault it pays the first 25 and the 48C base, skipping the final three instructions. Each completed callee ends with 2C for P0 RET. There is no ordinary callee base. Each attempted B edge costs 40J. Each push, POP and RET costs 1C. CALLEXT costs 24C, SDEL 28C, SLOAD 32C and each SNEW, SRENT and SEDIT 64C. A completed call to selector 1 uses 66+2C, selector 2 uses 29+67+67+2C, selector 3 uses 67+2C and selector 4 uses 34+65+29+66+2C. Include each failed opcode's compute charge, excluding unearned storage. For C count 21S only on a value load.

| Reached result | C | R | S | J | Gross U | Retained b |
|---|---:|---:|---:|---:|---:|---:|
| A succeeds | 144 | 35 | 21 | 0 | 200 | 0 |
| A renewal 553 | 139 | 35 | 0 | 0 | 174 | 0 |
| B replacement | 241 | 35 | 2090 | 40 | 2406 | 0, 1024 or 1045 |
| B retry | 386 | 35 | 3135 | 80 | 3636 | 0 |
| B occupied 02, 560 | 236 | 35 | 1045 | 40 | 1356 | 0 |
| C succeeds | 272 | 35 | 1150 | 0 | 1457 | 1024, 1044 or 1045 |
| C load 559 | 107 | 35 | 0 | 0 | 142 | 0 |
| C archive 561 | 172 | 35 | 0 | 0 | 207 | 0 |
| C edit 553 or 559 | 267 | 35 | 1066 | 0 | 1368 | 0 |

Every gross bill fits 6527. The component maxima 386, 35 and 3135 fit 18009, 6100 and 111911. A successful transaction settles N=max(0,U−b). Reserve 3263500 zhu from P before entry and return 500(6527−N) before the ordinary fee. No business cash is needed after reserve, so delta and peak are zero. Each primary cost tuple lists U, b and N for an attempt. A dash for N means no settlement. Only the retained totals reach the chain.

Use [BASE](../ACCEPTANCE.md) once for each published effect. For t confirmed transactions in d blocks and n the sum of their N, P closes at 10000000000−10000t−500n zhu and M at 800000000d+10000t zhu. Publish the listed identities at their respective heights, ordinary fees paid and credited of 1000000t u238 each, no fee burn, and gas burn and corresponding protocol loss 50000n u238. Head is 899999+d. Leave unrelated business keys unchanged.

On rejection keep only transactions at strictly lower heights. Restore the opening of the failed block, including keys, agreement facts, fees, reserves, rebates, gas burns, IDs and reward. The step table tracks tentative transaction outcomes. The primary commit column tracks the actual prediction at the block boundary. In [RXP-005 and 006](RXP.tsv) the same attempted renewal succeeds and C later fails 561. P retains 100 HAC in the first and pays 110000 zhu in the second. In RXP-010 both B and C survive an unsuccessful A. Across the 168 histories, 78 retain zero transactions, 24 retain one, one retains two and 65 retain three. Of 235 local successes, 14 are lost to a later rejection. The remaining 221 cost a combined 282800 net gas units across independent histories.

For each primary row, join the first token in observe to the last attempted step. Read back through its profile, order and cuts. Trace t and f denote the classified votes, and b inside a trace is local. Record the three raw slots before any probe. The next column predicts independent SSTAT and SLOAD results at head+1 on a fresh projection of each key. This is a sibling at the failed height after rejection. Read `live+recovery=value` as remaining blocks and loaded U8, 559 as a load fault, and Nil as absence for both probes. These are separate observations of the retained state and add no candidate charge.

## Design review

Evidence of renewal needs to identify the lease generation and the point of use. Enforce those conditions before archiving if they form part of the product promise. A shared payload of 2 cannot distinguish a stale receipt. A mark of 3 on the lease cannot prove that renewal happened first. A useful comparison is RXP-002 against 003. Both finish at 900001 with identical physical records and meet the promise. Merely moving the block boundary changes C's rebate by one gas unit. Preserve issuance height, selected branch, original bytes, local credits and the final charge independently. The illustrative exports ignore caller authorization and would need additional checks for public use.

The storage derivation follows [STORE](STORE.md), `hvm/src/state/keys.rs`, `hvm/src/state/storage/{mod,read,write,renew,rent}.rs` and `hvm/src/backend/services/storage.rs`. Program and meter declarations include `hvm/wire/src/rt/{contract/record,func_argv,bytecode/mod,callsite/codec,gas,error}.rs`, `hvm/src/{action/deploy,contract/loader,contract/policy,gas/schedule,gas/settlement,machine/entry/mod,machine/entry/invoke,machine/entry/returns,machine/runtime/warm}.rs`, `protocol/base/src/execution/tx_view/gas.rs` and `protocol/protocol/src/exec/{standard,gas}.rs`. See [CAP](CAP.md) and [RDM](RDM.md) for charge ordering and rollback assumptions.
