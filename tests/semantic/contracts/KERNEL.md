# Exact signed headroom for IR-034 and IR-035

`semantic_kernel` exercises the frozen wrapper on a signed type-3 transaction at height 900000. Both **(g,c,r) = (500,200,19)** and **(500,3,19)** are reachable on the installed Mainnet schedule. The construction uses an extra Main before the frozen Main. The wrapper and kernel retain their original code, input and output limits. The original IR entries and the paired draft evidence remain unchanged.

```sh
SEMANTIC_OUT=target/kernel-signed cargo test --locked -p fullnodetest --test semantic_kernel
```

Every ID in `semantic_kernel.jsonl` has three candidates. Position 0 signs and admits the deployment at 899999. Position 1 signs the first Main alone to measure its cost and check its receipt. Position 2, marked `FOCAL 2`, submits both Main actions in one signed transaction. Positions 1 and 2 are independent siblings of the deployment. The calibration transaction does not pay for any part of the focal transaction.

## Derivation

The transaction budget at byte 77 is 25259. The compute, resource and storage limits are 18009, 6100 and 111911. There are no selection edges or rebates. The second Main and wrapper consume 42 compute and 42 resource before K. Their 26-byte and 21-byte IR bodies cost two compute each. The remaining instruction costs through the inner call are 1 + 24 + 2 + 1 + 10. The first load costs 34 resource and the other operands and calls cost 8. The 48-compute Main entry base is charged after the body.

For required remaining compute c and resource r, let the first Main consume C₁, R₁ and S₁. The whole transaction must spend 24759 before the kernel.

```text
C₁ = 18009 − c − 42
R₁ = 6100 − r − 42
S₁ = 24759 − (18009 − c) − (6100 − r) = 650 + c + r
J₁ = 0
```

Use floor((C₁ − 72)/16) repetitions of `P1 P1 P1 MULDIV POP`, then (C₁ − 72) mod 16 NOPs. Each group costs 16 compute and leaves the stack empty. Finish with `BURN n`, `P1 PBUFL d LOG1` and `END`. Their fixed compute including the first Main entry base is 1 + 22 + 1 + 48 = 72. Choose d = S₁ − 1 data bytes. The one-byte topic and d data bytes spend exactly S₁ storage. Set n = R₁ − ceil(d/32) for the remaining resource charge. The code uses no contract before the frozen Main.

| ID | Compute work | BURN | Log bytes | First Main C/R/S | C/R/S immediately before K |
|---|---:|---:|---:|---|---|
| KERNEL.IR-034 | 17695 | 6011 | 869 | 17767 / 6039 / 869 | 17809 / 6081 / 869 |
| KERNEL.IR-035 | 17892 | 6018 | 672 | 17964 / 6039 / 672 | 18006 / 6081 / 672 |

The first Main costs 24675 in both histories. The first 84 units of the second Main leave exactly 500 total. Each neighbor below independently adjusts the first Main to preserve this total. The two focal candidate sizes are 6614 and 6471 ordinary transaction bytes.

## Decisions and observations

| ID | c | r | Output cap | Strict result |
|---|---:|---:|---:|---|
| KERNEL.IR-034 | 200 | 19 | 17 | Refuse the 20-resource reservation before startup |
| KERNEL.IR-034.R20 | 200 | 20 | 17 | Admit with actual 19-resource settlement |
| KERNEL.IR-034.CAP16 | 200 | 19 | 16 | Admit with exact reservation |
| KERNEL.IR-035 | 3 | 19 | 16 | Startup needs 192 cycles against 168. The attempted four-compute charge exceeds the limit |
| KERNEL.IR-035.C4 | 4 | 19 | 16 | Kernel completes. The wrapper jump fails |
| KERNEL.IR-035.C5 | 5 | 19 | 16 | The jump fits. Wrapper RET fails |
| KERNEL.IR-035.C6 | 6 | 19 | 16 | Wrapper returns to Main. Main RET fails |
| KERNEL.IR-035.C7 | 7 | 19 | 16 | Main returns. Entry settlement needs 18057 cumulative compute |
| KERNEL.IR-035.C54 | 54 | 19 | 16 | Entry settlement needs 18010, one above the limit |
| KERNEL.IR-035.C55 | 55 | 19 | 16 | Admit at exactly 18009 cumulative compute |

A successful kernel consumes 196 cycles, four compute and 19 resource. Returning costs three compute and the Main entry needs another 48. The three successful focal controls therefore charge 24833 gas each. They check escrow, refund, exact burn, fee, miner, payer, marker and unchanged contract. On a failed focal request the candidate publishes no effects. IR-034 reports resource exhaustion, with the outer base still affordable. IR-035 reports compute overflow with a secondary entry-base failure. The attempted startup debit fails its bucket check before either bucket changes.

## Scope

The block engine decides admission using normal limits. Each sibling uses a supplied funded parent and an authenticated deployment. No historical funding path is asserted. The prefix costs are independently metered and checked against signed receipts. Call-site balances follow from those costs and fixed instruction accounting. A diagnostic replay of the complete request checks all four final cost components and whether the inner and outer calls resumed. Cycle counts come from an isolated run of the same kernel with the derived limits. Block receipts do not expose cycle counters or discarded events.

IR-R09 has additional signed evidence here for both resource sides, `KERNEL.IR-034` and `KERNEL.IR-034.R20`. The original controls index deliberately locates the earlier model drafts. The branch with declared 17 bytes and actual 16 observes the current settlement rule. D09 remains a policy question.
