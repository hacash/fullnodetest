# RID · Whose ticket did the vendor approve?

In [RID-008 and RID-042](RID.tsv) two buyers pay the same vendor 2 HAC each. The vendor's four status entries match byte for byte. In 008 the vendor checks both orders. In 042 the vendor takes the first stamp as approval of the second order. The second buyer would have cleared the new floor, but never received the promised check.

[83 histories](RID.tsv) use [108 local transitions](../hvm/ticket-reuse.tsv) across nine profiles. Every profile has two signed transactions in order against the **same** receiver and edition. Execution stops at the first failure. These ASSUMED MODEL predictions follow the agreement and local declarations. They require independent rule approval and fixture binding.

## The two orders

Buyer I ordered ticket a. Buyer N ordered ticket b. Each order promises payment of exactly 2 HAC by that buyer to vendor V and an individual approval. For an order to qualify, V must compare sponsor P's live balance against the applicable audit floor in that order's Deferred, pass the comparison and write one in the buyer's assigned vote slot. That approval must still belong to the order at publication. Both orders must qualify for **MET**. Every other history is **MISS**.

The assigned slots come from the agreement. A signed request can supply the wrong slot. A later write to the same slot replaces the first order's evidence even if the value stays one. A receipt for 2, a copied approval, a retained zero or the ability to pass a hypothetical audit cannot earn the right. Both buyers also authorize a 3 HAC retail alternative. It misses the price promise. These tickets confer no independently transferable protocol asset.

The promised audit floor is message 2 for the first payment and after retail. Following a 2 HAC sale use message 4 for the second payment, even after a recorded dissent. A shortcut in Payable may still lead to a fresh check at the right floor. A shortcut in Deferred can skip that check entirely. The keyed programs below share one vote slot. Their ordinary live test uses message 2 even after a zero in that slot. Neither can fulfill both orders.

## Parent and signatures

Use strict chain 0, parent 899999, candidate H=900000 and, for a cut, H+1. Supply valid ancestors, fresh distinct transaction IDs and times, signatures, space and unrelated prerequisites. Each candidate starts with the ordinary reward to M. I, N, P, M and probe recipient O are distinct ordinary signing addresses. I and N hold 5 HAC each, M and O zero. V is a distinct, previously deployed version 1 contract with zero HAC, revision zero, empty status, two local abstract functions, no parents, libraries, user functions, calc functions or other business state. Bind the appropriate edition separately for each profile.

In each type 3 transaction use P as sole inline main address, fee 10000 zhu (`f40101`), zero marks and exactly two signatures. P signs the fee-inclusive hash. The buyer signs the transaction ID for both alternatives. Re-sign changed bodies. There is no explicit signer action, unrelated payment, ACTION instruction, extra9, rebate, height query or miner query. P funds only fees and gas. One HAC is 100000000 zhu.

| Gas byte m | Budget B | Reserve E in zhu |
|---:|---:|---:|
| 57 | 6527 | 3263500 |
| 58 | 6984 | 3492000 |
| 99 | 111911 | 55955500 |

For each transaction independently take **y = opening P − E** in 0 through 10000000000 zhu inclusive. Every 0603 read in that transaction sees this y, including zero. Gas work and the buyer's payment leave it unchanged during the checks. Negative y stops at reserve before entry. The first order carries no numerical y into V. Each local transition applies at either height and any listed byte with the proper parent. Primary cases use m=57 twice and no intervening credit.

## Wire and editions

For buyer X the actions in order are **slot, lower, K, ordinary audit floor, ceiling, repeat audit floor**. The five messages carry indices 0, 1, 2, 3 and 4. Use `04 01 01 61` for a, `04 01 01 62` for b and `04 01 08` followed by the unsigned eight-byte big-endian amount for each limit. The guards following K already contribute to the original top-level message list when Payable runs.

K is AstSelect(1,1) with bytes `00 19 01 01 02` then T2 and T3. Each Tn is the direct kind 14 transfer `00 0e [X] [V] f8 01 [n]`. Brackets denote raw 21-byte addresses and a single byte 02 or 03 respectively. K occupies 99 bytes. The five messages add 48. With the 230-byte signed framing including the fee and both signatures, billing size is 377. The 500 zhu per unit floor binds.

| Buyer and terms | Slot | Index 1 | Index 2 | Index 3 | Index 4 |
|---|---|---:|---:|---:|---:|
| I in every profile | a | 1000000 | 4000000 | 8000000 | 6000000 |
| N standard | per profile | 2000000 | 3000000 | 9000000 | 6000000 |
| N narrow | b | 2000000 | 3000000 | 6000001 | 6000000 |
| N advisory | b | 2000000 | 3000000 | 9000000 | 2500000 |

| Profile | N slot | N terms | Y | D | Return on zero | Edition bytes |
|---|---|---|---|---|---|---:|
| FRESH | b | standard | W | G | true | 240 |
| CLASH | a | standard | W | G | true | 240 |
| HOLD | a | standard | H | G | true | 248 |
| RELAY | b | narrow | L | G | true | 254 |
| GHOST | b | standard | W | S | true | 204 |
| ADVISE | b | advisory | W | G | false | 240 |
| ECHO | a | standard | W | E | false | 202 |
| VETO | a | standard | W | V | true | 202 |
| PIN | b | narrow | W | G | true | 240 |

### PayableHAC Y

Enter selector 65 decimal with tuple (Address X, Bytes amount) after booking the transfer. Take the amount at index 1 and write it to status key 01, called r. Register defer(Nil) under V and the explicit empty slot. A retail amount jumps directly to false. For 2 HAC run the optional gate before the window. H refuses if the requested vote key already exists. L accepts immediately if the old stamp s at key 02 is the amount for 2 HAC. W has no gate. Otherwise refuse below the lower limit or at and above the ceiling.

Concatenate the raw fragments in order. Configuration and marks are zero. The byte b in the prefix is 42 for W, 4a for H or 50 for L, all hex. In any fragment `B` expands to `22 16 [P] 01 06 03`, with the fixed 21 raw bytes of the sponsor and Fold64 serial 1. All relative offsets start at the end of the instruction.

| Fragment | Bytes | Hex |
|---|---:|---|
| Prefix | 18 | `25 62 40 25 46 96 28 09 01 42 22 03 f8 01 03 a2 e4 [b]` |
| Gate W | 0 | empty |
| Gate H | 8 | `24 06 21 97 38 a8 e4 44` |
| Gate L | 14 | `26 97 40 38 e4 08 22 03 f8 01 02 a2 e4 42` |
| Lower | 33 | `B 25 06 21 33 a4 e4 23` |
| Ceiling | 33 | `B 27 06 21 33 a7 e4 02` |
| Returns | 4 | `2b ee 2a ee` |

The prefix executes P1 ITEMGET DUP P1 SWAP SPUT PNIL NTCTL(defer) POP PBUF EQ BRS. The numbered limits use BalanceFungible returning U64, then an index push, TxMessage (0621) returning Bytes, CU64 and unsigned LT or GE. In H the call at index 0 supplies the Bytes key directly to SGET. TNIL and NOT test presence. In L, DUP TNIL BRS skips the eight-byte comparison on a miss. An extra Nil below the working operands is unused. Comparing Nil directly with Bytes would fault.

A true Y result reverts the child. Restore the payment, r, registration and seen membership. Keep the charge and warm edition. T3 can now overwrite the restored receipt and register under the same empty slot. False completes the child. K stops after one win, returning bitmap 01 or 02. Finish the remaining messages before draining the one callback. A new transaction starts with a fresh meter, machine cache, registry and snapshots, while V's status carries forward.

### Deferred D

Enter selector 50 decimal with Nil. Fetch the **old** stamp in G or S, or the **old** vote at the requested slot in E or V. Keep that operand below the current price from SGET r. Duplicate the price, write the copy to s and compare the other to retail. If retail, return false with no vote write. An old vote can remain visible through a later retail purchase.

On a discount use DUP TNIL BRS to skip the old-value comparison on a miss. On a hit compare the old Bytes stamp with `f80102` or the old U8 vote with U8(1). A match selects the repeat floor in G, jumps to a one in S and E, or jumps to a zero in V. Other discounts compare y with the ordinary floor. Each reached floor uses a fresh B. Write U8(0) on a failed comparison and U8(1) otherwise. Return false on a one. Return the profile's specified Bool on zero. True faults at D.status after RET and base settlement. K has closed, so no fallback is available.

Choose exactly one old lookup, one price fragment, one gate, one comparison section and the common endings in order. The bracketed operands take the hex values in the assembly table. The ordinary floor uses P2. The repeat floor uses PU8 04. The `e1 22` jump after a passed ordinary floor skips the entire repeat comparison.

| Fragment | Bytes | Hex |
|---|---:|---|
| Stamp lookup | 2 | `26 97` |
| Vote lookup | 4 | `24 06 21 97` |
| Price and stamp | 14 | `25 97 40 26 46 96 22 03 f8 01 03 a2 e4 [retail]` |
| Stamp gate | 12 | `40 38 e4 08 22 03 f8 01 02 a2 e4 [match]` |
| Vote gate | 8 | `40 38 e4 04 25 a2 e4 [match]` |
| Both floors | 69 | `B 26 06 21 33 a4 e4 2b e1 22 B 20 04 06 21 33 a4 e4 07` |
| Ordinary floor only | 33 | `B 26 06 21 33 a4 e4 07` |
| One | 7 | `24 06 21 25 96 2b ee` |
| Zero | 7 | `24 06 21 24 96 [zero] ee` |
| Retail | 2 | `2b ee` |

| D | Lookup and gate | retail | match | Floors | Zero byte | Code bytes |
|---|---|---|---|---|---|---:|
| G | stamp | 5f | 23 | both | 2b for ADVISE, 2a otherwise | 113 |
| S | stamp | 3b | 21 | ordinary | 2a | 77 |
| E | vote | 37 | 21 | ordinary | 2b | 75 |
| V | vote | 37 | 28 | ordinary | 2a | 75 |

The old price is a three-byte Bytes value. A one-byte vote is U8. A miss returns Nil, distinct from a stored U8(0). The miss skips the comparison and leaves Nil below later operands. RET takes only the top Bool.

## State, trace and publication

In the transition table, start at ROOT with I5N5V0.rn.sn.an.bn. I, N and V give whole HAC. The suffix n means absence. Read price and stamp digits 2 and 3 as Bytes f80102 and f80103. The last two positions give the U8 votes at hex keys 61 and 62.

On acceptance append one letter to the history, omitting ROOT. The first letter always describes I, the second N. Apply these rules in order to recover every token, including states with identical physical records. The effect column prefixes the letter with buyer and payment. A zero payment there means local rejection.

| Letter | Paid to V | New r and s | Vote at requested key | Evidence |
|---|---:|---|---|---|
| A | 2 | 2 | 1 | Reached live D comparison passed |
| F | 2 | 2 | 0 | Reached live D comparison failed, advisory return |
| C | 2 | 2 | 1 | Older stamp or vote supplied approval |
| R | 3 | 3 | unchanged | Retail bypassed audit |

Subtract the payment from its buyer and preserve the other vote. A describes the comparison the program actually made. Check its index and write destination separately. Only AA under FRESH, RELAY, ADVISE or PIN fulfills both orders. ROOT, one-letter prefixes, all other combinations and every CLASH history miss. On rejection restore the entire before state, including its history and goal. The table gives local results before considering a surrounding block.

In reads, Y2.a2 and Y3.a3 are tuple amounts. After an index 0 request, a or b followed by a value denotes that vote key. D.write.i0 identifies the key fetched for a write. D.s is the **previous** stamp read, D.r the current receipt. In trace, D.s is the **new** write, q is registration including membership, T and F after Y or D are true and false returns, and undo restores the T2 mark. The path omits guards with no branch. Track the price overwrites even where the bytes agree.

In the primary table, slash means both orders at H (cuts=J). Double slash means I at H and N at H+1 (cuts=C). There is no N attempt after first failure. For a rejected second order, J loses both and C retains only I. A failed reserve consumes zero VM units but also discards the candidate's provisional identity and accounting. A failed D loses every effect of the candidate including the last zero write. No rejected candidate leaves a reward, fee, gas burn, refund, ID, event, transfer or status change. Keep an already confirmed prefix and its charges. Compare the confirmed head, IDs and retained agreement in commit.

### RID-R01 · FRESH

The previous price changes the applicable audit. In RID-006 and 007 the second y is 5999999. The ordinary floor would pass. Old s2 sends D to index 4, which fails. Only 007 retains the first purchase. In 008 one extra zhu clears the second audit. In 010 I paid retail, so N uses index 2.

### RID-R02 · CLASH

RID-016 uses the same opening and vectors as 008. N supplies a instead of b. The second one replaces the first one with identical bytes. Both payments and both live checks survive. The vendor has no independently retained approval under b. In 015 the attempted replacement was a zero. Rejection leaves the confirmed one in a.

### RID-R03 · HOLD

In 024 the second Y sees the first vote before consulting P. It reverses the provisional 2 HAC transfer, receipt and registration. The winning 3 HAC transfer overwrites r. D reads s2, stamps 3 and leaves a1. That one belongs to I. In 026 I paid retail and a was empty when N arrived.

### RID-R04 · RELAY

Old s2 skips both Y limits. In 035 N has y=6000001, exactly the signed ceiling. D still makes a fresh comparison against 6000000 and both orders qualify. In 033 the same shortcut reaches a failed audit. The first stamp alone cannot settle the sale.

### RID-R05 · GHOST

In 040 and 041 N lands on opposite sides of 6000000. Both take TICKY-0049, which jumps directly from a matching old stamp to a write of one in b. Neither reaches 0603 in D. Even a matching balance at the planned audit time leaves the fresh check unperformed.

### RID-R06 · ADVISE

In 050 and 051 I paid 2 despite a zero in a. D follows the stamped price and uses the repeat floor of 2500000. One more zhu changes b0 to b1. In 052 and 053 one extra opening zhu lets I pass the ordinary floor, reaching an extra JMPS. The sponsor closes **499 zhu lower** and both approvals finally stand.

### RID-R07 · ECHO

RID-061 and 062 both end at I3N3V4.r2.s2.a1.bn. In 061 the first vote was zero. N passed the program's ordinary comparison and overwrote it, despite the agreement calling for the repeat floor. In 062 the first vote was one. N copied the vote and skipped the comparison. FA and AC preserve the difference.

### RID-R08 · VETO

In 070 and 071 the second D reads a1, writes a0 and returns true. The callback has already replaced the stamp. Neither the replacement nor zero survives. Only 071 preserves the earlier receipt. Compare HOLD, where the same occupied slot can cause retail.

### RID-R09 · PIN

N must have y below 6000001 at Y and at least 6000000 at D following a first approval. With equal bytes, the only qualifying y1 is 6723000. Scanning 077, 079 and 081 at successive opening zhu gives rejection, fulfillment and a retained retail purchase. Compare 082 with 035 for identical opening cash and different uses of the old stamp.

## Derive the bill

C, R and S are compute, resource and storage gas. J is the separate 40 units for each attempted selection child. Store D then Y. Edition framing adds 39 bytes to the two code lengths, comprising 10 metadata bytes, seven count bytes, eight extension bytes and seven per abstract function. Every edition is in 193 through 256 bytes. Pay 32 + ceil(size/64) = 36R once per transaction, even on a reverted first attempt.

| Reached work | C | R | S |
|---|---:|---:|---:|
| Each Y or D entry base | 80 | 0 | 0 |
| Y prefix | 156 | 15 | 128 |
| Y H gate | 102 | 2 | 8 on hit |
| Y L gate miss / hit | 69 / 74 | 0 / 3 | 0 / 24 |
| Each completed balance and limit comparison, including branch | 71 | 6 | 0 |
| Y return pair or D retail return | 2 | 0 | 0 |
| D old stamp lookup | 65 | 0 | 24 on hit |
| D old vote lookup | 97 | 2 | 8 on hit |
| D price and stamp | 201 | 5 | 152 |
| D gate miss | 4 | 0 | 0 |
| D gate stamp hit / vote hit | 9 | 3 / 2 | 0 |
| G ordinary success jump | 1 | 0 | 0 |
| D one or zero, including return | 164 | 2 | 64 |

A PBUF of the balance request costs 1C 1R. ACTVIEW adds 32C, ceil(22/12) R on the request and 1R on the reply. An index push and 0621 cost 33C 2R, including one R each for request and response. CU64, the ordered comparison and BRS add 5C. SGET costs 64C and 8S per returned byte. SPUT costs 128C and 32S per key and value byte, including unchanged writes. Copying Nil costs no R. Each reached DUP of a price or vote costs one R, each SWAP two, each equality one. Y adds 2R for ITEMGET and 8R for defer. The D ending consists of index 0 lookup, the vote push, SPUT and the two return instructions.

For TICKY-0003, C = 160 + 156 + 142 + 2 + 65 + 201 + 4 + 71 + 1 + 164 = 966. R = 36 + 15 + 12 + 5 + 6 + 2 = 76. S = 128 + 152 + 64 = 344, J = 40. TICKY-0007 adds 24S for the old stamp, 5C and 3R for the comparison and saves 1C on the jump. The adjacent rejection TICKY-0006 costs exactly as much locally.

Let U=C+R+S+J. Maxima are 1073C, 86R, 456S, 80J and 1665U. All fit the cumulative VM caps 18009, 6100, 111911 and the smallest transaction budget. The smallest refund is 2431000 zhu. Refund E−500U before the fee. P's business delta is always zero. With equal bytes y2=y1−500U1−10000 after first success. For 008, x=9986500 and the first bill is 723000. This leaves y2=6000000. The second bill is 738500 and final P=8525000.

Apply [BASE](../ACCEPTANCE.md) only to retained transactions. Credit each surviving ID at its inclusion height and M with 800000000 zhu per retained block plus 10000 per retained transaction. Multiply the retained zhu fees and burn by 100 for paid and credited fees, gas burn and corresponding protocol loss in u238. Legacy burn is zero. Require P + M + burn = x + issuance, and I + N + V = 10 HAC. Other business keys remain unchanged.

## Coverage and evidence

For each profile start with the first window and its ordinary floor. Each has four first bands. Seven profiles can retain A or R and two can also retain F. For each of those 20 prefixes split the full second domain only where a reached comparison changes result. HOLD after A has no limit. RELAY after A has only the repeat floor. GHOST, ECHO and VETO after A use both Y limits but no audit floor. All other second inputs use the two Y limits and one interior floor. This gives 36 first and 72 second bands. A repeat floor above a skipped ceiling creates no additional boundary.

| Scope | Accepted MET | Accepted MISS | Rejected MISS |
|---|---:|---:|---:|
| First local bands | 0 | 29 | 7 |
| Second local bands | 4 | 56 | 12 |
| First profile and y pairs | 0 | 89979000009 | 21000000 |
| Second profile, prefix and y triples | 10003500002 | 189964500018 | 32000000 |
| Primary histories | 7 | 49 | 27 |

The second counts treat y independently for each prefix. They include local continuations outside the no-credit histories. In the primary set seven stop on I, five at N reserve and fifteen at N Deferred. For a separate probe from each published head let each buyer independently sign a fresh type 2 kind 1 transfer to O of 299990000 zhu (`f402752f`) with fee 10000 and gas byte zero. It requires exactly 3 HAC. Retail leaves the buyer short, discount leaves exactly enough and an uncharged buyer retains 2 HAC after paying. Read V's unchanged keys separately. Exclude probes from every total.

Track the actual request index and payload, 0603 output, old operand retained across SPUT, selected child, original and replacement writes, restored epochs, registrations, per-entry settlement and confirmed balances. Obtain the claimed order and its assigned key independently. A later read of V alone cannot distinguish the histories in 061 and 062.

## Design review

Bind each vote to the buyer and unique order at issuance. Specify whether a repeated request should fail, leave an old approval untouched or authorize a replacement. A keyed lookup helps only if the program checks the caller's entitlement to that key. The programs here trust the signed slot. They do not enforce that entitlement against arbitrary callers. Price alone is also an unreliable proxy for consent. An advisory zero and a live approval both stamp 2. If an audit is mandatory, preserve its actual decision and reject a sale that would otherwise replace a needed vote.

Compare [TIL](TIL.md), [CBK](CBK.md), [TAG](TAG.md) and [the prior balance derivation](../review/READS11.md). Local anchors include `kit/engine/src/context/ledger.rs`, `protocol/action-derive/src/list/ast_select.rs`, `protocol/base/src/types/transaction/billing.rs`, `protocol/protocol/src/{actions/guard/payload,actions/transfer/hac,exec/standard,exec/gas}.rs`, `hvm/wire/src/{envfunc/requests,rt/bytecode/mod,rt/contract/record,rt/gas,rt/value/mod,rt/verify/stack}.rs`, `hvm/exec/src/{prices,comparison,builtin/control,builtin/logic,builtin/stack,builtin/values,builtin/container/read}.rs` and `hvm/src/{backend/services/status,contract/loader,envfunc/balances,envfunc/siblings,gas/schedule,machine/entry/returns,machine/runtime/deferred,machine/transaction,native/control/defer,state/status/mod}.rs`. The concrete parent, wire images, commitments and later trace evidence remain unbound.
