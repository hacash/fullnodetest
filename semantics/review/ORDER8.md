# Reconstructing order and block boundaries

[Round 8](ROUND8.md) composes operations from four independent graphs. Start with an edge's topic guide and choose a source within one deployment profile. Source IDs carry the program records and the agreement facts. Reconstruct the source from its witness, then use a sibling candidate for each alternative. The cited labels, fields and prices belong to this edition.

## Composition contract

One token is one transaction. Repetition supplies a new identity, witness and signatures as applicable. Repeating an edit still asks for its original revision. For a permutation bind each request to the same economic role, parameters and requested revision. Recompute block-dependent inputs and identities independently. Preserve valid sources, meaningful encodings, fee precharges, rewards, block capacity and any relied-upon prior setup.

At every successful transaction boundary, use the updated program values, including any installed revision. Reset temporary authorization, script proofs, active slots, warm loads, intent membership, queues and transaction-relative checks. A later transaction cannot provide an earlier missing approval. The business rule in each of these four topics applies to each retained transaction, including an intermediate transaction inside a successful block. Update validity at each such step. In a failed candidate undo the provisional agreement evidence along with the program changes. This is a different premise from [EVO](../topics/EVO.md), which checks continuous service at published heads.

All these operations are assumed independent of time, earlier fee accumulation, identity values and block placement except for the explicit state carried forward and the grouping of publication. A transaction with a failed first branch can still have an ACCEPT edge. Treat a REJECT edge as the terminal failure of its candidate. Never advance through that edge to execute the remainder of the same schedule. The self-target in an edge table is the result if that transaction were proposed alone. In a group restore the **block opening**.

For every confirmed block account for one eight-HAC reward at the stated heights. For each retained identity charge the ordinary 10000 zhu fee and 500 zhu per net gas unit with the applicable update burn and fallback transfers. Use the topic charge formulas and [BASE](../ACCEPTANCE.md). Confirm that the first failed step, tentative writes, restored scope, approval provider, registered callbacks and final drain agree with the referenced edge. Rejected suffixes can have attempted costs and no publication. None of the comparisons below establish equality of entire state databases, fees, transaction hashes, logs or receipts. Different block layouts can have different rewards even when their reported tips match.

## Comparing two actions

Each [pair](orders-08.tsv) uses two distinct tokens a and b. Forward means a,b and backward means b,a. The two edge lists include a rejection but exclude unreached operations. The ab_tip and ba_tip fields use one block. The two first fields give the first successful target if confirmed separately. A dash means the first attempt already rejected. The endpoint is the entire node, including historical flags.

For a successful request, compare the following effects by request token. Include zero and absent values.

| Topic | Effect fields |
|---|---|
| [UPR](../topics/UPR.md) | add_visits, reserved_delta, installed |
| [PEN](../topics/PEN.md) | retained_f_zhu, booked_hac, to_o_hac, to_n_hac, rights_effect |
| [ATM](../topics/ATM.md) | retained, F_zhu |
| [TRI](../topics/TRI.md) | payment_HAC, retained_f_zhu, attempted_edit on a successful transaction, change in the independent charge |

Order the comparisons below from top to bottom. The first applicable outcome wins.

| Class | Pairs | Meaning |
|---|---:|---|
| neither | 4389 | Both orders reject, possibly at different steps |
| one | 305 | Exactly one full order accepts |
| state | 377 | Both accept with distinct final nodes |
| effect | 74 | Same node, different effects assigned to a request |
| dependent | 0 | Effects match between orders but differ from an isolated request at the source |
| stable | 3337 | Both orders accept at the same node and each request keeps its isolated effect |

The stricter pair_safe flag requires stable and valid at the source and throughout both orders. Exactly 2715 pairs qualify. Valid refers to the declared agreement. This flag does not require that every remaining goal be attainable, that metering agree or that the same implementation path be used.

## More than two distinct operations

For each opening node, take every subset of the alphabet containing at least two tokens. A group passes the complete comparison when **every ordered prefix** succeeds, preserves validity and gives each request its original isolated effect, and the same subset always ends at the same node regardless of order. This includes prefixes missing one or more group members.

For the empty subset retain the opening node if valid. A single token must reach a valid node by acceptance. For a larger subset, first require every subset obtained by removing one token to pass. In turn, use the unique endpoint of each smaller subset as the source for its missing token. Require success, validity, the isolated effect and agreement of all resulting endpoints. Every permutation has exactly one last token, so this construction includes every order. A second count directly considers all permutations of pair-qualified groups. Compare every ordered prefix to the stored endpoint of its unordered members and every individual effect to its isolated value.

| Width | Subsets | Pass all pairs | Pass every prefix | Minimal exceptions |
|---|---:|---:|---:|---:|
| 2 | 8482 | 2715 | 2715 | 0 |
| 3 | 15024 | 2448 | 2439 | 9 |
| 4 | 16840 | 1432 | 1432 | 0 |
| 5 | 12308 | 579 | 579 | 0 |
| 6 | 5766 | 165 | 165 | 0 |
| 7 | 1592 | 34 | 34 | 0 |
| 8 | 199 | 4 | 4 | 0 |
| **All** | **60211** | **7377** | **7368** | **9** |

The [width table](width-08.tsv) gives one row per source and size. Minimal means the group fails but all proper subsets pass. Inherited counts pair-qualified failures with a smaller failing subset. None occur here. The independent permutation count is 575406 ordered sequences over qualifying groups. This count is separate from the three-token layouts below.

## Three requests, including repeats

In the [group index](sets-08.tsv) order the input multiset by the edge table's alphabet. Generate each distinct permutation once. A group has one, three or six orders. With m tokens there are m(m+1)(m+2)/6 groups and m³ ordered words per source. A repeated request receives a fresh identity, even when the earlier request made it ineligible.

| Topic | Sources | Tokens | Orders | Stop 1 | Stop 2 | Stop 3 | Complete |
|---|---:|---:|---:|---:|---:|---:|---:|
| UPR | 96 | 8 | 49152 | 28160 | 12248 | 5220 | 3524 |
| PEN | 56 | 8 | 28672 | 5760 | 4784 | 3888 | 14240 |
| ATM | 47 | 8 | 24064 | 2944 | 2176 | 1690 | 17254 |
| TRI | 194 | 6 | 41904 | 11052 | 8148 | 6034 | 16670 |
| **All** | **393** | | **143792** | **47916** | **27356** | **16832** | **51688** |

- stop1 through stop3 locate rejection. Complete counts sequences with all three accepted. Valid_complete further requires a valid final position. Endpoints counts distinct completed nodes. Outcomes counts distinct multisets of (token, effect) over completed sequences. Repeated identical tokens are interchangeable in this one comparison. Altered counts completed orders with at least one difference from isolated acceptance or effects.
- Split_sensitive counts ordered words with more than one published node across cuts. All_tips counts distinct final published positions across orders and cuts. Invalid_layouts and lost_layouts include all four placements of every permutation, including inherited invalidity or loss at the source.
- Repeat marks 19720 groups with repeated tokens. Prior marks 12576 distinct groups with a failed pair screen. The remaining 2448 pass every pair. Classify them in order by any rejection, any invalid completion, changing nodes, changing outcomes, differing isolated effects, then stable. This leaves five reject, two breach, two state and 2439 stable. The classifications are for the group. Check the individual trace before assigning a verdict to an ordering.

[All 54 exception orders](triples-08.tsv) cite their three pair IDs, isolated targets and the actual three attempted edges. Passed counts local successes. Changed lists accepted requests with a different effect. The valid_tip column refers to 00 after rollback. A valid surviving parent can have a rejected candidate.

- TRIAD-0001 through 0018 combine Visit, Pair and Hold in the three UPR profiles. Any pair fits the three-unit grant. All six orders require four units including the hold. The third request always rejects.
- TRIAD-0019 through 0030 combine X,Y,Z or Y,Z,Retry after U in EARLY. All six orders complete, but three different people can end up without a booking. The effect for the last token changes.
- TRIAD-0031 through 0042 repeat those two groups in LATE. The third Deferred rejects. TRIAD-0043 through 0054 use SAVED. Every order completes with a single identical endpoint per group, exceeding the independent limit.

## The four placements

A one in the first or second cut bit confirms the transaction at that position before the next. A successful last candidate also confirms. For a word with p successful transactions before the first failure, retain exactly the following number of leading transactions.

| p | 00 | 01 | 10 | 11 |
|---:|---:|---:|---:|---:|
| 0 | 0 | 0 | 0 | 0 |
| 1 | 0 | 0 | 1 | 1 |
| 2 | 0 | 2 | 1 | 2 |
| 3 | 3 | 3 | 3 | 3 |

This gives 575168 placements. To reconstruct independently, maintain a confirmed pointer and a tentative pointer. Advance the tentative pointer on acceptance and replace the confirmed pointer only at a successful boundary. On the first rejection stop and take the confirmed pointer. The four tips in [cuts](cuts-08.tsv) are node IDs in 00,01,10,11 order. The valid_bits and viable_bits use the same order. A viability bit of one means a valid goal can still be reached, including immediately.

Of 21208 schedules with different tips, 1086 change compliance history and 1303 change viability. Their intersection is 549, giving 1840 schedules in the table. History, viability and both denote the exclusive categories. A change to a retained transaction count can be invisible even at the node level if the operation returns to its source.

| Cut witness | Single block | Confirm first two, then try the third |
|---|---|---|
| CUT-0001 · Hold,Change,Hold | Last Hold fails at the upgraded contract. The first two disappear. | SAVE retains a migration that exercised the hold and overstated remaining credit. |
| CUT-0454 · renew,old,lateO | The late refusal restores PN-039. | PN-043 retains the stale funding of y. The unpaid x already lacked a compliant route at PN-039. |
| CUT-0634 · H1,X2,R1 | A's late vote loses all three. | AN-020 retains a delivery against the wrong order and two outstanding claims. |
| CUT-1091 · X,Y,U | A repeated U is inadmissible. Both bookings disappear. | TN-020 retains both premium bookings. No capacity remains for Z, but no excess has yet occurred. |

In [routes](routes-08.tsv), begin is one shortest path from the start. Correct_finish aims for valid and goal together. Any_finish ignores valid. First_breach aims for valid=0. First_loss aims for absence of any correct_finish, including a still-valid but stranded state. Cycle gives a shortest return through a different position. Here is the empty path, never means unreachable within the alphabet. Use the forward and reverse distance rules of [round 7](CLOSURE7.md). Among 393 positions, 76 already meet their local goal, 62 of them valid. Of 81 without a compliant continuation, 48 have already broken the promise and 33 remain valid.

The comparisons do not change ordering rules or authorize transaction reordering. They identify evidence needed to assess a proposed block. A fixed-alphabet proof cannot decide a history outside those premises, including a different activation boundary, unfunded fees or an unmodeled call.
