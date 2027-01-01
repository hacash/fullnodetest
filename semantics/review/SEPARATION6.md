# What evidence survives a comparison?

[Round 6](ROUND6.md) asks whether the closing balances alone can distinguish correct performance from an unmet obligation. The [473 comparison groups](separation-06.tsv) cover **39660 unordered pairs**. Each varies one declared input in one product. An input such as cuts is a whole string. Signatures, commitments and addresses may require independent binding when a single modeled input changes.

## Two observations that change the verdict

The [complete list of 76 pairs](facts-06.tsv) contains only accepted pairs with equal PAYMENT, STATE and HISTORY projections. The factual distinction determines compliance with the application agreement. It is absent from the projected closing records. This is a comparison of selected observations, with no assertion of equality of transaction bytes, identities, logs, total gas, block hashes or full databases.

| Pairs | Example and identical evidence | Reconstruct independently | Consequence |
|---|---|---|---|
| FACT-01 through FACT-16 | [MANDATE-129 and 137](../hvm/mandates.tsv) keep MJT, A=2, O=4, N=0 and x paid | Identify actual trustees on the release T. Count only the roles Y and Z present on T here. M cannot supply an absent T vote. | Two votes authorize the four. With one vote all four are unapproved. O is paid in both. |
| FACT-17 through FACT-76 | [TITLE-081 and 041](../hvm/titles.tsv) keep TJ, V holds both names, C holds none, the reserve is empty, F receives three zhu | Resolve a from payment order and buyer order. Apply any handoff in T. Freeze that owner before J. | A handoff in J leaves C entitled to two HAC. Moving the same name in T leaves no entitlement. |

For each pair retain both row IDs. Recover the named observation on both sides using the inputs and confirmed prefix. Check the two expected HAC values under the stated promise. Finally check the actual release, reserve and parties under the program. A change in entitlement can be valid. For example, C need receive nothing after giving up the name in T. In the other history the same zero payment leaves a debt.

## Reconstruction

For every input column, group by the other input columns. A group of size n contributes n(n−1)/2 pairs. Never fabricate missing coordinates for FOREIGN controls. Use table order for grouping and lexical order of the varied values within a group. Assign a pair to the first unequal layer in the following order. The layer orders the evidence, independently of execution chronology. Group counts in the index fix topic, axis, left value, right value and layer. The first differing column and both values describe the given example only.

| Topic | Decision | Payment | State | History | Obligation | Local | Meter | Tied | All | Same decision and payment, different obligation |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [CLR](../topics/CLR.md) | 1172 | 861 | 114 | 104 | 0 | 1317 | 0 | 1616 | 5184 | 24 |
| [MND](../topics/MND.md) | 912 | 1512 | 16 | 848 | 16 | 2344 | 0 | 1072 | 6720 | 16 |
| [DUE](../topics/DUE.md) | 810 | 675 | 1232 | 1151 | 0 | 1091 | 0 | 81 | 5040 | 617 |
| [VST](../topics/VST.md) | 3236 | 3516 | 363 | 1600 | 0 | 2770 | 0 | 2339 | 13824 | 0 |
| [TTL](../topics/TTL.md) | 1408 | 1044 | 878 | 246 | 60 | 864 | 0 | 1740 | 6240 | 640 |
| [TAG](../topics/TAG.md) | 656 | 516 | 56 | 164 | 0 | 580 | 0 | 680 | 2652 | 56 |
| Total | 8194 | 8124 | 2659 | 4113 | 76 | 8966 | 0 | 7528 | 39660 | 1353 |

The last column is a separate, overlapping question. Among pairs with equal decisions and listed payments, 1353 differ on the obligation projection, including whether an exposure once existed. In 1277 of them a state or history field already distinguishes the pair. The remaining 76 require the separate observations above. Read zero for VST as a consequence of fixed original promises and individual named payments. Comparing the reserve alone would hide a shortfall.

DECISION uses the decision field. PAYMENT includes listed business balances in their own units, including F. STATE covers selected stored markers and ownership. HISTORY covers the publication summary. OBLIGATION includes performance, authority or outstanding rights. LOCAL includes other execution and probe columns. METER covers the listed charges. It separates no additional pairs under this order. A tied pair need only match these fields. It may differ on unmodeled effects or a later continuation.

## Field order

Exclude id, the declared input columns and the VST node label. That label includes the input plan. Derive the ledger projection from named payments, plan and revision. Each line after inputs gives the exact columns in comparison order. The decision column always comes first.

### [CLR](../hvm/clearing.tsv)

- INPUT uses `order layout h x A_limit B_limit vote`
- PAYMENT uses `A_HAC A_atoms B_HAC B_atoms F_zhu`
- STATE uses `h_key x_key A_w B_w`
- HISTORY uses `retained txs blocks published_gap`
- OBLIGATION uses `matched_lots due_A_atoms due_B_HAC promise`
- LOCAL uses `staged hooks registered selection D_books D_writes first_stop probe probe_lots probe_A_w probe_B_w sync_count defer_count D_count SGET_hits`
- METER uses `partial_C partial_R S AST X9 kept_S kept_X9`

### [MND](../hvm/mandates.tsv)

- INPUT uses `mandate policy claim release gate cuts`
- PAYMENT uses `A_HAC O_HAC N_HAC F_zhu`
- STATE uses `A_b A_x A_y A_p A_r A_s`
- HISTORY uses `retained blocks`
- OBLIGATION uses `O_due_HAC N_due_HAC shortfall_HAC unapproved_HAC`
- LOCAL uses `M_check_ON M_count M_quorum M_write_b M_stop M_choice J_y T_p T_count T_quorum booked tested used_quorum T_reason T_choice D_write outcome ideal_T first_difference route_difference x_probe y_probe`
- METER uses `local_AST partial_C partial_R status_S kept_AST kept_C kept_R kept_S`

### [DUE](../hvm/due.tsv)

- INPUT uses `age care gap policy signal`
- PAYMENT uses `B_atoms C_atoms D_atoms P_atoms F_zhu`
- STATE uses `B_r physical`
- HISTORY uses `kept blocks head`
- OBLIGATION uses `outcome unpaid`
- LOCAL uses `x_height x_stat x_op x_physical x_r v_height v_live v_recovery v_stat promised basis_read choice first_gap path local_r selected deferred stop next_height next_live next_recovery next_stat next_go V_permits V_reg V_reg_restored`
- METER uses `V_AST V_entry_C V_extra9 X_S V_S published_S b_each b_selected b_kept`

### [VST](../hvm/vintage.tsv)

- INPUT uses `plan requests order cuts signal`
- PAYMENT uses `A_zhu C_zhu D_zhu F_zhu`
- STATE uses `A_rev`
- HISTORY uses `retained blocks`
- OBLIGATION uses `due_C due_D excess min_topup`
- LOCAL uses `local_routes stop local_edges`
- METER uses `local_entry_c local_status_s retained_status_s`

### [TTL](../hvm/titles.tsv)

- INPUT uses `offer buyers booking move policy cut signal`
- PAYMENT uses `D_zhu C_zhu V_zhu S_HAC A_HAC F_zhu`
- STATE uses `D_list C_list V_list A_k A_d A_r`
- HISTORY uses `retained blocks`
- OBLIGATION uses `C_due_HAC C_excess_HAC result`
- LOCAL uses `owner_after_TEX seen_at_booking seen_at_cleanup owner_at_J release_attempt first_stop local_edges`
- METER uses `local_entry_c local_status_s charged_status_s`

### [TAG](../hvm/tickets.tsv)

- INPUT uses `message relay pulse audit claim ending cut`
- PAYMENT uses `A_HAC B_HAC O_HAC N_HAC F_zhu`
- STATE uses `A_p A_t B_q B_d B_r`
- HISTORY uses `retained blocks`
- OBLIGATION uses `right open_HAC excess_HAC uncovered_HAC evidence`
- LOCAL uses `attempts A_slots B_slots discarded T_selection T_drain J_path stop local_edges`
- METER uses `local_entry_c local_status_s retained_status_s`
