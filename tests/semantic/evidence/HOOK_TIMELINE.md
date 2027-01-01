# Receiver entry timelines

Run after the frame tables have been closed.

```sh
python3 -B tests/semantic/evidence/hook_timeline.py JOURNALS CHECKS OUT.tsv
```

The checker reads the three original primary journals for receivers, frames and witnesses. It also reads `CHECKS/frames/cases.tsv` and the three compressed tables for transactions, frames and sites. IDs join the three journals. The original block position and transaction ordinal disambiguate repeated transactions and cuts. Sorting the output by frozen ID makes top-level scheduling irrelevant. Rows inside a transaction must remain in their recorded order.

The checks cover the primary histories of 363 predictions. Setup blocks and continuation probes remain outside the reported timeline. The checker reuses the receiver history selection, account derivation, signed ledger and settlement checks from [receiver_cases.py](receiver_cases.py), the contract record decoder and the structural validators for frame and witness records. The scenario programs and expected entry sequences are additional assertions. No case is selected by its observed verdict.

| Frozen scope | Additional assertions |
|---|---|
| HOOK 001–052 | Signed transfer bodies, pointer resolution, exact HAC, SAT, diamond and issued asset tuples, P2SH root, proof order, script arguments and actual kind, status type, inherited code, hook order, calls made under suspension, fee payer and balance views, recursive denial, deferred registration and failure chain |
| CBK 001–065 | Main groups and direct payments, payment amount and direction, W or Permit before Payable, caller resumption, lock ordinals, transient reads, inherited helper writes, binding and registration results, callback kind and value, retry and expiry, the 128-proof boundary, cache pressure, ordered registration and drain lengths |
| LCK 001–112 | Each selected STAMP history, guard at the correct script, repeated versus fresh reads, KEYED context, PASS, TAIL and DROP behavior, payment and group rollback, separate transaction lifetimes, cleanup and fallback |
| RLY 001–082 | Each selected RELAY history, T and library indices, invocation and replacement bytes, probe location and effect, forwarding versus ignoring a vote, actual host dispatch or denial, entry-specific failure and nested wrappers |
| SIG 001–052 | Each selected VOTE history, zero execution on invalid signer sets, intrinsic overlap, exact required and supplied voter sets, presence, count and threshold query arguments and answers, debit authority, write before final vote and root choice |

## Evidence and reconstruction

* Decode each top-level kind 46 body, retaining the witness independently of the lock, its typed library table and sibling orientation. Rebuild the leaf and path to the script address. Check each executed P2SH entry against the corresponding registration. HOOK-023 separately decodes its nested registration and expects no runtime dispatch.
* Compare the complete typed initial stack, selected program bytes and return of each planned entry. Reconcile ordinary calls with the caller's immediate, library source, selector, input, callee bytes, and returned value on resumption. A replacement need not resume its old frame.
* For a VM transfer, compare the yielded byte vector and host result including resolved addresses, kind, amount and handler status. Check that payment hooks run after dispatch and before caller resumption. A denied recursive request has an operand but no handler. An unauthorized debit can reach the handler and fail. A recipient refusal can follow a successful handler and leave the caller interrupted.
* For ACTVIEW and ACTENV, check handler payloads, typed replies and the complete resumed stack. The script also checks scenario-specific query results, selected memory and storage operations, the ordered exit chain and nested Main wrappers.
* Match candidate hashes and decisions, transaction counts, regular transaction cost triples, frame journal digests and the full regenerated focal frame tables. Replay passive witness save, commit, undo and publication, bind each signed transaction to the block wire, and compare retained fallback deltas with the published balance. Static SIG rejections have no local vector and must have no VM events and zero compute, resource and storage.
* Twenty-one in-memory negative controls perturb the decoded evidence after the genuine record passes. Examples include a transposed entry pair, the wrong counterparty, a changed asset width, script kind or witness, an extra recursive handler, stale state, an incorrect context, a changed host reply, reversed cleanup identity, an altered drain body and a false voter answer. The run fails unless each mutation triggers a scenario assertion.

## Reading a row

`positions` lists zero-based block offsets in the original receiver record. `attempts` excludes coinbase. A slash separates successive regular transactions in `trace` and `route_plan`. The frame order is preparation order, so the result printed beside a caller describes its eventual exit. `M` denotes Main, `W` a script, 55–58 Permit, 65–68 Payable, 50 Deferred and `call` an ordinary method or replacement. `!` means the frame has no normal recorded return. A truthy return is distinct from an interrupted frame. `*N` compresses consecutive identical entries.

`route_plan` describes the expected binding checked against the bytes and arguments. For example, `65@C4(W1)<C3` means C4 should receive HAC from the first script registration using C3's inherited body. C numbers denote deployment nonces under the fixture's deployer. P denotes the main signer, U another signer, D the RLY recipient and F the fallback address. W numbers denote the registration position in this transaction. For methods, `call1@C2` gives the selector and expected code provider. `argv_sha256` commits to the nested array of observed initial stacks by transaction and frame. The other two SHA-256 fields bind whole source lines, including their line terminators.

`proofs` counts top-level signed registrations, including failed and skipped ones. `registration` counts attempted callback registrations and `registered` counts those whose instruction resumed, including later reversals. `surrounded` counts ACTION sites with a checked callback interval. `resumed` counts ACTION sites whose caller continued. `handlers` counts host responses. `fallback_zhu` gives the retained change at F. `selections` comes from retained receipts. `frozen`, `unpublished` and `reverted` count passive witness writes across the selected blocks, including block bookkeeping. An inner overlay can be merged or discarded before an individual write reaches that observer.

## Evidence boundaries

* The observer records code and stack values at entry, yield and termination. It does not directly export a successful reserved entry's selector, owner, this-address, context or active-depth counter. The expected route follows from the frozen transfer, typed argument, deployment records and call instructions. A context query, a distinctive effect or an explicit error owner supplies extra evidence where present. A matching body alone cannot identify a caller. `?` and `shared_body` flag bodies with multiple candidate sources among the opening contracts and top-level proofs. Their absence is not a certificate of execution identity.
* CBK-057 through CBK-064 use indistinguishable END-only cleanup bodies. `anonymous_drain` reports the observed number of such bodies. The script checks the registration order, body count, attempt that exhausts the base charge, meter and exposed failure owner. It does not infer a per-body owner or captured handle ID from identical bytes. CBK-055 has a failed lookup with no prepared Payable body. Its entry contributes to the frozen E term through the actual failure chain. CBK-065 stops during creation, before a drain.
* HOOK-037 has scope `strict-control`. The strict execution stops with ActDisabled in the suspended payment and the Main wrapper. No third entry is observed. The conditional OutOfCallDepth claim requires the assumed host and is not established by this strict block.
* This checker does not directly observe opaque handles, every transient write, every opcode, unattempted alternatives, exact cache occupancy or missing event timings across independent observers. The sibling checks cover selected primary IDs. No additional auxiliary rows are promoted to full-block evidence.

