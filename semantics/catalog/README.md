# Business entry points and finite domains

The [action index](actions.tsv) covers 61 mainnet kinds. Its example column points to a relevant sequence including deliberately rejected inputs. 36 kinds are eligible at top level, 23 in AST, and 39 have host access, of which 25 are host-only. These sets overlap. Host access also depends on entry, depth, effects, budget, authorization and state.

The [primary index](cases.tsv) follows [topic order](summary.tsv). The [second-round subset](round2.tsv) contains CBK through ERA. The [third-round subset](round3.tsv) contains LIF through RBT. Its [review](../review/ROUND3.md) links the additional products, paired alternatives and revisions. See [gas thresholds](gates.tsv) with [GAT](../topics/GAT.md) and [time-dependent rent](leases.tsv) with [LSE](../topics/LSE.md). The [round 2 inventory](../review/ROUND2.md) also lists the five additional HVM matrices.

The [final primary segment](shared.tsv) adds DBL, RSP, HND, RID and OBS with the earlier 4821 rows unchanged. See the [rule index](../review/rulebook.tsv), [ledger map](../review/LEDGER-MAP.md), [shared-state derivation](../review/SHARED.md) and [scope](../review/REFERENCE.md).

The [round 11 projection](round11.tsv) contains LIV, PIV, RDR and TIL. All 4486 earlier rows preserve their edition 10 fields. Join each case to [its numerical binding](../review/examples-11.tsv) and [the trace sources](../review/READS11.md).

The [round 10 projection](round10.tsv) contains HFL, EDT, RXP and SGX. All 4179 earlier rows preserve their edition 09 fields. Read [round 10](../review/ROUND10.md) for the scope and [the funding equations](../review/CASH10.md) for computing every prefix.

The [round 9 projection](round9.tsv) contains LMR, DMC, RDM and RCL. All 3848 earlier rows preserve their edition 08 fields. Read [round 9](../review/ROUND9.md) for the scope and [meter intervals](../review/METER9.md) for reconstruction and acceptance.

The [round 8 projection](round8.tsv) contains UPR, PEN, ATM and TRI. All 3526 earlier rows preserve their edition 07 fields. Read [round 8](../review/ROUND8.md) for the models, [group comparisons](../review/width-08.tsv) and [publication boundaries](../review/cuts-08.tsv).

The [round 7 projection](round7.tsv) contains RQA, GRT, EVO and ORD. The first 3196 cases preserve all edition 06 fields. [Round 7](../review/ROUND7.md) explains how to follow the [reachable positions](../review/routes-07.tsv) and recover the [first loss](../review/loss-07.tsv) from an operation sequence.

The [round 6 projection](round6.tsv) contains CLR, MND, DUE, VST, TTL and TAG. [Round 6](../review/ROUND6.md) links the six products, [comparison groups](../review/separation-06.tsv) and [ledger successors](../review/vintage-closure.tsv). The first 2657 rows retain all edition 05 fields.

The [round 5 projection](round5.tsv) contains RNT, BND, LCK, PRV and FUS. [Round 5](../review/ROUND5.md) links the five products and [their single-axis comparisons](../review/separation.tsv). The first 2205 primary rows retain all edition 04 fields.

The [round 4 projection](round4.tsv) contains MAP, DRN, CLM and ENT. The [review](../review/ROUND4.md) separates current cases from prior-case reach judgments and control histories. To reconstruct old fields, reverse [changes in edition 04](../review/changes-04.tsv) before [changes in edition 03](../review/revisions.tsv) and take the appropriate original prefix.

## Two-member topology

[top-pairs.tsv](top-pairs.tsv) takes every ordered pair in a type 3 transaction at a permitted height. Assume each member is otherwise well formed, with a valid non-guard leaf in each AST. Ignore concrete parameters, state and availability of signatures. `min_tx_for_members` is the larger of two individual minima, only a lower bound.

| Class | Pairs | First sufficient exclusion in this classification |
|---|---:|---|
| NO_HOST_ONLY | 2548 | At least one member requires a host |
| NO_SOLO | 71 | HacdMint must stand alone |
| NO_UNIQUE | 2 | Duplicate AssetCreate or RequiredSigners |
| NO_UPDATE | 57 | Update can accompany only top-level guards |
| NO_ALL_GUARDS | 35 | No non-guard business leaf |
| SHAPE_ONLY | 1131 | Requires further evaluation |

Apply this priority once per pair. It does not prescribe implementation error order. Swapping two eligible actions may change the balance a guard reads. Two adjacent TEX actions automatically form a contiguous segment. A third can break contiguity. Two guards alone fail even though they could accompany a business leaf.

Check complete-tree rules, structure, height, signatures and type before relying on short-circuiting. Only reached leaves contribute runtime business conditions. Moving two incompatible actions into separate transactions changes signature scope, payer, settlement and recovery. Evaluate the new arrangement independently.

## Other indices

- [34 TEX cell kinds](tex-cells.tsv) correspond to the families in [TEX](../topics/TEX.md).
- [39 standard ABI entries](hosts.tsv) join family byte and sub-ID to kind. argc counts source arguments before packing. Kind 34 can use ACTION, kind 35 only top level or AST. See [sites and permissions](../hvm/PERMISSIONS.md).
- [190 named bytes](opcodes.tsv) include structural IR, host operations and runtime instructions. The current declarations distinguish IRLISTR at 0xf1 from IRLIST at 0xfa. The original inventory contained 189 items. See [baseline notes](../review/BASELINE.md). A navigation row does not promise every operand or runtime path was covered.
- Conditional result tables cover [payments and fallback](FLOW.md), [five transactions in all orders](ORDER.md) and [financial rounding](FINANCE.md). Their domains overlap the topical cases.

Workspace references include `protocol/protocol/src/{action_sets,mainnet/action_sets}.rs`, `protocol/base/src/action/scope.rs`, `protocol/action-derive/src/list/mod.rs`, `protocol/protocol/src/actions/tex/cell.rs`, `hvm/wire/src/{action_sets,catalog/standard,rt/bytecode/mod}.rs`, `hvm/src/hosts.rs` and `mainnet/params/src/lib.rs`. Declaration paths start in the shared workspace.
