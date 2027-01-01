# Distinguishing identical approvals and method bodies

[Program selection](DISPATCH_TRACE.md) sometimes narrows a decision to two or more identical byte strings. A matched program alone cannot distinguish their owners or the approval sign. [The signed control](../../approval_identity.rs) creates alternate versions of those deployments. [The reader](identity.py) derives the complete control list and compares the resulting programs, messages and state.

The input list comes from all CODE, CALL, LNK and EVO cases with transaction observations and an ambiguous site in this edition. The planner reopens the candidate, finds the transaction slot and precise prior image using the transaction witness, resolves each call and computes the alternatives. The source record digest, signed bytes, approval sign or selector, owner, revision and program remain in the plan. Caller, instruction offset, child frame, arguments and typed result identify each repeated method call. Grouping two sites requires the same transaction, revision, selector, chosen owner and alternatives.

| Variant | Programs or sites | Signed histories | Focal accept | Focal refuse |
| --- | ---: | ---: | ---: | ---: |
| Approval signs G and J | 35 | 35 | 24 | 11 |
| Local method and inherited alternatives | 55 | 51 | 39 | 12 |
| Total | 90 | 86 | 63 | 23 |

The histories refer to 67 distinct primaries. Deployment starts at height 899999 with the same opening, no preinstalled contract images, the fixture keys and adjusted protocol charges for resized contracts. The reader decodes each new deployment and checks the entire expected image. After deployment it checks the original business bytes including all signatures and reward transactions, skips the 89-byte header for byte comparison, then checks each height and parent link. It permits the original funding assignments between blocks only for the enumerated fixture addresses. Every other closing field must carry into the next opening. These are conditional parents.

## Approval

For the two old methods use the original program with a prefix that writes a typed U8 to the instance, reads it immediately and asserts equality. Sign 1 uses key `fa` and sign 2 uses `fb`. Both keys start absent. The first prepared frame of the exact transaction must contain the predicted sign's prefix and original body. In the 24 successful histories both a stored marker and a signed view through selector 251 confirm the surviving value. A sibling substitutes the opposite assertion. It must refuse with `ThrowAbort` from the same parent. Eleven rejected histories preserve the original opening, so the reached frame supplies the evidence there.

The first experimental design used one shared marker. CODE-042 performed two edits within one block and the later edit replaced the earlier marker. Separate keys preserve both observations. Captures made with the initial design carry no evidentiary weight.

## Method selection

Only the equally matching ancestors receive an owner-specific `PU8 n PU8 n EQ AST` prefix. The predicted local body remains byte-identical. Verify each ancestor after deployment, compare the original caller and offset, and require an immediate prepare event for the unmodified local program. Check the argument, terminal mode and typed return value at each site. This also covers reached children whose containing transaction subsequently fails.

The alternate deployments change code, gas and header identity. A successful comparison establishes the selection under the distinguishing deployment. The hidden owner of an indistinguishable original frame remains inferred. The experiment neither alters the 5,212 primary rows nor resolves the separate RCL construction problem.

## Reproduction

From the package root, use an existing complete capture and a new destination.

```sh
python3 -B scripts/semantic-controls.py --journals "$JOURNALS" \
  --only approval_identity --out target/approval-check

python3 -B tests/semantic/evidence/identity.py check "$JOURNALS" \
  target/approval-check/journals target/approval-review.tsv
```

The destination includes `identity.jsonl`, the plan, plus 86 signed records containing 262 candidate executions, 524 paired rechecks and 86 observation records. The observer reports 1,509 transaction attempts including rewards and 2,045 prepared frames. In `checks/approval_identity.tsv` each row identifies the primary, source digest, transaction, reached variant, outcome, observer record and signed record. A `signed_read` denotes one positive and one negative follow-up. The report's `controls` counts all blocks in that history.

