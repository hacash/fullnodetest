# Which observation would resolve the open rules?

The [73 paired histories](alternatives.tsv) keep both interpretations of the [open cases](open.tsv). Each side predicts a decision **if** that interpretation is adopted. None establishes which side is authoritative. The [decision register](DECISIONS.md) describes the source of each question. Keep these histories outside the primary projections.

| Issue | Product | Different decision | Different local charge only | Same recorded result |
|---|---|---:|---:|---:|
| D01 | 3 wrapper shapes × 4 leaf lists | 3 | 0 | 9 |
| D02 | 7 fee mantissas × 3 transfer orders | 12 | 0 | 9 |
| D09 | 8 ordered capacity triples × 5 resource levels | 8 | 25 | 7 |

`admission` in the distinction column means that only one interpretation accepts the entire candidate. `charge` means the two decisions agree while the **local** charges differ. Both can reject without changing fees on chain. `control` means agreement on all recorded results. The omission of provisional effects from a rejected ledger never implies a free local execution.

## D01 · No leaves, skipped leaves and guard-only leaves

Use [AST](../topics/AST.md) with a single type 3 selection and adequate funding under the current profile. T is the current-height guard and P1 pays 1 HAC from A to B. Each S00 attempts zero children. The outer S11 wrapper, where present, still tries the inner S00 once. Apply eligibility to the entire tree before this work. Left requires a business terminal. Right rejects trees containing at least one guard and no business terminal. An empty list separates these policies in all three wrappers. A guard alone fails both. P1, alone or with T, passes both. It never runs.

On acceptance publish [BASE](../ACCEPTANCE.md) once with the indicated gross gas, unchanged business balances and the identity at H. Only the S11 wrapper gets bitmap 01. Check empty-selection metadata separately. The presence of the same ID on the next attempt distinguishes publication even where balances hide the difference. The wrapper changing the attempt count leaves eligibility unchanged.

## D02 · Fee representation during a transfer

Use [INS](../topics/INS.md), H=1000000, X1, h=H−200 and A with 200000 HAC. Fresh type 2 transactions, one per independent case, 1 HAC ordinary fee. E replaces entry 0 with type 1 `ok`. T transfers X to B. A always signs and pays. B signs when E follows T. All three sequences use the specified q in 0.01 HAC units. Each positive unsigned mantissa is minimal and free of decimal trailing zeros. Two header bytes are separate. All bids clear the minimum of 10 units.

The first three q fit in two magnitude bytes. Four larger q have three or four magnitude bytes. At q=65536 the complete packet first exceeds four bytes. If T has already executed, preserve the provisional new owner and discard that transfer on a width rejection. If E precedes T a rejection leaves T unattempted. The resulting ledger agrees. Observe the validation stage separately if full-tree screening happens earlier.

A success adds one edit and q×10⁸ u238 to the inscription burn, charges A the full declaration plus 100 units, burns 0.9 HAC in ordinary fees and credits 0.1 HAC plus the block reward to M. Keep lists, counters, transfer events and owner index consistent. Earliest next edit H+200. A refusal leaves the original inscription eligible at H+1 on an independently advanced chain.

## D09 · A three-kernel reservation

Use [IR-R08–10](../topics/IR.md) with three calls to K(17,16,m,0), using fixed, distinct selectors as needed for caps m=16 or 17. Each kernel returns 16 zero bytes, costs 196 cycles and requires 4 compute units. Consume the outputs without business writes. Keep total gas and compute ample. The resource balance before the first is R+δ where δ exactly covers all intervening non-kernel resource work through entry to the third kernel. Take zero remaining resource demand after the third return. This is a call-site MODEL. A realizable wrapper or budget byte is a separate premise. The only variable admission gate is r.

Each call reserves 19+eᵢ where eᵢ=[mᵢ=17]. Both rules admit calls one and two. Left charges 19 on completion. Right charges the reservation. Just before the last admission, balances are R−38 and R−38−e₁−e₂. Both require 19+e₃.

    left passes when R ≥ 57+e₃
    right passes when R ≥ 57+e₁+e₂+e₃

There are e₁+e₂ separating integers for each triple. Summing over all triples gives eight. An extra unit reserved **only at the last call** can change its own price without changing its admission across the two rules. With all caps 17 and R=58, the third sees 20 versus 18. Left finishes at 12c,57r. Right stops at 8c,40r and publishes nothing. At R=60 both finish with different gas charges. At R=56 both reject. Their discarded local usage can still differ.

On acceptance combine kernel use with the independently bound prefix and intervening work exactly once, pay the resulting fee and gas and retain only the usual BASE effects. Kernel memory does not persist. This assessment cannot resolve the charge for an aborted execution. The nonzero exit of IR-033 needs a separate rule for that path.
