# Earliest refusal, unhandled exit and local interruption

Use [refusals.tsv](../../../verification/refusals.tsv) with [results.tsv](../../../verification/results.tsv) and the family readers. To rebuild the table from the package root after the primary, supplement, frame and checkpoint readers have completed, run

```sh
python3 -B tests/semantic/evidence/refusals.py "$JOURNALS" "$CHECKS" "$CHECKS/refusals.tsv"
```

The reader requires Python assertions. It takes the frozen ID and packet position, reopens the exact source line, checks its hash, and inspects the first failing attempt. It requires an unchanged publication boundary for refused candidates. For 2,178 primary records, the transaction stream is contiguous from zero and agrees with the block checkpoint. All 2,594 preceding attempts in these blocks completed without an uncaught failure. The 190 transactions after the stop never ran. A successful attempt before the stop does not publish its candidate state.

## Reading the boundary

The table has 2,206 refusals and two local interruptions. Frame descriptions run from the innermost unhandled error towards the outer entry. A frame label contains the entry, depth and code. `wrap` names the host operation, nested host code and propagated VM code. A dash indicates inapplicability or absence of an observation.

| Boundary | Cases | Interpretation |
| --- | ---: | --- |
| FAULT | 1,341 | An unhandled VM fault reaches the transaction boundary unchanged. |
| REVERT_TO_FAULT | 122 | A final unhandled revert becomes a fault at the transaction boundary. Preserve the rest of the diagnostic. |
| NO_VM_FAILURE | 566 | No uncaught failure in the final VM observation. Earlier or handled calls may have run. |
| NO_EXIT | 149 | Failure reported without a structured VM exit. Compare the diagnostic at both boundaries. |
| ADMISSION | 25 | Refusal checked at the admission boundary. |
| CONTROL | 4 | Separate signed budget or selected host and rebate settings. The control ID gives the precise input. |
| INJECTED | 1 | AST-041 stops on restoration failure in a disposable draft. |

Of the 122 propagated reverts, 103 came from Main and 15 from ordinary Abst boolean returns. Four crossed a host action as code 1. Another 439 true boolean returns are faults in special entries, including 375 Deferred, 61 Change, two Construct and one Append. The fault group also includes 34 unsigned bytes of value 1 and two byte strings containing 01. Retaining the type matters. In all 198 observed two-entry chains, the inner frame is at depth one and the outer frame at zero. Four propagate a revert and the remaining 194 propagate fault 604. A wrapped host code can be zero even when the outer diagnostic names a VM wrapper.

## How strong is each comparison?

- The reader takes exact VM error terms from the frozen path, rationale and observation, plus a narrow set of numeric grammars. It excludes named alternatives and validates the versioned code dictionary. It never turns every number in prose into a code.
- `DIRECT` (219) and `WRAPPED` (80) name the expected code at the corresponding boundary. Another two direct and one wrapped comparison use alternate controls. For `READ_CONTROL`, AST-040 uses 582 in the damaged snapshot and 581 in its independent read interruption. DIA-032 carries 581 directly. Both are local stops.
- `DIFFERENT` is IR-015. The reader requires the discrepancy to be reported by the results index. The Rust assertion and the primary results reader both fail. The diagnostic reader can pass when the evidence accurately records the conflict.
- `DOMAIN` (1,904) retains the family checks. There is no independent literal error name comparison in this column for those rows. Check the path, effects, signatures or other decisive condition specified in that family.
- As an independent sensitivity check the reader altered the error text, final kind, inner and outer order or return type where applicable. All 3,391 altered observations failed. These are changes to evidence in memory and add zero block executions.

## Family-specific stop checks

The [decision site index](../../../verification/decision-sites.tsv) unites the 2,208 frozen REJECT or ABORT predictions with the 2,208 observed refusals or local interruptions. They overlap at 2,207 IDs. DIA-019 lacks a second independent birth proof. Its ordered check reaches the predicted number mismatch on a prepared predecessor. INS-032 has an observed refusal and an OPEN prediction. The combined 2,209 records preserve 2,169 matches, one conflicting cause, 37 seeded refusals and both incomplete records.

All 1,904 DOMAIN rows in the literal comparison have a family-specific condition check. Source messages can distinguish failures in one release. Only the frozen cause and path carry the scope of the claim. Inspect the method, site, exposure of the event to the observer and qualifications before treating the stop as directly observed.

| Domain | Examination |
| --- | --- |
| [Ledger](LEDGER_STOPS.md) | 194 stops. Check admission, ID access, action and settlement order against 101 failure conditions. |
| [Assets](ASSET_STOPS.md) | 511 execution refusals, three admission failures, one local abort, the unbound number control and the open edit width. The reader adds 28 expanded comparisons. Some charge locations are inferred from measured budgets and prior work. |
| [Contracts](CONTRACT_STOPS.md) | 676 refusals. There are 636 ordinary agreements, 37 conditional seeded agreements, two draft cases with signed controls and IR-015. The reader preserves 58 blocked constructions when the accepted cases are included. |
| [Receivers](RECEIVER_STOPS.md) | 822 refusals. Check 648 VM sites, 173 protocol paths and the HOOK-037 host model. Equal code leaves multiple candidate identities in 167 cases. The reader infers 51 cleanup slots from order and verifies the failing actor. |

The four readers rejected 728, 866, 1,640 and 3,709 altered observations respectively. This adds 6,943 negative controls on top of the generic reader. No altered observation contributes a new primary count. The [join](decision_sites.py) requires all four domain tables and binds each site to its original ID, status, prediction and evidence class.

