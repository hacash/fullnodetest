# Paired evidence for the review controls

Run from the fullnodetest package directory with Python assertions enabled.

```sh
python3 -B tests/semantic/evidence/controls.py JOURNAL_DIR OUT.tsv
```

The frozen `semantics/review/controls.tsv` has **52 rows** after the header. The audit exports one row per rule in that order. The base index reads five original journals in JSONL or Zstandard format. The additional evidence columns use five more streams when present. Large sweep and projection journals are outside this audit.

| Journal | Rules | Distinct records | Ordinary sides | Conditional sides | Parameter sides | Draft sides |
|---|---:|---:|---:|---:|---:|---:|
| semantic_ledger | 14 | 15 | 24 | 4 | 0 | 0 |
| semantic_accounts | 2 | 2 | 4 | 0 | 0 | 0 |
| semantic_assets | 13 | 13 | 25 | 0 | 1 | 0 |
| semantic_contracts | 12 | 15 | 18 | 2 | 0 | 4 |
| semantic_receivers | 11 | 16 | 22 | 0 | 0 | 0 |
| Total | 52 | 61 | 93 | 6 | 1 | 4 |

## Reading the output

The left and right inputs come from the frozen table. Each side identifies the journal case, one-based line, SHA-256 over the uncompressed line including its newline, record level and observation mode. The zero-based coordinates name ordinary blocks, explicit parameter packets or specific draft traces. The wire digest refers to the complete candidate bytes. The two IR-R09 draft rows instead identify their common signed Main bytes. The original CODE-R10 cache substitution uses a disposable draft.

Each block history lists heights, outcomes, gross and charged gas summed over each accepted block, publication checks and the first refusal. A dash indicates that a rejection has no published gas receipt. The experiment may still have measured work before the refusal. A comma separates consecutive block observations. Two SET controls involve multiple blocks. Across all sides the focal histories contain 57 admitted and 46 refused candidates. Repeated setups, probes and auxiliary siblings are excluded from those counts.

The selectors fix IDs and positions before any verdict checks. The audit rejects duplicate or missing IDs, failed assertions, missing branch data, inconsistent openings, incorrect continuation heads, changed verdicts, missing reasons and gas discrepancies. It reconstructs both publication digests from raw states and deltas when a block commits. Refusals require an unchanged published state. It checks accounting, receipts and branch-specific observations. Receiver markers provide extra coordinates and cannot stand in for a candidate. The checks consume the journals produced by the authenticated tests. Python does not rerun the node or reauthenticate signatures.

## Evidence boundaries

- **46 pairs with two BLOCK sides in the base index** use ordinary detached candidate execution. Openings can include supplied balances, rights, heights or editions. These tests do not establish a complete historical path to every opening. TX-R03 uses correctly signed malformed bytes and stops at decoding.
- **Three pairs with two CONDITIONAL sides** also execute ordinary candidates. TX-R08 stipulates a historical marker before testing the exceptional transaction. PAY-R05 and CALL-R08 use positive SAT endowments. CALL-R08 also checks the corresponding HAC requests separately.
- **STORE-R06** compares an explicit PARAMETER engine with positive free allowances against the ordinary engine. Both consume the same opening and signed bytes. The left packet lives in `model_blocks[0]`. Its record also contains ordinary controls.
- **CODE-R10 and IR-R09** have two DRAFT sides each. CODE-R10 changes the digest at a fixed revision and length. The local charges show a single cold reload. IR-R09 checks the reservation at 19 and 20 resource units against the same signed Main. Both cases have successful setup blocks. No setup block is counted as a focal trial. D09 remains open.

## Additional checks and limits

The assertions in `ledger/more_controls.rs` are part of `semantic_accounts`. The test filter `more_controls::` runs only these two groups.

- AST-R05 uses `CONTROL.AST-018` at positions 0 and 1. Both openings have empty B and the same signed interval ending at 900000. The candidate at 900001 is independent of the successful first payment. Both traces charge 120 for three attempts. A threshold-1 sibling at 2 publishes payment at path [0,2] and selection mask 04. The failed threshold-2 candidate has one successful child and no surviving payment. The supplemental overlay also records the credit followed by rollback.
- BLK-R03 uses `CONTROL.BLK-016` at positions 1 and 2. Position 0 isolates the reward-only burn. The audit reads both distinct burn receipts with sources at the coinbase and fee posting, verifies the 1.01 HAC total and checks zero-address author rejection at 57600.
- AST-R02 uses AST-027 and AST-028. The successful sibling inside AST-027 must agree with the signed AST-028 request, changes and charged selection. GAS-R09 reads both miner balances, the dust counter and the later debits. The latter probes add a separate sponsor balance on each branch.
- SET-R01 binds SETTLE-028 under SET-055 and auxiliary SETTLE-020 under SET-020. SET-R04 binds SETTLE-132 under SET-022 and SETTLE-148 under SET-023. For the latter pair the concatenated signed ordinary transactions must be identical across the cut.
- CHN-R02 exposes both successful debits and the overflow rejection. MIX-R01 has two different residual failures. The solvent sibling at 2 publishes both directed SAT movements. The separate ledger traces below include the temporary writes on rejected branches. Hidden intent slots, live counts and cache occupancy are checked through observable lookups, registration results or charges.

The output carries the original limitation and the evidence qualification separately. For implementation details see the paired sections of `assets/NOTES.md`, `receivers/README.md` and `contracts/CONTROLS.md`. Their paths are relative to `tests/semantic`. This index covers review controls only. It does not change any primary decision, open issue or recorded discrepancy.

## Supplementary evidence

The base columns keep their original coordinates and classifications. Each side can additionally have an `extra_` journal, case, line, line hash, mode, coordinate, wire hash, result and observation. A blank mode means no supplemental stream is mapped. Small reproductions may omit a stream. In that case the mode reads NOT_SUPPLIED and only the base evidence counts. If a stream is supplied, the audit requires its complete mapped subset and verifies both sides. The full run contains **46 additional side observations across 23 pairs**.

| Source | Rules | Mode and checks |
|---|---|---|
| semantic_kernel | IR-R09 | SIGNED on both sides. Compare the second Main bytes against the signed draft. Check the preceding Main's calibration, independently recompute g/c/r and verify both strict decisions. |
| semantic_editions | CODE-R10 | FRESH_SIBLING on both sides. Recompute digests from the two stored images and verify the one-byte body difference, read transactions, returns and charges. |
| semantic_provisional | CHN-R02, MIX-R01 through MIX-R04 | LEDGER_TRACE for ten sides. Decode raw temporary balances, check reads, writes and event order, then compare with the original execution. |
| semantic_witnesses | AST-R02 | Two OVERLAY observations. WITNESS.AST-027 and WITNESS.AST-028 refer to the original pair. |
| controls/semantic_witnesses | All fifteen pairs with CONTROL.* IDs in semantic_accounts or semantic_ledger | Twenty-eight OVERLAY observations plus the two ADMISSION markers for TX-R03 left and BLK-R03 right. |

IR-R09 uses block 2 of KERNEL.IR-034 and KERNEL.IR-034.R20. The two independently signed padding actions give g=500 and c=200 with r=19 or 20. The first rejects before startup. The second admits the reservation, uses 196 cycles in the isolated calculation and charges 19 resource in the installed engine. The base DRAFT pair remains available to compare requests without padding. The extra SIGNED pair establishes strict reach for both headrooms. D09 remains an open policy decision.

CODE-R10 uses blocks 2 and 5 of EDITION.CODE-052. Identical signed reads on separate revision-1, 613-byte images return 8 and 3. These histories start cold. Only the original draft substitutes the digest while the table is already warm. See `contracts/KERNEL.md` and `contracts/EDITIONS.md` for the related controls. EDITION.HOOK-037 and EDITION.IR-015 have different inputs from the paired anchors. Neither supplies a side here. The rebate model concerns GAS-R08. The ledger pair GAS-R09 concerns dust at the miner and is independent.

### Temporary ledger writes

The provisional asset runs reconstruct each supplied opening in one layer. Parent and child snapshot IDs can differ because the sequence of construction layers is different. The audit requires exact equality of all other packet fields, including the signed wire, block hash, publication opening and closing digests, changes, receipt and error. Temporary writes do not imply publication.

- CHN-R02 shows the A debit first, then B. In units of 10⁻¹⁹ HAC the debits are 20000000000000000000 and 1 on the failed left, 10000000000000000000 and 1 on the admitted right.
- MIX-R01 shows M at 0, 3 and 0 SAT in both refusals. Neither attempt writes the diamond. The residuals follow from differences between opening and provisional balances.
- MIX-R02 and MIX-R03 measure the high points of Y and X and the order of the asset lists. The implied negative clearing amounts follow from supply and holdings. The observer has no access to the private clearing accumulator.
- MIX-R04 checks the failed lookup before any provisional registration. On the successful side, issuance precedes the sale. The observer sees the owner change and the credited balance read at the floor.

For the two witness streams the observer coordinate names a note at the same index as the original block. The wire hash refers to the original candidate. Each observation binds its decoded header hash, ordinary transaction span, action bytes and verdict. The checker replays reads and writes against the original opening and tracks save, commit and undo events. It requires the full state after freeze to agree with the admitted changes. A refusal undoes the attempted transaction. The enclosing candidate is discarded. The original publication check independently verifies the unchanged parent. The two admission markers have no ledger access trace.

AST-R05 first writes B from 0 to 2 HAC on both sides. TX-R04 first writes its recipient from 100 to 101 HAC on both sides. In each pair only the admitted side retains that credit. TX-R08 reads the historical 63447 and 63448 markers. PAY-R03 records the attempted payment and the presence or absence of the later lookup. PAY-R04 checks the contract balance reads, PAY-R06 the two debits before the overflowing credit, and ERA-R05 the asset split before channel close. These side observations make the discarded work visible separately from the published receipts.
