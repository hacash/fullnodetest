# Hacash block execution · Semantic reference

Use this reference to decide **what should survive a proposed block** before inspecting a node. It covers the cataloged action kinds, the named HVM interactions and the explicitly bounded business models below. A prediction has a validity domain, a reason and required evidence. The same answer from two implementations cannot settle an ambiguous rule. No node observations or test results are supplied here.

## Start with the consequential differences

| Compare | What agrees | What separates the outcomes |
|---|---|---|
| [DBL-001 and DBL-002](../topics/DBL.md) | P closes at 3774000 zhu, total work 2919, three stored bytes have the same values | One gas-byte change swaps the two named allocations. The first two selections reveal the swap before seal clears the slots. |
| [RSP-014 and RSP-032](../topics/RSP.md) | Merchant, amount, sponsor credit, receipt and cost | The witness names a different purchase. Read the retained authorization and the group that lost its writes. |
| [HND-059 and HND-060](../topics/HND.md) | Both store X1.Q1.D1.G1 and ship one | The second customer ordered two before the inherited selector changed. |
| [RID-008 and RID-042](../topics/RID.md) | Two buyers pay 2 HAC each, four keys agree | Only one history obtains both independent approvals. The other copies an earlier vote. |
| [OBS-017 and OBS-049](../topics/OBS.md) | A later nested payload is absent from the top-level count | The direct refusal loses the block. The selection can retain a fallback that delivers no diamond. |
| [FLOWY-0073 through 0076](CONTINUITY.md) | The same script purchase, upgrade and attempted shipment | A later refusal can leave no purchase, the purchase alone, or the purchase plus the edit. |
| [QN-104](STABILITY.md) | Every requested visit has settled | A saved outer operand leaves a further member visit available. Inspect the named history and the next accepted transition. |

These are expected distinctions under the selected agreements. A mismatch with an agreement can be an application design issue even if each VM rule was applied correctly.

## Coverage contract

| Scope | What is complete | Limits to preserve |
|---|---|---|
| [Primary catalog](../catalog/cases.tsv) | 5212 histories, 76 topics, 486 rules and 884 families. Every case has 17 fields and one guide. | 62 SPEC, 752 DERIVED, 4394 ASSUMED and 4 OPEN. A derived conclusion can still depend on assumptions. |
| [Action review](LEDGER-MAP.md) | 61 kinds with both accepted and rejected histories, [3721 ordered pairs](../catalog/top-pairs.tsv) classified by placement | A rejection can occur before or after the named action. Topology alone does not predict execution. |
| [Host and call gates](../hvm/PERMISSIONS.md) | 22 modeled sites crossed with 39 host interfaces and 19 call variants | Reachability, successful decoding, entry effects and prior checks remain separate. [190 byte declarations](../catalog/opcodes.tsv) and [34 exchange cell IDs](../catalog/tex-cells.tsv) are inventories. |
| [Advanced HVM](HVM-MAP.md) | All 45 unordered pairs of ten concerns. 22 direct, 18 ordered, 2 structural boundaries and 3 conditional extensions. | A boundary has an exclusion reason and a permitted construction. Pairwise coverage cannot establish all higher interactions. |
| [Combined histories](CONTINUITY.md) | All 288 combinations of 12 policies, six orders and four placements, including 552 attempted transactions | The fixed images, parties, three requests, prior setup and price assumptions matter. |
| [Shared state](SHARED.md) | 36 profiles, 731 local intervals and 703 funded paths. All budgets, opening amounts, permitted credits and block cuts in the stated domains | Ordinary funding adjustments extend the input model for 148 paths. An operational fixture must include the adjustments. |
| [Repeated operations](STABILITY.md) | All 1059 positions and 13340 edges of eight models, including the fixed point for any finite number of intervening accepted moves | Closure is over the declared operations and state projections. Resource exhaustion, signature availability and arbitrary new programs remain outside those projections. |

Keep these units separate. Tables overlap. A billion integer inputs covered by one threshold proof still provide one argument about that path. The new [391 primary rows](../catalog/shared.tsv) include 327 shared-state histories and 64 host controls. All earlier primary rows retain their fields. See [prior matrices](MATRICES.md), [source versions](BASELINE.md), [authority decisions](DECISIONS.md) and the [full topic index](../README.md).

## Which decisions are still open?

The [rule index](rulebook.tsv) groups every primary ID exactly once. A BOTH row has at least one acceptance and rejection (335 rules). ACCEPT and REJECT indicate the single direction represented for 100 and 47 rules respectively. The scope is descriptive. No rule is required to invent a reverse verdict for a fixed premise. Four rules contain an OPEN prediction. The only single-example rules besides the two open singleton rules are TEX-R08 and ASSET-R07. For the former use [GAS-028 and GAS-029](../topics/GAS.md), which straddle the 1188-unit precharge. For the latter use [ASSET-030 through 032](../topics/ASSET.md) to separate releasing the final slot, adding a twenty-first entry and merging an existing serial across the Fold64 boundary.

The [four open rows](open.tsv) depend on three independent choices. The [eight profiles](policies.tsv) give every assignment, leaving the original predictions open. Read each signature in the order of [73 controls](alternatives.tsv), A for ACCEPT and R for REJECT. Each issue selects its corresponding left or right column throughout. The signature distinguishes all eight assignments. Retain the detailed local charges even where decisions agree.

| Choice | Working recommendation pending approval | Distinguishing fact |
|---|---|---|
| D01 | Preserve the current guard-only exclusion until a positive business-leaf requirement is explicitly adopted. | Empty S00 has no guards and no leaves. AST-029 and TX-060 must follow the same rule. |
| D02 | Count the complete serialized Amount under the existing size predicate. | INS-032 has three magnitude bytes plus a two-byte header. The alternative permits an edit and 655.37 HAC burn. |
| D09 | Separate maximum admission from actual-output settlement when pricing delivered bytes. | IR-036 needs 20 units to start each kernel. The first actual cost of 19 leaves the second exactly enough. |

No recommendation changes the historical rule, expected state or authority status. The [decision register](DECISIONS.md) distinguishes protocol choices from product promises. Resolve policy using the stated version, height and authoritative evidence before scoring an affected observation.

## Evidence sufficient for review

1. Freeze the agreement, intended recipient, quantity, eligibility instant and permitted fallback. Bind the exact chain, parent, height, ordered signed bodies, IDs, fees, budget bytes and contract editions. Preserve any assumptions not yet witnessed.
2. Predict admission and the first decisive site, including skipped work. For the HVM preserve [entry and effect records](../hvm/evidence.tsv), the selected provider and state owner, actual typed values, snapshots, active entries, callback order and paid work across restoration.
3. Reconstruct the head from retained blocks only. Compare all touched raw keys, their absence or presence, counters, ownership and reverse indices, fees, burns, miner credits, edition transitions and identities. Use [BASE and the acceptance fields](../ACCEPTANCE.md) and the [ledger example](ACCOUNTING.md). Normalize only differences explicitly allowed for the chosen comparison.
4. Check the next permitted operation independently. Where the contract erases evidence, recover the original order and selected branch before assigning fulfillment. Where an observation is missing, leave that claim unverified. A successful fallback and a fulfilled order are distinct verdicts.

This completes the bounded derivation work. Universal equivalence for every legal block, policy ratification, fixture reachability on a particular chain and agreement with either full node remain separate claims.
