# Signed receiver continuations

This companion covers all 134 SIG and RLY state reads and all 61 HOOK, INT and CBK rows without a separate follow-up block in the primary record. Selection uses the original dispatch order and continuation plans. Each RNEXT identifier after the period is the frozen case ID.

Run from fullnodetest with a writable output directory. The input variable names the original journal file. With the variable unset, the test runs one signed sample with a true assertion and a failing sibling. Full and sample runs should use separate output directories because the test replaces its own journal.

~~~sh
SEMANTIC_JOURNALS=JOURNALS/semantic_receivers.jsonl.zst SEMANTIC_OUT=RUN \
    cargo test --locked -p fullnodetest --test semantic_receivers_next
~~~

For verification, place the full semantic_receivers_next.jsonl or its compressed .zst copy alongside the original in JOURNALS. The reader requires Python 3.10 or newer with assertions enabled. Compressed input uses zstd.

~~~sh
python3 -B tests/semantic/evidence/receivers_next.py JOURNALS OUT.tsv
~~~

The verifier reads both raw journals. It checks every candidate's state projection and publication, successful gas and receipts, rejected state preservation and the original focal block's serialized bytes. Each signed guard is rebuilt from the frozen roles and expected values. The rebuilt body, address list, fee, gas byte, assertion position and observed values must agree. The Rust test uses the strict detached Mainnet engine throughout. No block is mined, imported or sent to a live chain.

## Evidence boundaries

The 195 histories contain 1,832 block attempts, of which 763 were accepted and 1,069 were rejected. This count includes focal replays, deployment variants and deliberate failing controls. The results contain neither 1,832 independent predictions nor 1,069 mismatches.

* The first candidate in every record is an exact re-execution of the original signed focal bytes and opening. Acceptance advances the tip. Rejection retains the exact parent. Engine snapshot IDs may be assigned anew on reconstruction. The verifier checks the serialized parent binding, state rows and publication digests.
* On that surviving tip, 180 histories run signed Main guards containing 441 assertions. They include expected HAC and asset balances, absence of inherited U and V signature permissions in a new transaction, and the existing CBK-005 reader. Each assertion has a separate negative sibling on the same tip. Four more signed increments use the existing B.Payable hook in CBK-002, CBK-003, CBK-004 and CBK-008. Each checks the prior typed value through the callback and the new persistent value through the committed state.
* For 171 histories requiring an unavailable view, the first call to the reserved selector on the unchanged deployment must refuse. A separate signed deployment adds only an external getter to each queried image. Selector 254 runs SGET or SLOAD and returns. The original funding adjustment between deployment and H is repeated as a balance fixture. All business transactions, including signatures, are replayed byte-for-byte after the deployment. A combined read on that branch tests the public clauses alongside 302 additional status or storage assertions. Each additional assertion has a failing sibling. The verifier compares the new image with the old one, the declared funding changes, the business balances, title or issuance state where applicable, status, rent, transfers, selections and exact refusal text. This demonstrates the predicates under the added reader. It does not establish external access to those keys under the unmodified deployment.
* Cold loads of longer images can increase measured gas. The setup signer paid 500 extra zhu in CBK-029, CBK-030 and HOOK-050. There were also 35 focal gas deltas on the reader branches. Each is reconciled from the actual receipts. The verifier does not replace the original gas or business expectations with the instrumented values.
* The 15 INT predictions specify observations inside a single transaction. The original transaction is traced, then its unchanged action sequence is signed again with a fresh timestamp and executed on the surviving tip. The tests compare the two transactions' typed results, operation order and local charges. A fresh transaction receives new temporary state. These observations do not imply that an intent or temporary variable survived across transactions.
* Eleven CBK comparisons run the named alternate payload on the same opening or the original payload on the alternate deployment. CBK-048 retains the original fallback wrapper over the CBK-049 deployment to isolate removal of the extra registration. Its business values and absent slots are compared separately from the wrapper charge. Original CBK-003 frame counts remain checked by the primary Rust test. Its comparison here exports the CBK-001 frames and contrasts the published charges.

The local meter replays the signed transaction in a disposable draft. It exposes typed returns and transient behavior. The strict block result and reopened state independently determine publication. A missing getter or a deliberately false assertion must leave the parent unchanged.

## Index columns

The index contains one row per frozen ID. Both line numbers are one-based. The focal offset in the source record is zero-based. Scope is exact, separate-view or same-transaction. An exact branch accompanies every separate-view row. The two clause counts separate public assertions on the original head from assertions requiring additional code. Existing-hook counts are signed increments. False controls count individual changed expectations. Setup and focal gas differences are charged gas units. Sibling identifies the comparison ID and the invariant shared by both variants. Evidence records the checked query list or the corresponding transient return values.

