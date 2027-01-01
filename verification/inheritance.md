# Inherited library admission

The [HVM specification](../../hvm/README.md#inheritance-and-linked-libraries) separates inherited lookup from dependency validation. This report supplements the frozen campaign. The [89 observations](inheritance.tsv) identify each candidate by block hash and record the state digests before and after the candidate.

| Scope | Cases | Current result |
| --- | ---: | --- |
| Revised decision | CODE-014 | Reject two parent constructors in both orders, even without libraries. The frozen prediction was acceptance. |
| Revised decision | CODE-017 | Accept the locked library outside the direct parent list. The frozen prediction was refusal. |
| Revised reason | LNK-002 | Refuse the mutable dependency. Listing it as a parent also fails the parent lock check. |
| Direct | 28 | 12 accepted and 16 refused as predicted, including CODE-015 with a linked parent. |
| Locked control | 58 | 21 accepted and 37 refused with a locked library. The original mutable fixtures remain blocked. |

For the 58 RCL cases, both child contracts retain their original single parent and local library slot. The legal control locks the parent's dependency. The [checker](../scripts/semantic-inheritance.py) checks the installed tables and compares the target payload, outcome, gas and error against the seeded execution. The seeded execution alone cannot establish deployability.

The [focused tests](../tests/inherited_libraries.rs) also cover inherited dispatch and constructors, storage context, overlapping roles, transitive locks, the shared 64-address budget and edit admission. Two edit tests inject invalid dependencies or conflicting parent hooks to isolate revalidation.

## Direct parent hooks

Every pair of direct parents must have disjoint reserved selectors. The matrix exercises all 12 selectors in both orders, with and without a parent library, with and without a child override. Change and Append make the parent ineligible before collision detection. The remaining ten selectors must fail specifically on duplication. Other controls place a conflict at parent positions 1 and 12, allow the same hooks in a pure library and check both ordinary function precedence and local constructor override using state writes.

The frozen HOOK-046 premise with two PayableHAC providers can no longer be deployed. The receiver test uses P alone to exercise fallback and Q alone for payment success. These are separate controls. The original two-parent dispatch claim is retired. HOOK-045 still exercises an explicit receiver override. The signed matrix tests the deployment refusal for both PayableHAC parent orders.

The PRV matrix retains the original parent order and ordinary functions. Only the first parent declares PayableHAC. Q still provides Deferred. The EVO matrix keeps R as the only parent constructor and initializes Q through a signed call in the deployment block. This preserves the original status sentinels and issuer override. Both matrices retain their outcome, state and fee assertions.

## Reproduction

Run from fullnodetest with a fresh output directory. The last command checks that all 89 rows reproduce byte for byte.

```sh
cargo test --release --locked -p fullnodetest --test inherited_libraries
cargo test --release --locked -p fullnodetest --test semantic_receivers -- hooks::hook_authorization
SEMANTIC_OUT=target/inherit-core cargo test --release --locked -p fullnodetest --test semantic_contracts -- recall::recall_meter recall::signed_origin_recall links::linked_revisions code::deployment --test-threads=4
python3 -B scripts/semantic-inheritance.py target/inherit-core/semantic_contracts.jsonl target/inherit-cases.tsv
cmp verification/inheritance.tsv target/inherit-cases.tsv
```

## Earlier library regression before hook unification

The primary contract run covered 14,457 histories and 28,289 block attempts (19,506 accepted and 8,783 refused). Comparison with the prior journal found one primary decision change, CODE-017. IR-015 still refuses with JumpOverflow (206) where the frozen prediction specifies CodeNotWithEnd (205).

All 28,289 primary attempts passed the redb close and reopen check. The full semantic_contracts run passed 52 of 53 tests, with only the IR-015 discrepancy above. The R9 audit covered every padding value once in each of 2,430 bands. Of 640,605 points, 219,636 were direct and 420,969 paired a locked control with a seeded execution. The pairs agreed on outcome, gas and error. These 1,061,574 block attempts do not establish deployability of the mutable graphs.
