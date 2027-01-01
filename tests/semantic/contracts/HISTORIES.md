# Pricing and confirmed histories for rounds 10 and 11

## Reproduce the comparisons

Run from the fullnodetest package. Each invocation of the signed binary creates a new evidence file. Use different output directories if filtering by test name.

```sh
(
  cd tests/semantic/projections
  PYTHONDONTWRITEBYTECODE=1 python3 -c 'import checks, cash, reads; cash.run(); reads.run(); checks.finish()'
)
SEMANTIC_OUT=target/contract-histories cargo test --locked --release -p fullnodetest --test semantic_contract_histories -j 3
PYTHONDONTWRITEBYTECODE=1 python3 tests/semantic/contracts/check_histories.py target/contract-histories/semantic_contract_histories.jsonl
```

The final command matches every signed record to its exact sequence of candidate blocks and compares parent continuity, outcomes, surviving gas receipts and publication status. It also accepts disjoint files from filtered runs. It rejects missing, duplicate and extra rows.

The Python checks use the shared `Table` interface. A comparison consumes one frozen coordinate and supplies every non-identifier column. Duplicate or missing coordinates fail. A caller can open a JSONL stream in `checks.SINK` to retain row digests, differences and the underlying HVM identifiers. The level is `RECALC`. A reserve refusal can have an empty list of dependencies because no HVM path has started.

| Round | Tables and row counts | Total |
|---|---|---:|
| 10 | cash 17,496, boxes 648, plans 729, cuts 648, twins 5, examples 307 | 19,833 |
| 11 | profiles 48, turns 238, reserves 1,854, pairs 20,736, funding 2,304, loss 3,105, settlements 63, examples 335 | 28,683 |

### Independent inputs and arithmetic

`cash.py` reconstructs 1,546 attempted operations in 648 ordered paths. The four models implement the employer transfer and vault permit, the inherited contract and edit, physical rental settlement and generation, and the grant, lock and deadline. At each step compare physical and business state, earliest decisive stop, effect, goal, four gross charges, rebate, peak and payer delta. Cut letters determine the transaction heights. A locally successful operation can be lost at a later refusal in its block.

For each of the 27 letter-bound budgets, solve the reserve, debit and fee inequalities in order. At each inclusive segment endpoint and its in-domain neighbors, a second calculation applies the actual sequence of cash mutations and restores the last confirmed prefix. This includes the partial work on a short deposit, a failed forwarding payment and a short edit. A separate calculation builds affordable sets by letter and checks their product against the successful suffixes. Plans, changed cuts and equal physical projections are enumerated from these paths. The 307 case bindings use the primary schedule and opening as inputs.

`reads.py` starts with the thresholds and policies of the four source programs. It rebuilds the charge vector and refund-independent outcome from the reached branches, including failed attempts. It checks the 832 specified profile/balance points and each inclusive trace endpoint and its neighbors. All 286 trace IDs are linked to this input domain. The model excludes a rejected attempt's effects from published balances.

For each pair and budget, integrate the diagonal strips over the integer rectangle of openings and grants. Direct summation of the full and sloping parts of each strip is cross-checked against triangular inclusion and exclusion. Check the grant limits, the retained no-credit unions and the neighboring points, then search all byte pairs for minimum credits and one-sided gaps. For the 63 selected ledgers only the source comparison, opening, grant and placement are inputs. Resolve the two programs and budgets from the rebuilt source, retain only successful blocks and check conservation including the donor, miner and burn.

## Extra signed executions

The Rust binary shares the original contract images and diagnostic checks in `merchant.rs` and `tariff.rs`. It builds and signs real transactions, deploys both contracts on a detached Mainnet fixture and varies the payer opening. The projected parent and its prior funding are conditional. These are local rule executions without a historical ancestry claim. The fixture compares execution to a separate metered replay, checks the gross vector, first rejected transaction and surviving IDs, reconciles receipts, gas refunds, protocol burns and totals, and checks stored images, editions and status bytes. A signed body can be reused in independent forks when every signed field is unchanged. A budget change gets a fresh signature.

Evidence appears in `semantic_contract_histories.jsonl` with `level=BLOCK`. Join by the exact TSV identifier following `R10.` or `R11.`. Each row can contain several independent histories and each successful cut adds a block. The shared compact writer can omit full wires and receipt payloads. Amounts, stops, frame observations where logged and ordering inputs can be regenerated from the named tests.

| Test | Frozen identifiers | Rows | Signed opening trials |
|---|---|---:|---:|
| `tariff_cash_boundaries` | RDR subset of READX, JUMPX, LOCKX and BINDY | 594 | 5,672 |
| `edit_cash_boundaries` | EDT subset of CASHX | 3,888 | 52,864 |
| `edit_price_witnesses` | EDT subset of BINDX, BOXX, PLANX and CUTX | 522 | 2,300 |

* RDR uses 11 profiles, 58 turns, 447 shifted reserve bands and 78 examples. Both budgets are signed at the same opening on both ends of each reserve band and at adjacent openings. The retry check reads the actual Q and D operands, the tariff's live balance, the nested write and Main vote. An escrow refusal must occur before any VM frame.
* EDT uses all 144 schedules and all 27 budget triples. The endpoint sweep covers 26,944 reserve refusals, 10,368 short edits, 8,640 intrinsic refusals and 6,912 complete histories. Even a fully funded edit refusal pays only locally. Its tentative approval, price, counters and edition must all disappear. A successful edit publishes exactly 26 charged bytes and a 130,000,000 zhu protocol burn.
* The additional EDT witnesses include the 72 primary openings, 144 budget boxes, 162 plans and 144 cut comparisons. At each nonempty box, test its maximal tuple at both endpoints and a one-tier increase in every available direction at the upper endpoint. For plans, test each cited minimum and a highest compliant minimum, with one zhu less as a control. For cuts, execute the two base histories and distinguish early failure, different retained prefixes and block layout. These witness tests check selected schedules. Exhaustive integer counts, set unions and product claims are arithmetic results.
* Other binaries handle RXP, HFL, SGX and the cross-program order pairs. Distinguish single-profile RDR budget comparisons from actual two-order histories when combining evidence. No EDT schedules satisfy the opposite-goal twin predicate.

The projected history excludes unrelated ledger activity. Diagnostic drafts are independent and never supply a published parent. Full threshold domains depend on the programs' fixed comparison and pricing rules between tested integer points. The signed tests sample the designated points, including both sides of discontinuities. They make no claim that every integer opening was replayed.
