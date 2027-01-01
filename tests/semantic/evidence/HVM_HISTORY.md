# Signed HVM histories and IR list checks

## Signatures across upgrade, inheritance and reentry

The [HVM map](../../../semantics/review/HVM-MAP.md) has three CONDITIONAL rows. Their eight distinct primary examples exercise components of the proposed transactions. The [signed histories](../../hvm_history.rs) combine those components in new programs. The [reader](hvm_history.py) retains source locations and digests for the primary examples and records each new outcome separately. All nine histories have ASSUMED authority and MODEL reach.

| Comparison | Additional signer omitted | Declared and signed | Declared, signature missing |
| --- | --- | --- | --- |
| PAIRH-026 · old Change | Old hook writes 1, reads false and vetoes. Revision 0 and quote 2 survive. | Old hook writes 1, reads true and approves. Revision 1, marker 1 and quote 3 survive. | Static refusal. Quote 2 survives. |
| PAIRH-027 · inherited PayableHAC | Dynamic debit fails with 604 before receiver entry. U and B keep 9 and 0 HAC. | P checks U and invokes L in B's context. U and B hold 6 and 3 HAC. Only B gets marker 7. | Static refusal. B's key stays absent. |
| PAIRH-029 · recursive allowance | Inner visit skips the debit. Outer reads 9, leaves 7 and authorizes seven units. | Inner visit debits one. Outer reads 8, leaves 6 and refuses the seven-unit test. | Static refusal. A retains 9 units and no HAC. |

The omission removes both the declaration and the additional signature. In the missing-signature variant the declaration remains, main signs, and the static signer count fails before any VM frame. The latter candidate shares the signed variant's transaction ID and block hash. Their full wire bytes differ. Use the variant and `wire_sha256` to identify these packets.

## What the histories establish

Each record has four blocks. Block index 0 executes signed deployments at 899999 on a detached, funded parent. A separate issuer pays for deployments and initial payments. The main has exactly 100 HAC and the focal miner starts at zero. Index 1 is the strict chain 0 candidate at 900000. It contains one type 3 business transaction with gas byte 99 and a fee of 10,000 zhu. Each comparison keeps the same deployment, business action bytes and initial ledger. The extra ordinary signer is U in 027 and V otherwise.

Indices 2 and 3 submit separate signed View probes on the surviving head. They see the same typed results. The positive assertion accepts and the contrary assertion fails with ThrowAbort 652. After a refusal these probes run on the original parent at height 900000. After acceptance they run at 900001. Neither probe funds or changes the candidate.

- **026** uses a 35-byte edit priced at 175,000,000 zhu. The old hook attempts its status write before the signature lookup. The proposed hook would always veto. Only the accepted edit publishes the protocol burn, new edition and changed method. The quoted price in the static failure is an input. A discarded temporary charge has no independently observed ledger event in this trace.
- **027** deploys L, P and B in order. P supplies the only receiver and uses L in slot zero. B lists both parents. The checker compares the actual receiver tuple, main address, signature reply, library program and context address. The View checks absence and its SGET gives either Nil or U8(7). The unsigned dynamic failure never queries a signature inside P.
- **029** uses [the recursive fixture](../hvm_history/reentry.rs) with Edit on both visits to the same method. The first Payable registers cleanup. While the outer invocation waits, the inner code reads k=9 and two HAC, computes 21 and queries V. The bridge returns 121. Both admitted candidates finish the 2, 1 and 3 HAC legs, store r=121 and run one Deferred at six HAC. A and B have separate View results for availability. The probes also read A's r and d directly.

## Work and settlement

The Rust fixture predicts costs before submission using the reached branches, instruction charges, storage, cold program sizes and selector attempts. Its transaction draft is disposable. The reader compares the draft totals with the independent whole-block frame observer and checks published charges, transaction markers, balances, contract images, revision and status. The AST charge is accounted outside the VM. A refusal leaves its parent unchanged.

| Variant | Compute | Resource | Storage | AST | Published gas debit in zhu |
| --- | ---: | ---: | ---: | ---: | ---: |
| 026 omitted | 246 | 38 | 64 | 0 | 0 |
| 026 signed | 246 | 38 | 64 | 0 | 174,000 |
| 027 omitted | 97 | 6 | 0 | 0 | 0 |
| 027 signed | 440 | 141 | 64 | 0 | 322,500 |
| 029 omitted | 1,455 | 241 | 216 | 40 | 976,000 |
| 029 signed | 1,588 | 243 | 280 | 40 | 1,075,500 |
| Each missing signature | 0 | 0 | 0 | 0 | 0 |

## IR list checks

The final table in [the review baseline](../../../semantics/review/BASELINE.md) compares two list forms under the reviewed 190-byte profile. The [list fixture](../hvm_history/lists.rs) starts a Main with U8(2) already on the stack. An accepted program checks the preserved 2 with EQ and AST after the list. Normal fallthrough of an expression statement discards its one result. V1 uses a nonempty NOP body so the zero-length expression rule cannot mask the normal stack check.

| Row | List contents | 0xfa IRLIST | 0xf1 IRLISTR |
| --- | --- | --- | --- |
| V1 | NOP | Accept, 57 gas | Reject, missing result |
| V2 | Push 1 | Reject, extra result | Accept, 58 gas |
| V3 | Push 1 twice | Reject, excess | Reject, excess |
| V4.0 | Pop the prefix and restore 2 | Reject at POP | Reject at POP |
| V4.1 | Pop the prefix, restore 2 and add 1 to the stack | Reject at POP | Reject at POP |
| LEAVE.0 | Leave one explicit enclosing block at depth 0 | Accept, 58 gas | Accept, 58 gas |
| LEAVE.1 | Request a second enclosing block at depth 1 | Reject, no target | Reject, no target |

The leave examples place the list before a final NOP in a single explicit block. The statement list has an unreachable NOP after the exit. The expression list has an unreachable push of 1. The emitted jumps skip two and three bytes respectively, including the discarded expression's POP. The reader checks the complete serialized IR and the emitted bytecode for each accepted path. The refused paths cost zero and open no frame. Each rule links to the corresponding line and digest in the frozen Markdown.

These 14 ASSUMED MODEL examples share a detached parent at 899999. The main holds 100 HAC and a separate probe account has one HAC. The first block, at index 0, proposes the signed Main at 900000 with the same gas byte and fee as the signature comparisons. Two signed siblings from the surviving head query the main's HAC in zhu. One checks the whole remaining balance, while the other expects one zhu more and fails with 652. The probe account covers the fee and gas of its own read. These controls concern the reviewed bytes only. No historical activation or compatibility rule is inferred.

## Reproduce

From the fullnodetest directory, point `ORIGINAL` at completed primary journals and use a fresh destination.

```sh
python3 -B scripts/semantic-controls.py --journals "$ORIGINAL" \
  --only hvm_history --out target/hvm-pair-run
python3 -B tests/semantic/evidence/hvm_history.py "$ORIGINAL" \
  target/hvm-pair-run/journals target/hvm-pair-review.tsv
```

The supplementary report uses one row per variant, with one-based source lines and zero-based block indices. The signature comparisons have four accepted focal candidates and five refusals across 36 blocks. The list checks have four accepted focal candidates and ten refusals across 42 blocks. Together the 23 records cover 78 blocks including setup and probes. The comparisons make no claim of historical deployment or agreement on a policy beyond these fixed programs.
