# Diamond inscriptions in execution order

[Cases](INS.tsv) derive the combined effects of ordered lists, cooldowns, authorization and funding. These are expectations for review. Mainnet parameters and public fields define the baseline. State updates, charges and error classes without separate specifications remain assumptions underlying the DERIVED cases.

## Setup and notation

- H=1000000, ordinary valid block. X,Y,Z,U,V,W,J,K denote the first eight minted diamonds in order, in normal state with average mint price a=10 HAC. A,B,F are distinct ordinary signing accounts separate from the miner. X9 means A owns X with nine entries. @ sets last height h. Existing entries are (1,x0)…(1,x8) with ASCII content and corresponding lowercase prefixes for other diamonds. BY2 means B owns Y with two entries. Nonempty lists default to h=H−200, built by pushing once per 200 blocks starting at h−200(n−1). Empty lists default to h=0. Counts match this history.
- Sequences give height, transaction type and main address first. Commas separate actions within a transaction and // separates transactions in the same block. All required signatures are present unless varied. Type 3 signs exactly the inherent signer set plus disjoint top-level RequiredSigners shown as +B or +AB. Type 2 has a fixed 1 HAC fee. Type 3 fees and budget suffice under BASE. A trailing /q declares the protocol fee. q and related calculations use 0.01 HAC units (unit 246). P and E default to v=(1,ok). 00×k means k zero bytes. D,E,M indices start at 0. T(X,B) is kind 5 transferring X from main to B, decrementing and incrementing counts and updating the owner index while preserving inscriptions.
- X+v appends, X−i deletes stably and X[i]=v replaces. Ordinary writes set h=H. Clearing is explicit. G is the change in diamond_engraved. P,C,E,M,D,L denote changes to dia_insc_push, dia_insc_clean, dia_insc_edit, dia_insc_move, dia_insc_drop and dia_insc_live_diamond. A bare letter means +1.
- B(q) charges the main account q outside BASE, increases protocol_burn by the same amount and diamond_insc_burn_238 by q×10⁸. Only the listed changes and BASE survive success. Rejection discards preceding transactions, fees and events in the block. Follow-ups start independently from the result or original parent on rejection. With receipt capture, expect one inscription event per successful action and a payer burn event for that kind on positive amounts. Disabling capture preserves ledger outcomes.

## Rules

**INS-R01** Push 32 (P), Clean 33 (C), Edit 34 (E), Move 35 (M) and Drop 36 (D) can repeat at type 2 or 3 top level. Only E and M can appear inside AST, which needs type 3. Check placement even in skipped branches. Each current owner must be an ordinary signing address. Main must own the entire P or C batch regardless of extra signatures. E,M,D require each actual owner to sign while main pays.

**INS-R02** Check q against the minimum separately per action. Burn the full positive declaration without credit across actions. For each type 2 transaction with inscriptions, BASE includes 0.1 HAC to the miner and 0.9 HAC fee burn. Each successful type 3 inscription action adds 9 × encoded bytes in gas within BASE. E with v and q=10 costs 9×(2+6+1+3+1+1+2)=144 extra. M with q=0 or 20 adds 9×17 or 9×18 respectively. P and E content spans 1–64 bytes. Types 0–100 require each byte in 32–126. Types 101–255 allow binary. P and C require 1–200 valid distinct names.

**INS-R03** Push minimum f(n,a) uses length n before writing. Sum across the batch. Every touched diamond except for C needs H≥h+200. A P batch of k increments G once, P by k and L by the number initially empty.

| Existing n | 0–9 | 10–39 | 40–99 | 100–199 | 200 |
|---|---|---|---|---|---|
| f | 0 | 2a | 5a | 10a | Push forbidden |

**INS-R04** C bypasses cooldown, requires each list nonempty, costs 100a per diamond and clears lists with h=0. Increase C once and D by entries removed, decrease L by diamonds cleared. At H≥200 the same transaction can push again.

**INS-R05** E and D require 0≤i<n and cost a and 2a respectively, even at capacity. E increments only E. D increments D and decreases L only on last removal. Dropping the last entry still refreshes h. Empty list alone cannot determine the next eligible height.

**INS-R06** M requires distinct endpoints and an existing source index. Its only minimum is f(old target length, target average price). Move the intact item to the target tail and refresh both heights. Increment M once and change L by [target empty]−[source had one entry], using indicators. Total entry count changes by ΔP−ΔD because moves create no new inscription.

**INS-R07** Sₖ means AstSelect with minimum and maximum k. Charge 40 gas per attempted child. R is HeightScope(H+1,0), a catchable height mismatch. Missing the minimum reverts the group. The outer group may continue after undoing inner persistent changes and events while retaining spent gas. Hard errors such as cooldown failure reject immediately.

**INS-R08** Only E has a standard ACTION host entry, 0x22, limited to outer Main Edit. V₀ is ContractMainCall performing it there and exiting normally. V₁ performs it instead in a depth-one contract function without catching errors. Outer E uses owner authorization in the main transaction. Contract addresses cannot sign as owners.

**INS-R09** Protocol fee width remains open. The validation comment caps the mantissa at four bytes. The named check compares Amount.size to four, including the two-byte wire header. Only the disputed range is OPEN. Other rows satisfy both readings. Mainnet P preserves historical bytes via WireAmount. These examples use canonical encodings without treating noncanonical historical forms as current samples.

## Local anchors

- `mainnet/params/src/lib.rs` MAINNET_INSCRIPTION_RULES and AST_SNAPSHOT_TRY_GAS, plus `fullnode/mainnet/src/execution/diamond_mint.rs` calculate_diamond_average_bid_burn.
- Under `protocol/protocol/src/mainnet/` see `params.rs` InscriptionRules, `consts.rs` INSCRIPTION constants, `inscription/{mod,validation,records}.rs` declarations, check_protocol_cost and check_inscription_cooldown, `inscription/execute/` per-action fees and statistics and `receipt.rs` InscriptionMove and InscriptionEdit. Encoding uses `protocol/field/src/types/amount/wire.rs` Encode for Amount.
- Under `protocol/base/src/` see `action/scope.rs` ActScope, `types/transaction/{standard,signing}.rs` fee_got_view and deterministic_signers and `action_runtime.rs` select and extra_gas. Also see `docs/CONTRACTS.md` §18.3, `hvm/wire/src/catalog/standard.rs` ACTION, `hvm/src/hosts.rs` spec and `hvm/src/backend/host_actions.rs` TopOnly.

## Design review

INS-R09 changes a payer's outcome even when funds and owner consent suffice. At unit 246 the canonical mantissa 65537 takes three bytes, or five with the header. A four-byte total cap rejects before commitment. A mantissa cap accepts and burns 655.37 HAC under INS-R02. Specify which bytes count and include both two-byte and three-byte mantissas as boundary examples. To preserve the current named check, document the total-encoding interpretation. Any widening needs an explicit compatibility decision. INS-032 remains OPEN.

INS-R04 and INS-R05 also give two empty lists different clocks. With X1 and a=10, clearing for 1000 allows an immediate push while dropping for 20 leaves a 200-block wait. Document the clock reset as a distinct benefit of clearing so callers can quote both price and next eligible height from the chosen operation.
