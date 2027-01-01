# Round 3 · HVM assumption review

Two intent traces need explicit binding steps to reach their proposed decisions. A page cursor also needs its type spelled out, and one suggested two-revision repair omits authorization. These findings follow from the topic premises themselves and the cited interfaces. They do not assign correctness to a node.

The [rule ledger](vm-challenge.tsv) covers **416 initial ASSUMED rows in 85 rules**, comprising 400 MAIN and 16 MODEL cases. The [membership index](assumption-index.tsv) retains the original IDs grouped by primary rule. See the [applied revisions](revisions.tsv) for the edition 03 changes. KEEP (60) means the alternative fails under the stated premises. QUALIFY (22) identifies a reach, interpretation or evidence condition. CORRECT (3) flags at least one concrete change in the group. No whole rule required OPEN. The resource question in [D09](DECISIONS.md) remains undecided. No conclusion promotes an assumption to a specification.

| Topic | Rules | Cases | Topic | Rules | Cases |
|---|---:|---:|---|---:|---:|
| HOOK | 5 | 19 | NUM | 7 | 13 |
| CODE | 9 | 33 | CBK | 7 | 28 |
| CALL | 8 | 50 | LNK | 7 | 28 |
| INT | 7 | 42 | XIT | 4 | 66 |
| STORE | 4 | 9 | ALS | 4 | 51 |
| ENV | 8 | 27 | LSE | 0 | 0 |
| IR | 7 | 21 | CAP | 8 | 29 |

For each rule I read the public setup and rows, constructed a competing interpretation, and traced the first distinguishing admission check, typed value, state access, callback or unpaid charge. I used the [reviewed byte profile](BASELINE.md), the local protocol and HVM guides, and the referenced declarations to check whether the difference follows from a stated rule or still needs a policy choice. Paths in the evidence column use repository roots. Subsequent short paths under the same source tree share its `src/` prefix.

**Coverage is by rule.** IDs without individual discussion here or in the ledger inherit only the group's analysis. In particular the XIT structural family uses 17 adjacent pairs and the ALS family uses five partitions, two mutation orders and the site permissions. The companion matrices were outside the primary-row count. Arithmetic below is independent reconstruction of selected components. It does not give whole-program prices for fixtures with unspecified bytes. No execution, replay, node behavior or historical deployment supplies evidence.

## Corrections for the primary tables

### INT-013 · State which Main binds x

If “First Main” in the precondition means an earlier action, it leaves an A-owned record x in the transaction. The local push made inside A ends with that invocation. Even Main's own pushes would expire when Main returns. INT-R01 and INT-R02 distinguish the live record from the slot of the new frame. Compare INT-001 and CBK-021. See `hvm/src/frame/prepare.rs`, `hvm/src/intent/scope.rs`, `owned_bound_intent` in `hvm/src/native/control/control_args.rs` and the native `intent_arithmetic.rs`.

Use `Pick[Main calls Ext.Edit A {use_kind(x) → inc(k,255u8) → add(k,1u8)}, P→U 1]` with all three controls in the same A invocation. The cost column counts only the NTCTL operations in the first arm. Each row incurs one 40-unit AST edge for that arm.

| A operations | First failure | Paid NTCTL components | Fallback |
|---|---|---|---|
| Literal inc then add after the earlier Main | inc, IntentUnbound 709 | C16 R0 | Skipped |
| Rebind then inc then add | add, IntentOverflow 728 | C48 R17 | Skipped |
| Rebind then inc then add with 1u16 | None, result 256u16 | C48 R26 | Skipped on success |

The second row preserves the intended rejection. It charges R8 for use_kind, R9 for the returned U8 and zero native price for the failed add. Without rebind the two-Main path cannot establish overflow, and widening the increment alone still leaves 709. If “First Main” instead denotes the first selection arm itself, specify that A creates and binds x in the **same invocation** immediately before inc. The existing C32/R9 then remains correct for the arithmetic pair alone. See `hvm/wire/src/rt/native.rs` and `hvm/src/backend/services/native_calls.rs`.

### INT-043 · The second payment needs its own selection of x

INT-R06 gives each direct transfer an absent slot. The first Payable may create, bind, write and register x. Neither creating a record nor registering its explicit handle installs it as current for the next payment. The native destroy operation has no ID argument and acts on the current owned record. See `hvm/src/machine/transaction.rs` at `run_transfer_hook(t, side, None)` and `hvm/src/native/control/{binding,defer}.rs`.

1. On amount 1 run `i=new(x), use(i), put(k,5), defer_current(), SNEW(s,7,1)`.
2. On amount 2 run `use_kind(x), destroy(), j=new(y), defer(j), SDEL(s)` and return Bool(true).
3. After restoration verify live x with k=5, slot s still live, no y, only D(A,i), selection 02 and no surviving deletion rebate.

The two explicit pushes contribute C32/R16 if itemized. Keep the existing entry C240, J80, S1045 and SDEL C28 as components. If only the first payment binds, destroy fails with 709 before SDEL. That reading rejects the block, precludes the fallback and never reaches D. If the first payment literally calls new then put, even the first write fails. The edited sequence makes the intended acceptance reachable.

### INT-016 · Preserve the cursor tag

The INT default integer is U8. Replace the first result with `(U32(1),[a])`. Input cursor and limit may still be small unsigned values. Deleting a leaves [b,c], so index 1 returns c while the exclusive key anchor a returns b with a **Bytes** cursor. The next cursors are Nil and Bytes(b) respectively. Three page operations still cost C48/R33. See `hvm/src/native/control/intent_pages.rs` and `hvm/src/intent/pages.rs`.

### CODE-031 · A split edit also needs approval

Keep the primary LibraryError before G. The pre-edit table [L] has no slot 1. A plain append of K in its own first revision needs J, absent under CODE's unlisted-hook convention. The suggested split cannot finish on that setup.

Replace the follow-up with **revision 1 explicitly replaces slot 0 with L and appends K, revision 2 replaces slot 1 with B**. Use separate update transactions and keep the old G returning Nil. The first edit costs 11+22+21=54 encoded bytes, the second 11+22=33. Both select G, including the same-address replacement as in CODE-036. The successive lists are [L,K] and [L,B]. See `hvm/codegen/src/contract/edit.rs` and `hvm/src/action/update.rs`.

## Reach and diagnostic qualifications

These are clarifications of shorthand or scope. They preserve the proposed decisions under the completed setups.

- **INT-004, INT-007.** Select the first kind explicitly before destroying it, for example by `use_kind(Bytes(01))`. In the depth case pass i as an argument saved by the child so the eleventh push can name it after ten empty pushes.
- **INT-031, INT-032, INT-033, INT-034.** For INT-031 choose A parents [B,L], B libraries [L], both parents parentless and update-locked with disjoint reserved selectors. A owns D. Bind the result of new before put and defer_current in INT-031 and INT-032. In INT-033 and INT-034 add `use(i)` before destroy even after `defer(i)`. D still enters with the stale captured ID. For **CBK-028 and CBK-029** make the reopened x with `new_flat_kv` or bind its fresh handle before writing 9. Never grant a new registration during D.
- **HOOK-010, HOOK-043, CODE-022, LNK-030.** Count B's attempted entry base even though the version miss prevents its body. Specify SPUT as contract status access in HOOK-043 since a script may use rented slots. In CODE-022 zero loads means zero charged runtime loads despite a static lookup. Spell LNK-030 as `B(255) / U(A,u) / C(255) / B(256)` to match its stated opening x. Either opening input returns 11 before the update.
- **IR-024.** The diagnostic “code 1” describes the integer returned. Numeric interpreter error 1 is reserved for a catchable Revert. The chain scalar path in `hvm/src/machine/entry/invoke.rs` produces a Fault here. A helper returning interpreter codes in `entry/returns.rs` cannot by itself establish the chain error number.
- **Inner faults and ACTION.** For HOOK-034, HOOK-049, CALL-049, CALL-050, CBK-014, CBK-016, CBK-019, CBK-020, CBK-021, CBK-035, CBK-036, CBK-041, CBK-048, CBK-050, CBK-055, CBK-065, XIT-045, XIT-046, XIT-047, XIT-048, XIT-065, ALS-004 and ALS-012, label a hook failure at its origin. A nonfatal ordinary Fault crossing back through Main's ACTION maps to 604. INT-039 illustrates the two layers. A synchronous Revert stays catchable, as in ENV-039. Direct transfers and Deferred lack this surrounding ACTION boundary. See `hvm/src/machine/host.rs`, `hvm/src/hosts/bridge.rs` and `hvm/wire/src/rt/error.rs`.
- **IR-033.** Input 17 costs 2r, memory 8 KiB costs 16r and a 16-byte maximum adds 1r at admission. The nonzero guest exit after 196 cycles costs 4c. If adding a resource trace, distinguish 18r with zero actual output under `calc_exec` from 19r under the maximum-charge reading of the comment in `hvm/rv64/src/lib.rs`. Both give CalcTrap without a fallback. Keep D09 open for the price question.

## Arithmetic and reach checks

### Final callback limits

For CBK-R08 let m be 1 for Batch and 0 for Direct. Before cleanup add 49m(p+1) for Main and transfer instructions, 198p for the paired hooks and 34n for distinct handle registrations. Each D consumes 1 for END then 80 for its base. Resource before adding the cold records is 6mp+16p+34n.

| Case | Before D | D completed | Paid C | R before loads | Next attempted base |
|---|---:|---:|---:|---:|---:|
| CBK-057 | 4648 | 130 | 15178 | 4374 | None |
| CBK-059 | 6377 | 143 | 17961 | 4528 | 18041 |
| CBK-062 | 6332 | 144 | 17997 | 4512 | 18077 |
| CBK-064 | 6633 | 140 | 17974 | 4334 | 18054 |

The last three paid C totals include the following END. CBK-062 first completes 19 empty keys and 125 numbered keys from 128 through 4. ID 3 is next. CBK-065 fails earlier at creation 129. Its local C is 49+80+18+128×34+17+48=4564 and R is 6+8+128×34+1=4367 plus only the X₁ load. The 148 key bound in D13 assumes no additional registry cap, immutable editions and at most twenty loaded owners.

### Gas collisions and code-size premises

I find no inconsistent paid vector in the 29 selected CAP rows under the given schedules. The [ledger](vm-challenge.tsv) gives the independent thresholds for each of the eight groups. Three particularly discriminating comparisons are as follows.

- CAP-021 and CAP-022 both report 401. With 18009 compute already paid the first failing component is C. At 18008 the next 1C fits and R fails before the total. A failed base afterward cannot identify the earlier limit.
- CAP-048 and CAP-049 both leave S at 8400. The first advances the volume counter to 9600 before its unpaid log step. The second rejects 9601 in the handler, leaves volume at 8400 and pays the 20C. CAP-050 and CAP-051 then distinguish 20 from 19 units available.
- CAP-026, CAP-027, CAP-031, CAP-032 and CAP-033 retain MODEL status. A plausible 128-byte record starts with the empty 25-byte footprint. Each zero-parameter user function adds 4+3+1+1+1+2=12 bytes before code. Use the external 20-byte IR body and an unused second selector with 58 NOPs and END. This gives 25+12+20+12+59=128. For 21-byte IR remove one filler NOP. This is a size construction only. The precise deployed bytes, selector bindings and edition still need to be fixed. See `hvm/wire/src/rt/{contract/record,code,func_argv}.rs`.

The other MODEL premises remain limited to relaxed host permissions in HOOK-037, injected edition substitution in CODE-052, opening SAT funding in CALL-047, CALL-048, CALL-049, CALL-050, CALL-051 and CALL-052, free allowances in STORE-042 and artificial remaining budgets in IR-034 and IR-035.
