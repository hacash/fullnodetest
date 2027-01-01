# Discrepancies and unresolved premises

This register describes the frozen edition with manifest digest `7ce9e3ad0c55d1d8d2fe0a6f85d424e6f19f3bb40b606d06a6e303a12becb997`. [All 72 exceptions](exceptions.tsv) remain in the [results](results.tsv). Use [the supplementary index](supplements.tsv) to find the distinguishing experiments. No change to a node or frozen rule is part of this investigation.

## IR-015 · a different first refusal

**The predicted and observed verdicts are both REJECT.** The proposed block has no surviving effects. The difference is the first decisive error. The frozen row predicts `CodeNotWithEnd` (205). The signed candidate reports `JumpOverflow` (206) at PC 0 before entering a frame. The opening survives byte for byte. This is a failure of the precedence assertion.

The [four signed controls](../tests/semantic/contracts/EDITIONS.md) hold the parent and surrounding action fixed. They move the exit destination by one byte and change the terminal opcode separately.

| Lowered destination | END | NOP |
| --- | --- | --- |
| PC 3, last instruction | Accepted, 51 gas | CodeNotWithEnd 205 |
| PC 4, past the last byte | JumpOverflow 206 | JumpOverflow 206 |

The body `IRBLOCK 0 n IRLEAVE 0 last` lowers to a three-byte jump and one final byte. With `n=2`, the destination equals the length. Destination validation in [exits.rs](../../hvm/codegen/src/exits.rs) rejects that edge before [terminal validation](../../hvm/wire/src/rt/verify/mod.rs) can decide the NOP case. Changing only NOP to END still leaves the out-of-range edge. The fourth control repeats the original candidate hash `90fbfd19bc6f5c0e8e8087cbe3455ebeaa0aed1d2d0daad1ec9110c54da44aae`.

**Root cause after the archived run.** The ASSUMED prediction conflates a resolvable block label with an executable instruction address. The [emitter](../../hvm/codegen/src/emit.rs) resolves the leave to the offset immediately after the explicit block. Both children belong to that block, so even its last NOP is skipped. [Stored body generation](../../hvm/codegen/src/lib.rs) calls the structural check with an entry stack. In this mode the end offset is excluded. Only a fragment can leave its destination open for subsequent code. The [admission path](../../hvm/codegen/src/contract/admission.rs) calls the instruction stream verifier after generation succeeds. Reading the terminal check in the stream verifier alone gives the wrong precedence for this body.

The cached copies under `fullnodetest/target/fitir-validation/work/base/hvm` matched the Profile 04 hashes in [sources.tsv](sources.tsv) for both differing files. The comparison of `codegen/src/exits.rs` and `wire/src/rt/ir/codec.rs` found only changes to overlength diagnostics. Profile 04 already rejected a jump to the length in body mode at lines 166–167 of `exits.rs`. Source drift does not explain this discrepancy. This was a source comparison, without running a historical binary.

**Recommendation.** Preserve the original failing assertion. In a future edition use 206 for the original double fault and keep the PC 3 / NOP control as the isolated 205 case. To repair the original input, append END *outside* the explicit two-child block. Replacing its inner NOP with END leaves the destination outside the function. No observed acceptance or state error warrants a node change here.

## RCL · 58 blocked constructions

D and E are supposed to inherit U. U links library L. With only U in the instance parent list, [composition validation](../../hvm/src/contract/admission.rs) requires the missing L. Adding L as a parent makes an updateable contract a parent, which the same admission path disallows. The signed controls exercise both restrictions. A locked L at revision zero permits an alternative construction with different assumptions.

The [recall fixture](../tests/semantic/contracts/recall.rs) runs the stipulated runtime on injected D/E records. The resulting calls, costs, edits, probes and state transitions can be checked under that opening. Deployment of the frozen composition is still blocked. This affects 58 of 84 RCL cases, 1,548 of 2,430 related RECALL intervals and 420,969 of 640,605 boundary points. These counts come from nested families. Each affected primary keeps `BLOCKED` even if the seeded decision matches.

**Root cause after the archived run.** The [RCL model](../semantics/topics/RCL.md) combines the inherited implementation in RCL-R03 with an independently editable dependency in RCL-R04. The model explicitly conditions execution on setup. It omits the prerequisite already identified by [CODE-R03](../semantics/topics/CODE.md) and exercised by CODE-017. Each direct library of each parent must itself appear in the instance's inheritance list. Every such member must have neither Change nor Append. The local library table cannot satisfy the membership test. This restriction also appears in the legacy source at `vm/src/action/contract_exec.rs`, in `check_static_inherit_parents` and its membership test. The source comment calls for immutable v0 parents. No legacy execution was needed for this comparison.

Rechecking the archived primary histories identified exactly the pairs AD, DA, DD, DE and DC. They account for 38 old and 20 new cases. For each case blocks 0–1 refuse D and E for missing membership, blocks 2–3 refuse the expanded lists for the update hook, and all 232 refusals preserve their openings. Block 4 accepts the independently deployed immutable variant. Blocks 5 and 6 compare the variant and seeded execution on different openings. Both accept in 21 cases and both refuse in 37. The 26 AA, AB and AC histories use only the six admitted contracts. They do not prove the eight-contract setup.

Changing deployment order cannot recover the proposed composition. [Edit rules](../../hvm/codegen/src/contract/edit.rs) freeze inheritance and merge hooks by replacement or addition. Changing the body of Change to veto all edits leaves its selector present. The [update path](../../hvm/src/action/update.rs) also checks the proposed image. Even L0 has Change, so the limitation precedes the first edit.

**Recommendation.** Preserve the conditional model and the failed admission histories. For a future executable edition, use locked L and parents [U,L] to measure inherited routing. Use a directly linked mutable library to measure real upgrades. Two different locked deployments can compare This and Self, but cannot prove an in-place upgrade. Making the original combination deployable would require a separate decision on inheritance semantics.

## Thirteen incomplete predictions

### Eight historical diamond premises

[The fixed-proof report](../tests/semantic/assets/MINT.md) lists the available proof, control and missing input separately for each row. The archived predecessor hash and reward address bind the birth. Reusing the proof after changing either field cannot establish the original proposition.

| Cases | Missing premise |
| --- | --- |
| DIA-001 | First birth at the stipulated synthetic opening and height. |
| DIA-002, 003, 004, 006 | Consecutive proofs with the exact requested parent, fees, heights and previous burn state at four transition boundaries. |
| DIA-010 | A matching singleton transfer signed by the actual recipient in the prescribed mint block. |
| DIA-019 | Two distinct names and recipients that both succeed alone at the same number. The second bid in the paired block does observe the first tentative number. |
| DIA-022 | A proof paying the zero address at that number, followed by a correctly linked successor. |

Seven original mainnet windows supply separate positive evidence. The tests use 57 consecutive block bodies across the windows, 16 births and signed and deliberately false ownership checks. They preserve the real signed actions, predecessor links and smelt bytes. Each starting ledger is supplied, including balances and prior mint accounting. This establishes the selected transitions and leaves the eight original constructions incomplete. No new mining was performed.

### Four policy rows

| Case | Distinguishing observation | Unresolved choice |
| --- | --- | --- |
| AST-029, TX-060 | Signed `AstSelect(0,0,[])` accepted. | Require a business leaf in every tree, or exclude only guard-only trees. |
| INS-032 | Value 65537 has a three-byte mantissa and a five-byte full encoding. The request was refused. | Apply the four-byte limit to the entire amount or to the mantissa. |
| IR-036 | The second kernel reservation succeeds after a declared 17-byte output produced 16 bytes. | Settle 19 resource units on actual output, or retain 20 on declared size. |

The two empty-selector rows are separate observations of one policy. The current outcomes do not turn an OPEN prediction into a rule. The alternatives are retained in [the frozen policy tables](../semantics/review/alternatives.tsv).

[All 73 policy controls](policy-choices.tsv) were matched to 213 signed attempts, including setups and follow-ups. The [reader](../tests/semantic/evidence/policy_choices.py) reconstructs action bytes, compares both hypotheses, checks publication and verifies each distinguishing control. It rejected 292 alterations. The `consistent_side` column describes these inputs only. A control marked BOTH cannot distinguish the policies.

| Policy | Ordinary observation | What separates the alternatives |
| --- | --- | --- |
| D01 | Nine accepts and three refusals | Three empty shapes are admitted. Guard-only trees fail. A payment leaf under a zero cap changes structural eligibility without transferring funds. The S11 wrapper pays 40 gas on a successful child attempt. |
| D02 | Nine accepts and twelve refusals | Twelve three- or four-byte magnitudes exceed the four-byte limit on the entire amount. A denied edit permits a new edit one block later. Accepted edits retain the new title until the cooldown ends 200 blocks later. |
| D09 | 28 accepts and twelve refusals | Eight third-call decisions change. In 25 additional rows only local charges differ, which may include work in refused candidates. Seven rows cannot distinguish the alternatives. |

For D09 the ordinary and instrumented candidates use the same deployed parent. FORK-045 starts with 57 available units after overhead and caps of 16, 17 and 16. Actual settlement consumes 19 twice, leaving 19 for the third reservation. The instrumented sibling spends one extra unit after the second call, leaving 18. It refuses. The reader separates overhead and the extra instruction's compute charge from the local kernel debits. This shows the effect of the alternative resource policy under these assumptions. Both packets execute under the installed engine.

### PAY-050 · quantified arithmetic

The parameter spans all integers from 1 to 2,100,000,000,000,000. The signed campaign samples 101,978 points at carry, width, and related boundaries. The [integer model](../tests/semantic/evidence/satoshi_model.py) checks the variable SAT component, both final balances and canonical Fold64 round trips over the full interval. Each of 13 partitions has a satisfiable range witness. All 39 negated predicates per partition are unsatisfiable in that model. The constraints assume the fixed legs and authorization succeed. They cannot establish that every signed block would execute those steps. This row remains `INCOMPLETE`.

## Source and test controls

- Two of the 787 indexed files differ from the reviewed Profile 04 before execution. They are `hvm/codegen/src/exits.rs` and `hvm/wire/src/rt/ir/codec.rs`. [The source index](sources.tsv) preserves both digests. The follow-up above rules out those two changes as the cause of IR-015.
- AST-040 distinguishes a damaged opening (582) from a forced I/O failure (581) and the successful retry. DIA-032 also exercises the forced I/O failure. Early receipt and header rechecks lost the injected fault and instead observed the healthy branch. The retained diagnostic streams show those harness errors. The corrected verifier supplies the fault for rechecks and keeps the identical healthy retry as its own observation. AST-041 exercises restoration failure in a disposable draft.
- Equal contract revisions and sizes need a specific cache premise in CODE-052. Exact call-site budgets in IR-034 and IR-035, a configurable host policy in HOOK-037, storage parameters in STORE-041 and STORE-042 and reduced rebate budgets in GAS-030 and GAS-031 have distinct scope. [The evidence guide](evidence.md) links their separate controls. A correct control on another opening leaves the primary qualification unchanged.

### Diagnostic artifacts

The [passive frame trace](../tests/semantic/evidence/DISPATCH_TRACE.md) and the first argument diagnostic differ in 63 observations across 50 cases. The older diagnostic retained mutable list arguments until after execution. For ALS-001 it displayed `[2, 3, 4]` where the actual initial value was `[2]`. The frozen alias classes and append order reproduce both snapshots. The live values and mutation stamps agree with the prediction. Use the passive entry snapshot for initial operands.

The first approval identity experiment used a shared marker. Two edits within CODE-042 overwrote it. The retained [control](../tests/semantic/evidence/IDENTITY.md) gives the two edits separate markers and checks a false assertion on a sibling. Equal bytecode in the original 35 approval observations and 55 call sites still requires inference about identity. The alternate signed experiments establish distinguishability under the adjusted programs.

