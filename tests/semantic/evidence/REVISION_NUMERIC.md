# Signed arithmetic continuations

These 32 histories execute the next calculation in each NUM row. The original contracts expose a type checker. They have no generic getter or Append hook. To observe arithmetic on real private cells, the test replays both original packets strictly, then builds an independent signed deployment from the original deployment input. The additional method at selector 16 consists of SGET and RET. Every original function stays in place. The comparison below describes the precise changes needed for the rows whose original payment failed.

## Reproduction

Run in the fullnodetest directory with the primary journal in a working copy of `JOURNALS`. The plan contains the original two packets and predictions defined independently of the observed closing map.

```sh
PLAN=target/numeric-plan.jsonl
python3 -B tests/semantic/evidence/revision_numeric.py plan "$JOURNALS" "$PLAN"
SEMANTIC_NUMERIC_PLAN="$PLAN" SEMANTIC_OUT="$JOURNALS" \
  cargo test --release --locked -p fullnodetest --test semantic_revision_numeric -j 3
python3 -B tests/semantic/evidence/revision_numeric.py check "$JOURNALS" target/numeric.tsv
```

The output journal is `semantic_revision_numeric.jsonl`. Plain and Zstandard-compressed journals work. A run without a plan executes a separate SAMPLE.NUMERIC case with a signed empty reader deployment, a successful read and two refusals. It also checks that each mutation changes only one program byte in a compiler fixture.

## Input and branch boundaries

The deployment uses the original issuer and nonce at 899999. The buyer receives the same opening funds one block earlier. That is the only opening change. All subsequent blocks extend an actual published snapshot. The new image changes its storage fee and can change the cost of loading the image. The 900000 block carries the **identical signed payment transaction** from the primary case. The checker compares the entire transaction and coinbase bytes. All 19 originally accepted payments must preserve the original typed status and the balances of B and C.

For the other 13 rows the checker separately reconstructs the changed image from the original signed action. It matches the old operands before applying each prescribed change, checks every byte of the rest of the methods, recomputes the protocol price and compares the published image and edition.

| NUM rows | Change before payment |
|---|---|
| 002, 004 | Widen the right input to u16 or declare a u16 result respectively |
| 006, 011 | Set the shift count to 1u128 or the exponent to 4294967295u64 |
| 008, 009 | Explicitly convert the Boolean to u8 before the calculation or equality |
| 013, 015 | Set x to 6 in both divisions or step to 10u16 in all three operations |
| 021, 022 | Use z of 8 or index of 2u64 |
| 026 | Set the first weight to 1 and leave the other weight at zero |
| 029 | Remove only CU8 from the payment return path |
| 032 | Use a scale of 10 |

These alternate deployments are conditional controls. The original rejection or acceptance remains unchanged. The [revision gates](REVISION.md) separately test why the original image cannot gain this reader through a normal Append.

## Observations

The 32 groups contain 161 signed blocks, with 96 accepted and 65 refused. All 32 payments were admitted. Thirty pay C seven HAC. In NUM-028 and NUM-029 the temporary flag and Boolean are both written. The true result reverts the attempt. B receives three HAC and the successor sees Nil for P and K1. The meter trace records 120 SPUT operations and 116 cells remain across all terminal states. In NUM-003 and NUM-004 the ordinary frames return U32(255) and U32(256), while the caller stores the converted U8 and U16 results respectively.

At 900001 Main reads each P and Ki through the new View method, tests tag and value and executes the frozen calculation on values retrieved again from the same contract. The checker assembles every program independently and checks all 517 named SGET observations across positive and negative siblings. It also checks the exact owner-map reads, result frames and failure PCs. All 32 changed-result siblings and all 32 changed-tag siblings fail the intended AST with ThrowAbort 652. NUM-003 has a further sibling adding 1u8 to K1. It must fail at ADD with Arithmetic 521. The positive comparison uses a zero addend. The TSV therefore reports both the successful read result and the requested overflow result.

The strict publication record, receipts and passive overlay observations establish settlement. Ordered host operands, return values and failure PCs come from a separate meter replay of the same candidate. Individual private writes before rollback are visible on this replay. The strict overlay can consolidate them before publication. The checker verifies each journal in its own recorded order. In repeated runs independently flushed account and status writes changed order in some payment traces while signed bytes, receipts and published deltas stayed identical. Raw line hashes, including newlines, identify one specific journal. The output uses one-based source and numeric journal lines and lists ordered candidate hashes by stage.
