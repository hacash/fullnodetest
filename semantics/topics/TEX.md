# TEX · Exchange, repetition and segment settlement

[44 cases](TEX.tsv) derive the first rejection point or the unique delivery result from ordered authorizations, block context and opening holdings. They assume strict current mainnet block admission. Fast synchronization uses a separate trust path. No node or tests were run.

## Inputs and notation

Default chain ID c=0 and height h=802500. Each row has one Type 3 transaction unless specified. T1 and T2 denote separate transactions with distinct valid outer identities. Read cells in comma order and top-level actions left to right. A[…] is a kind 22 bundle authorized by A. A×t[…] is kind 23, executing that entire list for t rounds. The prefix `n*` repeats one item n consecutive times. M is the primary transaction account. @ denotes pointer 0, @1 pointer 1 and a letter denotes an inline address. M→A Z2 is an ordinary transfer.

A, B, C and M are distinct ordinary mainnet signing accounts. Bundle authorizations and outer signatures are separately complete. The miner is distinct. M starts with 100 HAC and fee 0.01 HAC. Use gas_max=0 for no gas and 70 when gas is required. Row-specific inputs take precedence. Other relevant opening balances default to zero apart from fees. Preserve unmentioned rights and evaluate conditions on the balance actually visible at that step.

Z denotes zhu, with 1 HAC=10⁸ Z. S denotes satoshis. X and Y are atoms of issued serials 1025 and 1026. Supply covers opening holdings with any surplus held by unrelated accounts. D is actual diamond count, P projected count. Lowercase names a,b,… and d1…dn stand for distinct, normally minted diamonds in the specified order. D{ab} means a name list. Mainnet maintains each diamond's owner record, account count and holding list together. Start them consistently and check all three on ownership changes. Require recorded events only with TEX receipts enabled. Rejection traces are diagnostic.

## The 34 cell IDs

Read [wire IDs](../catalog/tex-cells.tsv) in column order. A minus means the authorizer pays into escrow and a plus means the authorizer draws from it. A directed payment `>B` pays B and a directed draw `<@` takes from M. Comparisons put the authorizer's balance or named environment value on the left. Cell IDs and action kinds belong to separate namespaces.

| Quantity | − / + | ≤ / ≥ / = | Directed pay / draw |
| --- | --- | --- | --- |
| Z | 1 / 2 | 11 / 12 / 13 | 29 / 30 |
| S | 3 / 4 | 14 / 15 / 16 | 31 / 32 |
| D | 5 names / 6 count | 17 / 18 / 19 | 33 / 34 both names |
| X or Y | 7 / 8 | 20 / 21 / 22 | 35 / 36 |
| h | — | 23 / 24 / — | — |
| Chain c | — | — / — / 25 | — |
| P | — | 26 / 27 / 28 | — |

## Rules

**TEX-R01 · One segment.** Allow one contiguous top-level segment in Type 3, mixing 22 and 23. Precheck rejects second segments and TEX inside AST, even in unselected arms. Execute actions in order after outer gas escrow. Settle the segment once before the next ordinary action or at the end of the action list. Then complete remaining actions, finalization, gas refund and fee debit. Any failure rejects the block and leaves no block writes, charges or successful receipts. The next transaction starts with fresh escrow and cannot balance its predecessor.

**TEX-R02 · Reconciliation.** For each fungible unit at each prefix compute escrow L=Σdeposits−Σwithdrawals, with opposite simultaneous account changes. L may temporarily be negative. User balances must remain funded and representable at every step. Transfers must be positive. The per-cell Z limit is 10¹⁶. Both a single S transfer and an S balance are capped at 2.1×10¹⁵. Track assets by distinct nonzero serial. Require issuance for conditions, deposits and withdrawals. Missing holdings read 0, zero balances remove entries, and at most 20 asset types may coexist per account. At settlement first require zero Z, S and D count residuals, then zero per asset serial in ascending order, then deliver diamonds. A different serial, another currency or a directed payment cannot cancel a residual.

**TEX-R03 · Conditions.** Reread the authorizer's current value at each cell. Bounds are inclusive. Equality compares numeric values with no rounding of fractional Z. Use current block height h and chain ID c. Signing time cannot substitute for h. Conditions cause no movement and a passed condition places no retroactive constraint on later changes. Stop at the first failed condition without skipping cells.

**TEX-R04 · Directed transfers.** Move funds immediately. Require eligible ordinary signing addresses and exclude the authorizer, settlement address, system accounts and contracts as counterparties. Pay to @ or a static inline address. Draw only from @. Even inline M resolving to the same address fails that form requirement. Directed transfers bypass L and ordinary transfer hooks. These expectations follow endpoint rules, which narrow the broader description of eligible sources as transaction signers.

**TEX-R05 · Booking diamonds.** Escrow records pending names and counts. Each −D validates current ownership of 1–200 names. No name may be booked twice in the segment. Each +D requests 1–200 with cumulative limit 10000. A repeat also prechecks t×Σrequested counts for its own bundle against this limit. For account i, Pᵢ=Dᵢ−pending paymentsᵢ+pending receiptsᵢ. The intermediate result is signed. Directed transfers change D and preserve pending records. P grants no title to a specific name or early disposal right.

**TEX-R06 · Delivery.** Flatten payment records into ordered list F. For receipt cell j requesting qⱼ, let s₀=0 and sⱼ=Σₖ≤ⱼ qₖ. Assign positions sⱼ₋₁+1 through sⱼ of F, counted from 1. Within each slice merge adjacent runs of the same payer. Keep receipt-cell boundaries. Recheck deliveries against the same state before any delivery writes, including self-delivery. Self-delivery emits a record while preserving ownership and list position. Otherwise transfer from original payer to recipient in order and append names as received. When enabled, successful movement cells produce TexEscrow or TexDirected with zero-based round and cell numbers. Conditions occupy cell indices without movement events. TexDelivery occurs only at segment end.

**TEX-R07 · Repetition.** Authorization fixes the address and ordered cells. The outer transaction, choice of 22 or 23 and repeat count are separate. Kind 23 wire form requires t≥2 and excludes cells 5, 33 and 34. Mainnet disables 23 for [800000,802500), leaving 22 available. Require t≤200, t×n≤1024 per repeated bundle and Σ₂₃(t×n)≤1024 per transaction, with n cells per bundle. Count non-23 top-level actions plus Σ₂₃t against 200. Kind 22 consumes no repeated-cell allowance. Each round inherits balances and pending deliveries and rereads its conditions.

**TEX-R08 · Gas.** Let p=1+Σcell byte lengths, including the first list length byte. Cells 7, 8, 35 or 36 put the entire action in the asset transfer tier. Asset conditions alone do not. BASE(g) includes net settlement of the listed gas g once. Kind 23 requires positive budget and prepays the entire bundle before checking its authorization or executing its first cell. Kind 22 pays its applicable surcharge after successful action execution. Fold64 below 32 takes one byte, 1025 takes two and @ takes one.

| Kind | Without asset transfer | With asset transfer |
| --- | --- | --- |
| 22 | 0 | 9(120+p) |
| 23 | (t−1)p | 9(120+tp) |

## Limits and local references

The 16384-byte transaction limit and six bytes per paid name allow at most 2730 names even ignoring all overhead. Repetition can express 10000 requested diamonds but a single transaction cannot supply matching names. The 60000 payment cap cannot bind first on mainnet or replace the 200-name cell limit. Historical windows describe rules at their heights without claiming such transactions occurred. SAT examples close from zero holdings and assume no positive mainnet SAT source.

- See §§4.4, 8.4 and 8.6 of `docs/CORE-TYPES-SPEC.md`, rules 20, 23 and 74 of `docs/VM-ARCHITECTURE.md` and the authorization and repeated totals sections of `sdk/docs/README.md`.
- Mainnet limits use TEX_* constants, TX_ACTIONS_MAX and MAINNET_CHAIN_ID in `mainnet/params/src/lib.rs`, MAX_TX_SIZE in `mainnet/mint-params/src/lib.rs` and the length check in `kit/chain/src/validation/block.rs`. Field definitions are in `base/field/src/types/fold64.rs` and `protocol/field/src/types/{asset,balance,satoshi,diamond/list}.rs`.
- For cell_id, validate_repeat_bundle and expansion see `protocol/protocol/src/actions/tex/{cell,mod,codec}.rs` and `protocol/protocol/src/validation/facts/repeat.rs`. For precharge, endpoints, projected counts and FIFO slices see `protocol/protocol/src/actions/tex/exec/{mod,apply/directed,apply/conditions,apply/escrow,settlement}.rs`. Also see TexLedger in `protocol/base/src/execution/tex_ledger/mod.rs` and delivery checks in `protocol/base/src/corestate/diamonds.rs`. Details without an independent specification remain assumptions pending confirmation.

TEX-014 uses one funded zhu so the ordinary transfer could finish if the unissued asset were treated as an empty balance. See [the ledger review](../review/LEDGER-CHALLENGE.md) for additional isolating controls.

## Design review

- **Payment limits have two descriptions.** Under TEX-R05, 50 requests of 200 pass the count check and fail only at settlement with no payments, whereas 51 fail before the first round (TEX-034–035). The separate 60000 payment cap is described per DiaPay in the mainnet parameter comment. TexLedger.check_diamond_pay applies it cumulatively. The current byte limit masks that distinction. Specify the cumulative scope explicitly before considering larger transaction sizes and show the byte limit alongside the request quota.
- **A projected count does not identify a deliverable name.** In TEX-025, B has P=1 and D=0 and cannot send a to C. In TEX-027, A can temporarily transfer and recover a before successful settlement. TEX-R05–06 require actual ownership for directed payments and a fresh check at delivery. Display actual names, projected counts and pending commitments separately. Replacing ownership checks with the projection would change both the timing and meaning of delivery.
- **Per-round amounts and totals differ.** In TEX-038 one authorized 1Z list used once and then twice transfers 3Z. In TEX-040 the second round instead fails a balance condition and reverses the first. Under TEX-R03 and TEX-R07, repeated totals describe the all-rounds-success outcome. Present the round count, total on success and conditions that will be reread together in transaction review.
