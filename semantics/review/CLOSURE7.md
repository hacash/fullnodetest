# Reading and reconstructing the finite models

[Round 7](ROUND7.md) uses a graph to answer questions about repeated operations. Each position keeps both the projected program state and the minimum historical information used here to judge the agreement. An edge describes one candidate from that position. Position IDs are local to this edition. All paths use the alphabet of one fixed profile.

## Reconstructing successors

| Topic | State and edge tables | Independent rule |
|---|---|---|
| [RQA](../topics/RQA.md) | [States](../hvm/quota-nodes.tsv) · [Edges](../hvm/quota-edges.tsv) | Add visits from the surviving sale or replacement only. Count a hold as unavailable but unconsumed. Require at most four member and two guest visits. Goal requires exactly both. |
| [GRT](../topics/GRT.md) | [States](../hvm/grant-nodes.tsv) · [Edges](../hvm/grant-edges.tsv) | Follow issuer changes and actual debits. A later O debit cannot discharge N's renewed right. Goal requires N's actual payment, validity excludes any stale payment. |
| [EVO](../topics/EVO.md) | [States](../hvm/evolution-nodes.tsv) · [Edges](../hvm/evolution-edges.tsv) | Evaluate the old approval against the edition visible at its turn. Check the public read at each confirmed head and the value copied at migration. Goal needs A1, L1 or L2, read 7 and copy 7. An earlier published bad read still breaks continuity. |
| [ORD](../topics/ORD.md) | [States](../hvm/order-nodes.tsv) · [Edges](../hvm/order-edges.tsv) | Append successful reservations in action order. Remove actual payments or refunds by identity. A payment of anyone except the oldest pending person breaks the promise. Goal requires all three payments. |

Start with the unique node marked start=1 per profile. A node's witness gives one finite path to it. A dash denotes the initial path. A comma separates operations. Each operation is one proposed block. DU is one block containing two transactions. D,U is two proposals with a publication between them on success. Rejection keeps the exact projected parent. A later attempt after rejection is an independent candidate at the same height. Never include a rejected block as an ancestor.

Follow the local rules to derive each successor before reading the target ID. Start the next block with no inherited transaction-local memory, registrations or authorization. Retain every distinct tuple of program variables and agreement facts, including when only the latter differ. Expand each newly reached tuple with every operation. An already known tuple needs no further expansion because all its outgoing choices depend only on the tuple, the constant profile and the operation. A complete finite enumeration must have a witness for every listed position and exactly one target for every (position, operation) pair. By induction on the length of the word these two conditions give reachability and closure under the declared rules.

The conditions matter. Each step assumes a fresh valid identity, eligible raw programs, unchanged rules, adequate remaining fee funds, correct activation and sufficient budget unless specifically varied. Lifetime cost, signatures, identities, unrelated balances and height have been projected out. Prefixes that violate a premise cannot inherit the conclusion. Repetition is an assertion about finite sequences of the projection. An arbitrary real chain may run out of funds, change its rules or accept other calls.

## Reachability and loss of options

In [routes](routes-07.tsv), `here` means the empty path. `never` means no such finite route in this graph. A returned sequence is a shortest witness measured in proposed blocks. When tied, follow operation order in the edge table. The valid bit records compliance **so far**. Every valid=0 successor stays invalid on all further operations. The goal bit checks the specific endpoint, independently of past compliance.

| Column | Target or meaning |
|---|---|
| from_start | From the profile start to this node |
| to_goal | Any node with goal=1 |
| to_valid_goal | Goal and valid both one |
| to_breach | Any node with valid=0 |
| to_loss | A node whose to_valid_goal is never |
| to_sealed | A valid goal from which every reachable node is also a valid goal |
| future_safe | One exactly when no continuation can reach valid=0 |
| state_group | Lexically first ID among all mutually reachable positions, including this node |
| cycle | Shortest route back through a distinct position, remaining valid and unfinished throughout. Pure self-loops do not qualify. |

For a target set, mark it at distance zero. Repeatedly add every unmarked predecessor of the current layer, with distance one more. Stop when the layer is empty. An unmarked starting point cannot lead to any target. Compute loss from missing valid-goal distances. For sealed goals, exclude every node reaching the complement of valid goals, including at zero steps. Check the distances independently by expanding forward from every state. A cycle uses the induced graph of valid non-goals and at least one different node before a return.

There are 666 positions and 324 mutually reachable groups. Of 44 goal states, 37 are valid and 27 are sealed. The ten other valid goals are in SAVE. There are 245 positions from which no continuation breaches the agreement. A nontrivial cycle exists through 381 valid unfinished positions. For instance, Hold,Free can return a credit to its starting position indefinitely in the abstraction. The existence of a successful route does not ensure that any participant takes it.

The counts below overlap. Lost includes earlier violations. Stranded counts those still valid but already lost. Sealed counts valid goals that remain so under all choices. Safe means future_safe. Cycle counts nodes, independently of how many return words are possible.

| Profile | Nodes | Goal | Invalid | No goal reachable | Lost | Stranded | Safe | Sealed | Cycle |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| FRESH | 45 | 3 | 0 | 0 | 0 | 0 | 45 | 3 | 36 |
| SAVE | 165 | 11 | 84 | 84 | 84 | 0 | 3 | 1 | 68 |
| CROSS | 66 | 3 | 8 | 21 | 21 | 13 | 21 | 3 | 44 |
| CURRENT | 8 | 2 | 0 | 0 | 0 | 0 | 8 | 2 | 0 |
| UNION | 10 | 2 | 2 | 2 | 2 | 0 | 2 | 2 | 0 |
| Aligned | 12 | 2 | 0 | 0 | 0 | 0 | 12 | 2 | 0 |
| Lenient | 27 | 7 | 15 | 5 | 15 | 0 | 10 | 4 | 0 |
| Strict | 17 | 3 | 9 | 3 | 9 | 0 | 6 | 2 | 0 |
| Vacant | 14 | 3 | 6 | 0 | 6 | 0 | 6 | 2 | 0 |
| Sealed | 8 | 1 | 2 | 2 | 2 | 0 | 4 | 1 | 0 |
| SUFFIX | 38 | 1 | 0 | 0 | 0 | 0 | 38 | 1 | 37 |
| APPEND | 90 | 2 | 28 | 0 | 28 | 0 | 7 | 1 | 61 |
| FRONT | 90 | 2 | 28 | 0 | 28 | 0 | 7 | 1 | 61 |
| MERGE | 38 | 1 | 0 | 0 | 0 | 0 | 38 | 1 | 37 |
| SHARED | 38 | 1 | 0 | 0 | 0 | 0 | 38 | 1 | 37 |
| **Total** | **666** | **44** | **182** | **117** | **195** | **13** | **245** | **27** | **381** |

[Loss edges](loss-07.tsv) cross from outside Lost to inside it. Each witness reaches the source and takes that edge last. The before_plan is an alternative compliant completion from the source. The after_plan aims only at the endpoint from the target. In 54 cases the endpoint remains attainable but a compliant completion is gone. In CROSS, 12 first losses lead into 13 reachable stranded states. Other breaches can happen after a first loss. For example, one Duo already strands the member grant. A later excess guest sale cannot be counted as a second first loss.

## What later observations can tell us

Use [observations](observations-07.tsv) for all pairs of profiles in each topic. Compare the same operation on both sides. Equality refers only to the specified fields at the start and after every step of every finite word. Decision compares acceptance or rejection alone. Service and Records add the respective node columns below and the listed edge amounts or counts. Promise adds the independent facts, goal and valid to Decision. The names of the fields in the last column also give the order of the comma-separated obligation values in [matching histories](histories-07.tsv).

| Topic | Service | Records | Additional edge fields for both | Promise facts |
|---|---|---|---|---|
| RQA | A_HAC | k g h e A_HAC | paid_HAC | member guest |
| GRT | script_hac receiver_hac | status_b script_hac receiver_hac bound_script library_sentinel | paid_hac retained_f_zhu | phase holder open_hac old_hac fresh_hac stale_hac |
| EVO | quote | A_rev L_rev A_k A_a A_m quote provider | retained_txs | quote A_m |
| ORD | A_HAC X_HAC Y_HAC Z_HAC | enrolled q_byte A_HAC X_HAC Y_HAC Z_HAC | F_zhu | paid owed |

Constant roles are normalized across profiles. The EVO quote and provider can be derived by the separate read described in the guide. This does not insert an extra committed transaction. The edge amount in ORD includes the fallback. Earlier accumulated F payments, fee accounts, logs, gas and raw deployment bytes are outside these projections.

Begin with the two start positions. Compare initial node fields. Then enumerate reachable pairs breadth first. At each pair compare the chosen edge fields, followed by target node fields, for every common operation. Stop at the first difference and report the two final edge IDs and that field. Otherwise enqueue each unseen pair. When the queue empties, every successor pair has already been checked. This is a closed relation proving equality for the observation rule under every permitted continuation. The pairs_seen column counts distinct discovered pairs up to the stopping point. The left and right program bytes can still be different.

A second derivation groups all positions in a topic by current observations. Repeatedly split a group if two positions have different edge observations or lead to different groups under any one operation. The first split depth is the shortest distinguishing length. Once no split remains, further steps cannot separate any surviving pair. The table gives final classes and the last depth that introduced a split, in that order.

| Topic | Decision | Service | Records | Promise |
|---|---:|---:|---:|---:|
| RQA | 73 / 4 | 209 / 4 | 209 / 2 | 139 / 4 |
| GRT | 4 / 3 | 15 / 3 | 15 / 3 | 16 / 3 |
| EVO | 17 / 2 | 19 / 2 | 42 / 2 | 41 / 2 |
| ORD | 125 / 7 | 131 / 5 | 131 / 3 | 228 / 5 |

LENS-065 through 068 give a useful control. SUFFIX and MERGE agree in all four comparisons on a closed relation of 38 position pairs. J12 still registers two distinct captures and drains 21 in SUFFIX. MERGE registers a single Nil and drains once. Evidence of callback count or cost separates these programs immediately. Choose the observation according to the question under review.

The 211 [history pairs](histories-07.tsv) start from two different paths within one profile. Enumerate each unordered pair of distinct positions agreeing on Records fields. All 48 RQA, one GRT, ten EVO and 152 ORD matches differ in the tracked promise facts, goal or validity. Each pair also remains together in the final Service and Records partitions. The equal_pairs column counts reachable pairs from that position pair under identical future requests. It says nothing about how much the **earlier** paths cost. In 100 cases one compliant route is absent. Retain the signed earlier operations, branch outcomes and publication boundaries before evaluating the displayed business verdict.
