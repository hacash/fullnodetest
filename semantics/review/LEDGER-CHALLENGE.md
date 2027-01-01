# Ledger review of the edition 02 assumptions

Two changes are needed to make the earlier cases distinguish their intended outcomes. **GAS-002** describes undoing a transfer that cannot start. **TEX-014** leaves its maker unable to pay even under the competing interpretation. Both original block decisions remain REJECT.

The [rule table](ledger-challenge.tsv) groups 271 original [ASSUMED cases](assumption-index.tsv) under 63 rules. The cases comprise 183 MAIN, 14 HIST and 74 MODEL predictions, with 94 acceptances and 177 rejections. The review covers AST, GAS, TX, BLK, TEX, ASSET, CHN, DIA, INS, PAY, SET, NET, MIX and ERA. SIG and GAT contributed no ASSUMED cases in this edition. They still supply useful comparisons for signer sets and gas.

| Verdict | Rules | Cases in those groups | Meaning |
|---|---:|---:|---|
| KEEP | 31 | 127 | The working answer survives this challenge under the stated assumptions. |
| QUALIFY | 30 | 137 | A premise, competing cause or observation needs to be isolated. |
| CORRECT | 2 | 7 | At least one case in the group needs an edit. The specific edits are below. |
| OPEN | 0 | 0 | No additional policy question required suspending a working prediction in this review. |

Each row lists all original IDs for that rule. The challenge applies at rule level. A discriminator may focus on one case, compare several, or introduce an independent sibling. A verdict does not individually certify every field or establish that a fixture exists. The counts exclude prior OPEN, SPEC and DERIVED rows and supplemental matrices. The original [decision register](DECISIONS.md) still applies.

The evidence column names premises and observations needed for a future comparison. CORE refers to `docs/CORE-TYPES-SPEC.md`, VM to `docs/VM-ARCHITECTURE.md`, SDK to `sdk/docs/README.md` and D numbers to the decision register. Rule IDs refer to the corresponding [topic guides](../README.md). This is a paper review of declarations, arithmetic and proposed histories. No execution observations or node behavior enter the predictions.

## Corrections applied in [edition 03](revisions.tsv)

| Case and field | Earlier premise or wording | Proposed replacement and consequence |
|---|---|---|
| [GAS-002](../topics/GAS.tsv) · discard | “Undo reward and transfer” | “Discard the staged reward. No transfer, existence marker or fee entry was attempted.” Retirement at 33034 occurs during preparation. The reward can be provisional, the payment cannot. |
| [TEX-014](../topics/TEX.tsv) · pre and next | X unissued. A defaults to zero zhu. | Give A 1 zhu and B zero, retain X unissued. On an independent history with X issued to another account and A still holding no X, reuse the funded payment. The predicate passes and B receives 1 zhu. On the original history the missing issue still stops the first cell. |

In the original TEX-014, a rule that treats unissued X as zero passes the predicate and then fails for insufficient zhu. The funded change lets that interpretation finish. It also isolates the comparison from asset gas because the only asset cell is a condition. M independently pays the transaction fee.

## Where a second refusal can hide the first

| Prior case | Separating construction | What remains conditional |
|---|---|---|
| [INS-013](../topics/INS.tsv) | Drop index 1 from three entries. The new length is two and the clock is H. At H, index 1 isolates cooldown. After a confirmed drop, at H+200, index 2 isolates bounds and index 1 is valid. | The original edit of index 2 at H violates both conditions. Record the first check. An absent event cannot establish index priority. |
| [TEX-026](../topics/TEX.tsv) | Append B[+D1] after the existing bundle on a sibling. A now owns zero after the directed payment, with one name booked. Signed P=−1 passes P≤0 and fails P=0. Clipping P to zero lets A recover the name and deliver it to B. | Without the matching receipt, clipping still leaves a residual at the end. The original row needs cell-level evidence. |
| [PAY-017](../topics/PAY.tsv) | Add a companion using issued serial 1025 twice with minima 1 and 2 and A already holding 3. A single minimum of 3 should pass. | Serial 7 cannot be issued under ASSET-R01. The original structural refusal needs evidence that it precedes any balance or registration check. |
| [ERA-033](../topics/ERA.tsv) | Try Hidden(2,z) at 799999 with the same bound. Place the repeat at top level during the pause in a separate candidate. | Inside the pause, zero child work distinguishes neither of the two possible precheck failures. |
| [ERA-038](../topics/ERA.tsv) | Hold the new issue fixed and supply B's prior approval, omit B, then supply B's current approval in three siblings. Require a free serial and an open channel on each. | Only an action-time failure can show D's provisional 40 atoms. Eager rejection of a stale extra T2 signature would leave no temporary delivery. |
| [ERA-040](../topics/ERA.tsv) | At H−1 compare Issue(k,8,1), Issue(d,5,1) and Issue(d,8,1). These isolate the inaccessible serial, wrong price and a valid fee boundary. | The original has three obstacles. k is one above 835592, p=5 differs from 8, and the unmatured payout of 1 cannot cover 1.001 before miner fees. Record which check wins. |

## Reach and settlement checks

- **GAS-004 and PAY-040.** A funded sponsor lets a 1 HAC source send 2×10⁻²⁴ HAC, leaving mantissa 10²⁴−2 at unit 224. This fits ten bytes. For the PAY-040 opening position a 2 HAC source can send (2⁸⁰−2)×10⁻²⁴ HAC, leaving mantissa 791074180385370825293826 at the same unit. Separate sponsorship keeps the fee out of both residuals. Give GAS-004's next 8 HAC debit a funded sponsor and use a different miner next block. M could otherwise face its own fee shortfall or spend an additional reward.
- **ASSET-001 and DIA-016.** Set the inactive issuance field to 8 HAC so that advancing one block preserves its bytes. Bind a positive T3 gas byte such as 1 in DIA-016 and fund the reserve at the actual bid-dependent price to support the claimed reversal. The exact-type refusal alone requires no evidence of a positive precharge.
- **CHN-024.** Retain the actual bills 1@248 and 10@247 through the close. After three periods the gains are 300300×10⁻⁸ and 3003001×10⁻⁹ HAC. The difference is 10 u238. Normalizing the second bill before accrual erases the difference. The recorded principal allocations remain one each.
- **DIA-007.** Before mint 107000 there are 76999 burn-era samples under S(107000). Adding 6.3 to 692991 gives 692997.3, just below 77000×9. The stored average is 9. At 600000 there are 119999 earlier positive fifth heights, enough slots for 106999 prior numbers. Timing alone cannot establish the required mint fixtures.
- **MIX-011, MIX-015 and MIX-020.** The common premise is signed escrow. In MIX-011 the single maker briefly holds four Y against supply two. In MIX-020 a prior burn leaves no outstanding X. With a provisional credit the identity is 1 held + 1 burned − 1 owed = 1 issued. A rule limiting positive account positions throughout would stop these histories before the intended list or delivery observation. Keep D15 explicit.

## Distinguishing local work from retained rights

In [SET-053 and SET-054](../topics/SET.tsv), ITWU reaches W under quote 1 and fails in old Change. Cuts 110 retain IT, so B has four atoms and no r. Cuts 111 retain ITW, so C has three atoms and B.r is 1. The same local 480 entry units, 80 attempt units and 192 dynamic write units occur in both histories. Only the second history keeps W's fees, release and block reward.

For two inline endpoints a successful kind 19 uses 47 bytes and adds 423 resource units once under VM §71. A refused callback prevents that surcharge. A later Deferred failure can discard an already charged deposit. Explicitly bind endpoint form and record these amounts separately from the entry and write subtotals. At the floor, [STORE-R06](../topics/STORE.md) makes a full-price m-byte update cost 500000000m u238, or 0.05m HAC. Even a loose 16384-byte upper bound gives 819.2 HAC. The declared 1000 HAC covers that bound, 8 HAC issuance, three reserves of 0.559555 HAC and the stated fees and fallbacks. This bound says nothing about program validity or the individual VM buckets.

In [NET-031 through NET-048](../topics/NET.tsv), Exact on 2+1+3 reaches the first odd part after a quote of one. LEG and TOTAL have charged 234 for the first successful transfer. TX with separate transactions has charged 468 before the second cleanup fails. ONE with TX reaches 6/2 once. For the failed histories only BLOCKS keeps the preceding two atoms and quote. The count of all-even splits is four because only the two even cut positions are free. Of 288 Exact histories, 4×9+28=64 succeed under this model. The remaining policies contribute 1152 acceptances. These counts follow from the model without validating each matrix row. NET specifies a single Z invocation. A view that leaves k unchanged supplies no independent guarantee against a later fresh redemption.
