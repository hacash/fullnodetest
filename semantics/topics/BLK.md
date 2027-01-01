# BLK · Block admission and final entitlements

[36 cases](BLK.tsv) ask whether a candidate can be accepted on the given parent and who can spend how much HAC at each stage. Use strict mainnet validation. Exclude genesis setup, trusted synchronization, mempool, fork choice and archival. Assume valid external proofs, signatures, branch history, payload commitments and available storage except where explicitly varied. Resubmission on the same parent is a sibling candidate.

## Reading the rows

- Default h=900000. Parent P has height h−1 and time p. Block time t=p+300 and validation clock V=p+301. Bind compatible history and clock. M, A, B, D are distinct ordinary signers starting at 0, 100, 0, 0 HAC. C is a leading type 0 transaction with author M, canonical tier reward and no optional tail. Other transactions follow in listed order.
- X is type 2, A→B for 1, fee 0.01. Other arrows follow this convention with fee overrides. X×n uses p−i seconds for item i starting at 1. Other ordinary times default to p. Use one main address and signature, direct addresses, kind 1, two trailing zero bytes and explicitly mentioned extra actions. Ordinary IDs are fresh relative to the parent and prefix except in duplicate cases.
- Success rows give closing balances. Also publish the height, each ordinary ID→h, fee statistics and exact burns below. Settle the normal block storage budget under network rules. No contract writes. Discarding the whole block includes reward, successful prefix, transaction markers, fees, budget, burns, events and final settlement. Preserve the parent snapshot. Compare events only when receipts are enabled.
- MAIN includes future reward tiers. HIST specifies the relevant historical window without claiming the block actually existed. MODEL covers a supplied parent mismatch, unusual mantissas and other unproved states. ASSUMED marks a policy inferred from current declarations.

## BLK-R01 · Single-block boundaries and capacity

One version 1 header occupies 89 bytes. Decode exactly the declared 1–1000 complete transactions. Include exactly one C at index zero. Each transaction is at most 16384 bytes. Total payload including C is at most L=1048576. The preliminary wire limit is L+100. Payload lengths L+1 through L+11 still need a payload check. An understated count leaves trailing bytes in a single-block input. Do not assume a valid decoded object with an inconsistent count.

C occupies 1+21+3+16+1=42 bytes. X has 1+5+21+3+2+2+97+2=133 fixed bytes and 2+21+3=26 for the transfer. Y(s) adds one Blob with s−163 zero bytes and four bytes of kind and length. Y sequences use p−i seconds. The final transaction at capacity is L−42−63×16384=16342 bytes.

See `docs/CORE-TYPES-SPEC.md` sections 5–7, `mainnet/mint-params/src/lib.rs`, validate_intrinsic and validate_parent in `kit/chain/src/validation/block.rs` and Blob in `protocol/protocol/src/actions/guard/payload.rs`.

## BLK-R02 · Parent and clocks

Require the declared parent ID to equal P, h=P.height+1, p<t≤V and every ordinary transaction time ≤V. There is no feasible t at V=p. Transaction times may exceed t or appear in descending order. A known parent mismatch differs from an unavailable parent. From height 738654 apply ASERT with the correct same-branch anchor and target. See validate_parent above and check_time and verify_header in `mainnet/headers/src/headers.rs`.

## BLK-R03 · Reward and author

For h≥1 set k=⌊h/100000⌋.

| k | 0–1 | 2 | 3 | 4 | 5–15 | 16–25 | 26–35 | 36–45 | ≥46 |
|---|---|---|---|---|---|---|---|---|---|
| R | 1 | 2 | 3 | 5 | 8 | 5 | 3 | 2 | 1 |

C declares only R. Fees arrive later. Multiply each tier's reward by its overlap with [1,h] and sum, excluding genesis. At 499999, 1599999 and 4599999 cumulative rewards are 1199999, 9999999 and 19999999. From height 288×200=57600 the mainnet author must have version 0 and be outside the unknown-private-key system address class. Earlier addresses must still decode. Every gross credit to the all-zero address Z burns the full amount, leaving zero.

See BLOCK_REWARD_SCHEDULE and SIGNER_POLICY in `mainnet/params/src/lib.rs`, `fullnode/mainnet/src/consensus/{block,coinbase}.rs`, is_unknown in `protocol/policy/src/lib.rs` and rewards in `fullnode/mainnet/src/supply.rs`.

## BLK-R04 · Identity and atomicity

Register each ordinary ID in order in the block snapshot. A fee change alters the version hash and preserves the ID. Check both parent and earlier prefix. Any uncaught failure leaves only the parent. The historical exception requires the exact HISTORICAL_DUPLICATE_TX in `fullnode/mainnet/src/execution/transaction_rules.rs` and a prior marker at height 63448. All rows exclude that ID. See `docs/TRANSACTION-IDENTITY.md` and sections 8.6–8.7 of the core specification.

## BLK-R05 · Two credits and transaction fees

Credit R to M first. Settle ordinary transactions in order, deducting f from each main account. Miner entitlement g normally equals f. For non-type-3 transactions with extra9 and a fee unit exponent above 1 use g=f/10, once per transaction. Credit G=Σg to M's post-transaction balance at the end. R and earlier transfers are available during the block. Pending G cannot finance a debit.

Set u=10⁻¹⁰ HAC. Increase BaseTotal pay, got and burn90 by Σ⌊f/u⌋, Σ⌊g/u⌋ and Σ⌊(f−g)/u⌋. Record gas separately. Exact protocol_burn includes Σ(f−g), net gas and other actual protocol burns. Statistical remainders incur no second burn. With no unrelated issuance or losses, aggregate balances increase by R less exact protocol, black-hole and miner precision burns. Reward and FeeCredit events report gross amounts. G=0 produces no fee credit.

See fee_got_view in `protocol/base/src/types/transaction/standard.rs`, record_tx_fee_totals in `protocol/protocol/src/exec/accounting.rs`, total_fee in `kit/engine/src/engine/block.rs` and `protocol/base/src/corestate/{totals,reconciliation}.rs`. I appends type 0 text a to an empty diamond, sets last height to h and increments diamond_engraved, dia_insc_push and dia_insc_live_diamond once each under `protocol/protocol/src/mainnet/inscription/execute/push.rs`.

## BLK-R06 · Miner balance precision

The 12-byte storage limit leaves 10 magnitude bytes after unit and length. N=2⁸⁰−1=1208925819614629174706175. Let dⱼ=10^(j−248) HAC. For an ordinary miner with gross balance x choose F(x)=max₀≤ⱼ≤₂₅₅ min(N,⌊x/dⱼ⌋)dⱼ. Maximize the integer at each scale, then compare scales. A representable old balance cannot decrease. Add x−F(x) to miner_precision_burn separately at each credit. Do not carry reward dust to fee settlement. Aggregate individual g exactly first. Ordinary transfers have no such rounding privilege.

Use q=10⁻²⁴, r=10⁻²³ and S(f) for A's self-transfer of q paying f. Near N compare saturation at the finer scale with flooring at the coarser one. See AMOUNT_STORE_MAX_SIZE and floor_to_store in `protocol/field/src/types/amount/{mod,arithmetic}.rs` and hac_miner_credit in `protocol/base/src/corestate/balances.rs`.

## BLK-R07 · Height switches

Apply candidate h. Type 1 ends at 33033 inclusive. Self-transfer balance checking starts at 200000 and the six-byte fee cap at 200001. W=(2³²+1)u=0.4294967297 has five magnitude bytes and seven overall. In [800000,802500) disable kind 23 and gated Fitsh instructions. Preserve the diamond list setting and allow kind 22.

T23 is A's type 3 with fee 0.001, gas_max=1 and one kind 23. A authorizes the single condition CondChainIdEq(0), repeated twice. T22 uses kind 22 once. Both are fully signed with billable size over 200. At the floor price 50000u/gas, budget 147 reserves 0.000735 HAC. The condition list occupies 1+1+4=6 bytes. Only the extra non-asset repetition costs 6 gas, burning 0.00003. A single execution without extra9 burns no gas.

See `mainnet/params/src/lib.rs`, flags_at and protocol_rules_at in `mainnet/exec-params/src/lib.rs`, and the budget table, execute_repeat and GasPrice in `protocol/protocol/src/{params/mod,actions/tex/exec/mod,exec/gas}.rs`.

## Design review

- **Availability of fees.** BLK-030–032 give a miner an equal eventual opportunity to receive funds. Only a prior ordinary credit can cover the shortfall during settlement. Deferring G avoids circular funding from the fees of an unfinished block. This ordering also determines the outcome of a miner spending its own reward.
- **Rounding.** BLK-034–036 distinguish exact entitlement, credited amount and reported statistics. Preserving old wealth is necessary even at the mantissa cap. Combining fees once reduces avoidable loss. Carrying reward dust into that sum would change the two-stage entitlement. Confirm both the rule and the treatment of old authors independently.
- **Time.** BLK-013–015 show that a future-time refusal can expire as V advances. A failed parent-time lower bound cannot. Keep the validation clock in the fixture and distinguish retryable admission from an unchanged business failure.

Acceptance does not imply chain selection. These rows make no claims about missing parents, corrupt snapshots or reproduction of the original exception. The precision rows assume representable starting balances without claiming natural reachability from genesis.

