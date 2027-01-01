# Hacash consensus semantics · Integrated reference

Start with the [scope and conclusions](review/REFERENCE.md). The [5212 primary predictions](catalog/cases.tsv) span 76 topics, [486 rules](review/rulebook.tsv) and 884 families. Review [all 61 action kinds](review/ledger-map.tsv), [45 HVM interactions](review/hvm-map.tsv), [288 ordered contract histories](review/continuity.tsv), [shared-state funding](review/SHARED.md) and [completion under repeated operations](review/STABILITY.md). Independent assumptions and four open predictions remain explicit. This reference contains no execution results.

For the shortest review path, use the [19 contrasts](review/contrasts.tsv). Each names a plausible incorrect interpretation, the rows that expose it and the evidence needed. For an end-to-end HVM example, follow [a script deposit across an upgrade and a release](topics/SET.md).

## Where to start

1. Read the [design review](review/DESIGN.md). Start with who can authorize an operation, which contract owns each write, when a refusal can still select a fallback, and how the next transaction reveals an error.
2. Compare [five HVM outcomes](hvm/README.md) or work through [one complete ledger](review/ACCOUNTING.md). Open the linked topic to bind its symbols. Reusing an account name from another example requires an explicit mapping.
3. Check the [decision register](review/DECISIONS.md), [baseline and IR changes](review/BASELINE.md) and [acceptance criteria](ACCEPTANCE.md) before turning any prediction into a pass condition. Keep unresolved claims blocked.
4. Use the [entry point catalog](catalog/README.md) to locate an action, host, TEX cell or byte. The [17 fields](catalog/fields.tsv), [observation records](catalog/records.tsv) and [HVM evidence](hvm/evidence.tsv) describe the data to collect in later work.

## Primary cases

The topic links define rules and local notation. Case counts link to the corresponding TSV tables. [Summary](catalog/summary.tsv) also breaks down reach and decision by topic.

| Rules and guide | Subject | Cases | Rules | Families | ASSUMED | OPEN |
|---|---|---:|---:|---:|---:|---:|
| [HOOK](topics/HOOK.md) | Transfer hooks and P2SH | [52](topics/HOOK.tsv) | 7 | 11 | 19 | 0 |
| [CODE](topics/CODE.md) | Deployment, upgrades and inheritance | [52](topics/CODE.tsv) | 10 | 12 | 33 | 0 |
| [CALL](topics/CALL.md) | Contract calls, libraries and frames | [52](topics/CALL.tsv) | 8 | 15 | 50 | 0 |
| [INT](topics/INT.md) | Intents, volatile state and deferred execution | [46](topics/INT.tsv) | 8 | 14 | 42 | 0 |
| [STORE](topics/STORE.md) | Persistent state and storage leases | [42](topics/STORE.tsv) | 7 | 16 | 9 | 0 |
| [ENV](topics/ENV.md) | Host queries and execution environment | [42](topics/ENV.tsv) | 10 | 15 | 27 | 0 |
| [IR](topics/IR.md) | IR control flow and computation | [36](topics/IR.tsv) | 10 | 14 | 21 | 1 |
| [NUM](topics/NUM.md) | Integer and financial operations | [32](topics/NUM.tsv) | 9 | 17 | 13 | 0 |
| [AST](topics/AST.md) | Conditions, selection and fallback | [44](topics/AST.tsv) | 7 | 11 | 8 | 1 |
| [GAS](topics/GAS.md) | Gas reservation, refund and burn | [32](topics/GAS.tsv) | 9 | 12 | 5 | 0 |
| [TX](topics/TX.md) | Identity, signatures and admission | [77](topics/TX.tsv) | 8 | 22 | 19 | 1 |
| [BLK](topics/BLK.md) | Block admission and settlement | [36](topics/BLK.tsv) | 7 | 14 | 13 | 0 |
| [TEX](topics/TEX.md) | Exchange, escrow and settlement | [44](topics/TEX.tsv) | 8 | 10 | 24 | 0 |
| [ASSET](topics/ASSET.md) | Asset issuance and transfers | [32](topics/ASSET.tsv) | 7 | 11 | 8 | 0 |
| [CHN](topics/CHN.md) | Channels and interest | [32](topics/CHN.tsv) | 7 | 12 | 7 | 0 |
| [DIA](topics/DIA.md) | Diamond minting and transfers | [32](topics/DIA.tsv) | 8 | 17 | 14 | 0 |
| [INS](topics/INS.md) | Inscriptions and charges | [32](topics/INS.tsv) | 9 | 10 | 7 | 1 |
| [PAY](topics/PAY.md) | Payments and balances | [50](topics/PAY.tsv) | 7 | 9 | 26 | 0 |
| [CBK](topics/CBK.md) | Repeated payments, shared intents and deferred queues | [65](topics/CBK.tsv) | 8 | 11 | 28 | 0 |
| [LNK](topics/LNK.md) | Provider changes and multiple revisions | [64](topics/LNK.tsv) | 11 | 18 | 28 | 0 |
| [XIT](topics/XIT.md) | IR results across callback and payment boundaries | [66](topics/XIT.tsv) | 4 | 15 | 66 | 0 |
| [SIG](topics/SIG.md) | Signature origins and dynamic payment authority | [52](topics/SIG.tsv) | 3 | 4 | 0 | 0 |
| [ALS](topics/ALS.md) | Shared arguments across Pure calls and replacement | [51](topics/ALS.tsv) | 4 | 5 | 51 | 0 |
| [SET](topics/SET.md) | Script deposits, upgrades and contract release | [60](topics/SET.tsv) | 4 | 5 | 60 | 0 |
| [LSE](topics/LSE.md) | Rent, rollback and confirmation over time | [56](topics/LSE.tsv) | 4 | 16 | 0 | 0 |
| [CAP](topics/CAP.md) | HVM limits and ordered resource failures | [55](topics/CAP.tsv) | 8 | 17 | 29 | 0 |
| [NET](topics/NET.md) | Split payments and rounded entitlements | [54](topics/NET.tsv) | 4 | 4 | 54 | 0 |
| [GAT](topics/GAT.md) | Nested asset guards and fee solvency | [57](topics/GAT.tsv) | 4 | 7 | 0 | 0 |
| [MIX](topics/MIX.md) | Multi-asset clearing and ownership histories | [60](topics/MIX.tsv) | 9 | 16 | 18 | 0 |
| [ERA](topics/ERA.md) | Authorization and settlement across height switches | [54](topics/ERA.tsv) | 6 | 23 | 8 | 0 |
| [LIF](topics/LIF.md) | Script bookings, receipts and staggered upgrades | [60](topics/LIF.tsv) | 6 | 14 | 14 | 0 |
| [RLY](topics/RLY.md) | Permission changes across a payment and its callbacks | [82](topics/RLY.tsv) | 5 | 18 | 82 | 0 |
| [BUD](topics/BUD.md) | Block pricing, old approval and later consumers | [58](topics/BUD.tsv) | 4 | 5 | 58 | 0 |
| [HLD](topics/HLD.md) | Contract custody, inscription and cooldown | [64](topics/HLD.tsv) | 4 | 4 | 64 | 0 |
| [FRC](topics/FRC.md) | Channel interest, balance precision and callback timing | [72](topics/FRC.tsv) | 6 | 8 | 72 | 0 |
| [RBT](topics/RBT.md) | Deletion, retry, gas and fee solvency | [80](topics/RBT.tsv) | 5 | 6 | 80 | 0 |
| [MAP](topics/MAP.md) | Receipt migration at the status capacity boundary | [72](topics/MAP.tsv) | 5 | 12 | 72 | 0 |
| [DRN](topics/DRN.md) | Callback cost after a whole payment group reverts | [108](topics/DRN.tsv) | 5 | 6 | 108 | 0 |
| [CLM](topics/CLM.md) | Cumulative awards across successive settlements | [84](topics/CLM.tsv) | 5 | 15 | 84 | 0 |
| [ENT](topics/ENT.md) | IR entry stacks and typed exits | [66](topics/ENT.tsv) | 5 | 14 | 66 | 0 |
| [RNT](topics/RNT.md) | Recursive calls and overlapping allowance writes | [88](topics/RNT.tsv) | 6 | 18 | 88 | 0 |
| [BND](topics/BND.md) | Intent bindings during delegation and replacement | [72](topics/BND.tsv) | 9 | 9 | 72 | 0 |
| [LCK](topics/LCK.md) | Repeated script payments through a shared library | [112](topics/LCK.tsv) | 5 | 12 | 112 | 0 |
| [PRV](topics/PRV.md) | Inherited approval and evolving quote providers | [100](topics/PRV.tsv) | 5 | 14 | 100 | 0 |
| [FUS](topics/FUS.md) | Nested reservations and ordered settlement after an upgrade | [80](topics/FUS.tsv) | 6 | 8 | 80 | 0 |
| [CLR](topics/CLR.md) | Reciprocal deliveries and published credit exposure | [80](topics/CLR.tsv) | 6 | 17 | 80 | 0 |
| [MND](topics/MND.md) | Beneficiary changes and separate authority to pay | [84](topics/MND.tsv) | 6 | 17 | 84 | 0 |
| [DUE](topics/DUE.md) | Filing rights across expiry and recovery | [80](topics/DUE.tsv) | 6 | 20 | 80 | 0 |
| [VST](topics/VST.md) | Historic entitlements and the price of a later claim | [92](topics/VST.tsv) | 5 | 8 | 92 | 0 |
| [TTL](topics/TTL.md) | Named title at exchange close and later collection | [115](topics/TTL.tsv) | 6 | 10 | 115 | 0 |
| [TAG](topics/TAG.md) | Equal payments and distinct order identities | [88](topics/TAG.tsv) | 6 | 14 | 88 | 0 |
| [RQA](topics/RQA.md) | Repeated recursive debits and service limits | [74](topics/RQA.tsv) | 6 | 12 | 74 | 0 |
| [GRT](topics/GRT.md) | Revocation and renewal of a script payment grant | [90](topics/GRT.tsv) | 5 | 10 | 90 | 0 |
| [EVO](topics/EVO.md) | Read continuity and receipt migration across dependent upgrades | [72](topics/EVO.tsv) | 7 | 14 | 72 | 0 |
| [ORD](topics/ORD.md) | Callback order and payment priority across batches | [94](topics/ORD.tsv) | 6 | 22 | 94 | 0 |
| [UPR](topics/UPR.md) | Reservation exercise inside an upgrade approval | [73](topics/UPR.tsv) | 7 | 7 | 73 | 0 |
| [PEN](topics/PEN.md) | Script renewal and collection of funded invoices | [80](topics/PEN.tsv) | 6 | 13 | 80 | 0 |
| [ATM](topics/ATM.md) | Atomic exchange and per-order compensation | [68](topics/ATM.tsv) | 7 | 7 | 68 | 0 |
| [TRI](topics/TRI.md) | Three scripts sharing a changing capacity limit | [101](topics/TRI.tsv) | 5 | 27 | 101 | 0 |
| [LMR](topics/LMR.md) | Lock retries and receiver settlement | [81](topics/LMR.tsv) | 6 | 6 | 81 | 0 |
| [DMC](topics/DMC.md) | Two-sided asset receipts and reverse settlement | [84](topics/DMC.tsv) | 5 | 18 | 84 | 0 |
| [RDM](topics/RDM.md) | Redemption credits and final fee liquidity | [82](topics/RDM.tsv) | 6 | 7 | 82 | 0 |
| [RCL](topics/RCL.md) | Counter restoration and library call costs | [84](topics/RCL.tsv) | 5 | 9 | 84 | 0 |
| [HFL](topics/HFL.md) | Wages, reimbursed payments and cash on hand | [89](topics/HFL.tsv) | 7 | 10 | 89 | 0 |
| [EDT](topics/EDT.md) | Booked quantities across a selector change | [72](topics/EDT.tsv) | 5 | 5 | 72 | 0 |
| [RXP](topics/RXP.md) | Lease renewal and check-in across expiry | [72](topics/RXP.tsv) | 5 | 7 | 72 | 0 |
| [SGX](topics/SGX.md) | Script grants, payment windows and repeated proofs | [74](topics/SGX.tsv) | 6 | 6 | 74 | 0 |
| [LIV](topics/LIV.md) | Live quotes and the last debit | [100](topics/LIV.tsv) | 7 | 12 | 100 | 0 |
| [PIV](topics/PIV.md) | Script approval of a split payment | [83](topics/PIV.tsv) | 7 | 13 | 83 | 0 |
| [RDR](topics/RDR.md) | Saved quantities and fresh library calls | [78](topics/RDR.tsv) | 5 | 5 | 78 | 0 |
| [TIL](topics/TIL.md) | Message limits and the price paid at audit | [74](topics/TIL.tsv) | 7 | 7 | 74 | 0 |
| [DBL](topics/DBL.md) | Named reservations after a recursive count | [82](topics/DBL.tsv) | 7 | 8 | 82 | 0 |
| [RSP](topics/RSP.md) | One grant and two script payments | [82](topics/RSP.tsv) | 7 | 10 | 82 | 0 |
| [HND](topics/HND.md) | Inherited dispatch after a balance-sensitive edit | [80](topics/HND.tsv) | 6 | 6 | 80 | 0 |
| [RID](topics/RID.md) | Fresh approval or a copied price stamp | [83](topics/RID.tsv) | 9 | 9 | 83 | 0 |
| [OBS](topics/OBS.md) | Live host predicates after a title transfer | [64](topics/OBS.tsv) | 6 | 2 | 64 | 0 |
| **Total** | | **5212** | **486** | **884** | **4394** | **4** |

- **Predictions** include 3000 ACCEPT, 2206 REJECT, 2 local ABORT and 4 OPEN. These are expected decisions for the stated inputs.
- **Authority** includes 62 SPEC, 752 DERIVED, [4394 ASSUMED](review/assumptions.tsv) and [4 OPEN](review/open.tsv). The four open rows concern three independent policy choices. Derived rows inherit unresolved dependencies. Equal outputs from two nodes cannot resolve policy.
- **Reach** includes 1746 MAIN constructions, 67 HIST windows, 3397 MODEL cases and 2 LOCAL conditions. MAIN includes intentionally invalid candidates. The reach label does not certify a fixture or historical occurrence.
- **HVM** accounts for 4630 cases in HOOK, CODE, CALL, INT, STORE, ENV, IR, NUM, CBK, LNK, XIT, SIG, ALS, SET, LSE, CAP, NET, LIF, RLY, BUD, HLD, FRC, RBT, MAP, DRN, CLM, ENT, RNT, BND, LCK, PRV, FUS, CLR, MND, DUE, VST, TTL, TAG, RQA, GRT, EVO, ORD, UPR, PEN, ATM, TRI, LMR, DMC, RDM, RCL, HFL, EDT, RXP, SGX, LIV, PIV, RDR, TIL, DBL, RSP, HND, RID and OBS. Some other topics also cross the VM boundary.

## Additional comparisons

The [shared-state and query cases](catalog/shared.tsv) extend the earlier projections. See [binding and reachability](review/SHARED.md), [the ledger review](review/LEDGER-MAP.md), [the HVM review](review/HVM-MAP.md) and [the combined history](review/CONTINUITY.md). The [stability analysis](review/STABILITY.md) revisits eight complete finite graphs.

Historical editions retain their counts.

[Round 11](review/ROUND11.md) derives [48 live balance profiles](review/profiles-11.tsv), [238 transitions](review/turns-11.tsv), [1854 reserve comparisons](review/reserves-11.tsv) and [20736 two-order assignments](review/pairs-11.tsv). Review the [3105 loss intervals](review/loss-11.tsv) where the first delivery is unchanged and the second order fails.

[Round 10](review/ROUND10.md) covers 648 schedules and [17496 budget assignments across those schedules](review/cash-10.tsv). Compare [one additional cut](review/cuts-10.tsv), [funding requirements by agreement](review/plans-10.tsv) or [the affordable budgets](review/boxes-10.tsv). [Round 9](review/ROUND9.md) partitions 1244604 operand choices into 3767 intervals. The [paired comparisons](review/contrasts-09.tsv) reuse those inputs. [Round 8](review/ROUND8.md) adds 2756 edges in four application models. The [orders and cuts](review/ORDER8.md) reuse these edges. [Round 7](review/ROUND7.md) covers 10584 transitions in four models. Read the [reachability and observation rules](review/CLOSURE7.md) before using these counts. [Round 6](review/ROUND6.md) adds 5524 histories in six domains. The [pairs](review/separation-06.tsv), [observations](review/facts-06.tsv) and [successor table](review/vintage-closure.tsv) describe these histories. [Round 5](review/ROUND5.md) adds 2754 histories across five domains. The [comparison index](review/separation.tsv) groups pairs drawn from those same histories. [Round 4](review/ROUND4.md) adds 4248 explicit histories across four products. The [drain intervals](hvm/drain-bounds.tsv) overlap one of those products. [Round 3](review/ROUND3.md) adds 1002 histories in five products and [73 paired alternatives](review/ALTERNATIVES.md). [Round 2](review/ROUND2.md) adds 4493 rows across seven finite domains. See [the matrix review](review/MATRICES.md) for the combined counts and scope. The earlier comparison tables are listed below. Each matrix has its own universe and prerequisites. Counts overlap the topics and one another. Do not add them to the primary total or infer exhaustive coverage of arbitrary programs, histories or input values.

| Domain | Closed set or comparison | Guide |
|---|---|---|
| [132 payment chains](hvm/chains.tsv) | Three update timings, two sender classes, direct and reentrant transfers, first failure and cleanup | [Derivations](hvm/CHAINS.md) and [checkpoints](hvm/checkpoints.tsv) |
| [176 Abst outcomes](hvm/abst.tsv) | 22 eligible selector and provider combinations × 8 typed returns | [Reserved entries](hvm/ABST.md) |
| [858 host permissions](hvm/permissions.tsv) and [418 calls](hvm/calls.tsv) | [22 sites](hvm/sites.tsv) × 39 host operations or 19 call variants | [Authority and frames](hvm/PERMISSIONS.md) |
| Script library evolution | 12 outcomes for caller binding, inherited resolution, upgrade order and cleanup | [Library cases](hvm/LIBRARY.md) |
| [336 transfer flows](catalog/flow.tsv) | Four assets × seven sender modes × four receivers × three postconditions | [Payment model](catalog/FLOW.md) |
| [480 transaction orders](catalog/order.tsv) | All permutations of five transactions at four opening balances | [Settlement order](catalog/ORDER.md) |
| [65 arithmetic outcomes](catalog/finance.tsv) | Selected financial kernels, rounding and error propagation | [Numeric method](catalog/FINANCE.md) |
| [3721 ordered pairs](catalog/top-pairs.tsv) | 61 × 61 action kinds, 1131 require further checks after shape filtering | [Topology](catalog/README.md) |
| Business interactions | Reward, issuance, channel, ownership, cooldown and fee counterfactuals | [Cross-topic ledgers](review/CROSS.md) and [HVM links](hvm/links.tsv) |

## Maintaining this reference

- Use edition and case ID as a stable key. Keep a rule's premises, business rationale, version scope and alternative outcomes together. Preserve earlier predictions when a decision changes. Each topic includes design considerations.
- The topic TSVs are the editorial source of primary cases. Read UTF-8, split physical lines, then split literal tabs with no CSV quoting. Keep the header unchanged. Preserve exact types, exponents and source bytes where meaningful. A dash marks an inapplicable field under its local schema.
- Concatenate the topic rows in summary order under one header for the combined table. Recalculate distinct rules and families, decision, basis and reach counts. Project the full rows with basis ASSUMED or OPEN into the review tables. Keep the second-round projection in its published topic order, CBK through ERA. Round 3 runs from LIF through RBT. Round 4 runs from MAP through ENT. Round 5 runs from RNT through FUS. Round 6 runs from CLR through TAG. Round 7 runs from RQA through ORD. Round 8 runs from UPR through TRI. Reconstruct [order comparisons](review/ORDER8.md) from the four round 8 graphs. Round 9 runs from LMR through RCL. Follow the [price and partition rules](review/METER9.md) for its four projections. Round 10 runs from HFL through SGX. Use the [cash guide](review/CASH10.md) for the six projections. Round 11 runs from LIV through TIL. Use [live balances](review/READS11.md) to regenerate its eight projections. The final primary segment runs from DBL through OBS. Keep the 327 shared-state bindings separate from the 64 host controls. Follow [the finite models](review/CLOSURE7.md) for the node and edge tables. Recalculate the [observation comparisons](review/SEPARATION6.md) from round 6. Recalculate [the separation index](review/SEPARATION.md) from the round 5 matrices. Preserve both edition-specific change tables and the 416 original reach classifications. Retain the original 687 IDs in the rule review even when the assumption projection grows. Refresh each action example's reach, decision and sequence using its case ID. Keep supplemental matrices separate.
- Require an independently derived result, an operation that distinguishes the closest alternative, evidence for both surviving and forbidden effects, and a follow-up observation. Record a symbolic cost until all inputs are bound. Preserve evidence of discarded work separately from the final state. Review unresolved policy before assigning a normative verdict.
