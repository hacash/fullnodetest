# When can an agreement still be kept?

A valid payment can consume the last route to completion. A completed order can still admit an extra delivery later. This review separates these questions for **all 1059 positions and 13340 candidate edges** in eight finite business models. The stronger service conditions are explicit review criteria. They add no consensus rejection rule.

| Model | Source of permitted moves | What the promise remembers |
|---|---|---|
| [RQA](../topics/RQA.md) | [Repeated visits](../hvm/quota-edges.tsv) | Actual visits for each person, including fallback |
| [GRT](../topics/GRT.md) | [Renewed grant](../hvm/grant-edges.tsv) | Which holder actually spent under which right |
| [EVO](../topics/EVO.md) | [Code evolution](../hvm/evolution-edges.tsv) | Every published read and the migration result |
| [ORD](../topics/ORD.md) | [Ordered callbacks](../hvm/order-edges.tsv) | Who was owed payment first at dispatch |
| [UPR](../topics/UPR.md) | [Approval and reservations](../hvm/upgrade-edges.tsv) | Delivered and reserved units across a revision |
| [PEN](../topics/PEN.md) | [Pending invoices](../hvm/pending-edges.tsv) | Authority at funding and the entitled collector |
| [ATM](../topics/ATM.md) | [Atomic exchange](../hvm/atomic-edges.tsv) | Each order's own compensation at publication |
| [TRI](../topics/TRI.md) | [Three scripts](../hvm/triple-edges.tsv) | Units owed by the actual edition used for each order |

## What is being guaranteed?

Select one of [30 fixed profiles](profiles-final.tsv). Start at any listed [position](positions-final.tsv). Use the source topic's valid and goal facts at every published head. One move is one accepted graph edge. An edge representing several transactions stays atomic. A rejected candidate leaves its parent unchanged. Repetition means fresh valid signatures, IDs and sufficient resources whenever the source assumes them. Include every outgoing move, including successful fallbacks, renewals, reversals and self-loops.

Take V as the valid positions and F as those in V meeting the goal. A **retained** goal stays valid and complete after every finite continuation in that profile. A temporary goal may be entirely appropriate for a revocable service. Record the intended lifetime before adjudicating a difference.

| Question | Positions |
|---|---:|
| Valid now | 829 |
| Goal flag set, regardless of validity | 120 |
| Both valid and complete now | 99 |
| Both remain true under every continuation | 89 |
| Can reach valid completion at least once | 783 |
| Can reach retained completion | 729 |
| Can guarantee retained completion with one other accepted move before or between choices | 589 |
| Same guarantee with any finite number of other accepted moves | 501 |

All 54 positions that can complete once but never reach retained completion are in RQA.SAVE. At [QN-104](../hvm/quota-nodes.tsv) after Twin,Duo,Duo, four member visits and two guest visits have settled. The club still shows one member credit. QUOTA-0722 admits Solo and publishes the fifth member visit at QN-133. Hold only postpones this risk because Free restores the credit. The customer has already received the order. Whether the service may permit a further visit is an independent design question.

## Finite construction

1. Start T at F. Remove any position with an accepted successor outside the current set until the set stops changing. The result is the largest closed subset of F. Removed positions have a finite path out. Verify independently by reverse reachability from every position outside F.
2. Let R(A) start at T. Add any member of A with an accepted successor already added. Repeat to a fixed point. Layer numbers count the minimum remaining number of chosen moves. For a one-time goal start from F inside V.
3. Let W0=R(V). At each choice point another party may first insert an accepted move from the same profile. Observe the actual resulting position, then replan. For j≥1 let A_j be the valid positions whose accepted successors **all** belong to W_(j−1). Set W_j=R(A_j). Continue until equality. Rejected candidates need no move in this accounting.
4. To see sufficiency, choose an edge that drops the current layer when no other move arrives. An inserted move consumes one allowance and leaves a winning lower-budget position. For necessity, a valid position outside A_j admits an insertion that loses the lower guarantee. If it lies inside A_j but outside R(A_j), withholding insertions either prevents completion forever or forces departure from A_j.
5. The sets decrease and the graph is finite. At equality every insertion stays in the final set. After the last insertion the rank reaches zero in finitely many choices. This allows arbitrary finite delays. It assumes an eventual opportunity to continue, full knowledge of the position and availability of signatures under the model. No conclusion applies to an infinitely stalled chain.

The reachability arithmetic was also recomputed by traversing predecessors. This checks the closure conditional on the supplied edges. The result cannot establish availability of unmodeled operations, changing rules or resources omitted by the original projections.

## How to verify the tables

- [Positions](positions-final.tsv) gives a shortest edge sequence to a one-time goal, to T without interference, with one extra move, and with arbitrarily many finite insertions. A recorded route is the no-insertion branch of a plan. After an insertion use its successor row and decrease the remaining allowance by one. For ALL continue using any_finite. `routes_by_budget` lists the routes for 0,1,... separately until the sets stabilize. Reuse the last column for larger budgets. Here means already at target and never means outside that layer. `choice` lists every shortest first step at the strongest available guarantee.
- [Obstructions](obstructions-final.tsv) identifies all 228 positions that leave the winning region as the allowance increases. OTHER_FIRST lists possible first insertions outside the previous winning set. NO_CONTINUATION lists the outgoing accepted edges when none can lead to the current attractor without leaving the required region. Reconstruct the whole fixed point when a cycle prevents a local proof.
- [Moves](admission-final.tsv) classifies every edge. REJECT retains the source. OUTSIDE starts outside W0. From W0, BREAK loses validity in one accepted step, LOSE stays valid but removes every path to T, ADVANCE strictly lowers the minimum remaining steps, STAY keeps the position and PRESERVE keeps some continuation. The before and after fields are distances to T. A dash denotes absence. next_turn marks membership of the target in W1. The same predicates give the profile counts.
- The 8588 acceptances from W0 include **89 BREAK and 86 LOSE**. Rejecting either category as a business policy would preserve the option to complete on the resulting edges. It would not oblige anyone to choose a completing sequence. To guarantee progress on chosen steps use the strict rank drop and the current allowance.

## Different failures require different evidence

At [EN-013](../hvm/evolution-nodes.tsv) one permitted library revision D changes the observed price from 7 to 9. EVOLVE-0097 immediately loses continuity even if another edit later restores the read. At [TN-007](../hvm/triple-nodes.tsv) after U,X, Y is individually affordable and [TRIPLE-0040](../hvm/triple-edges.tsv) reaches TN-020 without exceeding four. The third buyer can no longer obtain the required two units. A review that checks only successful transactions or immediate cap violations misses this second failure.

Across the 30 initial positions, twelve tolerate any finite number of insertions, three tolerate two, five tolerate one and ten require an uninterrupted choice of the completion strategy. All can reach T under some order. These are conditional service results, with every input and transition tied to its original guide. The [acceptance criteria](../ACCEPTANCE.md) continue to govern any later implementation comparison.
