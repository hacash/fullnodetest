# HFL · Which balance can pay the next bill?

A wage is coming in. A customer wants to make a deposit, draw against it and forward one zhu more than the draw. The net business cost of the last operation is one zhu. It can nevertheless require more than six million zhu before either payment moves.

[89 examples](HFL.tsv) use [496 transaction steps](../hvm/float-sequence.tsv). They belong to 192 schedules comprising eight profiles, six orders and four choices of block boundaries. Use [the cash rules](../review/CASH10.md) for publication, amounts, guards and all 27 gas assignments. All predictions are conditional on the stated signed transactions and contract image. They supply a target for subsequent implementation.

## HFL-R01 · An incoming payment also needs a sponsor

Start independently at H=900000 on chain 0 under strict contemporary mainnet declarations. Ordinary P is main and signs every transaction. E the employer, U the final recipient and M the miner are distinct ordinary accounts. E has 4000000 zhu and U and M start at zero. P opens with x whole zhu from zero through 10000000000. The [fully funded steps](../hvm/float-sequence.tsv) use the upper endpoint. P has no other assets or activity. Amounts below are in zhu. Use valid times, fresh identities, zero marks and one type 3 transaction per letter. The fee is 10000, gas price is 500 and the raw budget bytes are assigned to A,B,C by letter. The initial example uses 57 for each. The miner is separate and never spends a reward.

- A is the direct kind 13 E→P for 4000000. E also signs this transaction. There is no hook or surcharge. Positive gas budget still locks the whole reserve. Refund all of it before collecting the fee. Settled P gain is 3990000.
- B is a raw kind 44 followed by direct kind 1 P→V for 3000000. Only V is a contract. Credit is conditional on finalization. B creates one right to draw 3000000.
- C combines a direct kind 13 V→P draw of 3000000 and a direct kind 1 P→U payment of 3000001. There is no selection or fallback. The profile determines their order. Authorization of the draw belongs to V.PermitHAC. Neither the sponsor's signature nor the float in V establishes that a right was earned.

The agreement requires an actual delivery to U backed by **an already completed B**. The employer can pay at any point. A later deposit cannot earn an earlier withdrawal. At a retained prefix MET means that U received its payment on an earned draw. MISS includes both incomplete service and delivery before entitlement. Distinguish these by the delivery and the historical breach bit.

Use all permutations of ABC. J at a gap keeps the next transaction in the current block. C at a gap publishes the successful block before the next transaction at height +1. Stop on the first rejected transaction and restore the opening of its block. A new transaction resets the proofs, registry, active frames and warm editions even when the two transactions share a height.

## HFL-R02 · Deposit first, charge the ordinary fee last

V is a version 1 address with a revision zero, parentless, local raw image. Its only stored procedures, in reserved selector order, are below. Use zero marks and code configuration and no extra exports, libraries or extensions. Incoming arguments are ignored. P1 and P0 push U8 values. There is no IR or compiler-generated code.

| Selector | Raw body | C including base | R before cold load | S |
|---|---|---:|---:|---:|
| 50 Deferred | `P1 P1 SPUT END` | 211 | 0 | 64 |
| 55 PermitHAC in CHECK | `P1 SGET P1 P0 SPUT P1 NEQ RET` | 279 | 1 | 72 |
| 55 PermitHAC in PASS | `P1 SGET P1 P0 SPUT POP PFALSE RET` | 278 | 0 | 72 |
| 65 PayableHAC | `PNIL NTCTL(defer) POP END` | 99 | 8 | 0 |

Take the 25 fixed bytes and three seven-byte record headers from [RDM](RDM.md). Body lengths 4,8,5 give **63 bytes**, hence 33R for the first visit per transaction. In setup an independent account deposits 6000000 through Payable and Deferred. Another valid draw of 3000000 consumes that right, leaving V with 3000000 float and one present key 01 with U8(0). No setup bill enters these three transactions. Model these intentionally narrow programs only for the stated participants and amounts. They do not enforce recipient identity or price.

B starts with `BURN(n) NOP NOP NOP END`. It consumes (53,n,0), including the Main base. LOW uses n=0. FULL uses n=6059. After the transfer Payable registers an empty scope and Deferred runs warm exactly once. Two pushes and SPUT cost 130C+64S. END and the base add 81C. A successful B therefore costs (363,n+41,64) and has gross 468 or 6527. At m=57 FULL exactly fills both the R allowance and the gas budget. No rebate accrues.

With B first and m=57 the ordinary fee is still due when the callback has finished. At x=6263499, Pad paid and the transfer cannot start. At 6263500, escrow and deposit fit. FULL has no refund and still needs 10000. **All 10000 openings from 6263500 through 6273499** lose the final fee and publish neither the credit nor the debit. LOW refunds 3029500 and can pay the fee at the lower boundary. See [HFL-009 through 018](HFL.tsv). Insufficient funds for the subsequent wage transaction are a distinct failure.

## HFL-R03 · Draw first

CHECK reads the U8 at key 01, writes U8(0), then tests the saved value against U8(1). NEQ costs 2C and the comparison of two one-byte values costs 1R. The read costs 64C+8S and the write costs 128C+64S. The base is 80C after the body. A true result rolls back the transfer and the write. It escapes C with no alternative. PASS drops the read and returns false. CHECK therefore costs (279,34,72) and PASS (278,33,72) with the fresh load.

The DRAW route pays V→P first. When authorized, it needs only one extra zhu after escrow for the second transfer. An earlier refusal never reaches that send. With ABC, CHECK-DRAW-FULL and 57-57-57, B closes at x+3990000−6273500=x−2283500. C needs 3263500 to start and one more zhu to send. The complete history therefore requires x≥5547001. [HFL-019 through 021](HFL.tsv) span three outcomes. At 5546999 C cannot reserve. At 5547000 it draws and clears the key but cannot forward. At 5547001 delivery settles and P finishes with 3061000. The failed draw-first forwarding attempt has already incurred 385 gas units locally. Its provisional draw and key clearance disappear together.

## HFL-R04 · Send first

SEND requires 3000001 after escrow before touching V. The same ABC example now needs x≥8547001. If sending fails, the local gas use of C is zero. If the transfer to U succeeds and V then refuses the draw, the block loses both payments, including the earlier one to U. A failed C in this order can require 3000001 liquid zhu merely to reach the refusal. A successful SEND has precisely the same final balances, per-letter gas charges and status as a successful DRAW for the same check and Pad. The two signed operations differ internally.

## HFL-R05 · Publish only the confirmed prefix

With CHECK-DRAW-FULL, 57-57-57 and x=5547000, compare ABC in [HFL-020, 022, 030 and 034](HFL.tsv). Every C fails while sending. The preceding local A and B each finished correctly.

| Cuts | Retained | P | V | k | E | Last confirmed height |
|---|---|---:|---:|---:|---:|---:|
| JJ | None | 5547000 | 3000000 | 0 | 4000000 | 899999 |
| JC | A,B | 3263500 | 6000000 | 1 | 0 | 900000 |
| CJ | A | 9537000 | 3000000 | 0 | 0 | 900000 |
| CC | A,B | 3263500 | 6000000 | 1 | 0 | 900001 |

In JC and CC, a fresh draw-first retry using the same budget and no other transfer is still short one zhu. In CJ, P now has ample cash but a standalone CHECK draw must still refuse. A new deposit is needed first. At BCA and x=9537001, B and draw-first C both finish, leaving P=3061000. A cannot reserve its own 3263500 despite the promised incoming 4000000. With a cut before A the delivery remains MET after rejection. With JJ it disappears.

## HFL-R06 · A solvent vault can still pay too early

The profile name fixes CHECK or PASS, then DRAW or SEND, then FULL or LOW. Only PASS can settle C before B. In that case C consumes the opening float. A subsequent B restores the vault balance and creates an **unspent** right. Compare histories by the actual arrival time of that right, excluding any discarded grant. Each CHECK profile completes 12 of its 24 fully funded histories, all meeting the agreement. Each PASS profile completes 24 with 12 early releases. Across all eight, 144 complete and 48 reject. The 96 completions meeting the agreement are exactly those with B before C.

`E4000000.V3000000.U0.K0.X0` encodes E, V and U balances, the U8 status value and the historical breach bit. X is a fact reconstructed from the ordering of successful requests. It has no on-chain key. For each confirmed step use delta only for P's business cash. The changes for A, B and a successful C are +4000000, −3000000 and −1. Check P's balance after fees and gas separately. E+V+U plus P's cumulative business change is always 7000000. The amounts are exact zhu with canonical encodings. Unlisted state is unchanged except for [BASE](../ACCEPTANCE.md).

## HFL-R07 · Choose a budget independently for each identity

The same P opening of 5547001 permits ABC with 57-58-57. B locks 228500 more and refunds exactly that difference. With 57-57-58 the extra reserve instead falls on C, which cannot start. Compare [HFL-078 and 080](HFL.tsv). The three numbers always follow A,B,C, including when A arrives last. A larger reservation changes the earliest failure even if the same completed operation would pay exactly the same final charge. [BOXX-0001](../review/boxes-10.tsv) gives every successful assignment for each opening.

For the [primary cases](HFL.tsv), use the step ID in observe to identify the fully funded operation at the point where that example ends. Read the associated [cash row](../review/cash-10.tsv) at the stated x. A failed reserve does no action work. A failed deposit debit reaches only Pad. The trace in the step row applies after the business cash gate is satisfied. Earlier gates override it. A fee failure reaches the complete provisional action result and refund, with no publication by the failed block.

## Design review

A promise to reimburse before forwarding should state whether the customer must finance the outgoing amount before reimbursement. A terminal balance cannot show that requirement. Also distinguish a proven deposit from a balance carried by V for unrelated reasons. An independent audit needs the successful grant creation, the value immediately before exercise, the payment order and the retained block boundary. A client's affordability calculation must include escrow even for a transaction consisting only of incoming wages.

Local anchors include [GAS](GAS.md), [CBK](CBK.md), [RDM](RDM.md), `protocol/protocol/src/exec/{standard,gas}.rs`, `protocol/protocol/src/actions/transfer/hac.rs`, `hvm/src/machine/entry/{scope,returns}.rs`, `hvm/src/backend/services/status.rs`, `hvm/exec/src/{comparison,prices,builtin/logic}.rs` and `hvm/wire/src/rt/{value/mod,gas}.rs`.
