# Signed HVM postconditions

The probe suite turns a predicted return value or balance into a condition for a new signed payment. A successful block must transfer exactly one zhu to a fresh marker account. A signed sibling with one changed literal must fail at that comparison before the payment. The original candidate, its outcome and its assumptions stay intact.

## Reproduction

Run from the fullnodetest directory. Set JOURNALS to a directory with the original `semantic_contracts.jsonl` or its compressed copy. The test writes a new `semantic_hvm_probes.jsonl` there. Use a separate working directory containing the source journal when preserving an earlier run.

```sh
PLAN=target/hvm-postconditions.jsonl
python3 -B tests/semantic/evidence/hvm_probes.py plan "$JOURNALS" "$PLAN"
SEMANTIC_PROBE_PLAN="$PLAN" SEMANTIC_OUT="$JOURNALS" \
  cargo test --release --locked -p fullnodetest --test semantic_hvm_probes -j 3
python3 -B tests/semantic/evidence/hvm_probes.py check "$JOURNALS" target/hvm-postconditions.tsv
```

The plan writer produces plain JSONL. The Rust reader accepts that file or a Zstandard-compressed copy. With no plan it runs only a small fixture. The checker can reconstruct every planned query from the frozen catalog and original journal, so the intermediate plan need not be archived. Original and probe line numbers start at one. Each line hash includes the newline. Candidate indices and block positions start at zero.

## Construction

1. Select the ordinary source packet by identity and position. Predict each query independently from the frozen commitments, next requests, fixture conventions and the claims table. Input sizes for IR gas come from the signed request. Original opening records identify script addresses and pre-existing balances for the residual publication checks. The caller never copies a resulting field, a charged fee or a diagnostic return into its own predicate.
2. Decode and replay the source wire under strict Mainnet rules. On admission, check every entry of the child against the recorded parent and changes. On refusal, require the original signed block error and retain the unchanged opening. Every probe starts from this exact state and producing block hash. Probe siblings never run sequentially.
3. The auditor is the new coinbase recipient. Its current-block reward covers the probe fee and gas. Existing issuer checks on claims, quota and upgrade service calls use the original test issuer P. No extra funded account, image, parent edit or contract method is inserted.
4. Compile each query into Main bytecode. The caller duplicates the result, tests its exact runtime type with TIS and AST, compares the literal with EQ and AST, then ends. A separate ordinary transfer follows Main. Each negative value sibling flips only the least significant bit of one literal or the Boolean opcode. A further sibling changes only the tested type for every contract method. Each failure must reach the intended assertion PC with the same observed return prefix as the successful payment. Request signatures and block hashes naturally change.
5. The checker separately assembles the expected program, address list, fee, gas tier, timestamp and action bytes. It verifies the complete original closing map against each new opening, the precise block link, the marker transfer receipt, transaction height, gas price, state deltas and rollback. The strict engine authenticates the request. The stored signer is recovered from the actual signature. A passive storage trace allows independent replay of every read, checkpoint and write. The meter supplies the typed values and stop PCs from a disposable execution of the same transaction.

## Archived result

The 1,552 primary packets generated 7,564 signed candidates. Each packet has one positive child or retry. The 6,012 refusals comprise 4,277 value changes, 1,641 type changes and 94 additional dispatch controls. There are 1,202 direct View calls, 439 ordinary invocations and 2,636 balance queries in the positive programs. Every executed balance query requires a matching account read. Every attempted contract query requires its image and edition fetches, including the dispatcher controls.

| Mode | Rows | What the signed assertion covers |
|---|---:|---|
| CALL | 1,086 | A new method result, sometimes with related balances or a predicted state transition |
| HOLDINGS | 348 | Directed business balances, SAT, issued assets or diamond counts |
| SETTLEMENT | 55 | Independent operation and IR size billing or zero debit after a standalone refusal |
| PUBLICATION | 63 | Miner reward and declared transaction fees, plus payer preservation on refusals |

The checker also compares 1,974 named fields in first-read status maps on positive requests. It checks 326 net cell changes against predicted service calls. Counts refer to the positive candidates, including repeated observations of the same fixture under distinct primary IDs. For status predicates the observer can see the first complete owner map. An individual SGET key is private to the interpreter.

## Method coverage

- HND and RDR call the original selector 9 and assert the frozen packed quote. EDT calls selector 4 and checks the edited quote. These 230 callers enforce the typed result inside the block. The original POP probes have a separately funded auditor. The new programs use the exact original closing state.
- DBL executes the live seal method. LEDGER, HOLD and REBASE use K. RECOVER, LOCAL and SUM use A+B. OWNED and FULL use 2A+B. Only a successful comparison may publish the reset state 3/0/0. RCL invokes work on the next named owner. Work returns zero, so the meaningful counter test comes from the first owner-map read and the resulting tick and booking writes.
- CLM compares the new claim offer after the recorded deposits, along with funded positions and payment results. For nine histories with no surviving deposit the signed assertions cover balances only. RQA releases or parks according to the saved hold. UPR asks for one visit using the remaining old or migrated allowance. The positive branch must publish exactly the predicted fields. Each wrong literal or type must discard provisional changes.
- PRV and EVO compare direct library and effective receiver quotations. FUS checks the library and receiver units and delivery balances. RNT compares the seven-unit quota against two owners. CALL checks typed owner cells including widened readers. LNK follows the live selector to each accessible sentinel. In LNK-048 the K relay reaches L's cell. CODE uses callable methods on twelve histories. These observations describe current behavior. Several editions can legitimately implement the same answer.

## Deliberate dispatch failures and limits

| Control | Count | Expected stop |
|---|---:|---|
| Request the EDT quote through View instead of the ordinary invocation | 72 | CallLocInView 327 at the nested This call |
| Ask for the unavailable PRV or EVO provider | 15 | CallNotExist 321 |
| Follow L or K around the LNK-046/047 relay cycle | 4 | OutOfCallDepth 407 |
| Invoke an internal selector with Edit in CALL-013 and CODE-045/047, after the corresponding View succeeded | 3 | CallNotExternal 331 |

The dispatch siblings exercise a different operation or selector and are counted separately from the one-byte literal mutations. They must fail during dispatch before a resumed result or marker payment. Sibling index zero is always the positive case. Subsequent candidates follow the query order, with the value control first and the type control next for each contract query. The last candidates follow the explicit stops in the PROBE metadata. Every RUN note carries the compiled program, recovered signer, transaction ID, result prefix, meter vector, stop location and passive storage events.

The table keeps the original classifications. CODE-052 and IR-034/035 are drafts in the primary journal and have no ordinary focal packet for this suite. See the separate EDITIONS and KERNEL controls. The 58 blocked RCL cases still depend on seeded D/E images. The IR-015 primary discrepancy remains. The IR-036 probe checks the realized charge-19 branch and leaves the D09 policy choice open.

The 63 publication-only probes cover 39 CODE, 17 ENV and seven IR packets. They establish a fresh signed observation of a fee or rollback consequence. They do not establish a method's private result, a new image digest, internal message data or a kernel cycle count. Similarly a holdings-only check can verify the surviving transfer when a getter is unavailable. It cannot reveal hidden cells such as MAP.d by itself. The separate [contract trace checks](CONTRACT_TRACES.md) inspect exact images and full typed state records where those fields are available.
