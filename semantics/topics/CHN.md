# CHN · Bilateral channels, settlement and reuse

The [cases](CHN.tsv) derive entitlements from ordered parties, liquid balances and opening height. Reconcile both accounts, the channel, stock, volumes and exact issuance.

## Inputs and notation

- Strict mainnet validation. Rows are independent. Default height H = 1,000,000. K consists of sixteen 01 bytes. A, B, P and miner M are distinct ordinary signing accounts outside system ranges. Each has 100 HAC available unless overridden. No SAT, diamonds or other assets initially. Miner credits are exactly representable. Numbers denote HAC. Q = 10¹⁰. m@u = m × 10^(u−248) HAC. Preserve explicit mantissa and unit. Otherwise remove decimal trailing zeros.
- ∅ means unused K. L(x,y) is the first round of K, opened by A and B in that order at H with principal x and y. They could have started with 100+x and 100+y, P covering fees. Prior actions and counters belong to the parent. S denotes that round closed by agreement. O(x,y) opens K and C closes it. Square brackets contain sequential top-level actions. Arrows separate transactions in a block. Use distinct fresh identities.
- Default type 2, P pays, full signatures, gas_max=0, fee=0.01. Type 3 also defaults to zero budget. E means RequiredSigners. Listed signatures are the whole set, in address order for reproducibility. BASE(X) charges X 0.01, credits M 0.01, adds 10⁸ each to pay and got, zero net gas and extra burn, and records the identity. Add the block reward once. The commit column excludes ordinary fees. Rejection discards the whole candidate including receipts and earlier transactions.
- Oᵥ(x,y) and Cᵥ(x,y), written with ordinary version digits, abbreviate the complete changes below. Sum deltas and keep the last state for repeated keys. Check events when enabled.

## CHN-R01 · Placement and authority

Kinds 2 and 3 require transaction type ≥2, top level only. Neither can be an AST child or nested CALL. Opening requires both parties' consent even for zero contributions. A close carries only K. Read the bills and check both parties against the current transaction. Earlier signatures do not carry over. Type 2 allows both signatures alongside a sponsor. Type 3 requires the exact union of main signer, inherent signers and disjoint E declarations. For an isolated close, payer A declares B, payer P declares A and B. With open and close together O already supplies both.

## CHN-R02 · Principal admission

K starts and ends with nonzero bytes. Parties are distinct signers. Current assumptions limit each encoded amount to six bytes including the two-byte header. Both are nonnegative with a positive sum. Each funds its own side. For two nonzero principals their sum at the finer unit must fit u64 and permit conversion to a u64 integer at unit 238. Ordinary balance arithmetic aligns in u128 with at most 12 bytes in the new amount.

## CHN-R03 · Rounds and bills

| Current K | O | C |
|---|---|---|
| ∅ | First round v=1 | Missing |
| 0 open | Reject | Both authorize, transition to 2 |
| 2 closed by agreement | Same ordered parties, increment v without Uint4 overflow | Reject |
| 1 challenged or 3 finally closed | Reject | Reject |

Oᵥ sets status open, current opening height, closing height 0, version v, arbitration lock 5000, attribution 0 and both principal bills. Clear challenge and distribution. Cᵥ preserves the version, opening height and bills. Record agreement, closing height and original principal allocations without interest. No wait for the arbitration lock. Later actions read the successful prefix in this block. Reuse allows new amounts and restarts accrual.

## CHN-R04 · Interest

For opening h and close t≥h, n=⌊(t−h)/10000⌋ with no inclusive adjustment. Use 0.001 per period. For principal m@u, compute on unit u−8. Start at g₀=m×10⁸. Each period gives gᵢ₊₁=gᵢ+⌊gᵢ/1000⌋. Gain is (gₙ−g₀)@(u−8). Zero principal, zero periods or u<8 yields zero gain. If needed, choose the smallest k≥0 such that ⌊(gₙ−g₀)/10ᵏ⌋≤2⁶⁴−1 and raise the unit by k, assuming it remains representable. Attribution 0 computes separately. Attribution 1 or 2 computes once on the combined representation, giving all interest to one side without changing principal allocation.

- Two periods on 2 and 3 give combined interest 5×0.002001=0.010005. The first block of a new round has zero periods.
- For 1@248 successive gross grid values are 100100000, 100200100, 100300300, 100400600, 100501000, 100601501. Flooring only at the end gives 100601502. Equal-value 10@247 reaches 1003003001 at period three on a finer grid.
- Three periods on 6 and 7 give 1801800 and 2102100 gain units. Pooling 13 combines remainders 0.6 and 0.7 in period three to give 3903901.

## CHN-R05 · Write set and conservation

D=⌊Q(x+y)⌋. For gains a and b let J=a+b and I=⌊QJ⌋. T gives MintTotal deltas in order of `opening_channel`, `channel_deposit_238`, `channel_open_total`, `channel_close_total`, `channel_closed_hac_volume_238`, `channel_interest_238`.

| Action | Liquid Δ(A,B) | T | Exact channel interest |
|---|---|---|---|
| Oᵥ(x,y) | −x, −y | (+1,+D,+1,0,0,0) | 0 |
| Cᵥ(x,y) | +(x+a), +(y+b) | (−1,−D,0,+1,+D,+I) | +J |

Also write K per R03. Liquid and locked changes sum to J, zero on opening. Floor totals once per channel. Never use D for principal refunds or I for exact issuance. Check ChannelOpened version and ChannelClosed version, parties, locks, actual payouts, SAT and I.

## CHN-R06 · Settlement order

The ordinary fee follows actions. A main payer can use proceeds of the close or run short after locking all available funds. Type 3 with a positive budget requires a precharge before any action. Budget byte 1 gives 147 units at a positive minimum price, so zero liquidity cannot cover it. Uncaught failure discards the entire block.

## CHN-R07 · Conditional states

Mainnet opening carries only HAC with attribution 0. Treat positive SAT bills and other attribution modes as MODEL. With seeded SAT s and r backed by the original counters, return each to its original side and reduce `channel_deposit_sat` by s+r with zero SAT interest. Challenges, final closure and maximum versions are state boundaries without an assumed normal creation path.

## Design review

Consent from both sides, ordered reuse and a new age each round preserve the parties' distinct claims even when one contributes zero. CHN-028–029 show why merging transactions is unsafe when the closing proceeds are needed for a fee.

CHN-024 raises a separate economic policy question. If equal deposited values should generate equal interest, the current per-encoding grid fails that criterion by one unit at 239 after three periods. If precision is part of the agreement, both parties need to see the exact signed representation and its payout implications. Preserve historical encodings when reconstructing old rounds. Specify the accrual grid, the treatment of trailing zeros and the rule for already open channels before considering a different policy. CHN-025 separates this question from the timing of truncation. CHN-026–027 separate it from statistics.

## Reference points

Workspace paths include `mainnet/params/src/lib.rs` for signers and fee floor, `protocol/base/src/{action/scope,types/transaction/signing,corestate/reconciliation}.rs`, `protocol/field/src/types/channel.rs` and the amount codecs. See `protocol/protocol/src/` under `actions/guard/signers.rs`, `exec/standard.rs`, `params/mod.rs`, `mainnet/channel/{mod,channelview,interest,execute}.rs`, `mainnet/state/mod.rs` (table 0x0C and MintTotal) and `mainnet/receipt.rs`. Where no independent written rule exists the length, attribution and rounding conventions remain provisional.
