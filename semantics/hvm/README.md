# Reviewing HVM interactions

Start with [the payment and upgrade sequence](CHAINS.md). Give the receiver, library and parent different initial values so that a write through the wrong address is observable. These are predicted states.

## Carrying state into the next transaction

Use [the pair index](../review/HVM-MAP.md) for 45 combinations of the ten primary concerns. Follow [one script order](../review/CONTINUITY.md) through its callbacks, an upgrade and a call through a library. [Shared-state histories](../review/SHARED.md) preserve the running balance and entitlement together. [Stability](../review/STABILITY.md) asks what later admissions can still change. [OBS](../topics/OBS.md) distinguishes a missing reply from a refusal after the reply.

[Round 11](../review/ROUND11.md) follows the available HAC balance through [a resumed Main](../topics/LIV.md), [a script and merchant](../topics/PIV.md), [two library quotes](../topics/RDR.md) and [a signed price policy](../topics/TIL.md). Trace an extra 35 gas units across two independent orders in [BOOKY-0001 through 0004](../review/settlements-11.tsv).

[Round 10](../review/ROUND10.md) joins [an incoming wage and a reimbursement](../topics/HFL.md), [inherited dispatch after an edit](../topics/EDT.md), [expiring lease records](../topics/RXP.md) and [one script grant across multiple requests](../topics/SGX.md) to a common funding calculation. The [worked cases](../review/examples-10.tsv) name each decisive transaction and the prefix that actually survives.

## Paying for the selected outcome

[Round 9](../review/ROUND9.md) derives the first decisive constraint, paid work and final records for [script retries](../topics/LMR.md), [paired asset receipts](../topics/DMC.md), [refunds and fees](../topics/RDM.md) and [nested library calls](../topics/RCL.md). Start with [one budget and program](../review/thresholds-09.tsv), locate its last acceptance and inspect the [next failure](../review/boundaries-09.tsv).

## Reordering requests

[Round 8](../review/ROUND8.md) combines [migration and reentry](../topics/UPR.md), [script grants and vested claims](../topics/PEN.md), [two settlement ledgers](../topics/ATM.md) and [a shared limit across scripts](../topics/TRI.md). The [composition guide](../review/ORDER8.md) specifies how to expand sequences, recover the last confirmed state and compare the effect assigned to each transaction.

## Repeating a request

[Round 7](../review/ROUND7.md) covers repeated [recursive debits](../topics/RQA.md), [script authorization](../topics/GRT.md), [dependent upgrades](../topics/EVO.md) and [reservation queues](../topics/ORD.md). Start with a node's witness. Select any operation, follow the target and keep the independent agreement facts alongside the program records. Use [shortest continuations](../review/routes-07.tsv) and the [observation rules](../review/CLOSURE7.md) when choosing evidence.

## Recovering the original obligation

[Round 6](../review/ROUND6.md) follows [credit across two transfers](../topics/CLR.md), [trustee votes and bill ownership](../topics/MND.md), [timely filing across expiry](../topics/DUE.md), [pricing across revisions](../topics/VST.md), [the owner of a named diamond](../topics/TTL.md) and [equal payments with different order labels](../topics/TAG.md). Trace ordinary completion, synchronous refusal and final failure separately. Use the [76 paired observations](../review/facts-06.tsv) to decide which evidence must survive an earlier step.

## A script payment through two callbacks

[Round 5](../review/ROUND5.md) connects [recursive state updates](../topics/RNT.md), [intent slots](../topics/BND.md), [the scope of a script payment](../topics/LCK.md) and [dispatch across upgrades](../topics/PRV.md). Follow [one combined payment](../topics/FUS.md) through booking, conditional replacement, ordered settlement and publication. To choose what to observe, read [the comparison index](../review/SEPARATION.md).

## How much evidence is enough?

[Round 4](../review/ROUND4.md) reviews reach in the previous six topics. [MAP](../topics/MAP.md) changes the order of two status writes under an inherited receiver and a new local Deferred. [DRN](../topics/DRN.md) holds the paid pairs and queue constant and changes the active entry on retry. [CLM](../topics/CLM.md) distinguishes how much has accrued from how much was already paid. [ENT](../topics/ENT.md) follows an identical typed exit from entry validation through ordinary data, synchronous status and late refusal. Keep the distinction between a fully funded application that computes the wrong award and a candidate rejected before it could make that computation.

## Following an operation through round 3

- [LIF](../topics/LIF.md) tracks an authorized script spend through inherited hooks, live intent bindings, queue order, two approvals and a later sale.
- [RLY](../topics/RLY.md) moves the same request between a suspended caller, a code replacement, a lock and two forms of Abst. [BUD](../topics/BUD.md) compares the authority in an old edition with the revision a payment sees at a later block price.
- [HLD](../topics/HLD.md) changes the legal owner during a sponsored inscription. [FRC](../topics/FRC.md) moves exact balance conversion between delivery and cleanup. [RBT](../topics/RBT.md) follows a restored deletion to the fee.
- Read the [review of 85 earlier VM rules](../review/VM-CHALLENGE.md) and the [matrix boundaries](../review/MATRICES.md) before combining their assumptions.

## Deeper comparisons in round 2

The [coverage review](../review/ROUND2.md) records the bounds and surviving uncertainties. The following guides include primary cases and, where applicable, full parameter tables.

| Question | Derivations | Finite table |
|---|---|---|
| Can the same witness be used twice? Which callback runs? | [Repeated payments](../topics/CBK.md) and [resource limits](../topics/CAP.md) | [Rent and rollback](../catalog/leases.tsv) with [LSE](../topics/LSE.md) |
| Which code controls a later withdrawal? | [Successive revisions](../topics/LNK.md) and [settlement](../topics/SET.md) | [384 histories](settlement.tsv) |
| Does signer origin matter to the executed payment? | [Consent](../topics/SIG.md) | [384 authority combinations](consent.tsv) |
| Is a typed result an entry refusal? | [IR exits](../topics/XIT.md) | [336 consumers and shapes](exits.tsv) |
| Can Pure code affect a future debit? | [Shared arguments](../topics/ALS.md) | [240 sharing combinations](aliases.tsv) |
| Is splitting a transfer neutral? | [Receipt arithmetic](../topics/NET.md) | [1440 payment splits](rounding.tsv) |

## Five cases that look similar in a balance report

A pays B 3 HAC from 9. B and F start empty. While Main is suspended in ACTION, A authorizes and registers cleanup. B accepts, writes B.k through library L and registers an inherited cleanup. The latter runs first using parent Q's code to copy B.k into B.done. A then writes 33. A separate transaction changes B's acceptance logic from writing 11 to writing 22. ∅ means absent. P's fees are separate.

| Case | Difference | Outcome | A / B in HAC | F in zhu | B revision | B.k / B.done | A.permit / A.done |
|---|---|---|---|---|---|---|---|
| CHAIN-044 | Upgrade, payment | Primary | 6 / 3 | 0 | 1 | 22 / 22 | 7 / 33 |
| CHAIN-088 | Payment, upgrade | Primary | 6 / 3 | 0 | 1 | 11 / 11 | 7 / 33 |
| CHAIN-038 | Upgrade first, Main returns true after both hooks | Fallback | 9 / 0 | 11 | 1 | ∅ / ∅ | ∅ / ∅ |
| CHAIN-043 | Upgrade first, final A cleanup returns true | Reject | 9 / 0 | 0 | 0 | ∅ / ∅ | ∅ / ∅ |
| CHAIN-131 | Upgrade confirmed in earlier block, same failure | Reject | 9 / 0 | 0 | 1 | ∅ / ∅ | ∅ / ∅ |

Check L.k=77 and Q.done=88 throughout. Even combining final balances, revision and verdict misses 044 versus 088. [Checkpoints](checkpoints.tsv) specify intermediate values for four paths. During cleanup the pending column lists work still to execute in future order, independent of internal queue representation.

## Navigate by question

| Question | Derivation |
|---|---|
| Who consents and what survives a retry? | [HOOK](../topics/HOOK.md) and [336 payment combinations](../catalog/FLOW.md) |
| Can an inherited hook catchably refuse? Who registers cleanup? | [176 reserved entry cases](ABST.md) and [INT](../topics/INT.md) |
| Which revision authorizes and when is a dependency looked up again? | [CODE](../topics/CODE.md) 034–052 and [12 script and library cases](LIBRARY.md) |
| Which code and state are used by a frame? | [CALL](../topics/CALL.md) 001–016 and the splicing cases |
| Can a child frame issue an action or access a host? | [Permission matrices](PERMISSIONS.md) and [ENV](../topics/ENV.md) |
| Which keys, credits and quotas survive? | [AST](../topics/AST.md), [STORE](../topics/STORE.md), [GAS](../topics/GAS.md) |
| How do local exits and rounding affect payments? | [IR](../topics/IR.md), [NUM](../topics/NUM.md), [65 FIN examples](../catalog/FINANCE.md) |

## Evidence

[Cross-topic comparisons](links.tsv) match specific claims only. Keep each row's actual symbols and amounts. [HVM records](evidence.tsv) inherit instance, block_no and tx_no from the [general standard](../ACCEPTANCE.md). Assign eid per entry within a transaction and fid per frame within an entry. Increment activation when replacing code, preserve the old record and distinguish AST epochs. Use seq for transaction event order. Link the action path to entry, frame, resolution, host and restoration. Process addresses are unsuitable as protocol identifiers.

Treat permission, resolution, function return, entry settlement and publication as five independent observations. Record whether evidence comes from a later on-chain read, an optional receipt or diagnostics. A later read cannot prove which discarded writes or cold loads occurred. Leave missing evidence INCOMPLETE.
