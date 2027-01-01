# EVO · Can a reader trust a receipt through two upgrades?

One customer holds a confirmed voucher for **seven visits**. The issuer promises to show seven at every confirmed head and copy exactly seven into a replacement register. Compare [EVO-021, 035 and 043](EVO.tsv). With one library edit and one customer contract edit, a migration **after** the block copies seven. Moving it **between** the two transactions copies nine. Both blocks finish with the same code, an approval stamp of nine and a public quote of seven.

The [72 primary cases](EVO.tsv) select edges from [78 reachable states](../hvm/evolution-nodes.tsv) and [624 candidate blocks](../hvm/evolution-edges.tsv). These are conditional ASSUMED MODEL predictions. The promise comes from the original issuance, independently of any program return, migration or approval. The archive, quote, stamp and copy count visits. No transfer or exercise of a visit occurs.

## Starting agreements and programs

Start each profile independently at H=900000 on chain 0 with full validation. P is the issuer and payer, B the sole beneficiary and W the miner. All are separate ordinary addresses. Use distinct confirmed kind 40 deployments R,Q,L,A in that order by P with four-byte nonces 1 through 4. Their revision is 0. P has 1000 HAC after setup. Use short external raw bytecode functions with distinct four-byte selectors 00000001 through 00000004 for unit, peek, quote, copy respectively. Pack Nil for zero declared arguments and return U8. Reserved entries accept their prescribed parameter. Use empty constructor input. Each local Construct sets its own k, then returns Nil. The one-byte ASCII status keys k,a,m (hex 6b,61,6d) hold U8 values. All other status is absent. Keep the issuance record for B separately from the table.

| Address | Links | Contents at setup |
|---|---|---|
| R | None | k=3. When present, unit reads k once and returns it. |
| Q | None | k=4. When present, unit reads k once and returns k+2 as U8. |
| L | None | k=5. unit reads k once. peek returns Self.View.unit(). Change accepts with Nil. |
| A | Direct parents below, library slot 0=L | k=7, a and m absent. No local unit. quote returns Use.View 0.peek(). Local Change, Append and copy are defined below. |

R and Q have no approval hooks, libraries or parents. Their constructors can coexist under [CODE-R03](CODE.md). A supplies its own constructor and both approvals. The inherited code in an approval path supplies an ordinary value. A parent cannot supply the approval hook under these premises. Unlisted functions and hooks are absent. Every operation preserves all four k values.

| Profile | A's parents | Parents declaring unit | A accepts a returned 9 | L1 accepts repair |
|---|---|---|---|---|
| Aligned | R,Q | R,Q | Yes | Yes |
| Lenient | Q,R | R,Q | Yes | Yes |
| Strict | Q,R | R,Q | No | Yes |
| Vacant | R,Q | Neither | Yes | Yes |
| Sealed | R,Q | Neither | Yes | No |

Use the **same eight requests** at every node. One token is one candidate block. Each letter is one separate transaction, including inside DU, DMU or DV. A comma separates blocks. A slash in the tables separates transactions within the focal block. Accepting confirms that block. Rejecting leaves the parent for the next request. Each attempt has fresh identities. Reusing a packet preserves the requested revision.

| Token | Transaction or ordered transactions |
|---|---|
| D | Kind 41 requests L1, replacing peek with This.View.unit(). In Sealed also replace Change with a hook returning Bool(true). |
| U | Kind 41 requests A1, adding a local unit that reads k once and returns it. |
| F | Kind 41 requests L2, replacing peek with the original Self.View.unit() body. |
| M | Kind 44 Main calls Ext.Edit A.copy(), discards its ordinary result and returns Nil. |
| V | Kind 44 Main calls Ext.View A.quote(). Return Nil for 7, Bool(true) otherwise. No fallback. |
| DU | D / U |
| DMU | D / M / U |
| DV | D / V |

Each kind 41 stands alone. Each Main uses the actual A index in [P,A]. Bind valid signatures, short encodings, sufficient budgets, block space, full price and fresh counters. D's sealing variant belongs only to its profile. Do not change an edit to the next available revision on retry.

## EVO-R01 · Derive the service before judging an edit

At A, calling L.peek with Use selects L's code while retaining A for both context and This. Every successful unit here reads **A.k**. The code owner changes the arithmetic. The candidate call in L1 is admissible because L has its own unit. A remote caller can subsequently miss that selector. A separate call of Ext.View L.peek always returns 5. See [PRV](PRV.md), [CALL-R01](CALL.md) and [LNK-R02](LNK.md).

| L edition | A edition | Inner code provider | A.quote |
|---|---|---|---|
| 0 or 2 | Either | L via Self | 7 |
| 1 | 1 | A via This | 7 |
| 1 | 0 | R in Aligned | 7 |
| 1 | 0 | Q in Lenient and Strict | 9 |
| 1 | 0 | None in Vacant and Sealed | miss |

V exposes three distinct paths. A 7 confirms a read. A 9 is ordinary data and reaches the explicit Main refusal. A miss faults on resolution, before a comparison or a read of k. The node's quote is the independent prediction for a fresh call at that head. No V transaction is inserted to compute the node.

## EVO-R02 · Determine the approving program from the old domain

Merge and check the proposed image and links. U moves an existing selector from R or Q to A in the first three profiles, so it requires **Change**. In Vacant and Sealed, U adds a new selector without displacing another, so it requires **Append**. D and F replace a local function and require L.Change. Use [CODE-R06 through R09](CODE.md) and [LNK-R05](LNK.md).

After provisional pricing, the selected old A hook calls Self.View.quote() before installation. A missing unit faults before any stamp. On a return x, write a=x, then return Bool(true) only in Strict with x=9, otherwise Nil. A refusal loses that tentative stamp. Successful U publishes a and A1 together. In particular the proposed unit cannot make a failing old Append succeed. No hook uses Ext. The old L0.Change approves D even when D changes the next vote.

## EVO-R03 · Count only published heads for continuity

Run the letters left to right against tentative writes. Stop at the first failure and discard the entire candidate, including completed earlier transactions. On success publish once. For a node with previous validity v, compute the following at that boundary.

    valid' = v AND (A.quote = 7) AND (m absent OR m = 7)
    goal'  = (A revision = 1) AND (L revision in {1,2}) AND (A.quote = 7) AND (m = 7)

The opening bits are valid=1 and goal=0. A miss makes the equality false. Goal describes current completion of the rollout and correct copy. Valid also remembers every earlier confirmed head. The stamp a is internal evidence of approval. It never fixes the promised quantity. A rejected candidate preserves both bits. Neither bit is a contract key.

In Lenient, DU takes EN-013 to EN-017. L1 is visible to the second transaction, so A0.Change stamps 9. A1 supplies 7 at publication. In D,U the first block publishes EN-014 with quote 9. The next block reaches EN-019. The two endpoints have identical editions and status but different validity. M then reaches EN-025 or EN-029, both complete. DV from EN-013 rejects and restores L0. D,V retains the first block even after V rejects.

## EVO-R04 · Copy once

At A, copy reads m once. A hit returns the saved quantity immediately. On absence, call Self.View.quote(), write the returned number to m and return it. The copy performs no separate comparison with the issuance. A miss in quote prevents the write. Even the strict approval program places no restriction on M.

At EN-014, M obtains Q's 7+2 and commits m=9. F restores the service to 7 at EN-032, but any further M still returns 9. At EN-064, the opposite check matters. The missing quote blocks V, yet a second M returns the earlier 7 with no load of L. An accepted repeat can tell an observer nothing about current read availability.

## EVO-R05 · Evaluate a migration inside the candidate

From the openings with m absent, apply D, then the copy rule, then the approval rule if reached.

| Profile | M after D | U after M | Published effect of DMU |
|---|---|---|---|
| Aligned | R gives 7 | Change stamps 7 | A1,L1,m=7,a=7. Goal and promise both hold. |
| Lenient | Q gives 9 | Change stamps 9 | A1,L1,m=9,a=9. The quote is 7 but the copy breaks the promise. |
| Strict | Q gives 9 | Change stamps 9 and refuses | Keep A0,L0 and both absent keys. |
| Vacant or Sealed | Lookup fault | Skipped | Keep A0,L0 and both absent keys. |

With a prior M in Vacant, the middle transaction returns 7 and the first fault moves to Append. With a prior U in Lenient, M can tentatively write 7 through the local unit. The final U requests A1 again and rejects before pricing. This removes the tentative L1 and m while retaining the previously confirmed A1 and a. A callback or a second action in one Main would have different transaction boundaries.

## EVO-R06 · Separate availability, recovery and correctness

F needs only the old L1.Change. In Vacant, D,F,U,M recovers the read, allows Append and completes with valid=0. In Sealed, L1.Change refuses F and the old A0.Append cannot reach unit. After a confirmed D at A0, neither edit can restore the service. Both Sealed states EN-072 and EN-077 have this property. Starting with U instead allows U,D,M to finish even in Sealed.

Eight states have m=9. No transition overwrites a present m. These and the two Sealed states above are exactly the ten states without a path to the goal. To see sufficiency elsewhere, at L0 install U first if needed, then D. At L1 with A0 and an incompatible read, F is available outside Sealed. At any remaining A0 the read is 7, so U succeeds. Finish with M if m is absent. This establishes existence of a recovery order. Repeating a refusal or a read cannot ensure progress. No transition restores a lost valid bit.

## EVO-R07 · Close the bounded domain under retries

The projection key is profile, A and L revisions, a, m and valid. The fixed k, provider, quote and goal follow from that key. Each node has a witness from its profile's start. A dash means the empty witness, absent status, no provider on a miss or no applicable event in its column. The alphabet is D,U,F,M,V,DU,DMU,DV at every node. Check a requested revision against current+1 before pricing or approval. Failed requests return to source. Accepted V and M on a present copy also stay at source in this projection, while paying for real transactions.

Every other accepted edge increases A revision + L revision + presence(m) by at least one. The maximum is four. Removing unchanged steps therefore leaves a witness of length at most four. Conversely every row of the successor table follows the rules above and has a represented target. This covers arbitrary repetitions **only within this projection**.

| Profile | Nodes | Valid | Goal | Goal and valid | No path to goal | Accepted edges |
|---|---:|---:|---:|---:|---:|---:|
| Aligned | 12 | 12 | 2 | 2 | 0 | 46 |
| Lenient | 27 | 12 | 7 | 4 | 5 | 79 |
| Strict | 17 | 8 | 3 | 2 | 3 | 47 |
| Vacant | 14 | 8 | 3 | 2 | 0 | 39 |
| Sealed | 8 | 6 | 1 | 1 | 2 | 21 |
| Total | 78 | 46 | 16 | 11 | 10 | 232 |

Count six revision pairs times two copy choices (absent or 7) in Aligned. Sealed excludes L2, giving eight. Vacant has the twelve base choices and a second history bit at A1,L2 for each copy choice, depending on whether D exposed a miss. Strict has the analogous twelve plus two and also three wrong copies at A0,L1, A0,L2 and A1,L2. Lenient admits these same seventeen shapes and a=9 at A1 with either L1 or L2. For each such L edition the copy can be absent or 7 with either validity, or 9 with lost validity, adding ten.

The accepted edge counts in alphabet order are 20,25,23,76,68,4,4,12. D requires L0. U passes at 6,8,5,4,2 nodes respectively in profile order after excluding A1, missing reads and strict vetoes. F accepts at 4,10,5,4,0 nodes with L1 and a willing Change. Only two empty copies at a miss block M. V needs one of the 68 readable heads quoting 7. DU and DMU both need A0,L0 and successful approval through a parent, possible in two profiles with two opening copy choices each. DV works from ten A1,L0 nodes and two Aligned A0,L0 nodes. The 624 edges contain 392 rejections, 111 successful unchanged projections and 121 advances.

## Accounting and evidence

Use fresh type 3 transactions with gas_max=99 and fee 10000 zhu. Keep purity below the floor. Assume images and edit packets at most 2048 bytes each, adequate precharge, limits and encodable balances. Apply [BASE](../ACCEPTANCE.md) once. P pays each retained fee, 500 zhu per net gas unit and 500000000 u238 per encoded edit byte at full price. Credit W the fees and 8 HAC per retained block under the fixed schedule. Include each retained ID, gas refund and burn, contract burn, billed bytes, update count and edition (revision, size, digest). No discount use. Discard these effects on rejection.

Each listed witness has at most four blocks. Even allowing three transactions per block plus a three-transaction focal candidate, fifteen full precharges at 111911 units and fifteen fees cost at most 8.394825 HAC. There are at most three distinct retained edits and at most two more priced tentatively in a rejected block. At 0.05 HAC per byte, five maximum packets cost at most 512 HAC. P covers these deliberately loose bounds. Unbounded repetition is a claim about the projected transitions only.

- The edge columns attempted and skipped partition the token at the first stop. The slash lists cover attempted transactions only. Cold loads use dots within a transaction, charged at 32 + ceil(encoded size / 64) resource units per listed edition. Static checks are separate. Check lookup order, frame code and context, typed arguments and exits, tentative writes and the final revision records. A local A1 or L1/L2 write includes its matching edition. A plus joins writes within one transaction.
- Each reached approval costs 80 entry compute and each Main 48. Revision mismatch reaches neither an approval nor an edit charge. The priced edits column lists provisional charges even if later lost. Record remaining instructions, calls, action costs and settlement separately. The C and S columns are subtotals. An absent m costs zero dynamic storage to read. Each U8 hit costs 8, each one-byte key and U8 write costs 64. A reached stamp after a quote costs 72 including the read of k, even under veto.
- In EVO-044, the entry total is 80+48+80=208 and storage is 0+72+72=144. L1, m=9 and a=9 are all local writes. A1 never installs. Neither edit charge survives. In EVO-043 the same subtotals survive with three IDs and two accepted edits. Check each confirmed head separately to recover continuity. A final status dump cannot distinguish EN-017 from EN-019.

This model fixes A at revisions 0–1 and L at 0–2 by the available packets. Protocol revision limits are wider. The graph omits independent edits, new issuances, exercise, compensation, unrelated failures, elapsed height, identities and balances. Each continuation assumes funding, fresh transactions and the same active rules. It cannot establish perpetual funding, mainnet attainability or behavior after a different release. Bind actual bytes, prices and historical conditions before a normative verdict.

## Design review

An issuer that promises a stable displayed amount must decide which observation boundaries count. Requiring every transaction to return the agreed amount would disallow the intermediate 9 in Lenient DU. This agreement protects published heads and the durable copy. A verifier should retain both the confirmed read history and the original entitlement, and compare the copied amount to that entitlement before making it immutable. Keep a repair path whose old authorization can still run after the dependency changes.

Local declarations used for these assumptions include `hvm/codegen/src/contract/edit.rs`, `hvm/src/action/update.rs`, `hvm/src/contract/{admission,static_calls,resolve,policy,loader}.rs`, `hvm/src/backend/{contract_calls,services/status}.rs`, `hvm/src/machine/entry/returns.rs` and `hvm/src/gas/schedule.rs`. See also [STORE](STORE.md), [GAS](GAS.md) and [HVM evidence](../hvm/evidence.tsv).
