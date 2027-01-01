# Contract revisions, authorization and dependencies

[Cases](CODE.tsv) distinguish candidate admission, approval by the old revision and the edition visible to later calls. Comparing revision numbers alone misses incorrect approval, load charges and same-size replacements. These are derived expectations without node execution. Priorities and constraints absent from the formal rules remain current assumptions for review.

## Inputs and notation

- H defaults to 900000 after the FitSH pause. Each case starts independently with strictly checked type 3 transactions, main address M, sufficient signatures, funds, gas in all three dimensions and block space. Derive A,P,Q,L,K,B from M with nonces 1 through 6 and subsequent addresses in order. Except for deployment targets, references were deployed in dependency order before H. Transactions have distinct identities. Arrows order actions in one transaction. A slash separates transactions in the same block. For multiple heights judge the last block with earlier heights confirmed.
- D(X) is kind 40 with empty constructor input and revision 0. U(X) is kind 41 from 0 to 1 unless overridden. M(X.f) is kind 44 invoking Ext.Edit via the transaction address table. Main checks the return data then returns Nil. Ordinary f,g,q,w,a have distinct fixed four-byte selectors, external bytecode, Nil for no argument, no implicit effects and U8 numbers by default. P,Q default to no parents or update hooks. C,G,J denote Construct, Change and Append. Listed hooks return Nil unless specified. Unlisted hooks are absent. X.k=v is SPUT on a one-byte initially absent key, checked with SGET.
- +Xr adds revision r. X↑r replaces with the stated edits at r. Write both the record and E(X)=(revision, encoded size, encoded content digest). E0 denotes edition at revision 0. Preserve unedited content, existing state and independent leases. Read-only cases still incur BASE. REJECT leaves no candidate changes from the parent's perspective, including earlier transactions, fees, statistics, allowances, logs and transaction records. Local traces locate decisions only.

## Charges

Each D or U includes applicable standard transaction charges in BASE, counting BASE once per transaction. For D, b=|ContractSto|+64. For U, b=|ContractEdit|. Mainnet free quota is zero. Default to an encodable positive price p in u238 per action satisfying `p ≥ ceil(max(tx purity, height floor) × b × 10000 / 10⁶)`. M pays p, cumulative contract burn increases by p, the appropriate deployment or update count by one and cumulative billed bytes by b. Discount usage stays unchanged. Check burn event 40 or 41 if expense collection is enabled. Shorter code earns no refund. An empty-list object is 25 bytes, an empty edit 11. A library address adds 21 and a slot replacement adds 22.

Cost parentheses list cold loads in order within BASE. ∅ means none and / resets at a new transaction. Each load L(X) costs 32 + ceil(|X| / 64) resource gas. Static reads neither charge nor warm. Each reserved entry costs 80 compute gas and Main 48, plus instructions, actions and dynamic charges. IR costs ceil(original IR bytes / 20) per frame including compilation cache hits. Zero on chain allows local metering before rejection.

## Rules

**CODE-R01** Kind 40 is top-level only and may coexist with 40 and 44. Kind 41 must be the sole non-guard action at top level. Main address and a four-byte nonce determine the address. Check topology before reserved bits, address and existence. Validate deployment object and initial revision, links, call sites and input. After satisfying fees, write both records before C. A later action failure undoes both.

**CODE-R02** Find C on the instance then parents in declared order, stopping at first match. Pass Bytes of length 0 through 1280. Without C only empty input is valid. G and J take Nil. Success statuses are Nil, false, zero integers, empty or all-zero bytes and the all-zero address. Returning true from any of these three hooks faults. Reserved entries forbid Ext even for a visible read-only target.

**CODE-R03** Parent and library lists independently exclude duplicates and direct self-reference. They allow at most 12 and 64 existing addresses respectively. Parents may have no parent, G or J. Every parent's libraries must be a subset of the instance parent list. When any parent uses libraries all parents must have disjoint reserved selectors. The instance library list cannot fill a missing parent membership. Ordinary selectors use first match. Frame state belongs to the instance and the implementation supplies code and libraries.

**CODE-R04** Lower IR to instructions and scan every candidate function and hook at instruction boundaries, skipping byte payloads. Parent lookup follows declared order.

| Call | Search |
|---|---|
| This | State instance then its parents |
| Self / Upper / Super | Code provider only / provider then parents / provider parents only |
| Ext / Use / CODE_CALL | Library slot then parents / library slot only / library slot only |

Check access after lookup. Only Ext.Edit needs external. RV64IM is limited to internal user functions invoked with Pure, with no input or one Bytes, output undeclared or Bytes. Keep the legacy calcfuncs list empty. Static acceptance leaves entry, argument and effect checks at runtime.

**CODE-R05** The function descriptor starts with output in the high nibble and arity n in the low nibble. Next come ceil(n / 2) bytes, high nibble first. Hex 32-23 means (U8,U16)→U16. Check ordinary argument shape first. For n≥2 require a tuple of that length. Convert one argument as one value. Integer values must fit and Bool is separate. Convert output to its declaration. CODE_CALL preserves the outer output constraint. Argument and result errors bypass business alternatives.

**CODE-R06** Advance exactly one revision up to 65535. Freeze inheritance. Forbid empty edits, repeated replacement slots, duplicate signatures within a category and C edits. Replace libraries using pre-edit bounds, then append. Revalidate the merged object including existing call sites.

**CODE-R07** Let O(s) be the address first declaring s on the instance then parents. Choose G alone for any library replacement, valid hook edit, local signature replacement or change of O(s) for any old selector s. Other valid additions choose J alone. Restricting comparison to the old domain excludes new selectors. Comparing providers detects parent shadowing.

**CODE-R08** After candidate admission check price, tentatively charge and count, then call the old G or J. No substitution or candidate self-approval. On success publish the new record and E together and invalidate that cache entry. The next transaction loads cold. Failure undoes authorization effects and tentative block charges.

**CODE-R09** Links store addresses. An update does not retroactively admit all remote callers. An old caller encounters the new dependency's first match, visibility and ABI at runtime. Updating the caller rechecks all local call sites after merging. A later block's failure leaves a confirmed dependency intact.

**CODE-R10** AST business rollback restores state while retaining paid loads and cache. Read ledger E before each hit. Missing E fails. Any tuple difference frees the stale slot before checking capacity 20. Cold records must reproduce E and settle load charges before insertion. Hits work at capacity. The injected model covers reads only. Neither 40 nor 41 can be an AST child, so no same-transaction upgrade rollback is implied on mainnet. Cache validation and ABI conversion details still need specification review.

## Local anchors

- Scope and encoding use `hvm/wire/src/contract/mod.rs`, `protocol/protocol/src/validation/level/mod.rs#check_top_rule`, `hvm/wire/src/rt/contract/record.rs#ContractEdition` and `hvm/wire/src/rt/func_argv.rs#FuncArgvTypes`.
- Lifecycle and pricing use Contract updates and snapshots in `hvm/README.md`, contract caching in `docs/HVM-EXECUTOR-ARCHITECTURE.md`, `hvm/src/action/{deploy,update,fees}.rs`, `mainnet/exec-params/src/lib.rs#execution_params`, `hvm/src/contract_vm/discount.rs#contract_protocol_cost_min`, `hvm/src/gas/schedule.rs#GasExtra` and `hvm/exec/src/prices.rs#div_op`.
- Admission uses `hvm/codegen/src/contract/{admission,edit}.rs`, `hvm/src/contract/admission.rs` linked_parent_composition_error and effective_userfn_lookup_changed, and `hvm/src/contract/static_calls.rs#check_call_target`.
- Calls and rollback use `hvm/wire/src/rt/callsite/mod.rs#CallSpec`, `hvm/src/contract/resolve.rs#check_call_access`, `hvm/src/backend/contract_calls.rs#check_call_mode`, `hvm/src/frame/{boundary,prepare}.rs`, `hvm/src/contract/{loader,cache}.rs` and `hvm/wire/src/rt/cap.rs#SpaceCap`.

In the revised follow-up to CODE-031 the same-address replacement in revision 1 deliberately selects Change. The [approval review](../review/VM-CHALLENGE.md) explains why a standalone append would fail before the intended second edit.

## Design review

CODE-R06 and CODE-R09 make caller compatibility time-dependent. Suppose A has only J and calls external L.f with Ext.Edit. After L makes f internal, A cannot append an unrelated g because its old call fails admission. Replacing the caller body would require G under CODE-R07, which this A lacks. A successful append policy therefore gives no lasting guarantee that an append remains possible. Document this consequence for authors of append-only contracts and specify a compatibility policy for upgradable dependencies, including retention of old external selectors and argument types. The table assumes address-based links throughout.
