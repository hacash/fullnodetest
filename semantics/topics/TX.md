# TX · Transaction identity, authority and admission

[77 cases](TX.tsv) derive the result of full validation of an ordinary mainnet block from the candidate, parent state and signer roles. Historical heights construct boundaries without claiming that these transactions occurred. These are predictions, with no test or node execution.

## Reading the cases

Unless overridden, height h=900000, chain id 0, validation clock V=1900000000, block time V−2 and transaction time t=V−3. A valid coinbase for miner P comes first. M, A, B, C and Aᵢ are distinct signable addresses holding 100 HAC each. K is a contract, S a script. Other transaction identities are absent from the parent. Unspecified checks pass. Recompute affected signatures and Merkle commitments unless explicitly retained. Rows are independent. Actions at h share one transaction unless separated.

- Tn denotes type n, normally with single main address M. The first list entry replaces M. #i uses a zero-based index. Both `gas_max` and `ano_mark` default to 0. `sig[...]` gives the complete outer list, otherwise use the smallest valid set. Default fee f=0.0001 HAC takes three bytes. One zhu is 10⁻⁸ HAC.
- P1 is kind 1, M→B for 1 HAC. Q is kind 14, A→B for 1 HAC. Both default to inline addresses. E is `RequiredSigners`, G[a,b] is `HeightScope`, L is `ChainAllow`. Sel(x,y) is ordered `AstSelect(1,1)` stopping on first success. Selⁿ(x) nests n one-child selectors.
- I is transaction id, H its hash, X[I] its existence height under prefix `0x0a`. BASE includes X[I]=h, reward and applicable statistics. Add fees to business deltas. Ordinary transfers cost M f and pay P f per transaction. M also pays actual gas for T3. Two transactions earn just one block reward.
- Zero on chain after rejection includes rewards, fees and gas. The parent stays intact. Retry means a corrected candidate on that parent with fresh signatures as required. Observe full bodies, header, state and any available traces. Rejection need not leave a persistent receipt.

## TX-R01 Identity and fee versions

For ordinary transactions W=type‖time‖address field, A₀=two-byte count‖complete action encodings in order and Z=two raw tail bytes for T3, empty otherwise. Digest W‖A₀‖Z for I and W‖fee‖A₀‖Z for H. Both exclude outer signatures and include signatures encoded inside actions. Merkle leaves use H in block order including T0, whose I=H digests its full encoding. Check identity, fee version and outer signature completeness separately. Changing address representation or action order changes both preimages even for equal net effects.

## TX-R02 Type and height

Decode T0 through T3. Exactly position 0 requires T0. Each other transaction must have time ≤V and raw size ≤16384. T1 ends at h=33033 inclusive. T1/2 require `gas_max=0` and all ordinary types require `ano_mark=0`. T3 looks up the budget at min(gas_max,99) while retaining the raw byte in identity. Above h=200000 the fee encoding is limited to six bytes. Mainnet has no separate active numerical cap. Width is two bytes plus effective mantissa bytes, so adjacent mantissas 2³²−1 and 2³² straddle the limit. The SDK builds only T2/3, a separate constraint from historical block admission.

## TX-R03 Address roles

A first byte below 20 denotes an inline address. Mainnet admits versions 0, 1 and 5. List tag 20+n permits 1≤n≤235. Pointer tag 20+i permits encoding i≤235, but resolving requires i<n. A single address counts as length 1. The main address requires version 0 and excludes unknown-key system addresses with 16 leading zero payload bytes unless the last four are all FF. Remaining entries require signatures only as their roles dictate. Invalid recipient indices fail during endpoint resolution. Invalid required source indices fail during signer collection.

## TX-R04 Signers and declarations

M signs H for T2/3. Other signers and all T1 signers sign I. R₀ deduplicates M and resolved version-0 `req_sign` addresses from the whole tree except E. This includes conditions, both branches and children skipped after early success. E, when present, is unique and top-level, nonempty, resolved to distinct signable addresses with known-key status.

| Requirement | T1/2 | T3 |
|---|---|---|
| Static | Deduplicate main and required signable addresses, each needs at least one correct entry. E requires T2 or later. | R₀ and E disjoint, D=R₀∪E, size ≤200. |
| Extra entries | T2 merges overlap between E and R₀ but still validates E internally. | Raw list is exactly a permutation of D, unique by both public key and address. |
| Dynamic authority | Extra valid signatures may qualify. | Include required principals in D in advance. |

A builder replacing a signature for the same key differs from verifying a raw list. T2 overlap behavior is inferred from current declarations. Close-channel parties come from the ledger. For T3 add only missing parties to E when another action already requires one. TEX maker signatures are independent of the outer set.

## TX-R05 Count and size together

The signature list takes 2+97s bytes. At 169 entries this alone exceeds the limit. For a single address, three-byte fee, P1, n inline 21-byte E entries and n+1 signatures, size is 159+4+118n, where 159=1+5+21+3+2+26+2+97+2. Thus n≤137 for this family. An undersigned transaction can reach the D count check, although a fully signed 200-person transaction cannot fit a block's transaction limit. Replace E with an n-byte Blob and retain only M's signature for size 163+n.

## TX-R06 Precheck and scope

Distinguish decoding, layout with time and size, transaction precheck, preparation, actions and settlement. Precheck covers the T3 deterministic set, 1..200 top actions, TEX repetition budget and window, activation and whole-tree structure. Preparation checks the main address, fee length, historical type, signatures, duplicates and tail fields. Missing authorization precedes duplicate rejection. Existence and fee entries may be staged before a later action fails. Debit the fee last. Rejection discards all writes from the candidate.

| Origin | Conditions |
|---|---|
| Top | Exclude CALL_ONLY. Only requires one top action. Unique counts by kind. OnlyCanWithGuard requires top count=top guard count+1 and exactly one nonguard leaf in the tree. |
| AST child | Only AST, GUARD and CALL. Select adds 1 on a path, If including grouped selection adds 2, total ≤6. |
| Contract call | Only CALL and CALL_ONLY, subject to minimum type, activation and signatures. |
| Whole tree | Each node meets minimum type and flag requirements. Assume terminal classification for guard-only trees. Containers supply no business leaf. Top-level kinds 22/23 form at most one contiguous run. |

## TX-R07 Conditions and fallback

Mainnet requires no top-level chain declaration. Each applicable L must be nonempty and contain 0. G requires a≤h and either b=0 or h≤b. Missing a valid interval permits fallback. A reversed interval with nonzero upper bound is malformed. At top level a miss rejects the block. An AST can skip only recoverable failures. Each child attempt in the simple transfer examples costs 40 gas at the floor of 50000 u238 per gas, or 0.0002 HAC per attempt. This rate assumes the small fee f and no additional charges.

## TX-R08 Duplicate detection and historical exception

Read X[I] on the current branch including earlier writes in the block. An absent marker passes. An existing marker qualifies for an exception only when its stored height is 63448 and I equals J=`f22deb27dd2893397c2bc203ddc9bc9034e455fe630d8ee310e8b5ecc6dc5628`. Candidate height has no extra restriction. Other checks still apply. Success at k≠63448 replaces X[J] with k and removes eligibility. MODEL rows assume hypothetical states without inferring the historical transaction body or actual repeat height.

## Design review

- **Guard-only trees (TX-R06, TX-059/060).** The wording in `docs/CORE-TYPES-SPEC.md` near line 192 refers to top-level guards. The terminal predicate in `protocol/protocol/src/validation/level/mod.rs` near lines 118 and 245 requires at least one guard and zero nonguard leaves to trigger rejection. A wrapped G qualifies, while an empty selector supplies neither kind of leaf. Accepting the latter would write X and charge f for no business action. Specify explicitly whether this is an intended fee-only transaction. If the goal is to require business work, require a nonguard leaf and assess activation separately. TX-060 remains OPEN.
- **Signer capacity (TX-R05, TX-041–044).** The 200-person precheck ceiling cannot describe a usable signing capacity. Adding one more signer to the 16329-byte instance yields 16447 bytes with just 139 signers. Publish the count and encoded-size limits together and estimate final signed size before collecting signatures. Keep both validation gates distinct.

## Local sources

Paths start at the workspace root.

- `docs/TRANSACTION-IDENTITY.md` on identity and fee bumps, `docs/CORE-TYPES-SPEC.md` sections 4.4, 5.1, 7.1–7.5, 8.2–8.7.
- `mainnet/params/src/lib.rs` (`ADDRESS_ADMISSION`, `SIGNER_POLICY`, `MAX_TYPE3_SIGNERS`), `mainnet/mint-params/src/lib.rs` (`MAX_TX_SIZE`), `kit/chain/src/validation/block.rs` (layout and clocks), `mainnet/exec-params/src/lib.rs` (`protocol_rules_at`).
- `protocol/field/src/types/{addr_or_list,addr_or_ptr,amount/wire}.rs` (encoding), `protocol/policy/src/lib.rs` (`ReservedLow32`), `protocol/base/src/types/transaction/{signing,billing}.rs` (`deterministic_signers`, `verify_type3_signatures_exact` and canonical sizes).
- `protocol/protocol/src/actions/guard/{signers,scope}.rs` (`validate_against` and height predicate), `protocol/protocol/src/mainnet/channel/mod.rs` (open and close authorities), `protocol/action-derive/src/list/ast_{select,if}.rs` (`req_sign`), `protocol/protocol/src/validation/{facts,level}/mod.rs` (guards and topology), `fullnode/mainnet/src/execution/transaction_rules.rs` (`allow_duplicate`).
