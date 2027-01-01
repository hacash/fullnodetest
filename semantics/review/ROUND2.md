# Round 2 · How complete is the derivation?

**Incomplete for arbitrary mainnet histories.** This round closes seven finite questions under explicit conditions and adds 694 [primary predictions](../catalog/round2.tsv) in twelve topics. A row is a claim to review. No case has been executed for this work. At the close of round 2 the first 765 case IDs retained their original order and data. [Round 3](ROUND3.md) records subsequent changes to six earlier cases.

## Seven bounded questions

Each matrix contains the entire Cartesian product below, including stopped paths. Its local guide specifies which premises are held fixed. Repeated terminal balances may conceal different earlier decisions. The primary set also contains selected contrasts from these matrices. Never add the matrix rows to the primary case count.

| Question | Product | Rows | Accept | Reject | Derivation |
|---|---|---:|---:|---:|---|
| [Which attempted charge is unaffordable?](../catalog/gates.tsv) | 3 initial holdings × 3 transfer amounts × 3 floors × 27 budget bytes | 729 | 85 | 644 | [GAT](../topics/GAT.md) |
| [What does the next storage touch see?](../catalog/leases.tsv) | 5 ages × 7 first operations × 7 second operations × 4 boundaries | 980 | 358 | 622 | [LSE](../topics/LSE.md) |
| [Can the caller see mutation through a Pure call?](../hvm/aliases.tsv) | 5 identity partitions × 2 orders × 2 required values × 4 routes × 3 sites | 240 | 158 | 82 | [ALS](../topics/ALS.md) |
| [Is the actual debit authorized?](../hvm/consent.tsv) | 4 origins for each of 2 signers × 4 signature sets × 2 thresholds × 3 sites | 384 | 46 | 338 | [SIG](../topics/SIG.md) |
| [Where is a typed exit interpreted?](../hvm/exits.tsv) | 3 shapes × 2 branches × 7 values × 8 consumers | 336 | 291 | 45 | [XIT](../topics/XIT.md) |
| [Which approval and receipt survive a release?](../hvm/settlement.tsv) | 3 orders × 8 block cuts × 2 script limits × 2 policies × 4 status variations | 384 | 128 | 256 | [SET](../topics/SET.md) |
| [Does splitting a payment alter the entitlement?](../hvm/rounding.tsv) | 32 ordered splits × 3 layouts × 3 programs × 5 rounding modes | 1440 | 1216 | 224 | [NET](../topics/NET.md) |
| **Total matrix rows** | | **4493** | **2282** | **2211** | |

The matrices contain expected decisions, including the first rejecting event where relevant. For coverage of a later event, count only cases that actually reach it. Of 384 authorization cells, only 54 enter Main. Saturating the 330 static rejections cannot establish anything about a receiver. Likewise the 384 release histories include 16 masked variations for each of two possible failures. Require evidence of entry before giving credit for a callback.

## Where to challenge the conclusions

The [contrasts](contrasts.tsv) name primary cases that should disagree on at least one observation. Read the topic definitions before varying a field. Many comparisons require rebuilding a signer set, bound program or versioned parent while preserving a shared economic input.

1. **Do two approvals apply to the same intent?** [CBK](../topics/CBK.md) reuses script proofs, enters several hooks, reopens kinds and registers cleanup across nested alternatives. Check surviving binding identities and the queue before and after each restoration. Distinguish a structural count bound from the number of callbacks that can be paid for.
2. **Who authorizes replacement?** [LNK](../topics/LNK.md) distinguishes locked parents, an overridden provider, simultaneous slot changes and separate editions observed between approvals. A proposed update of a locked inherited dependency is a rejected input. It cannot serve as a successful history for a later lookup.
3. **Can the next step really run?** [CAP](../topics/CAP.md) separates transaction usage, each resource component, warm code, rebates, log volume and temporary capacity. Same net debit does not establish the same admission point. The model cases need independent deployment and byte-length witnesses.
4. **When does conservation hold?** [MIX](../topics/MIX.md) compares issued atoms, directed movement, signed clearing amounts, diamond ordering, creator and owner authority, inscriptions and renewed channels. [ASSET-R04–05](../topics/ASSET.md) now explicitly qualify the ordinary supply equation during an open clearing segment. The original primary predictions remain intact.
5. **Which height owns the decision?** [ERA](../topics/ERA.md) keeps signed inputs fixed where possible and derives eligibility at distinct candidate heights. Rebuild compatible parents and clocks. Earlier rejected candidates do not occupy identities. Identical proposed transactions after a previous confirmation require a separate replay classification.

## Editorial checks

The seven products contain all 4493 distinct parameter tuples within their separate domains. There are 341 direct links from primary evidence fields to a matching matrix row. Standalone structural admissions, alternate liquidity conditions and additional histories use their own premises. Keep the tables synchronized by checking each combination exactly once. Reconcile final asset and HAC positions, lifetime projections, actual signature gates, failure cuts and rounding against independent arithmetic. The checks cover document structure and selected arithmetic implications only. Neither program execution nor reachability has been established.

## What still prevents a completeness claim?

| Boundary | Covered here | Still unproved |
|---|---|---|
| Arbitrary programs | Selected legal sites, byte profiles, typed results, calls and effects | All valid control-flow graphs, recursive paths, compiler output and operand combinations |
| Time and reordering | All cuts for one four-transaction family, finite deployment histories, specific activation windows | Arbitrary chains of upgrades, unrelated concurrent operations and every possible historical parent |
| Resources | Critical thresholds and exact components for selected programs | Gas totals for unbound bytecode, all cost schedules, and reachability of hypothetical meter prefixes |
| Economics | Specific supplies, custody, closing ledgers, all six-atom splits | Arbitrary quantities, precisions, amounts, counterparties and sequences of netting periods |
| Rule authority | Defined premises, explicit assumptions and separate competing alternatives | Ratification of the [policy decisions](DECISIONS.md) and every consequence of a changed policy |
| Evidence | Required prior, intermediate, later and forbidden effects | Whether deployed code actually follows any of these predictions |

A DERIVED label covers the implication, conditional on the stated assumptions. The new primary rows contain 352 DERIVED and 342 ASSUMED claims, with 590 MAIN, 34 HIST and 70 MODEL inputs. The new matrices inherit the assumptions of their topic. SET is conditional on bound programs and upgrade costs. None of these classifications promotes an unbound MODEL to an observed mainnet execution.

## Rule for adding another family

Start by naming the earlier event and the later operation whose result may change. Specify an alternative outcome before looking at any implementation result. Hold the other causes fixed or spell out why a valid new binding is necessary. Keep a discriminating intermediate observation even if the same final ledger is expected. A new combination is valuable if it distinguishes policies, changes the first failure, changes a right or proves that an apparently reachable suffix is masked. Replicating an identical decision with different address labels adds no independent evidence.

For a finite domain record dimensions, exclusions, unique tuples, expected result counts and conditions that suppress later stages. Preserve the original issue when a new rule replaces it. Reconcile changed observations in all dependent families before calling that rule decided. See [acceptance](../ACCEPTANCE.md) and the [design review](DESIGN.md).

