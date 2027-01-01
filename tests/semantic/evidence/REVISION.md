# Signed revision and authority checks

The revision suite sends signed alternatives from each selected HVM case's surviving tip. A stale revision and a skipped revision must both report the predicted successor. At that successor the underpriced request must fail the protocol fee check. A full payment must reach the current contract's approval rule. Successful requests also exercise the reader or new approval rule installed by the edit.

## Reproduction

Run in the fullnodetest directory with a working copy of the primary journal in `JOURNALS`. The checker reads both plain JSONL and JSONL compressed with Zstandard. A complete run writes `semantic_revision.jsonl`. Without the plan the Rust test runs a deployment fixture.

```sh
PLAN=target/revision-plan.jsonl
python3 -B tests/semantic/evidence/revision.py plan "$JOURNALS" "$PLAN"
SEMANTIC_REVISION_PLAN="$PLAN" SEMANTIC_OUT="$JOURNALS" \
  cargo test --release --locked -p fullnodetest --test semantic_revision -j 3
python3 -B tests/semantic/evidence/revision.py check "$JOURNALS" target/revision.tsv
```

The planner chooses the source packet by case ID and position. It predicts the address, revision, status values and denial conditions from the frozen catalog, scenario conventions and the status-space table before issuing any request. The full source block supplies replay input. The checker regenerates all plans from the catalog and the primary journal.

## Signed paths

The Rust test decodes and strictly reexecutes each ordinary source candidate. An accepted candidate supplies its child. A refusal must reproduce its exact error and preserve its parent. In either case the test compares the materialized tip against the complete recorded map. All sibling blocks use that snapshot directly. The original deployer signs when specified. Otherwise the signing auditor also receives the block reward. No funds are added to these starting maps.

| Stage | Expected behavior |
|---|---|
| stale, skip | Request R or R+2. The contract reports R+1. No hook runs and the protocol fee remains unbooked. |
| one_zhu | Request R+1 for one zhu. Both exact price levels and the edit byte count must appear in the refusal. |
| full | Pay 125,000,000 zhu for a 25-byte Append or 170,000,000 for a 34-byte Change. The current hook, if present, must be the first VM frame. Its code bytes must match the original image. |
| absent, reuse, collision | For an empty deployment slot, first try to update it. Deploy a 48-byte reader for 560,000,000 zhu from the original issuer at the same nonce. A second signed deployment from this child uses a fresh timestamp and must fail on the occupied address. |
| read, wrong | On the successful child use View to access the reader. Test exact tags and values for each requested cell. A signed sibling changes the last literal or inverts the Nil check. The last assertion must fail with ThrowAbort 652 after identical getter results. |
| new_authorizer | Each successful Change and each deployment supplies a new Change method. Submit a further full-price edit at the next revision. The new method must return true and reject the request. |

The checker reconstructs the action and user transaction bytes up to the signature, checks address ordering and tier, then replays the passive overlay observations through the shared witness validator. It checks the exact gas escrow, protocol debit, refund, transaction fee and final signer balance when applicable. Every rejected transaction must roll back all of its provisional writes. A successful publication must contain the complete predicted image, the successor edition and only the expected changes to status. The reader has selector 245 and contains only SGET and RET. Hook code, PCs and return values come from a separate meter replay. Reads and writes come from the strict observed execution.

## Results and boundaries

The 1,589 groups cover 1,412 distinct primary IDs. The 8,540 signed requests gave 1,770 acceptances and 6,770 refusals. The 1,522 existing-image groups cover 1,098 Append and 424 Change operations. Full-price execution approved 818 edits. There were 629 missing Append methods, 15 missing callees inside Append, 50 explicit Append denials and 10 explicit Change denials. The 67 empty slots all admitted deployment. All 481 new Change rules rejected their next edit.

Successful branches contain 1,857 signed typed reader comparisons. In 1,536 comparisons the expected value already held before approval. The other 321 values changed during the authorization. For example, a MAP guard can delete r, a UPR guard can release an old hold and an EDT guard can stamp a new G. The TSV distinguishes both counts. The signed reader operates **after** the new edit. It cannot recover a pre-edit value erased by the hook. In those cases the prior state is checked separately from the original observation. Approval failure provides no new reader.

The original statuses remain attached to every row, including 58 seeded RCL cases and the open policy in IR-036. This exercise does not establish deployability of those RCL parents. The excluded IDs are CAP (55), XIT-001 through 034, 30 ENV and 23 IR cases without a selected editable target, and the CODE-052 draft. Empty-slot controls include histories where no deployment was attempted. They establish present deployability only. The [HVM postconditions](HVM_PROBES.md) exercise methods already available on the original tip. The [trace checks](CONTRACT_TRACES.md) cover stored state and historical classifications.

Each index row gives the original ID, source outcome, zero-based source block, one-based journal lines and digests of the complete raw lines including newlines. Extra `.APPEND`, `.CHANGE` and `.LIBRARY` IDs identify distinct requests from the same original snapshot. The ordered stages, result initials and block hashes line up by position. The burn column counts only protocol fees surviving publication. A zero on a denied request can coexist with a full temporary debit followed by undo.
