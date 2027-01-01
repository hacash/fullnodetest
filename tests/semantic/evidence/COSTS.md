# Comparing stated costs with executed work

Run from `fullnodetest` after the witness, posting, frame and assurance checks. Keep assertions enabled.

```sh
python3 -B tests/semantic/evidence/cost_terms.py CHECKS CHECKS/cost-terms.tsv
```

The table is in catalog order. The `cost` column is copied from the frozen prediction. The `comparisons` object stores each term as `[relation, predicted, observed]`. Relation `eq` denotes equality. For `ge`, the observation must meet the stated lower bound. Amounts are integers or exact fractions, including the sub-zhu fee pair TX-012 / TX-014. The script joins the original journal indices, the transaction overlay, committed economic postings, complete block measurements and diagnostic meter vectors before doing the arithmetic.

## Scope

| Measure | Count |
| --- | ---: |
| Primary rows | 5,212 |
| Comparable spans on ordinary candidates | 5,170 |
| With at least one numerical comparison beyond the final refusal vector | 4,703 |
| Of those, only the contract fixture's bound ordinary fee | 119 |
| Only the zero-posting check on the final failed candidate | 467 |
| Special records without a focal ordinary span | 42 |
| Equalities, including vector comparisons | 18,312 |
| Lower bounds | 3,252 |

A vector equality counts once. The 42 special records include static admission refusals, isolated models and missing proof inputs. The main indexes and dedicated controls still apply. The local ABORT cases occupy ordinary executor positions but keep their local classification. Seeded executions retain the deployment limitation. A comparison of the minimum cost leaves the exact total to the complete accounting and topic checks. These are additional assertions over the same cases.

## Reading a span

- `span` gives the original zero-based block ordinals. It excludes setup and follow-ups. A graph transition starts at its specified source. A multi-block billing example retains charges on its already committed prefix. The sequence of `verdicts` records the raw block outcomes.
- `work` lists one [compute, resource, storage, other] vector per attempted user transaction in order. The first three entries are whole-block observations. Where available the last entry J comes from a separately metered execution that must agree on C/R/S. For accepted transactions with a gas receipt it can also be derived from the gross units minus those three buckets. It can include selection attempts and non-VM charges. A missing measurement is `null`.
- `published` lists [gross, charged] on surviving transactions. A refused block has no published bill. `fee_zhu`, `charge_zhu` and `refund_zhu` are sums on the surviving span. A zero amount on a refusal says nothing about unposted costs.
- `final_posted` tests that fee, gas, refund, protocol burn and miner fee entitlement all end at zero in the last failed block. It excludes any earlier block in the span. `bound_fee` applies the signed contract fixture fee of 10,000 zhu per published transaction.
- The per-operation ledger is in `witnesses/postings.tsv.zst`. Split cost, history and continuation assertions also live in the individual Rust targets and the domain readers.

## Common pitfalls

| Input | Treatment |
| --- | --- |
| NET, BUD, SET | The stated storage subtotal prices successful status writes. Count resumed SPUT sites separately. Add the measured SGET result widths for the complete storage bucket, including discarded work. |
| HLD | A successful engraving inside ACTION returns the surcharge in the handler. A top-level engraving incurs it outside the VM. Count it once. |
| INS | Remove metered gas and the ordinary fee discount from aggregate protocol burn before comparing the inscription amount. |
| RBT, RDM | Settlement terms may describe a provisional calculation inside a refused block. Check attempted C/R/S independently. Bind the published net charge only when a bill survives. |
| DBL, HND, EDT | Keep the attempt order. A late refusal in a new block leaves the earlier fees posted. |
| HFL | Locate the numbered cash step in the path. The frozen work term describes that step while fees and gas describe the surviving prefix. |
| LSE | Two operations can occupy one transaction. Sum the successful dynamic storage increments. |
| CAP, RDR, LMR, RID and related cases | Compare ordered vectors including J and the gross total when specified. A successful full-vector comparison still cannot identify the unique internal implementation of a charge. |

## Sensitivity

The checker makes nine temporary copies after the positive checks. It changes compute, read storage, attempt order, write count, a refused fee, a sub-zhu fee, a refund, a host surcharge and one selection attempt. Each must fail at the affected ID. The canonical streams are read only.


## Attempted work on four domains

[An additional reader](attempt_costs.py) works on the original journals and the tables after the refusal checks. It preserves the initial cost table and writes a separate [per-case result](../../../verification/attempt-costs.tsv).

```sh
python3 -B tests/semantic/evidence/attempt_costs.py JOURNALS CHECKS CHECKS/attempt-costs.tsv
```

There are 124 additional comparisons on existing cases. The selected decisions include 56 accepts, 67 refusals and one local abort. For an ordinary failed block the reader also requires the zero posting vector. This does not undo charges of any earlier accepted block. The evidence for AST-040 and AST-041 uses the isolated execution with a local fault. AST-029 quotes the conditional amount on the admitted branch. Its structural policy stays open.

| Term | Cases | Derivation |
| --- | ---: | --- |
| Selector | 43 | Interpret G as 40 per attempted child. Read J separately from VM work. Account for exhaustion before a new attempt. On the two local fault records subtract VM work from reported consumption. AST-022 quotes only the published result and is outside this group. |
| Era | 21 | Recompute each explicit U expression and compare the total with all four diagnostic buckets, including work on refused packets. The posted refund has separate checks. |
| Clearing | 28 | Sum the attempted transaction charges up to the failed position. MIX-060 settles a prefix first. Other siblings with the same number or amount must stay out of this sum. |
| Arithmetic | 32 | Separate the G expression in each frozen NUM row from surrounding work in the selected payment. Reconstruct C, R, S and J as described below. |

The arithmetic calculation reads the paid hook and each entered expression from the passive frame records for block 1, transaction 1. These programs are straight-line. The price list is closed to the accepted operations. Buffer payloads and immediate bytes do not count as opcodes. A failed child may leave the parent suspended at CALLSELFPURE. That call is charged. Its unexecuted SPUT suffix is excluded. An output conversion can instead fail after the callee's RET was charged. Child reads and stores are charged even when publication fails later.

The reader prices the arithmetic sites by frame and PC and subtracts the independently priced entry and surrounding instructions from the actual compute bucket. Both values must equal G. A positive FINPOW3 exponent uses its actual literal width in bits after discarding leading zeros. NUM-031 has exponents 4, 4,294,967,296 and 0, so G is 57 + 297 + 32 = 386. The remaining compute is 655. Total C is 1,041. Loading the deployed contract, frame allocation and data operations determine R. Typed read and write sizes at reached storage sites determine S. NUM-028 attempts the fallback payment and spends 80 in J. The other 31 spend 40. This decomposes an aggregate measurement under the stated pricing rules. It cannot exclude mutually offsetting internal charges.

The negative controls replace one expected amount in all 124 rows. Each arithmetic row also receives four separate one-unit changes. The C, R and S changes modify both recorded totals together, so a comparison of those two totals alone would accept the change. The independent derivations detect all 128 altered vectors. These alterations affect only in-memory copies.

