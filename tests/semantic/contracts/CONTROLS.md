# Paired contract controls

The following pairs bind both branches of the twelve relevant rows in `semantics/review/controls.tsv`. The identifier in each evidence column is the key in `semantic_contracts.jsonl`. A shared ID means the test runs extra siblings within the same record and keeps the original candidate distinct. The `focal(identifier, blocks)` function in `check_evidence.py` selects that candidate by position, independently of its decision.

| Anchor | Left evidence | Right evidence | Distinguishing observations |
|---|---|---|---|
| CODE-R04 | CODE-022, Use.View | CODE-022, Ext.View | `inherited_visibility` signs both A deployments. Missing local f rejects with no entry charge. Ext.View admits, then an independent signed Main obtains L's 2 using P code. P retains 9. The cold charge covers A, L and P only during execution. |
| CODE-R10 | CODE-052, same digest | CODE-052, changed digest | `warmth` fills the twenty positions, checks warm 8 and one cold reload returning 3, then repeats 3 and revisits all peers without another debit. The equal-revision substitution occurs only in a disposable draft. Occupancy is inferred from the load charges. |
| CALL-R08 | CALL-049, Ext.View | CALL-049, Use.View | `abst_read_controls` exercises each with SAT and HAC. Ext.View fails inside Self.g before L or caller resumption. Use.View returns zero. Context reads in L, g, Payable and Main give B, B, B and M. Conditional SAT holdings remain 100/100 or move to 93/107. |
| ENV-R02 | ENV-005, nested cap 1 | ENV-005, nested cap 0 | `first_variant` checks two counts, both messages, blob lengths and contents, including 42 and ffee after Main. The nested child adds 40 on the transaction meter. A fresh transaction sees zero counts. |
| ENV-R06 | ENV-023, transfer q | ENV-023, transfer t | `first_variant` checks the address vector, A's pt or pq then rs, B's received name and both counts. The independent signed read and all five owner records verify publication. This fixture enables the holding index. |
| IR-R03 | IR-014, displacement +1 | IR-014, displacement 0 | `structure` rejects PC 4 at the region boundary check. PC 3 admits, runs NOP and returns Nil. IR-013 separately tests a jump into an immediate and its repair. |
| IR-R06 | IR-024, U8(1) | IR-023, Bool(true) | `effects` checks both returned scalar tags, the provisional write and LOG1 attempt, 40 or 80 edge cost, and the surviving k and D balances. |
| IR-R08 | IR-033, HALT 1 | IR-033, HALT 0 | `kernel_case` keeps the input, wrapper and selection. Both kernels consume 196 cycles. Trap charges 18 resource units with no fallback. Success returns sixteen zero bytes at 19 units. The alternative trap price is a policy question. |
| IR-R09 | IR-034, 19 resource | IR-034, 20 resource | `kernel_case` pairs direct limits with signed Main drafts at g=500 and c=200. A 17-byte cap prevents startup at 19 and completes at 20 for 4 compute and 19 resource units. A separate 16-byte-cap trial succeeds at 19. Artificial headroom remains MODEL evidence. |
| LNK-R06 | LNK-030, last B(256) | LNK-030, last B(255) | `link_sequence` fixes the first B to 255 in the pair. Both read 11 then 21. The last conversion erases the revision or yields 21. A signed continuation reads 11 or 21 on the surviving head. The original default-argument sequence runs separately. |
| XIT-R03 | XIT-047 and EXIT-317 | XIT-039 and EXIT-301 | `exit_shapes` checks U8(1) versus Bool(true), one receiver write, suspended ACTION without a return, and 40 or 80 in attempts. The fault reaches ActCallError(604). The refusal restores payment and delivers one zhu to the fallback. |
| CAP-R04 | CAP-026, 21 bytes | CAP-024, 20 bytes | `limits` signs concrete 128-byte records with selector 1 active and one NOP moved to the unused method. Both activations return zero. One cold load costs 34. The 436 demand stops at 388 before the second base. The 434 demand delivers five zhu. |

## Reading the evidence

The controls preserve the frozen reach labels. A signed block shows execution from a particular opening. The positive SAT balances in CALL have no demonstrated historical origin. ENV uses detached account assignments and real mint metadata. Equal-revision substitution and exact kernel headroom are local premises. The empty focal selections for CODE-052, IR-034 and IR-035 exclude setup blocks from signed candidate counts. IR-036 remains INCOMPLETE while D09 is open. The last block in IR-015 must report JumpOverflow (206). Its preceding no-exit sibling must report CodeNotWithEnd (205).

The continuation modules issue fresh transactions on surviving heads. Variants that need another deployment or initial condition use separate parents. In particular ENV-017 binds a two-zhu opening directly, ENV-041 installs a context-reporting library, and CALL-034/035 install the altered callee. CODE-030 leaves the unlisted parent selector absent so that f is a new selector. CODE-034 separately tests shadowing. CODE-031 signs both edits with their 54 and 33 byte charges. The remaining storage-only observations use full record and status comparisons. Some CAP alternatives compare neighboring cases with different inputs. The tests do not claim a complete enumeration of every possible changed parameter, historical issuance path or discarded event.

Run the focused audit from the package root after the complete suite or a fresh invocation with all seven filters. The Rust test intentionally retains any disagreements in its exit status. The Python audit checks both control roles, primary indices, signed request equality where appropriate, changed inputs from a common parent, and follow-up lineage. It lists any separate primary disagreements.

```sh
SEMANTIC_OUT=target/contract-pairs cargo test --locked -p fullnodetest --test semantic_contracts -- code:: calls:: environment:: ir:: links:: exits:: caps::
python3 -B tests/semantic/contracts/check_controls.py target/contract-pairs
```
