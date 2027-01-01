# Round 8 · When every pair works but the group fails

After an upgrade, three scripts each authorize one HAC for a separate booking. The receiving contract delegates to the upgraded library. Each receipt consumes two of four shared units. Every pair succeeds in both orders, assigns the same effect to each request and leaves the same records. A third booking exposes three different design choices.

| Receiver policy | What happens to the third booking? | What survives in one block? |
|---|---|---|
| EARLY | Payable refuses while selection is open | Two bookings, one fallback. Reordering changes who receives the service. |
| LATE | Deferred refuses after selection | No booking in this block, no fallback. Confirming two bookings earlier preserves both. |
| SAVED | A resumed activation replaces the inner debit with a write based on the earlier counter | All three bookings and all three payments, in every order. Six units are owed, the counter reports three. |

Read [TRI-013 through 015](../topics/TRI.tsv) and [the 54 orderings](triples-08.tsv). In SAVED the defect under this agreement survives even a comparison across every permutation. Derive the total from the independently established rates at the time of each booking.

## Scope and starting points

| Guide | Primary | States | Operations | Edges | Accept | Reject |
|---|---:|---:|---:|---:|---:|---:|
| [UPR · reentry during an old approval](../topics/UPR.md) | [73](../topics/UPR.tsv) | [96](../hvm/upgrade-nodes.tsv) | 8 | [768](../hvm/upgrade-edges.tsv) | 328 | 440 |
| [PEN · authorization and funded invoices](../topics/PEN.md) | [80](../topics/PEN.tsv) | [56](../hvm/pending-nodes.tsv) | 8 | [448](../hvm/pending-edges.tsv) | 358 | 90 |
| [ATM · settlement by order and serial](../topics/ATM.md) | [68](../topics/ATM.tsv) | [47](../hvm/atomic-nodes.tsv) | 8 | [376](../hvm/atomic-edges.tsv) | 330 | 46 |
| [TRI · shared booking capacity](../topics/TRI.md) | [101](../topics/TRI.tsv) | [194](../hvm/triple-nodes.tsv) | 6 | [1164](../hvm/triple-edges.tsv) | 877 | 287 |
| **Total** | **322** | **393** | | **2756** | **1873** | **883** |

The [322 primary predictions](../catalog/round8.tsv) include 252 acceptances and 70 rejections under 25 rules in 54 families. All are ASSUMED and MODEL. The [combined catalogue](../catalog/cases.tsv) contains 3848 primary rows in 59 topics. All 3526 earlier primary cases retain their fields. Graph edges, starting positions, orders, cut layouts and selected cases overlap. None should be added to the primary count.

## Review paths

1. **UPR** combines a held entitlement, a pending edit, an old approval, a delegated ordinary call and a second activation of the approving contract's selector. The old approval can exercise the hold while its outer frame still remembers the previous offer. Compare UPR-001, 002 and 004. In SAVE the same closing records at UN-063, UN-083 and UN-085 support different delivery histories. A later Clamp can correct the counter without restoring the old promise. The relevant operation is a reentrant ordinary call inside approval. No nested transaction applies an update from within a running frame.
2. **PEN** separates authority to spend from the right to collect. In PIN, O can collect the confirmed invoice after revocation but cannot spend under the renewal. In BOTH either outcome can reverse. Compare PEN-012/014 and PEN-064/068. The script, helper library, escrow, signed delegate and recorded creditor have distinct roles. One extra signature can identify a requester without establishing the right to a specific invoice.
3. **ATM** compares two independently maintained contract ledgers, nested all-or-nothing selections and two reverse audits. H1 pays for serial 1025. X2 sends serial 1026. Counting quantities alone lets POOL approve two outstanding obligations. See ATM-029/030. A refund at AN-031 also gives a more subtle pair. R1,J1 and J1,R1 both finish at AN-036. In [AB-05120](orders-08.tsv) the first request receives the refund and the other takes F. Attribution changes even though closing records match.
4. **TRI** joins multiple independent scripts to a single resource account through an inherited Payable, a shared library, ordinary reentry, intent capture and a deferred vote. Try Fix before and after the second premium booking. TRI-021 and 025 use the same final revision and price for Z. One booking fits. The other cannot fit even after repair.

## Which evidence changes the verdict?

- [Pair order](orders-08.tsv) compares 8482 pairs of distinct operations from the same opening node. There are 74 pairs with the same successful closing node but a different assignment of effects to the requests.
- [Larger groups](width-08.tsv) screen 60211 subsets of distinct operations, from two up to the full local alphabet. Of 7377 passing every pair check, nine fail as groups. Each minimal difference occurs at width three in this particular universe.
- [Three-operation schedules](sets-08.tsv) include repetition. The 34744 groups cover 143792 ordered schedules and 575168 placements across blocks. These are coordinates, including cases where a rejection skips a suffix.
- [Publication boundaries](cuts-08.tsv) isolate 1840 schedules where the cuts affect past compliance, the continued possibility of compliant completion, or both. [Future routes](routes-08.tsv) give witnesses from the start and continuations from all 393 positions.
- [Reproduction and acceptance](ORDER8.md) specifies exactly what was compared, how to expand every schedule and which earlier evidence to preserve.

This is a finite derivation about four composed applications. Each uses its own roles, state, rule window and funded operations. Combining a token from one guide with a token from another requires a separately defined joint ledger. Only documented observation fields are projected. No node execution, implementation tests or replay was performed. A business disagreement in a hypothetical program does not establish a consensus defect.
