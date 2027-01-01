# Authority, lookup and frame identity

The matrices classify the next operation at a specified site. All cells use ASSUMED and MODEL. Separately establish that the program can reach the site. A static rejection during deployment or validation prevents any claim about runtime execution.

## The 22 starting positions

[sites.tsv](sites.tsv) binds P to the transaction main address, S to a script with a valid witness, T to the transaction address table, W to the script's own library list, A to a state contract, U to a direct parent and L to a library. For inherited code take A's parents [U,L], with U listing L. Both are update-locked, with no further parents or shared reserved selectors. Use an independent construction with L as an ordinary library for direct calls from A. A0 and A1 can use different definitions.

- `this` identifies the state contract, `context` the current address, `code` the implementing contract and `table` the owner or source of the library bindings. A dash denotes absence. Neither a script nor Main acquires a contract merely by having an address.
- Function depth and the number of active VM entries are independent. Main and P2SH start at 0, Abst at 1. Invoke and CODE_CALL both increment depth. With limit 32, 30→31 is allowed and 31→32 fails. CODE_CALL reuses the workspace, intent stack and original return contract.
- Assume valid encoding, arguments, authorizations, depth headroom, budget and library slot i, ordinary contract code, no injected libraries and all earlier checks passed. A local predicate may be meaningful even when a proposed fixture cannot get through earlier checks.

## Ext-A

[permissions.tsv](permissions.tsv) crosses every position with the [39 standard hosts](../catalog/hosts.tsv). DENY means ActDisabled before running the handler. DISPATCH still needs valid payload, authority, business conditions and callbacks.

Pure excludes even a height read. The other 19 positions admit all 25 read-only hosts. Only M0 permits the 13 transfer actions and kind 34 inscription edit. Kind 35 can appear in AST but has no ACTION row. S0 has depth 0 but is a script. M6 reuses Main's frame but has depth 1. A1 uses a parent's code but is still Abst. Thus 19×25+14=489 positions dispatch and 369 deny.

ACTENV preserves earlier operands and pushes the result. ACTVIEW replaces its input. ACTION consumes an operand and leaves no Nil placeholder on success. Distinguish read errors from recoverable action errors.

## Calls

[calls.tsv](calls.tsv) crosses six targets and three requested effects plus CODE_CALL with every site. Of 418 cells, 292 require further resolution and 126 already fail.

1. Abst cannot Invoke Ext at any effect. P2SH may request Edit only for Use. Outermost Main may request Edit only for Ext. The entry kind persists in ordinary child frames. CODE_CALL is a splice outside these six Invoke targets.
2. Pure may only call Pure. View cannot call Edit. Splice keeps the effect. A4→Ext(Edit) fails first with CallInAbst, S3→Use(Edit) with CallInPure. Equal final state does not make these errors interchangeable.
3. A missing required this or code gives CallInvalid. Ext and Use consult the current library table. Only Ext switches state and context to the target anchor. This looks in the state contract then its parents. Self searches only the code owner. Upper searches that owner then its parents. Super skips that owner. Ext follows inheritance, Use and splice stop at the library. Search direct parents in declaration order. A load failure terminates lookup.
4. RESOLVE means continue. O is the first actual provider. A miss gives CallNotExist. Ext(Edit) requires external visibility and cannot skip a private hit for a public parent. The next frame gets O's code and libraries. A switched state context stays at the anchor even when the provider is a parent. RV64IM bodies have additional Pure restrictions.
5. At M2 let A, U and L all provide f. This selects A.f, Self and Upper select U.f. Super cannot find a parent of U. Ext(i) and Use(i) both find L.f, with state L and A respectively. From A1, Ext is forbidden and Use still operates for A.

Record entry, depth, effect, selector, slot, ordered candidates, first hit, return convention and dispatch count. Under these premises a denied call faults through AST without fallback or block commit. For allowed calls distinguish A.k, U.k and L.k by assigning three different values.

## Design review

A context switch changes whose state is accessible. The entry restrictions and effect rules have to survive code substitution as well as ordinary calls. Otherwise replacing a frame would change the authority of an identical operation. Keep the three axes visible in the review record. In particular, a third-level reentry budget cannot explain a denied ACTION that never dispatched.

See `docs/CONTRACTS.md` section 18, `hvm/src/frame/{exec,prepare}.rs`, `hvm/src/backend/{host_actions,contract_calls,driver}.rs`, `hvm/src/contract/{admission,policy,resolve}.rs` and `hvm/wire/src/rt/{cap,callsite/mod}.rs`.
