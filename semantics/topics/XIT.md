# XIT · From a nested IR exit to a final payment

[Primary cases](XIT.tsv) and [the exit matrix](../hvm/exits.tsv) connect structural admission, typed return, ordinary calls, P2SH, inherited code, reentry and deferred settlement. Read the [byte profiles](../review/BASELINE.md) first. All XIT examples use 0xfa IRLIST and 0xf1 IRLISTR. These shapes refer to the reviewed declarations. No assumption about historical activation follows.

## XIT-R01 · Five ways to leave a region

At H=900000 use strict mainnet validation, type 3, one fully funded ordinary payer P, gas_max=99, ordinary fee 10000 zhu and a separate miner. Blocks are independent. Code uses valid IR configuration, legal limits, no hidden return casts and no user-defined opcodes. Assume independent funded addresses and commitments for each different program. B and R mean explicit IRBLOCK and IRBLOCKR inside the implicit function root. L and J denote IRLIST and IRLISTR. X is IRBYTECODE. U0 and U1 push unsigned U8 values. T and F as expressions are booleans. Eᵢ denotes IRLEAVE i. Operands in parentheses supply a result to the selected block. A list is a sequence without implicit pops. A normal exit leaves 0 values for L and 1 for J. An ordinary block discards an expression used as a statement.

| Shape inside Main | Normal effect and discriminator |
|---|---|
| L[] | Valid statement, zero values |
| J[U1] | One value. When used as a standalone statement, enclosing block discards it |
| L[U1,X(POP)] | List owns a value for POP, zero remain |
| J[U1,X(POP),U0] | One result U0, can supply a parent expression |
| R[B[L[E1(v),NOP]],Nil] | Only R and B count. Exit supplies v to R and bypasses Nil |

Validate even skipped operands and list tails. A declared result does not authorize consumption of a preexisting outer operand. A transfer directly to an outer exit is checked in its target region. Packing a list, map or tuple requires an explicit nonzero literal count immediately before the final packing instruction, matching the number of preceding items. Map arity must be even.

## XIT-R02 · A common discriminating expression

    Branch = IRIF(c, E1(v), NOP)
    Plain  = R[B[Branch], Nil]
    Zero   = R[B[L[Branch,NOP]], Nil]
    One    = R[B[J[Branch,U1]], Nil]

c is the supplied Boolean, not an integer. v is one of Nil, Bool(false), Bool(true), U8(0), U8(1), Bytes(00) or Bytes(01). Embed the literal at the exit. All evaluated entries finish by returning the stated expression or status. Inspect the raw typed value before status conversion.

- For true, E1(v) skips B and exits R, returning v. No wrapper adds a target. In One the enclosing block's normal POP is bypassed.
- For false, control stays in B. Zero leaves no residue. One produces U1, discarded once because the expression occurs as a statement. R yields Nil for every shape. A retained U1 would give an incorrect result.
- For these three shapes the same c and v determine the same result at a given site. Code bytes, operation counts and charges may differ. Rebind any witness or address that commits to different code. Mark the path independently even if v is Nil.

Use no external constant folding when binding the programs. A valid raw form for a statement replacing the indicated root is followed by END unless an explicit RET is given. In isolated structural rows `check x=n` means assert equality in Main, then END. Admission rejections refer to submitting the indicated Main body, never to requiring an invalid contract in the parent.

## XIT-R03 · Eight distinct value consumers

A, D and Q are distinct contracts. P, Fallback and the miner are distinct ordinary accounts. S is a script. P holds 100 HAC, A and S each hold 9, D and Fallback start at 0. All keys are single bytes, initially absent. Q is update-locked, has no parents and owns a sentinel Q.k=99. Required handlers exist with sufficient authorization. Rebind the parent separately for each row. All state writes below are scalar U8 status writes. Unspecified entries return Nil.

The top-level selection is S11[first, P→Fallback 1 zhu]. The first child always enters Main. All payments below run by Main ACTION at depth zero. For LOCK register the corresponding P2SH witness at top level before selection. Consume returns as specified. Independent probes may read status at H+1 or from the surviving parent.

| Site | First child | Where the expression is consumed |
|---|---|---|
| DATA | Main calls external A.f by Ext Edit. f writes A.k=7 and returns the expression | Ordinary untyped data. Main consumes it without forwarding and returns Nil |
| PASS | Same A.f as DATA | Main forwards the result unchanged as its own status |
| LOCK | S pays D 3 HAC. D.Payable writes D.k=9 | Script returns the expression as lock status before D runs |
| PERMIT | A pays D 3 HAC. A.Permit writes A.k=7. D.Payable writes D.k=9 | Permit returns the expression before D runs |
| PAY | P pays A 3 HAC. A.Payable writes A.k=7 | Payable returns the expression while Main is suspended |
| PARENT | Same payment, A inherits Payable from Q | Q's body writes A.k=7 and returns the expression. Preserve Q.k=99 |
| RESUME | P pays A 3 HAC. A.Payable writes A.k=7 and registers A.Deferred, which writes A.done=8 | Payable succeeds. Main resumes and returns the expression before cleanup |
| FINAL | Same registration and writes as RESUME | Main succeeds. A.Deferred writes A.done=8 then returns the expression |

## XIT-R04 · Decision and journal

Typed data alone cannot veto a payment. For status, Nil, Bool(false), U8(0) and Bytes(00) permit completion. Bool(true) at the six synchronous status sites selects fallback and erases the first child's effects. A nonzero integer or byte string faults. At FINAL all three unfavorable statuses reject the block, even though selection finished. A lost registration at RESUME can never enter Deferred. A failed Deferred at FINAL did enter and did write provisionally. Neither leaves A.done. No failure alters Q.k. S has no contract status table.

`P_business_delta_zhu` excludes BASE. On each acceptance also debit P's ordinary fee and charged gas, add the scheduled reward and ordinary fee to the miner, burn gas and publish the ID. Apply the complete [acceptance accounting](../ACCEPTANCE.md). Candidate rejection applies none of these deltas. `entry_base` counts 48 per Main, 64 per script and 80 per entered Abst. No separate entry base for A.f or inheritance. `ast_gas` is 40 per attempted selection child. These are local subtotals even on rejection. Include warm/cold access, IR length, host actions, storage, instruction and resource costs once. Status storage costs 64 dynamic gas per one-byte key and value written, including attempts whose business effects are later lost.

## Design review

A compiler can preserve a displayed result and still change the persistent outcome by changing its type or the boundary at which it is interpreted. Compare Bool(true) with U8(1), and DATA with PASS. Conflating an ordinary call and an entry would erase A.k in a valid DATA case. Compare RESUME with FINAL before treating refusal as recoverable. Finally, static region rules should make the meaning of an outer value independent of surrounding temporaries. A list whose legal output depended on a caller's stack would defeat local reasoning about composition.

See [IR](IR.md), [HOOK](HOOK.md), [CALL](CALL.md), `hvm/wire/src/rt/ir/{position,parse/stack_rules}.rs`, `hvm/codegen/src/{emit,exits}.rs`, `hvm/src/machine/entry/returns.rs` and `hvm/src/action/p2sh.rs`. Admission classes and status assumptions are conditional on that profile.

