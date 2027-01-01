# Decisions needed before freezing the oracle

The [OPEN projection](open.tsv) lists four cases with competing predictions across three issues. [ASSUMED](assumptions.tsv) contains rows with a provisional answer. A local source definition can explain an observation but cannot ratify a business rule. No decision below changes historical behavior. The proposed choices are for protocol review.

The [round 3 alternatives](ALTERNATIVES.md) derive both readings over 73 placements. The [field revisions](revisions.tsv) change no policy decisions.

## Explicitly open cases

### D01 · Does a root selection need any business leaf?

TX-060 and AST-029 each use a type 3 transaction containing a single Select(0,0,[]) and sufficient signatures and resources.

- Require at least one non-guard leaf and the candidate fails during admission. No fee, identity, or child attempt survives.
- Forbid only trees containing guards but no non-guard terminals and this tree passes. It has no guard either. Zero successes suffice, so the identity is recorded, BASE applies, and no child gas is spent.

The distinction between an empty top-level list and a nonempty tree with zero leaves matters. The current terminal condition in `protocol/protocol/src/validation/level/mod.rs` favors the second reading. The text about top-level guards in `docs/CORE-TYPES-SPEC.md` does not settle all nested cases. AST-005 and AST-028 both contain a business leaf without executing it. Requiring a leaf cannot guarantee a business effect. If the intended purpose is a structural rule, specify that directly. If the purpose is to require a payment, both alternatives fall short. Keep structural admission independent of later branch outcomes.

### D02 · What does the inscription fee width count?

INS-032 edits an eligible inscription. Supply enough HAC. A mantissa of 65537 at unit 246 requires three magnitude bytes and five bytes in the complete Amount. Including the header rejects before the edit. Counting only magnitude accepts, replaces the entry, starts cooldown and burns 655.37 HAC in addition to the transaction fee. Check payer, burn and next-height eligibility.

The description in `protocol/protocol/src/mainnet/inscription/validation.rs` uses mantissa length. Its predicate compares `Amount.size()`, which includes the header under `protocol/field/src/types/amount/wire.rs`. A serialization cap should define the exact bytes counted. An economic cap needs an explicit numerical bound because the exponent can vary. Recommend preserving the full-encoding interpretation for the current profile until the protocol adopts a versioned alternative.

### D09 · How much of a reserved RV64 output is charged?

IR-036 calls two kernels with input 17 bytes, memory 8 KiB, declared output 17 bytes, actual output 16. Both readings reserve 2+16+2=20 resource units per admission. The opening budget is 39+δ with δ exactly covering the intervening work.

- Charge actual output and the first costs 19. The next sees 20, starts and completes. Total kernel cost 8 compute and 38 resource units.
- Charge the maximum and the first costs 20. The next sees 19 and fails before starting. Reject the entire block.

Record the second admission balance and completed kernel count separately from net fees. The run comment in `hvm/rv64/src/lib.rs` describes maximum cost while `calc_exec` and the charge in `hvm/src/calc.rs` use actual length. Reserving capacity and settling actual output is coherent if the resource measures delivered bytes. If the resource pays for reserved capacity, the maximum is coherent instead. Specify the objective and treatment of aborted calls before freezing this case.

## High-impact interpretations to review

These cases have a working answer. The following questions concern why that answer should hold. The numeric order is stable across editions.

| ID | Discriminator | Working interpretation and review criterion |
|---|---|---|
| D03 | [DIA-013](../topics/DIA.tsv), n>1, previous birth block H differs from life identifier G | Predict H. The field comment in `protocol/protocol/src/mainnet/hacd/mod.rs` points to G, whereas `fullnode/mainnet/src/execution/diamond_mint.rs` compares H. Bind each candidate to its own valid proof. A G rule would change the predecessor predicate and dependent birth records. Specify whether lineage is anchored to a block or a collectible before resolving. |
| D04 | [HOST-001, 241, 361 and 601](../hvm/permissions.tsv) and the corresponding [sites](../hvm/sites.tsv) | Preserve root-only Main Edit authority for ACTION. Check Use(Edit) from P2SH, the state address in a script context and depth after CODE_CALL separately. Permission to load code must never silently authorize a debit or supply a storage owner. |
| D05 | [CODE-034–048](../topics/CODE.tsv), [L02–L08](../hvm/LIBRARY.md) | Resolve old and new dispatch before classifying a change. A new local override can replace an inherited provider. Require old Change for that override. Decide the stability guarantee made to indirect callers, especially with compatible ABI and different output. |
| D06 | [CHAIN-038 versus 043](../hvm/CHAINS.md), INT, AST and STORE | Specify which writes, identities, queue entries and refundable credits revert. Preserve work already spent, warm access history and consumed log capacity within the running transaction under the proposed rules. Require separate evidence for the fallback budget and absence of discarded callbacks. |
| D07 | [Finance](../catalog/FINANCE.md), CHN-024, PAY-038/039, GAS and BLK | Define the precision of principal, interest, miner receipts and aggregate statistics separately. State the rounding point, beneficiary and remainder. Require a reason whenever equivalent amounts can buy different rights or yield different payouts. |
| D08 | DIA-R07, ENV and TEX delivery | Order matters wherever a later call can observe it. Compare permuted lists, tail replacement after removal and split batches with the same owners. Specify canonical ordering or exact mutation order for every consensus-visible list. |
| D10 | [TX-012–014](../topics/TX.tsv), ordinary fee encoding | Section 8.6 of `docs/CORE-TYPES-SPEC.md` describes a lower bound. `protocol/protocol/src/exec/standard.rs`, `validation/facts/mod.rs` within the same crate and `mainnet/params/src/lib.rs` indicate a maximum of six encoded bytes above height 200000. Width seven passes this gate at 200000 and fails at 200001. Six passes at both. Add width five as a control for a proposed minimum of six. Keep this gate independent of D02 and fee affordability. |
| D11 | [CALL-012/013 and CODE-045–048](DESIGN.md), same read-only body, changed visibility | Under `hvm/src/contract/policy.rs` the external flag gates context-switching Edit calls. Decide whether a published interface guarantees this effect boundary or exclusive invocation for every effect. Changing it alters both callable sites and which future updates can pass readmission. |
| D12 | [CALL-036–038](../topics/CALL.tsv), DUP compared with CLONE | Define Pure separately from immutability of arguments. Require evidence of both the original and returned list, and of the value subsequently persisted by the caller. Any promise of deep isolation changes the predicted stored value for shared arguments. |

## Additional review questions from round 2

These questions have conditional predictions. The OPEN count remains four. Some belong to the contract's own business policy. Keep the source of the policy explicit.

| ID | Cases | What the review must decide |
|---|---|---|
| D13 | [CBK-059–065](../topics/CBK.tsv) and [CAP](../topics/CAP.md) | Distinguish registration eligibility from the resources needed to finish every callback. Is there an independent queue cap in this profile? The structural bound of 148 assumes no independent cap, immutable editions and the specified cache lifetime. Neither 148 nor a single measured threshold would establish a general settlement guarantee. |
| D14 | [LSE-008–010](../topics/LSE.tsv) | Specify whether a successful View read may persist elapsed rent or remove an exhausted record. All three projected probes can be Nil. Only the successful KEEP path deletes the stale physical record here. Define separately how a read-only external query projects the next height. |
| D15 | [MIX-015–016](../topics/MIX.tsv) | Define when the supply bound applies to user-visible holdings during clearing. Under the working rule, signed escrow balances temporary credits and must return to zero. The individual amount limit applies throughout. Requiring an account-only supply bound at every cell would exclude otherwise balanced trades. |
| D16 | [SIG-018/020/022](../topics/SIG.tsv) and [SET-005/006](../topics/SET.tsv) | Distinguish a transaction-wide vote from permission to spend and the policy of a particular receiver. Specify whether a deposit creates a fixed entitlement or a later release evaluates a fresh quote. The two release programs deliberately make different promises. |
| D17 | [NET-001–015](../topics/NET.tsv) | Specify whether rounding applies to each receipt, each transaction or a cumulative quantity. At six identical receipts the credited quote can be 0, 3 or 6. The choice belongs to the contract terms. The VM must preserve the chosen evaluation order and typed arithmetic. |
| D18 | [ERA-017/020](../topics/ERA.tsv) and [XIT](../topics/XIT.md) | Distinguish whole-program structural admission from a height rule checked when an instruction runs. Preserve the code profile and signed bytes for comparisons spanning activation. Record the earliest check that excludes the operation. |

## Questions from round 4

These are conditional design questions. The three questions blocking an OPEN decision remain D01, D02 and D09.

| ID | Cases | Decision to record |
|---|---|---|
| D19 | [MAP-053–056](../topics/MAP.tsv) | Should contract authors support old receipts until the first successful migration, or require an explicit migration before new sales? Describe the maximum payload at every intermediate save and the allowed readers for mixed revisions. |
| D20 | [DRN-104–108](../topics/DRN.tsv) | Does a reverted group restore the creation counter and registration identities while retaining compute and cold loads? Separate the count of successful creations in a live scope from cumulative attempted work. State whether earlier capacity reservation is an application obligation. |
| D21 | [CLM-025, CLM-039 and CLM-053](../topics/CLM.tsv) | Is the application promising a quote, a single closed award or an accumulating unpaid right? Define the scope of the paid marker, who funds the award and the required result when a receiver declines after the marker was provisionally advanced. |
| D22 | [ENT-012 and ENT-036](../topics/ENT.tsv) | Must every stored function be admissible with one packed argument, even when a replacement could provide additional operands? State what an offline success promises and which entry and activation profile bind that promise. |

## Questions from round 5

These choices affect the application contract or interpretation of a frame rule. They do not expand the four existing OPEN rows.

| ID | Cases | Decision to record |
|---|---|---|
| D23 | [RNT-001/002](../topics/RNT.md) | May a later outer write replace a completed nested debit? If every debit must count, define the independent amount owed and the permitted response to a changed value. |
| D24 | [BND-009/010 and 017/018](../topics/BND.md) | Which intent pushes are local after replacement? State whether inbound slots may be removed and whether the base consumes depth. |
| D25 | [LCK-007/031/057/074](../topics/LCK.md) | Is a right per script, per transaction across payers, or persistent across transactions? Identify the stage authorized to refuse a repeat and whether receiver execution is permitted on refusal. |
| D26 | [PRV-041/048](../topics/PRV.md) | Which instance supplies the binding quote when a script and an inherited function resolve the same library under different contexts? Is it acceptable for a previously usable approval to depend on a newly missing selector? |
| D27 | [FUS-004/005/029](../topics/FUS.md) | Should an independent receipt check stop the whole payment or offer a smaller alternative? Define its ordering relative to selection, the required historical quote and the callback that supplies each input. |

## Questions from round 6

These are decisions about the modeled agreements. The four existing OPEN cases retain their prior scope.

| ID | Cases | Decision to record |
|---|---|---|
| D28 | [CLR-033/035](../topics/CLR.md) | Can one leg become final alone? Define the allowed exposure at transaction and block boundaries and the authority for corrective delivery. |
| D29 | [MND-004/005 and 029/031](../topics/MND.md) | Does a mandate affect outstanding bills? Which votes must be present on the specific release, including payment to the original creditor? |
| D30 | [DUE-002/006 and 030](../topics/DUE.md) | What proves timely filing after recovery or re-creation of the record? Decide whether loss of evidence suspends the debt or changes entitlement. |
| D31 | [VST-001/047/070](../topics/VST.md) | Does re-pricing apply to a confirmed deposit? If one person receives too much, who must fund the other's shortfall? |
| D32 | [TTL-049/057](../topics/TTL.md) | Which owner and instant determine the award? Can a failed promotion cancel the underlying exchange? |
| D33 | [TAG-021/057/063/065](../topics/TAG.md) | Which order identity binds both parties after selection? At what point can disagreement still be resolved by paying the alternative? |

## Questions from round 7

These choices specify hypothetical application agreements. The four original OPEN rows retain their scope.

| ID | Cases | Decision to record |
|---|---|---|
| D34 | [RQA-001 through 004](../topics/RQA.md) | Which beneficiary consumes each nested reservation? Must every accepted sale leave sufficient capacity for the outstanding promises? |
| D35 | [GRT-025 and 065](../topics/GRT.md) | Can an earlier delegate act after renewal? Specify whether a failed earlier claim can change which later release must undergo final review. |
| D36 | [EVO-021, 035 and 043](../topics/EVO.md) | Must a quote remain valid at every confirmed head, at every internal use, or both? What authorizes repair of a permanent copy? |
| D37 | [ORD-001 through 010](../topics/ORD.md) | Does priority follow the winning booking order across transactions? Specify who may cancel a reservation and whether rebooking can restore its former priority. |

## Questions from round 8

These agreements are conditional application choices. They do not change the four OPEN predictions.

| ID | Cases | Decision to record |
|---|---|---|
| D38 | [UPR-001/002/004](../topics/UPR.md) | Does approval exercise a prior reservation? Which value must the new edition publish, and can an intervening overstated offer count as compliant after correction? |
| D39 | [PEN-012/014 and 064/068](../topics/PEN.md) | Which right expires at revocation? Does withdrawal follow the original invoice, and who earns a newly funded invoice when the originator lacks authority? |
| D40 | [ATM-029/030](../topics/ATM.md) | May payment for one serial support delivery of another? Decide when each order becomes binding and how to prove the effect of a refund. |
| D41 | [TRI-013/014/015](../topics/TRI.md) | Does capacity apply to all scripts jointly? Define the rate at booking and whether a full pool chooses an alternative or rejects the block. |

## Questions from round 9

These are requirements for the example agreements and their evidence. The four OPEN cases remain unchanged.

| ID | Cases | Decision to record |
|---|---|---|
| D42 | [LMR-R06](../topics/LMR.md) | Does the agreement guarantee the last fallback when the receiver changes size? Which image and fee assumptions support that guarantee? |
| D43 | [DMC-R01 and R04](../topics/DMC.md) | Must both acknowledgements persist, which form qualifies and who funds a late rent obligation after selection closes? |
| D44 | [RDM-038/056/062](../topics/RDM.md) | Must the cash option fund the final fee without a refund? What evidence connects the surviving deletion to that payment? |
| D45 | [RCL-001/009/017](../topics/RCL.md) | Which revision and owner owe the second increment? Can an agreement accept two overwriting writes or a call that only returns a constant? |

## Questions from round 10

These decisions concern application promises. No OPEN prediction has been resolved by the funding arithmetic.

| ID | Cases | Decision to record |
|---|---|---|
| D46 | [HFL-020/022/030/034](../topics/HFL.md) | Who funds the forward payment while the reserve is locked? Is the original right still usable after the failed block? |
| D47 | [EDT-001/002/008](../topics/EDT.md) | Which quote is owed after a selector changes owner? Does the later dispatch have to use the recorded quantity? |
| D48 | [RXP-001/009](../topics/RXP.md) | Must renewal already cover the actual generation at check-in? What evidence carries the original generation after a receipt is consumed? |
| D49 | [TWINX-0005](twins-10.tsv) | Which height establishes timely exercise? Must a later rejected request change the assessment of a confirmed delivery? |

## Questions from round 11

These are application agreements to review before treating a mismatch as a defect. The four earlier OPEN cases are unchanged.

| ID | Cases | Decision to record |
|---|---|---|
| D50 | [LIV-006/007](../topics/LIV.md) | Which remaining balance authorizes a booking? Must the caller reserve a later delivery payment before selecting a size? |
| D51 | [PIV-077/080](../topics/PIV.md) | Can either party accept a one-sided payment? Which record certifies both obligations after a selection restores an earlier group? |
| D52 | [RDR-010/049/077/078](../topics/RDR.md) | Which quantity binds after a nested call writes a new quote? Is a mismatch allowed to trigger a second offer? |
| D53 | [BOOKY-0017/0020/0023](settlements-11.tsv) | Can sponsor liquidity change the buyer's price? Must a retail fallback obtain separate approval and which messages govern the check? |

## Shared-state decisions

The [eight policy combinations](policies.tsv) preserve both outcomes of D01, D02 and D09. These additional questions concern business scope.

| ID | Cases | Decision to record |
|---|---|---|
| D54 | [DBL-001/002](../topics/DBL.md) | Which evidence preserves each named allocation after a receipt is cleared? |
| D55 | [RSP-014/032](../topics/RSP.md) | Does the proof bind the order as well as the destination and price? |
| D56 | [HND-059/060](../topics/HND.md) | Can approval revise a previously accepted order without new buyer consent? |
| D57 | [RID-008/042](../topics/RID.md) | Is a new validation required even if a copied decision happens to be correct? |
| D58 | [OBS-017/049](../topics/OBS.md) | Does a successful alternative without any delivery satisfy the application? |
| D59 | [QN-104](STABILITY.md) | At which published head may the sponsor release evidence, and must fulfillment remain true afterward? |

## Recording a resolution

Record decision ID, affected rules and rows, business objective, alternatives, distinguishing inputs, chosen outcome, rejected outcomes, scope by chain and inclusive height interval, supporting evidence, approver and version. Keep the prior edition. Re-derive dependent predictions, including projections, under the new scope. An unresolved premise blocks only the claims that depend on it. Missing observations, unreachable fixtures and undecided policy are different conditions. See [acceptance](../ACCEPTANCE.md).

