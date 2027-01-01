# First-capture ASSET and STORE cross-check

Use the original completed journals and the corresponding results, witnesses and frames tables. Run from fullnodetest with Python assertions enabled.

```sh
python3 -B tests/semantic/evidence/asset_crosscheck.py JOURNALS CHECKS OUTPUT.tsv
```

Each of the 74 rows identifies the unmodified original by ID, line and digest. This is an additional check on specific predicates. It neither changes primary classifications nor folds later supplemental tests into the original captures.

## What is checked

* **ASSET** reconstructs the ordered issuance, payment, floor and nested action bytes from the frozen sequences and metadata. It binds the transaction primary, signer sets, opening HAC, prior sponsored issues, the prior burn and occupied slots. Transaction time and signature verification belong to the original admission and witness checks. The script compares every provisional business balance and registry mutation in sequence, including the two Z credit-and-clear cycles and the failed 21st slot. It distinguishes reverted actions, earlier unpublished transactions and frozen changes. For accepted histories it also compares the ordered event bytes and the exact VM metadata and balance query results. Opening amounts are whole HAC. The posting list uses whole HAC or atomic counts per serial.
* **STORE** checks the opening funds, the T and eleven-transaction U setups, service order, storage operands, typed results, interruption points and selected intermediate writes. It binds the named storage charges in the successful diagnostic meter to receipt gross and net gas. It reconstructs deploy and update lengths, prices, budget usage and the 65-block depletion history. Prices are in u238. An offer is written as raw size followed by `@` and the submitted payment. A rejected offer is not a posted payment. STORE-041 and STORE-042 are conditional custom-parameter observations.
* **Links** give block index, relation and outcome. Child and sibling require identical full opening bytes, a matching parent identifier, the correct predecessor hash and the prescribed height. A jump preserves state while skipping intermediate heights. An adjustment explicitly enumerates changed opening keys. The metadata reader adds exactly one 100 HAC observer. The first ASSET-011 repair changes A from 8 to 9 HAC. The separately verified grant history is in [NEXT](NEXT.md).

## Qualifications

The original STORE-008 continuation reads retained state after an empty block. It lacks the two named H+1 SGET calls. STORE-011 uses Edit SGET and SLOAD in the successful sibling, so it cannot establish the stated View SSTAT continuation. ASSET-016 adds a floor and changes transaction time when restoring the missing signature. Signed reads and stored values do not check the external formatting, filter or API responses in ASSET-019, ASSET-029, ASSET-032, STORE-014 or STORE-021. STORE-029 shows the transient operations and later restored values. The discarded VM child writes were never flushed to the store overlay. Its temporary rebate can be derived from the available credit. The observed settled rebate is zero.

The first-capture report preserves the frozen reach and basis. A supported decision does not remove an assumption, prove a skipped interval or establish a missing continuation. See also [the scope crosswalk](ASSETS_SCOPE.md).
