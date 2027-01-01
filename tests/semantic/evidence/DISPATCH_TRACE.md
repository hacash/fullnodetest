# Contract dispatch inside a full block

From the fullnodetest directory, run after the [scope checker](CONTRACTS_SCOPE.md) and [frame extraction](frames.py).

```sh
python3 -B tests/semantic/evidence/dispatch_trace.py JOURNALS CHECKS OUT.tsv
```

Keep Python assertions enabled. Inputs are `semantic_contracts`, `semantic_witnesses` and `semantic_frames` in JOURNALS, plus `contracts-scope.tsv` and the four main frame tables in CHECKS. The output preserves the 1,555 frozen case IDs in catalog order. Source, witness and frame line numbers start at one. Each digest covers the decompressed JSONL line including its newline. The candidate index starts at zero. Transaction zero is coinbase. A slot and yield ordinal, such as `2.5`, identify the sixth site in transaction two.

The check joins original candidate hashes, authority and overlay records, full-block frame observations, the original meter diagnostics and the derived frame, site and transaction tables. It reconstructs all derived rows for each focal candidate, including unsuccessful transactions, and requires an exact ordered match. Original classifications remain 1,495 MATCH, 58 BLOCKED, one MISMATCH and one INCOMPLETE. A successful checker run means the stated comparisons hold. It leaves the deployment assumptions, policy questions and disagreements intact.

## Which code ran

Of 1,555 cases, 1,445 have at least one focal frame. There are 107 signed attempts without a focal VM frame and three primary drafts. The checker compares all 8,858 prepared programs and 15,967 yield sites with the signed input or the applicable stored programs. In the exercised IR subset a separate encoder derives jump offsets, statement cleanup, block targets, list behavior and loop exits. This covers 182 lowered frames across CAP, XIT, IR and ENT. The encoder only handles forms with an executed witness. It makes no claim about arbitrary malformed IR.

Each approval uses the method domain and hooks visible before that update. The checker verifies the encoded price, reconstructed successor and applicable old program. Of 478 edit attempts, 29 never entered an approval frame. The other 449 split into 414 whose expected old hook differs from its alternative or has no alternative, and 35 whose old Change and Append bodies are identical. Full bytes resolve all 97 earlier length and site ties between different bodies. In five installed edits the observed old hook also differs from the successor's hook under that selector. If both versions contain the same program, the bytes cannot distinguish when the VM loaded it.

The `routes` column uses the [scope notation](CONTRACTS_SCOPE.md) and adds the predicted provider revision. A call resolves against the complete image and edition available at that transaction. Every prepared child must follow its call in event order, match the selected program and receive the converted arguments. The checker follows replacement chains for the original output conversion. Among 4,869 calls, 4,762 entered an ordinary frame, six crossed the RV64 boundary, 59 stopped at a call gate, shape, lookup or visibility check, 12 failed input conversion and 30 stopped on a budget. Within the ordinary entries there were 88 replacements and 902 calls to nonzero provider revisions. The 4,393 successful resumptions include preserved caller slots and the expected return. Four failed output conversions are visible after an ordinary body returned.

A full program match can still leave the provider ambiguous. The 55 `same-body` sites have another matching declaration with the same code in the relevant search domain. The predicted order comes from the signed parent lists. Raw frame events do not carry a provider ID or internal search visits. Returned context addresses give direct checks in 279 places. At ENV-042 the identical deferred programs return K then C, and each observes balances 5, 3 and 2. This resolves the earlier context-order limitation.

### A bounded comparison with earlier code

For 697 entered sites whose caller or lookup anchor had already changed within the candidate block, keep the specific call instruction and argument fixed. Resolve that single site again using only records from the block opening. This compares local dispatch rules. It does not presume the earlier program would reach that site. The observer always ran the original signed candidate.

| Contrast | Sites | What separates the versions |
|---|---:|---|
| Old lookup, slot, visibility or input would fail | 25 | The current site reaches a child. |
| Program changed | 241 | The observed callee bytes differ from the earlier body, as in CODE-044. |
| Input changed | 5 | With equal code the required operand type changes. LNK-030 enters with U8 after the override. |
| Same entry | 426 | The earlier program and entry argument would agree at this site. The full revision record still matters. |

This comparison cannot prove the state of a private cache. It only distinguishes the versions that produce observable differences. Upgrades committed in prior blocks are already part of the opening.

## Typed values, effects and rollback

The full-block stream exposes the operand values as each frame starts and resumes. In 63 argument observations across 50 cases the original meter's initial arguments show a later list value. The checker reproduces both snapshots from the frozen alias partition and append order. ALS-001 starts with two lists displaying `[2]`. The first list in the old diagnostic already displays `[2, 3, 4]`. The live input agrees with the frozen precondition. This is a diagnostic timing difference. The checker also compares the exact six-byte stamps for all 47 ALS mutation paths, including discarded attempts, and requires no stamp for four denials. In CALL-036 and CALL-038 a lower caller slot changes across the Pure call. CALL-037 preserves that slot after cloning. These observations distinguish sharing by its effects. They do not supply object IDs.

The checker reads the full stack key on each of 3,352 successful SGETs. It predicts the exact value at the inferred owner from the transaction opening and prior successful stores, resetting private writes at observed fallback boundaries in the selection programs. It uses no post-state value to predict a read. In 188 reads across 131 cases a previous write to that cell was discarded and the observed value differs from the last physical store. The check also binds 3,165 successful SPUTs to their operands and 2,278 visible changed cells to matching stores. The remaining 887 lack individual overlay deltas. The VM can write an equal value, coalesce writes or discard a private layer. The check does not assign those cases an unsupported individual cause.

There are 4,194 extension sites including 33 XIT and seven ENT sites outside the earlier ordinary dispatch index. The checker distinguishes instruction execution, handler invocation and typed resumption. It verifies the following outcomes.

- Two action or query sites stop before the handler. Of 2,696 handler invocations, 18 fail inside the handler. Another five produce valid raw results that exceed 1,280 bytes and never reach the VM stack.
- For 1,905 successful query resumptions the checker derives the bytes from the request, signed transaction, frozen predictions and applicable opening. It verifies returned type and width, remaining stack and result. Examples include the message and blob projection, signature set, assigned diamond holdings and mint batches, staged credits, escrow and HND's prior price debit.
- The 768 successful transfer handlers are checked for body, direction, asset, amount and handler gas. Of these, 149 do not resume the caller. Handler success alone does not establish payment publication.
- The stack supplies operands for 91 completed and six interrupted LOG1 sites. The checker verifies topics, data, predicted contexts, sizes and resumption. A missing resumption can follow a provisional emission. This stream does not independently establish the final log receipt or survival of every log.
- Native operations have stack and resumption evidence. They do not have separate action-handler records. The checks cover typed context, memory and selected intent operations, plus the named ENV native results. Opaque handles and the exact private deferred queue remain hidden.

## Negative controls and remaining limits

The checker requires twelve corruptions of in-memory copies to fail. `negative_control` names the changed evidence on each source row.

| Cases | Deliberate corruption |
|---|---|
| PRV-005, LNK-030, HND-005 | Substitute old Change for Append at equal length, remove the newly local method, or expose the price before its debit. |
| CALL-001, CALL-025, CALL-042, CALL-045 | Substitute parent context, remove a tuple narrowing, leak a discarded value into the retry, or alter a log at equal size. |
| ENV-034, ENV-042 | Dispatch the forbidden Pure query or reverse a deferred context. |
| IR-001, XIT-040, ALS-001 | Change a jump displacement, alter inherited Payable code, or expose the final list at entry. |

The checker never changes a journal or prediction. The 58 seeded RCL rows retain their deployment block. IR-015 still predicts 205 and observes 206. IR-036 still needs the reservation policy decision. The CODE-052 and IR-034/035 primary drafts remain distinct from their supplemental signed histories. The trace checks cover the focal candidate and rely on the separate origin and scope checks for its construction. They do not observe the execution of individual RV64 guest instructions.
