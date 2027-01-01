# Which HVM interactions have a concrete prediction?

The [pair table](hvm-map.tsv) covers all 45 unordered pairs of ten HVM concerns. It cites 82 distinct primary cases in 14 topics. **Forty pairs** have a direct or ordered example, **two** have a placement restriction with a legal separate-transaction comparison and **three** have a new conditional signature example. This is a review of expected semantics. No candidate was run.

For a quick counterexample, compare rows 018 and 025. A skipped action can require a signature before any selection runs. Later, an actual signer can still lose a payment in Deferred because the prior invoice belongs to someone else. The useful evidence is the exact signer set in the first case and the relationship between that set and the stored right in the second.

## Locate a pair

Each cell gives the three-digit suffix of a PAIRH row. The lower half mirrors the upper half and is omitted. Ten choices for one concern and nine for the other, divided by two for order, gives 45. The table follows the triangle in row order.

| Concern | P2SH | AST | AUTH | DEFER | UPGRADE | INHERIT | LIBRARY | REENTRY | STATE |
|---|---|---|---|---|---|---|---|---|---|
| HOOK | 001 | 002 | 003 | 004 | 005 | 006 | 007 | 008 | 009 |
| P2SH | | 010 | 011 | 012 | 013 | 014 | 015 | 016 | 017 |
| AST | | | 018 | 019 | 020 | 021 | 022 | 023 | 024 |
| AUTH | | | | 025 | 026 | 027 | 028 | 029 | 030 |
| DEFER | | | | | 031 | 032 | 033 | 034 | 035 |
| UPGRADE | | | | | | 036 | 037 | 038 | 039 |
| INHERIT | | | | | | | 040 | 041 | 042 |
| LIBRARY | | | | | | | | 043 | 044 |
| REENTRY | | | | | | | | | 045 |

- HOOK means synchronous abstract transfer entries, including Permit and Payable. P2SH means registration and subsequent use of a script proof. AST covers selection, rollback and tree legality. AUTH covers transaction signatures, dynamic payer checks and the program's use of those signatures.
- DEFER covers registering, restoring and draining a callback. UPGRADE means a contract edit, its old approval hook and the resulting edition. INHERIT tracks selector lookup through a parent. LIBRARY tracks dispatch through a library slot and the context that executes its code.
- REENTRY requires another active invocation of the same instance while a caller waits. Rows 008, 016, 023, 029, 034, 038, 041 and 045 include the stronger same-selector form. Row 043 uses distinct bodies at the same instance. STATE requires an effect or right carried between transactions. Separately record whether a block boundary protects that history.

| Scope | Rows | What the cited cases provide |
|---|---:|---|
| DIRECT | 22 | The focal interaction within one transaction. A row can compare independent controls or name a later consequence. |
| ORDERED | 18 | A setup, dependency, publication or contrast over successive transactions, with the cut retained where it matters. |
| BOUNDARY | 2 | A forbidden placement and an allowed way to exercise the surrounding operations in separate transactions. |
| CONDITIONAL | 3 | Existing components for the new composite inputs below. Their original IDs keep their own predictions. |

The cases cell contains primary IDs separated by a plus sign. Open the matching topic's TSV and read each ID with its companion Markdown guide. A plus links evidence. It only implies an ordered composition when setup and path explicitly say so. In particular, letters, units, heights, editions and cuts are local to a fixture. A quoted LIF triple is [A HAC, B HAC, A.r], with the same amounts at A.x and B.x after confirmation and script balance 32 minus the two amounts. In RDR the key D records dispatch, while in RNT the letter W denotes a replacement Main.

Keep the basis, reach and qualifications of every original case. Treat the comparison and any new combined predictions as **ASSUMED MODEL**. The coverage count is over named pairs. It establishes neither that every combination of programs is reachable nor that a concrete deployment or consensus implementation conforms. In particular a SAT endowment still needs an independent funding history.

## Three signature comparisons

For the three conditional rows use a strict chain 0 type 3 transaction at 900000 after a valid parent. Take the named base fixture, short admitted raw programs, distinct ordinary roles, byte 99, fee 10000 zhu and ample funds and limits. Use a fresh signed wire for each variant. Additional V is an ordinary account distinct from every other role. When used, place one top-level kind 0x0414 RequiredSigners with a single inline address before the business action. Require exactly the main and that signer. For the companion omission, remove the guard and signature together. If the guard remains and the signer is missing, stop at static admission in all three examples.

Each CheckSignature uses the raw 21 address bytes as an ACTVIEW 09 request and consumes the returned Bool in its stated frame. Assume a valid verification result for each supplied signature. The comparisons concern the consequence of those inputs. Bind identities, bytecode, prior deployments, prices and resource headroom independently. Capture a new meter for the changed programs, including the literal push, query, branch and every reached entry. The 21-byte request and one-byte reply contribute 2+1 resource units to ACTVIEW and the operation costs 32 compute. Apply [BASE](../ACCEPTANCE.md) once per retained transaction. No original full-program gas total is transferred to these variants.

### 026 · Make a cosigner visible to the old Change

Use [CODE](../topics/CODE.md) with M as main, A at revision zero, k absent and external f returning U8(2). Replace f with U8(3) and replace G, the Change hook, with one returning Bool(true). The old G first writes U8(1) to k and returns the negation of CheckSignature(V). Keep 41 the only non-guard action. Price the same edit before approval in both cases.

M alone passes static checks. The old vote returns true, so undo k, the proposed record and edition, tentative burn and counters. M and declared V pass both static and old approval checks. Retain k=1 and revision 1. In a separate successful reader transaction the new f returns 3. A substituted candidate vote would wrongly refuse the second input. Compare [the signer ABI](../topics/ENV.md) separately from edition eligibility.

### 027 · Put the payer check in an inherited receiver

Use [HOOK](../topics/HOOK.md) with main M and dynamic ordinary payer U. Use U in the guard instead of V. U starts at 9 HAC, B at zero. B has parents P,L and no local PayableHAC. Both parents lack parents and update hooks. Only P supplies that selector, and P lists L in slot zero. Deploy L before P before B. Under Main Edit issue one inline kind 14 ACTION for U→B 3 HAC. The inherited handler requires (Address U, Bytes f80103), main M and CheckSignature(U). On success it invokes Use.Edit L.f to set U8(7) at B.k and returns Nil. Reject mismatches by nonzero U8.

With U declared and signing, the dynamic authorization and receiver query both pass. Keep U/B=6/3 HAC, B.k=7 and untouched parent status. With only M the transaction is statically admissible, but the dynamic debit faults before a receiver or helper can run. Keep 9/0 and k absent. The omission therefore gives **no observation** of a false signer query in P.

### 029 · Condition only the inner debit on a signature

Start from [RNT](../topics/RNT.md) at X.Payable with FRESH, This and the original registration by X. Keep the bridge and both visits in Edit. In the invocation of A.visit with argument 1 only, after the two reads and before the debit, query V. On true put k=8. On false skip that PUT. Return the same U8(21) in either case. V has no payment obligation. The earlier query inputs stay k=9 and A=2 HAC.

In each case the bridge adds 100, the waiting outer call writes r=121, rereads k and subtracts two. Without V it sees 9 and leaves 7. With V it sees 8 and leaves 6. Both candidates deliver six HAC and write d=6. A separate seven-unit availability query distinguishes them. The original View case supplies the read-only arithmetic. Here both branches execute under Edit, with the program choosing whether to spend.

## Legal placement and evidence

The two BOUNDARY rows prevent a false inference from an invented trace. In 020, a kind 41 hidden under selection fails whole-tree scope even in a branch expected to be skipped. Perform the update in its own transaction and apply the next lock against the newly effective cap. In 031, an edit between two booking actions would violate the top-level rule. Finish the booking and its drain, submit the edit separately, then start a new booking. The original queue never crosses that boundary. See [the entry review](ENTRY-REACH.md) and [LIF](../topics/LIF.md).

For every row compare the first decisive failure, intervening reversals, actual provider and state owner, typed entry result, charged work, bindings, registration history, published IDs and final business records. Keep a failed candidate's attempted writes separate from the surviving head. Evidence requirements come from [acceptance](../ACCEPTANCE.md) and [the HVM records](../hvm/evidence.tsv). Relevant local declarations include `protocol/protocol/src/actions/guard/signers.rs`, `protocol/protocol/src/validation/level/mod.rs`, `protocol/base/src/action_runtime.rs` and `hvm/src/{machine/transaction,machine/entry/invoke,machine/entry/returns,machine/hooks/p2sh,machine/runtime/deferred,contract/admission,contract/resolve,action/update}.rs`.
