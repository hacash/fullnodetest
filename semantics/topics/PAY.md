# PAY · Ordered payments and account balances

[50 cases](PAY.tsv) derive the balance available after each action, the first failure and the changes that may commit with the block. Exact storage limits, error order, special addresses and counter conventions supported only by current declarations are marked ASSUMED where applicable.

## Reading the cases

- Default h=810001, full validation of an ordinary block, type 2, `gas_max=ano_mark=0`. X[…] is one transaction with main address X. Commas order actions, → starts another transaction in the same block, and h+1 starts a separate candidate. Identities are distinct, signatures complete unless stated, and the miner is separate. Ordinary addresses are distinct, signable, unreserved version 0. #i indexes the current transaction's address list from zero, with the main address first.
- A=n means n HAC. A=(n,s) adds s SAT. Unspecified components are zero. A new recipient may have no record. An otherwise unspecified main address starts at 1 HAC. Successful rows normally give final balances including the 1 HAC fee on each main address. BASE(X) debits X only once and includes standard block effects. BASE(X,Y) charges each respective transaction once. No extra gas is due. A rejected block restores the preceding state, including fees, events and transaction markers. Later spending may use another funded main address for fees.
- Enable transfer and burn events by default. Only these event types appear in the stated order. T denotes a transfer event and B a burn event, distinguished from account B by context. Z is the all-zero 21-byte address. R is exact cumulative `blackhole_burn`, U is `blackhole_hac_burn_238`, V is `blackhole_sat_burn`. Δ denotes increments. Unlisted business fields, counters and holdings remain unchanged.
- Earlier independent transfers can fund ordinary integer balances on mainnet. Genesis funds HAC. These payment actions can only move or consume SAT. No origin of positive SAT is established here, so positive starting SAT requires MODEL. An initial aggregate above the cap isolates a per-account boundary. HIST uses rules at the stated height without claiming that such a transaction occurred.

## PAY-R01 Direction and signatures

Resolve addresses before deduplicating principals. Ordinary private-key transactions require the union of the main address and all explicit sources. A repeated source signs once. Merely receiving funds or having a balance checked creates no signature requirement. Each #i must resolve in this transaction. Amount n is in the indicated currency.

| Direction | HAC | SAT | Debit | Credit |
|---|---|---|---|---|
| Send | 1(Y,n) | 10(Y,n) | Main | Y |
| Collect | 13(X,n) | 11(X,n) | X | Main |
| Directed | 14(X,Y,n) | 12(X,Y,n) | X | Y |

## PAY-R02 Funding every prefix

For each account and currency let b be the opening balance and dᵢ cumulative outgoing payments less actual receipts through step i. Append the main address fee as a separate HAC outflow at the end of its transaction. Ordinary transfers between distinct addresses require b≥max(0,d₁,…,dₖ). Check that each balance b−dᵢ is representable. Self-transfers and burns have additional rules below.

The largest prefix deficit sets minimum funding. Reordering the same net flows can therefore change admission. A type 2 main address can pay the fee from receipts within that transaction. It must settle before a later transaction can fund it. Any unhandled failure rejects the entire current block. Earlier confirmed blocks stand.

## PAY-R03 Balance floors

F(a,H,S,D,L) denotes `BalanceFloor`. Omitted trailing arguments default to zero or empty. Skip zero HAC, SAT and diamond count requirements. L is an ordered list of asset ids and minima. H cannot be negative. Require at least one effective constraint. Allow at most 20 entries in L with positive ids, positive quantities and unique ids.

After checking structure, compare current balances to minima in order H, S, D, L, treating absent balances as zero. Equality passes. A successful check reserves nothing. The top level cannot consist entirely of guards. Insufficient balances are recoverable and structural errors are hard failures. No enclosing branch catches either in these cases.

## PAY-R04 Same address and height

Check recipient eligibility first. For HAC self-transfers at a private-key address, heights below 200000 waive positivity and balance checks. At 200000 and above the amount must be positive and covered. Only check funds, without subtracting or emitting T or B. Other address classes cannot self-transfer HAC. SAT self-transfers are forbidden. HAC between distinct addresses always requires a positive amount. Type 1 ends at 33033, and SAT and F require at least type 2. Both sides of the self-transfer boundary therefore use type 2.

## PAY-R05 SAT amounts

K=2100000000000000. Between distinct parties require 1≤s≤min(source balance,K−recipient balance), with the instruction itself bounded by K. Check the instruction range first, then source funds, then recipient capacity. HAC and SAT settle independently without automatic conversion.

## PAY-R06 Exact amounts

m@u represents m×10^(u−248) HAC. Set x=1@224, y=1@223, z=1@209 and M80=2^80−1. Compare by value. For two nonzero operands, align to the smaller exponent and require mantissas and arithmetic to fit unsigned 128 bits. Strip decimal trailing zeros from nonzero results until the exponent reaches 255 or no zeros remain. A stored mantissa must fit M80, or 12 bytes including the two header bytes.

Assume a credit into a zero balance preserves the incoming representation and check that width separately. Each intermediate write must fit. Miner precision rounding is unavailable here. Subtracting x from 1 leaves 10^24−1≤M80, while subtracting y leaves 10^25−1>M80. Construct long mantissas in their original binary representation without simplifying them first.

## PAY-R07 Special destinations

P(j) is a version-0 address with 16 leading zero payload bytes and final four bytes encoding j. P(0)=Z can receive and consumes the payment. Values 0<j<2^32−1 are barred. P(2^32−1) is exempt from this restriction. Z starts empty and retains the default balance after success.

For successive HAC credits qᵢ and SAT credits sᵢ to Z, ΔR=Σqᵢ, ΔU=Σ⌊10^10 qᵢ⌋ and ΔV=Σsᵢ. Holdings plus exact burns conserve the amounts transferred. Integer statistics generate no change. With receipts enabled each transfer from a distinct address to Z emits T then B for the same amount. Disabling receipts preserves the accounting.

## Local sources

Paths start at the workspace root.

- Direction, topology and timing follow `docs/CORE-TYPES-SPEC.md` (`TransferIntent`), `protocol/protocol/src/actions/transfer/{hac,satoshi,execute}.rs` (action declarations, `exec_transfer`), `protocol/base/src/types/transaction/signing.rs` (`legacy_req_sign`), `protocol/protocol/src/exec/standard.rs` steps 5 and 7, and `protocol/protocol/src/validation/level/mod.rs` (`topology_facts`).
- Floors, heights and roles use `protocol/protocol/src/actions/guard/{balance,execute}.rs` (`BalanceFloor`), `mainnet/params/src/lib.rs` (`HAC_SELF_TRANSFER_BALANCE_CHECK_FROM`, `SIGNER_POLICY`), `mainnet/exec-params/src/lib.rs` (`protocol_rules_at`) and `protocol/policy/src/lib.rs` (`is_unknown`).
- Numeric limits and starting state come from `protocol/field/src/types/amount/{mod,arithmetic,wire,unit}.rs` (`UNIT_MEI`, `compute_unsigned`, `check_store_long`, `to_unit_u128`), `protocol/field/src/types/satoshi.rs` (`SATOSHI_MAX`) and `fullnode/mainnet/src/consensus/genesis.rs` (`genesis_state_rows`).
- Accounting assumptions follow `protocol/base/src/corestate/{balances,mod,reconciliation,totals}.rs` (`hac_transfer_revertible`, `sat_transfer_revertible`, `blackhole_engulf`, `HacReconciliation`, `total_record_blackhole_hac`). They imply no additional claim of SAT reachability.

## Design review

- **Equivalent amounts at first receipt (PAY-R06, PAY-038/039).** Under `compute_unsigned` a zero left operand returns the incoming amount unchanged. A first credit of 10^25@223 therefore needs 11 mantissa bytes, even though 1@248 fits and has the same value. Crediting an existing 1 HAC produces a compact 2@248. Specify whether first receipt must preserve representation, including the order of normalization and width checks. Retain the ASSUMED outcomes until that choice is confirmed.
- **Burn reporting (PAY-R07, PAY-042/043).** Two payments of 6@237 and one of 12@237 destroy equal HAC. With `total_record_blackhole_hac` converting each credit separately, U rises by 0 or 1 respectively. Use exact R for reconciliation and document U as the sum of individually truncated credits. Any change to cumulative rounding would change recorded counters and needs an explicit protocol decision.
