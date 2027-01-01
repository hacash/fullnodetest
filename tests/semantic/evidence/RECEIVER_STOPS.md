# Receiver refusal paths

Run from `fullnodetest` after generating the primary results, refusal, supplement, receiver, witness and frame evidence.

```sh
python3 -B tests/semantic/evidence/receiver_stops.py JOURNALS CHECKS OUTPUT.tsv
```

`JOURNALS` contains the completed receiver, witness, frame and edition JSONL journals. `CHECKS` contains `results.tsv`, `refusals.tsv`, `supplements.tsv`, `receiver-cases.tsv`, `frames/cases.tsv` and `witnesses/cases.tsv.zst`. Use the matching indexes for that capture. The checker reads archived data and writes one TSV row per rejected receiver prediction, sorted by ID. An assertion failure identifies the offending primary ID. Preserve normal Python assertion checking.

## What the comparison found

The archived run agreed on the decisive failure in all 822 cases. The 696 cases classified as `DOMAIN` in the narrower literal-name comparison split into 523 VM sites and 173 protocol paths.

| Comparison | Count | Observation |
|---|---:|---|
| VM_SITE | 648 | Decisive VM entry and exit chain. Includes 107 failures propagated through a suspended Main ACTION. |
| PROTOCOL_PATH | 173 | Protocol refusal, including 41 VM-facing errors without an entry exit and 132 failures without a final VM diagnostic. |
| MODEL_DEPTH | 1 | HOOK-037 under the stipulated alternate host policy, paired with the earlier denial under ordinary rules. |

All 821 ordinary observations use signed strict execution. The comparison retains the catalog's scope and preconditions, including `ASSUMED` and `MODEL`. A successful comparison of the corresponding fixture cannot establish historical reachability or turn its assumptions into protocol requirements.

## Predicting a stop

`predictions()` selects `REJECT` rows from the 26 receiver topics in `semantics/catalog/cases.tsv` before the checker opens the observations. It reads the named frozen tables under `semantics/hvm` and expands the topic macros. The receiver fixture sources under `tests/semantic/receivers` determine concrete deployment ordinals, selectors, raw arguments and authorizations. Numeric VM codes and operand widths use the local HVM wire declarations. The assigned cause, transaction cut, entry order and secondary discriminators do not use result messages. The saved assurance index, when present, supplies an additional domain and row digest check.

The literal-name projection uses only `path`, `why` and `observe`, excluding the expressly absent depth error in HOOK-034. It independently reconstructs `frozen_terms` and `prior_comparison`. The 696 rows without such names still specify observable consequences through their topics and fixtures. Codes in those rows are derived encodings of those consequences. The catalog does not require a specific diagnostic string for every case.

| Topics | Main discriminators |
|---|---|
| HOOK, CBK, INT, SIG | Proof placement and capacity, signer set, duplicate registration, authority and ownership, entry permission, synchronous refusal, cleanup and nested errors |
| LIF, SET, BND, TAG, LCK, RLY | Parent dispatch, version change, binding errors, caught votes, retry order and the distinction between a failed transfer handler and a failed hook |
| ORD, GRT, PEN, MND, TRI | Frozen edge operation, registration collision, revision gate before Change and late refusal |
| LMR, DMC, DRN | First unpaid charge, paid vector, entry base and owner of the attempted cleanup |
| HFL, SGX, RID, RSP | Failed step inside a signed cut, reserve, missing proof, deposit, forwarding, final fee or late status |
| LIV, PIV, OBS, TIL | Live funds, typed reply or failed inquiry, selection minimum, message index and callback vote |

## Reading a row

- `expected_slot` is the transaction ordinal within the decisive block. Coinbase is zero. `expected_skipped` counts signed transactions after the failure. The checker verifies all earlier attempts, transaction markers, the final undo and unchanged publication. In 92 cases at least one prior regular transaction ran in the failing block. In 66 cases a signed suffix remained unattempted, totaling 79 transactions.
- `expected_order` records prepared roots in the failed transaction, including earlier rolled-back branches. `M` is Main, `K` is P2SH, `P Y` are PermitHAC and PayableHAC, `p y` are PermitAsset and PayableAsset, `D` is Deferred and `C` is Change. `none` means no body prepared. A pre-body load or selector failure can still have a VM exit. Ordinary nested frames are counted in `observed_frames` and excluded from the root sequence.
- `expected_code` is the inner code. `code` is the reported outer code. `via_action` names the suspended transfer kind. The checker compares both exit records, error versus revert, the actual inner status and any disappearance of that status in the outer wrapper. It distinguishes `Bool(true)` from `U8(1)` even when both statuses print as one. `observed_location` identifies the frame and byte offset of the decisive operation or a separate load, resolution or entry base.
- `expected_nonce` is the deployment ordinal of the failing contract. All 498 such exits match their derived addresses, including inherited selectors. The 37 lock exits use the signed proof and, for ACTION, the suspended transfer's source. `observed_actor` comes from the innermost exit.
- `branch_checks` records stronger per-case tests. The 418 rows with `expected_votes` compare the full sequence of prepared root returns. `N F T U` mean Nil, false, true and U8(1). `!` means the root did not issue a return event. This can happen when a nested entry stops the caller. A dash omits that additional whole-sequence prediction. The decisive exit is checked separately. Typed checks include 88 exact sequences of live HAC reads, all 55 OBS input sequences, lock witnesses and payment arguments.
- `meter_check` distinguishes compute, resource, storage and transaction shortfalls. The LMR and DMC checks reconstruct the first attempted increment before accounting for paid unwind. `TX_short` and `unwind_C` are calculations from frozen charges and paid vectors. Multiple missed steps need not emit separate diagnostics. DRN END exhaustion also checks the reported secondary base failure. An attempted base after a normal body can itself be the decisive fault.

## Limits and negative controls

`observed_order` is based on the actual programs, their opening arguments and the contract images available at the decisive transaction. The checker retains multiple candidates for identical bodies. Brackets mark ambiguous selector symbols. In 167 rows a body admits multiple owners or roles, including 72 with multiple possible symbols. Typed arguments, handler records and the innermost exit give additional discrimination. The earlier bodies alone cannot establish unique identities. The 51 `queue_inferred` values follow from registration order, paid capacity and the attempted callback ordinal. The owner is checked directly. The captured ID is not exposed by the Nil-only cleanup program.

HOOK-037 has no ordinary focal frame for the stipulated depth limit. The alternate record exposes two frames, two action sites and a depth refusal with code 407 wrapped as 604. The identical signed packet under ordinary host policy stops at ActDisabled 223, also wrapped as 604. The checker asserts both causes and keeps the ordinary denial separate from the model result.

For each ID the checker rejects altered data in memory. The archived run rejected 3,709 mutations covering skipped transactions, displaced entries, changed nested codes, opposite status types, earlier votes, wrong owners, altered inquiry inputs, missing cause details and changed gas demands. These are tests of the evidence comparisons. They add no signed cases. Reversing journal iteration while preserving source coordinates gave byte-identical sorted output.

