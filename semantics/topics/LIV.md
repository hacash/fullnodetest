# LIV · How much is still available when the callback votes?

A customer authorizes a 60-zhu booking if affordable, otherwise an 8-zhu booking. Either also requires a 12-zhu delivery payment and at least 60 zhu still available **before** refund. The agreement uses the spendable balance just after gas prepayment. It selects the largest eligible booking. A result with no booking is incomplete. Actual contract choices can disagree with that promise.

[100 primary cases](LIV.tsv) anchor all [96 intervals](../hvm/live-reads.tsv). The first eleven are one program with only opening cash changed. At y=119 the 8-zhu booking publishes. At 120 the bigger booking wins the selection and fails in Deferred. At 132 it succeeds. The difference between [LIV-006 and 007](LIV.tsv) also changes the gas bill without changing the delivered amount.

## LIV-R01 · Money before selection

Use [the round 11 conditions](../review/READS11.md). At H=900000 on chain 0 take one fresh fully checked type 3 transaction signed by its sole main P, separate miner M, ordinary delivery recipient U and a prior parentless version 1 contract A. A, U and M start empty. All addresses are distinct. No other activity, balances in transit, state keys, rebates or pending calls. Use inline addresses, zero marks and raw code. P opens with x=500B+y zhu for integer y from 0 through 10000000000. The 100 primary points use m=57, B=6527. The branch predictions also hold at H+1 with a fresh equivalent parent.

Each profile fixes the order FIRST or LAST, the Main decision NOW, HOLD or SAVED and A's final minimum h=60 or 48. The first top-level action Z is a kind 44 Main observing P and returning normally. T is a direct kind 1 P→U for 12 zhu. S11 is kind 25 with minimum and maximum one. M in a program denotes the large Main, separate from miner M in a balance.

    FIRST    Z, T, S11[M,F]
    LAST     Z, S11[M,F], T

A direct T before selection needs y≥12. On a shortfall only Z has charged. Otherwise let g=y−12 in FIRST, g=y in LAST. Each attempted child gets the same g on entry. The earlier T belongs to the transaction outside the child snapshot. If the entire block fails, that payment also disappears.

## LIV-R02 · Exact programs and payment visibility

Q is `PBUF(P || 01) ACTVIEW(03)`. The 22 bytes are the complete 21-byte raw address and Fold64 serial 1. Kind 0603 produces the current HAC balance as U64 whole zhu. V(d) is `PBUF(A || amount(d)) ACTION(01)` paying P→A. The 24-byte body omits kind bytes. Use f10106 for 60, f00108 for 8 and f0010c for the direct 12. No payment carries extra9. All comparisons below are unsigned LT. A true returned from an ordinary entry here is a refusal. Deferred has a separate final status rule.

| Place | Exact sequence with Q and V expanded as defined |
|---|---|
| Z | Q POP END |
| M, NOW | Q PU16(80) LT BRS(+59) V(60) Q PU16(60) LT RET PTRUE RET |
| M, HOLD | Same sequence with the second threshold 72 |
| M, SAVED | Q PU16(80) LT BRS(+59) Q V(60) PU16(60) LT RET PTRUE RET |
| F | Q PU16(20) LT BRS(+29) V(8) END PTRUE RET |
| A.PayableHAC | PNIL NTCTL(defer) POP Q PU16(40) LT RET |
| A.Deferred | P1 Q SPUT Q PU16(h) LT RET |

Q has length 26 and V has length 28. The signed relative jumps count from just after the operand and land at PTRUE. The extra saved value in M stays below the payment body. ACTION consumes only that top body and returns no value. Use revision zero and no libraries or other functions. In selector order Deferred (50) and PayableHAC (65) have length 59 and 35. A raw record with 25 fixed bytes and two seven-byte headers is 133 bytes. Assume a matching admissible image and edition. Its first load costs 32+ceil(133/64)=35R. Z has already started the VM before any child mark. Paid work and a successfully loaded edition are retained on an attempted child's restoration.

At g<80 the large candidate votes true before a transfer. At g<20 the smaller candidate also votes true immediately. Otherwise its debit already fits. For either payment, P has been debited and A credited when synchronous Payable begins. Payable registers the empty-scope item before comparing its actual reading g−d against 40. Therefore a reached small payment refuses for g<48 and a reached large payment refuses for g<100. Two refusals leave the top-level selection below its minimum. A refusal propagated by ACTION skips the remaining Main instructions, including F's END. Charge the host step and Main base even then.

## LIV-R03 · Restore, then quote again

A large payment passing its receiver can still lose in the resumed Main. NOW requires g−60≥60. HOLD requires g−60≥72, reserving another 12. The winning lower bounds on g are 120 and 132. In both cases, a loss after registration restores P, A, the registration and its uniqueness key. F must read g again. It can register A once and drain that item once. Bitmap 01 is a surviving large request, 02 is the small request. No registration survives a block rejection.

In LAST-NOW-60, y=99, the receiver reads 39 on the first attempted payment and refuses. F reads 99, the second receiver reads 91 and the final callback reads 79. At y=100 the first receiver reads 40 and passes. Main reads 40 after resuming and refuses instead. F reads 100, the second receiver reads 92 and the callback reads 80. The second history adds the resumed Q, a threshold, LT and RET, costing **37C+4R** more. Both retain the same payment size. P closes at 2575579 then 2555080 with m=57. One extra opening zhu leaves 20499 fewer at the head.

## LIV-R04 · Deferred cannot reopen the order

On a win, T has either already settled or can still settle under the limits above. Deferred writes the U64 balance to status key 01 and requests P’s balance a second time through Q. This second query reads the account balance independently of the stamp. Both calls see y−d−12. Neither sees a refund yet. The status payload is eight bytes even for a small balance. The callback rejects the entire candidate on a final true. The write is then local, and the alternative cannot run.

For LAST-NOW-60, g=y. Large is selected at 120. It can settle only at 132. The smaller booking settles from 80 through 119 inclusive. The result is exactly two acceptance ranges. At y=120 the absent alternative would have left 100 spendable. The selected booking leaves 48, so the callback faults. No receipt is present in the parent.

## LIV-R05 · Resume from a saved value

SAVED takes its second Q before suspending to make the transfer. After a successful receiver that operand still equals g. Its comparison with 60 always passes. The receiver's test g≥100 now controls whether F is tried. In LAST-SAVED-60 this loses every proposed larger booking from y=100 through 131 in Deferred. A fresh read at 100 would have preserved the small booking. SAVED also pays for the second Q on a receiver refusal. That operand is then discarded with the body.

## LIV-R06 · Independent delivery rule

The requested size is determined by the signed amounts and the agreed floor, independently of the profile.

| y | Largest permitted size |
|---|---|
| 0…79 | No eligible service |
| 80…131 | 8 |
| 132 and above | 60 |

MET requires a published payment of the indicated positive size, the delivery payment and the correct final receipt. MISS covers rejected histories and any other outcome. In LAST-NOW-48 at y=120 the larger payment publishes below the agreed floor. In FIRST-HOLD-60 at y=132, 12 has already moved when Main sets aside another 12. F wins and publishes 8 while 60 was affordable. A stricter local test need not preserve the customer's choice.

## LIV-R07 · Recover each interval and its bill

Let w be 120 for NOW, 132 for HOLD and 100 for SAVED. The large path publishes if g≥w and y≥h+72. The small path publishes if 48≤g<w and y≥h+20. A reached Deferred below its corresponding y bound rejects. Separate the direct early shortage and both failed selection arms as above. Subdivide at the actual read changes g=20,48,80,100,w and the promise boundaries y=80,132. Coalesce adjacent pieces only when every recorded field agrees, including the requirement.

| Charge | C | R | S |
|---|---:|---:|---:|
| Z | 83 | 4 | 0 |
| M or F exits at its front gate | 88 | 4 | 0 |
| M or F reaches a receiver refusal, excluding load and any saved Q | 270 | 19 | 0 |
| Add saved Q on such a refusal in M | 33 | 4 | 0 |
| M with a receiver pass, including either second Q and return | 307 | 23 | 0 |
| F with a receiver pass | 271 | 19 | 0 |
| Deferred, whether it passes or rejects | 279 | 8 | 288 |

Add one 35R load if any receiver runs and 40J per attempted child. Each Q costs 1+32C and 1+2+1R for the literal, request and reply. The gate costs 33+1+2+2=38C before either branch. V adds 1+48C and 1+2R. A reached Payable costs 1+16+1+33+1+2+1+80=135C and 8+4R. Main adds the separate 48C base. Deferred costs 1+33+128+33+1+2+1+80=279C and 32(1+8)S. Cumulative costs fit all three gas bytes. Apply [BASE](../ACCEPTANCE.md) once per accepted transaction. Gas burn is 500(C+R+S+J) zhu. P closes at x minus the two payments, gas burn and 10000 fee. Retain one identity at H, fee paid and credited of 1000000 u238 each and gas burn of 50000 times gross in u238. A single-block example pays the separate miner 800010000 zhu. On rejection none of those changes publish.

In the [interval rows](../hvm/live-reads.tsv), reads are in actual order. Gate marks the initial threshold, Y60 and Y8 are receiver refusals and Main is the post-return refusal. warm identifies the child that first warms A. D_value is the tentative physical value even on veto. A8.U12.Ky−20 means A has 8 zhu, U has 12 and key 01 at A holds U64(y−20). Knil is absence. Lost effects and live receipts are distinct. Recheck the published entry at the next height or the unchanged parent from a sibling.

## Design review

A quote needs an explicit reference point. If the delivery debit is due later, an exact reservation in Main can prevent a late failure. If delivery already happened the same reservation double-counts it. A program using a saved balance must identify the actions allowed before that value is consumed. Record the charge of a discarded attempt even if both routes write the same class of receipt. A following request by P can depend on that charge.

The local setup is deliberately limited to the named transactions. Payable observes the fixed sponsor. It cannot establish the wider terms of any real offer by this balance check alone. See [ENV](ENV.md), [CBK](CBK.md), [LMR](LMR.md), `protocol/base/src/action_runtime.rs`, `hvm/wire/src/envfunc/requests.rs`, `hvm/src/envfunc/balances.rs`, `hvm/src/backend/{host_actions,services/status}.rs`, `hvm/exec/src/builtin/{logic,control}.rs` and `hvm/src/machine/entry/{scope,returns}.rs`.
