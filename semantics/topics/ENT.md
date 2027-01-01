# ENT · What can an IR body consume on entry?

[66 primary cases](ENT.tsv) select from [168 concrete combinations](../hvm/entry-stack.tsv) of seven prefixes, four typed exits and six sites. These MODEL rows use [profile 04](../review/BASELINE.md) and its [changed declarations](../review/profile-04.tsv). An off-chain check with an unspecified entry, admission of a stored function, frame preparation and interpretation of a returned value answer different questions. Record the first stage that stops the candidate.

## Common payload

Use [XIT notation](XIT.md) with an implicit top-level sequence. Concatenate the prefix bytes below and `ee f3 0002 f2 0001 f9 01 v 24`. This suffix is `RET(R[B[E1(v)],U0])`. Count only B and R. E1 supplies v to R, crossing B. Following [IR-R04](IR.md), expect `v e2 0002 42 24 ee` after expansion. The jump skips the discard and U0, then RET consumes the supplied value. The four v bytes are 2b for Bool(false), 2a for Bool(true), 24 for U8(0) and 25 for U8(1). Matrix tags F and T denote the booleans. In transfers F is the fallback address.

| Form | Prefix | Local child obligations | Allowed root inputs in this domain |
|---|---|---|---|
| bare | empty | None | Empty, Argv, Shared(2) |
| pop | `f0 0001 42` | X(POP) at root | Argv, Shared(2) |
| two | `f0 0002 4242` | X(POP POP) at root | Shared(2) only |
| inner | `f2 0001 f0 0001 42` | B contains a read below its own floor | None |
| own | `fa 0002 25 f0 0001 42` | L produces and consumes U1 | Empty, Argv, Shared(2) |
| carry | `f2 0002 f0 0001 25 f9 00` | B reaches its own valueless exit with one live extra value | None |
| skip | `f2 0002 f9 00 f2 0001 f0 0001 42` | An unreachable nested B still has a read below its floor | None |

The `wire` column omits the outer action or function envelope. `local_region` means the nested regions satisfy their own obligations. `empty`, `argv` and `shared2` predict the root check at exactly 0, 1 or 2 initial operands, including child obligations. `optional` is the union of the first two checks. There is no optional entry at execution. The spare operands in these small bodies stay below the returned value. All forms are independent of stack and expansion limits in this example. Do not generalize this table to arbitrary raw bytecode.

## Placement and financing

At H=900000 use full validation with profile 04 active as a hypothesis. P funds and signs each fresh type 3 transaction, fee 10000 zhu, gas_max=99, sufficient HAC for all charges. Miner, P, empty ordinary A and F, script S with 9 HAC and a fresh prospective contract B are distinct. Use an independent parent for every coordinate. Bind all lengths, selector signatures, proofs and addresses to that coordinate. Recompute S and its funding for each LOCK. No other payments, authorizations, approvals, callbacks or receipts are required. A new ordinary fee and identity apply per transaction.

In each row T uses `S11[first, P→F 1 zhu]`. A grouped first child is `S22[P→A 3 HAC, Main]`. Both transfers there use inline ordinary destinations. W precedes selection in T where indicated. For a stored body, put a separate kind 40 deployment D immediately before T in the same candidate. D has no constructor, parent or libraries. Its only functions are the ones stated. Use a valid image with billable length n=encoded length+64≤2048 and full price 500000000 u238 per billable byte under [STORE](STORE.md). Choose a valid low fee purity. A bad stored body first fails D. No T is attempted then.

| Site | First child and placement of the payload | Input to the IR body | Consumer |
|---|---|---|---|
| MAIN | Grouped, kind 44 Main contains the IR | Empty | Main status |
| LOCK | Kind 14 S→A 3 HAC, W registers the corresponding short script proof with IR body | One packed lock argument | Lock status |
| PAY | Kind 1 P→B 3 HAC, B.PayableHAC contains the IR | One packed hook argument | Payment status |
| FINAL | As in PAY with a normal raw Payable registering Nil once. B.Deferred contains the IR | One packed deferred argument | Cleanup after selection |
| DATA | Grouped, raw Main uses PNIL, Ext.Edit B.f, POP and END | One packed Nil | Ordinary data discarded by Main |
| TAIL | Grouped, raw Main uses P1, PNIL and CODE_CALL B.f | Two shared slots, top Nil | Replaced Main status |

For DATA and TAIL use the correct B slot in the transaction address list [P,B]. f is external, takes zero declared parameters and has no output conversion. No instruction after replacement runs in the old body. All other entries and surrounding actions use valid encodings. Use the [receipt and selection conventions](HOOK.md) and [common acceptance rules](../ACCEPTANCE.md).

## Derivations

- **ENT-R01** A single root POP needs one operand. Optional admission can succeed where the actual Main check cannot. MAIN reaches the first payment and the attempt to run Main, then stops at preparation before paying the Main entry base. LOCK supplies the operand. W must admit the IR before the payment. Ordinary calls, Payable and Deferred have one input even for an empty parameter declaration or a Nil value.
- **ENT-R02** With two POPs even one packed input is insufficient. A hypothetical Shared(2) would suffice. The contract function must first be storable under Argv. Reject D even when every intended caller uses CODE_CALL with two operands. A later wide stack cannot authorize an earlier deployment.
- **ENT-R03** Check an explicit child's relative height independently of the caller prefix. Reject inner on the first POP in B, carry on departure from B and skip on the nested B obligation. In skip the enclosing E0 does not make the malformed child admissible. Distinguish a rejected W or D from the later preparation stop in MAIN.
- **ENT-R04** In own, the list pushes its own U1 and removes it. This both repairs the missing operand and respects the list floor. The subsequent E1 alone supplies v. Changing T to U1 changes the outcome of a synchronous status consumer even with identical instruction counts.
- **ENT-R05** With no prefix all placements reach the suffix. Use these as controls for the return convention. F and U0 deliver. DATA discards even T and U1. At MAIN, LOCK, PAY and TAIL, T undoes the first child and pays the fallback. U1 faults without fallback. At FINAL both T and U1 discard the candidate. Preserve the distinction between a late refusal and an invalid status even when both discard it.

## What to observe

`entered` counts execution of this IR body alone. `attempts` counts selected tree edges visited, including failed attempts. Charge 40 each. The grouped route visits three edges before any fallback, the other routes one. A fallback visits one more. W or D failure visits zero. `ir_compute` includes ceiling(raw bytes/20) per activation, three executed suffix instructions and 0, 1 or 2 prefix instructions for bare, pop or own. Keep these charges even on a compiled-code cache hit. Add the surrounding entry bases, raw instructions, cold loads, transaction costs and applicable success surcharges separately. Retain the first stop and attempted charges even for rejected candidates.

`P_out_zhu` excludes fees, gas and deployment. A normal LOCK reduces S to 6 HAC. Other deliveries debit P by 3 HAC. A fallback debits P by just one zhu of business value. `deployment` counts surviving B records. An accepted fallback keeps a preceding D. Include IDs of surviving transactions, their fees, gas burn, any D charge and the 8 HAC reward for an accepted candidate. With rejection use the entire parent state including absent B, no transaction IDs and no new reward. Never infer which status was returned from balances alone.

## Design review

A tool that accepts a program under either starting height can mislead an author preparing a Main action. Show the required input and placement on the result. A second design choice concerns future code usable only through replacement. Allowing it would require a separately specified admission rule, including how ordinary invocation is excluded. Do not infer that rule from a possible live frame. Compare `hvm/src/action/main_call.rs`, `hvm/codegen/src/contract/admission.rs`, `hvm/src/frame/prepare.rs` and `hvm/codegen/src/exits.rs` against the [pinned profile](../review/BASELINE.md) before binding a concrete program.
