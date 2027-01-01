# Which observations separate a pair of histories?

The [comparison index](separation.tsv) groups 17827 unordered pairs into 384 rows. Every pair differs in exactly one **input column** of a single round 5 matrix. All other declared input columns match. Changing a program may also require rebinding its address, witness, signatures or prior funding. The comparison holds named roles fixed. It does not assert that just one wire byte changes.

## Method

Use the first 4, 6, 6, 5 and 7 fields after id for RNT, BND, LCK, PRV and FUS respectively. For a chosen axis, collect matching values of all other inputs. Compare each pair of existing members once. Omit nonexistent coordinates. For BND, only successful synchronous prefixes have Retry and Veto variants. For FUS the two early controls have fixed later choices. PRV order and cuts are each single categorical inputs. A change can move multiple transactions or boundaries.

Read the layers below in order. Assign the pair to the first layer containing any unequal field. This is a priority for evidence, independent of temporal execution order. Each table row fixes the topic, changed axis, left and right values and layer. The count covers all such pairs. The two example IDs identify one pair, and the column is the first differing field of **that example**. No claim that all pairs in the group differ on that same field is implied.

| Layer | Evidence |
|---|---|
| DECISION | Predicted acceptance or rejection of the history |
| PAYMENT | Retained business balances, excluding fees, gas, rewards and edit prices |
| STATE | Named retained keys and revision numbers |
| HISTORY | Which labeled transactions survived, their order and count of retained blocks when listed |
| LOCAL | Specific nested events, observations, attempted effects or counters, even if lost |
| METER | The supplied charge columns, including partial charges where indicated |
| TIED | All of those projections agree. The two histories may still differ in unlisted semantics, charges or program bytes. |

| Domain | Decision | Payment | State | History | Local | Meter | Tied | Pairs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [RNT](../hvm/reentrance.tsv) | 848 | 64 | 632 | 0 | 1044 | 196 | 366 | 3150 |
| [BND](../hvm/bindings.tsv) | 596 | 100 | 436 | 0 | 1059 | 196 | 102 | 2489 |
| [LCK](../hvm/stamps.tsv) | 1290 | 1372 | 0 | 548 | 1173 | 0 | 3681 | 8064 |
| [PRV](../hvm/provider-switch.tsv) | 536 | 282 | 696 | 430 | 78 | 0 | 474 | 2496 |
| [FUS](../hvm/weave.tsv) | 392 | 72 | 76 | 204 | 480 | 0 | 404 | 1628 |
| **All** | **3662** | **1890** | **1840** | **1182** | **3834** | **392** | **5027** | **17827** |

The first four layers distinguish 8574 pairs. An additional 4226 agree there and differ on local or metering columns. Some local information may be available from captured receipts, some only from the execution itself. A metering subtotal alone does not determine final billed gas. The totals are neither a coverage percentage nor a fault probability.

## Practical comparisons

- **Reentrant reservation.** Among the 105 CACHE versus FRESH pairs, 16 have a different retained allowance, 40 differ first on local evidence, and 49 agree on these projections. None change the admission decision or business payment. PAIR-102 shows the 7 versus 6 result.
- **Intent handover.** Code versus Use gives 213 pairs. There are 22 decision changes, 78 differences first visible in retained keys, 95 local differences and 18 meter differences. PAIR-171 catches two early pop failures with different costs. PAIR-172 changes the result.
- **Script result.** DROP versus PASS gives 384 pairs. Eight differ on decision, four on payment and four on local evidence. The 368 ties include histories in which there is no repeated key and therefore no true return for DROP to consume.
- **Upgrade.** FINAL versus NOW changes 64 of 192 decisions. A missing selector can preempt either policy. Matching outcomes do not prove both policies ran.
- **Settlement.** Only eight of 160 check versus record pairs differ in the decision. In the regular product this requires go, SAVED and XE. PAIR-384 is one example. A retry, a prior type failure or a missing first sample prevents the intended disagreement.

## Exact field lists

Use decision first in each domain, then these fields in the order shown. The dash means that layer adds no fields. Derived verdict labels such as agreement are excluded.

### RNT

- **PAYMENT** `A_HAC` `B_HAC`
- **STATE** `A_k` `B_k` `A_r` `A_d`
- **HISTORY** —
- **LOCAL** `first_stop` `status` `outer_HAC` `entry` `prior_entries` `grant` `inner_depth` `this` `context` `code` `library` `inner_k` `inner_HAC` `inner_write` `inner_return` `to_outer` `reread` `outer_write` `legs` `registrations` `D_HAC` `writes` `chosen_before_D` `tries` `transfers` `D_count` `SGET` `SPUT` `balances` `defer_ok` `cold`
- **METER** `calls_C` `partial_C` `partial_R` `S` `AST`

### BND

- **PAYMENT** `A_HAC`
- **STATE** `A_h` `A_u` `A_r` `A_a` `A_b`
- **HISTORY** —
- **LOCAL** `stop` `step_base` `step_local` `before` `after` `step_local_after` `pay_back` `second_slot` `tries` `queue_once` `drained` `local_hur` `local_ab` `selection`
- **METER** `C` `R_plus_load` `S` `J` `gross_plus_load`

### LCK

- **PAYMENT** `S_HAC` `Z_HAC` `A_HAC` `F_zhu`
- **STATE** `A_q` `A_d`
- **HISTORY** `retained` `blocks`
- **LOCAL** `second_route` `second_seen` `attempted_payable` `created_callbacks` `entered_deferred` `local_edges`
- **METER** `local_entry_c` `local_status_s` `surviving_status_s`

### PRV

- **PAYMENT** `S_HAC` `A_HAC` `F_zhu`
- **STATE** `A_rev` `L_rev` `A_u` `A_t` `A_v` `A_d`
- **HISTORY** `retained` `blocks`
- **LOCAL** `first_stop` `T_path` `approval` `approval_rate` `receive_rate` `local_edges`
- **METER** `local_entry_c` `local_status_s` `surviving_status_s`

### FUS

- **PAYMENT** `S_HAC` `A_HAC`
- **STATE** `A_k` `A_t` `A_a` `A_b` `L_rev`
- **HISTORY** `retained` `blocks`
- **LOCAL** `stop` `selection` `drain` `observed_ab` `first_queue` `quote` `inner_k` `outer_k` `tries` `local_edges`
- **METER** `local_entry_c` `local_status_s` `surviving_status_s`

## Independent count

For each axis, sum n(n−1)/2 across all groups with equal remaining inputs. Alternatively compare every pair in the full topic and keep only those with one differing input. Both methods must reproduce the counts by axis, value pair and layer. Compare this bounded analysis with [the round summary](ROUND5.md) and [the decision register](DECISIONS.md).
