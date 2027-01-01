# Diamond minting and transfers with fixed proofs

[Cases](DIA.tsv) predict candidate admission, initial rights, ownership after transfers and order visible to the next transaction. These are expectations only, without execution or replay.

## Setup and notation

Use normal current mainnet validation and historical mainnet admission. Exclude Pending, fast sync, derivative chains and deferral, with an empty bid book. HIST specifies a rule window without claiming a particular historical mint at that height. MAIN likewise describes rule-based constructions. Rows are independent. Cross-block sequences are explicit. BASE includes standard charges, transaction existence records, block rewards and statistics. Amounts are HAC and listed fees break down BASE. Reject or abort discards only the candidate block. Enable relevant selectors for event observations.

- P is main payer, R block reward recipient and A,B,C ordinary accounts. All five are distinct nonreserved version 0 addresses. O is the all-zero address. U is version 0 with all payload bytes zero except the last byte 1. Signatures are complete unless varied. Transfers default to type 2 at fee 1 per transaction. Default h=900000.
- Lowercase aliases stand for distinct valid six-byte names, minted or unminted as specified. A(abc) means A holds three in order a,b,c with primary records owned by A in status 1. A() means count 0 and no list key. L[i..j] denotes a separate ordered range of distinct legal names. Unlisted accounts start without diamonds, with other parent-chain owners accounting for remaining supply.
- S(n) means numbers through n−1 were minted consecutively. Latest birth block ID H differs from its life gene G. Cumulative bid burn D=9×max(0,n−30001) assumes an original bid of 10 for each burn-era mint. S(1) has no predecessor. Default S=S(110001) with D=720000.
- M(n,F) is a single kind 4 transaction for number n and bid F. Default M=M(110001,10), type 2, immediately after coinbase with P paying and A receiving. Assume a fixed valid proof for each stated input with name z, raw gene material q, nonce and required message. Consecutive mints use y then z. Default prev is zero for the first and H thereafter. Explicit changes take priority. An earlier prerequisite failure requires no proof for unreachable later steps.
- Check only input binding and records. Supply the fixed expected Q0,Q1,Q2 values separately for their windows, independently of the node being evaluated. No proof or gene computation is required here. Execution details without separate specifications are current assumptions.

## Mint decisions and accounting

**DIA-R01** Kind 4 is TOP_ONLY, the sole top-level action without guards, AST or contract call entry. Declared minimum type is 2 and normal minting further requires exactly 2. The main type 2 signature binds the fee-inclusive version. The diamond recipient needs no separate signature. Raising the fee alone and signing again changes hash while retaining id. An existing on-chain id stops the transaction before its action. A fresh id still needs the next number.

**DIA-R02** Check recipient eligibility and transaction type, then require h divisible by 5, n=latest.number+1 and for n>1 prev=latest.born_hash. Empty windows leave the number unchanged. Given a valid proof check the declared name then require its primary record absent. Neither signer, bidder nor previous owner can waive uniqueness. With no predecessor the first number is 1. Only predecessor equality is waived.

**DIA-R03** Threshold changes occur strictly above the stated numbers. K is the current block ID, F original transaction fee, g the share paid to R and d=F−g. The table uses normally representable amounts. In general lower the unit code by one for R only when n>30000 and the fee unit code exceeds 1. Otherwise g=F. Both D records and transaction fee statistics use u238, so compare listed amounts multiplied by 10¹⁰.

| n | 32-byte message tail | g | Average burn v | life_gene binding |
|---|---|---|---|---|
| 1–20000 | Absent, read as zeros | F | 10 | Q0(q) |
| 20001–30000 | Required | F | 10 | Q0(q) |
| 30001–40000 | Required | F/10 | 10 | Q0(q) |
| 40001–41000 | Required | F/10 | V | Q1(q,K) |
| 41001 onward | Required | F/10 | V | Q2(q,K,encoded F) |

V=floor((D+d)/(n−30000))+1. The denominator counts burn-era samples. Include the current burn and add one even on exact division. Values exceeding Uint2 cannot be stored. P pays F, R gets g in addition to the block reward. Transaction pay, got and burn90 increase by F,g,d respectively. The bid total tracks the same burn without a second debit.

**DIA-R04** J(n) denotes the full write set for the new name. Both latest_diamond and diamond_smelt[z] hold (z,n,h,K,prev,recipient,F,nonce,v,corresponding Q). Set diamond_name[n]=z, diamond[z]=(1,recipient,0,empty inscriptions) and increment minted_diamond. Both the dedicated total and MintTotal.hacd_bid_burn_238 represent D+d. A zero increment allows the default dedicated key. Increment recipient count and append z. Later transfers affect circulating rights only.

For O retain birth, number and primary record owned by O but clear the balance, delete the list, increment blackhole_hacd_burn_count and emit a kind 4 diamond burn event. Ordinary transfers to O have no such exception. Reward addresses must use version 0. Only O is eligible among reserved addresses. ReservedLow32 requires 16 leading zero payload bytes with the final four bytes other than all FF.

**DIA-R05** After action and transaction success, normal admission checks the first mint's position and minimum price. Historical h≤600000 permits prior ordinary transactions. Later heights require index 1. There is no special minimum for n≤107000. Later numbers require original F at least the height's block reward, 8 at h=900000. Post-execution rejection still discards the block. Higher local bids may cause deferral, outside this table and distinct from permanent rejection.

## Transfer and batch decisions

**DIA-R06** Kinds 5 and 7 pay a named recipient from main, 5 transferring a single diamond. Kind 6 names both ends. Kind 8 pays main from a named source. Ordinary sources of 6 and 8 must sign. Resolve addresses before checking self-transfer. It cannot reorder holdings. A list contains 1–200 distinct legal names, each exactly six bytes from WTYUIAHXVMEKBSZN. For kinds 6–8 empty, duplicate, invalid and 201-item lists fail during list decoding. The cap applies per action.

**DIA-R07** Mainnet always enables ownership lists. For a valid batch T, decrement and increment endpoint counts by |T|. List byte length is six times count. Scan sender slots from left to right for members of T. Fill each match from the last item, shorten and check that slot again. Append T in request order to the recipient. Delete empty list keys. Change only owner in each primary record, preserving inscriptions, inscription height and status. Number, birth, latest and supply stay fixed. Sending [b,a] from abcde in one batch removes slot a first then b, leaving edc. Sending b then a separately leaves dec. Subsequent indexed reads can distinguish these equal holdings.

**DIA-R08** Determine deliverability for the whole batch. Wrong ownership of an existing normal primary record allows Revert. An unminted name gives NOT_FOUND with priority over wrong ownership. Use the first error within a class. A missing primary record with a birth record, unknown status, or disagreement among counts, list lengths and batch membership is a nonrevertible consistency failure. Underlying read or decoding failure aborts local processing. Uncaught top-level Revert rejects the block.

Type 3 Sel(T) is AstSelect(1,1) with main A trying kind 7 to pay C the list T then kind 5 to pay C only a. Only Revert permits the second attempt. Each snapshot attempt costs 40 gas. Ordinary diamond transfers have no extra9. Funds and gas suffice.

## Local anchors and limits

- Identity and scope use `docs/TRANSACTION-IDENTITY.md`, TOP_ONLY in `protocol/base/src/action/scope.rs`, HacdMintData and HacdMint in `protocol/protocol/src/mainnet/hacd/mod.rs` and existence checks in `protocol/protocol/src/exec/standard.rs`. Transfers use `protocol/protocol/src/actions/transfer/diamond.rs` and legacy_req_sign in `protocol/base/src/types/transaction/signing.rs`.
- Thresholds use `protocol/protocol/src/mainnet/consts.rs` and MAINNET_DIAMOND_MINT_RULES and BLOCK_REWARD_SCHEDULE in `mainnet/params/src/lib.rs`. Under `fullnode/mainnet/src/` see `params.rs`, `admission.rs` after_execute, `bidding/policy.rs` check_diamond_bid, `execution/diamond_mint.rs` execute_hacd_mint and `consensus/diamond/mod.rs` verify_diamond_reward. Transaction accounting uses `protocol/protocol/src/exec/accounting.rs`.
- Under `protocol/base/src/corestate/` see `diamonds.rs` DiamondBatch and hacd_transfer_revertible and `mod.rs` blackhole_engulf. Ordering uses DiamondOwnedFrame and drop_batch in `protocol/field/src/types/diamond_sto.rs`. See also `mainnet/exec-params/src/lib.rs` flags_at, `protocol/base/src/action_runtime.rs` select and `base/sys/src/error/classification.rs` is_fatal.
- Same-block double minting here covers competing transactions for the same number only. A proof for the next number depending on the current block's birth ID is not presumed available. Disabled lists, injected record conflicts and average overflow lack established mainnet constructions.

## Design review

DIA-R02 and DIA-013 expose a terminology conflict. The HacdMintData.prev_hash comment says previous life hash, while execute_hacd_mint compares latest.born_hash. With G≠H and correct number 110001, using G fails equality even though the number passes. A matching proof using H can pass. Specify the preceding diamond's birth block ID as the field meaning if retaining current policy. Keep life_gene a distinct record field and document first-number handling separately. DIA-013 stays ASSUMED pending that clarification.
