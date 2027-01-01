# GAT · What does a skipped payment cost?

The [primary comparisons](GAT.tsv) and [budget table](../catalog/gates.tsv) join AST, GAS, PAY, TX and ASSET. An inner payment can succeed, disappear on rollback and still decide whether a different payment is affordable. These predictions come from the equations below.

## Parent and operations

At H=900000 use an otherwise valid mainnet block, chain 0, an ordinary miner M with zero initial HAC and one fully signed type 3 transaction by A. All actors are distinct ordinary signers. Prior issuance of serial 1025 supplies 100 atoms. B holds b, A holds 100−b and C holds zero. A has 10 HAC, B, C and D have zero HAC. Recipients are inline. M receives 8 HAC plus the ordinary fee. Use fee 1000000 u238 (10000 zhu), Amount 1 at unit 244. One gas costs 50000 u238 (500 zhu) at the floor for every variant. Use raw gas byte m from the row.

X moves x atoms A→B. Y moves one atom A→C. Both are kind 17. Z transfers one zhu A→C. W transfers two zhu A→D. Both are kind 1. F(n) checks B's asset balance against positive n, kind 1043. Sij is AstSelect with minimum i and maximum j. I is AstIf with three selection groups.

    T(q) = S11[ I( S22[X,F(q)], S22[Y,F(q+1)], S22[Z,F(1)] ), W ]

The top-level action T(q) has four or fewer layers. The main signer covers all payments. A second transaction gets its own budget, fee and ID. Use distinct times at most the block time. Each subsequent probe is independent and fully funded.

## GAT-R01 · Four histories

Let s=b+x. Every charge must fit for the following terminal results.

| Route | Predicate | First decision and recovery | Survives | Root bitmap |
|---|---|---|---|---|
| Y | s>q | X visible to both floors, true group succeeds | X, Y | 01 |
| YW | s=q | F(q+1) misses by one after Y. Discard Y then X. Do not try the false group | W | 02 |
| Z | s<q and b≥1 | Undo X before evaluating the false group, its floor sees b | Z | 01 |
| ZW | s<q and b=0 | False floor sees zero after Z, discard Z too | W | 02 |

YW and ZW can have identical closing business balances. Their gas charges and required traces differ. Y keeps both successful S22 bitmaps 03. Z keeps only the false S22 bitmap 03. Either fallback discards all descendants of I. Record discarded paths as diagnostics.

## GAT-R02 · Charge boundaries

An attempted edge costs 40. The kind, address, serial and atom count of X occupy 2+21+2+w bytes. With x=30 or 31, w=1 and a=234 gas. At 32, w=2 and a=243. Y costs 234. Z, W and checks have no extra charge. Containers return zero usage. The ordered cumulative demands follow from the tree.

| Event | Demand |
|---|---:|
| Enter I, enter condition, try X | 40, 80, 120 |
| X surcharge, enter first floor | 120+a, 160+a |
| Enter selected group, enter payment | 200+a, 240+a |
| Y surcharge if true | 240+a+234 |
| Enter selected floor | 280+a+234×[s≥q] |
| Try W only on branch Revert | 320+a+234×[s≥q] |

With budget B find the first demand greater than B. The previous demand is the local usage U, initially zero. A failed surcharge can occur after a provisional payment. A failed edge charge prevents entering that child. Neither can be caught as a business refusal. On acceptance U is the final demand. No rebates. Gross reservation E=500B zhu, irreversible gas Cg=500U zhu, refund E−Cg. A owes the ordinary fee separately. No extra9 share is taken out of a type 3 fee.

## GAT-R03 · Price steps

With x=31 the complete demands are Y 748, YW 788, Z 514 and ZW 554. With x=32 add nine whenever the route is feasible. At b=2,q=32,x=31, byte 25 buys exactly 748. Raising x to 32 keeps both guards true and fails at the last floor edge. Lowering b to 1 instead at x=31 consumes all 748 then fails **before W**. Giving the latter byte 26 buys 801, permits the fallback and charges 788.

The [budget table](../catalog/gates.tsv) contains all 3×3×3×27=729 combinations of b∈{0,1,2}, x∈{30,31,32}, q∈{31,32,33} and m∈[0,26]. Larger bytes through 255 have the same terminal path and net charge as m=26 here. B≥801 and the maximum B=111911 reserves 55955500 zhu, below A's funds. Recalculate reserves and refunds for such bytes. `route_if_funded` is counterfactual on a rejected row. `stop` locates the first unpaid charge. `paid_prefix` counts locally paid units. Final balances include all block effects. A rejected candidate records no fee, reward or burn.

## GAT-R04 · Solvency and late gates

Let a₀ be A's opening zhu and t the largest temporary outgoing HAC transfer on this path. W costs 2 and Z costs 1. Both can be attempted with Z first undone. Never sum the two debits. Full admission needs a₀≥E. Each reached debit must fit after reservation. If a debit produces a recoverable balance failure, derive a new path. Settlement needs a₀≥500U+10000+committed zhu. Requiring E plus the fee initially would reject a valid refund-funded fee.

With an ordinary top-level floor after T, no root selection remains active. A later failure discards the entire transaction and earlier unconfirmed transactions. An already confirmed prefix survives. An inherent signer is required even if its leaf will be skipped.

In GAT-045 lowering the opening balance to 267000 zhu consumes the entire balance at reservation. There is no zhu left for Z. Even if the balance miss is recoverable, W would need 2 zhu. The funded path's refund of 10000 cannot finance either earlier payment. Distinguish the first missing debit from a later insufficient fee.

## Design review

A quote based solely on the chosen leaf cannot price recoverable work. A caller may need a larger budget to choose the cheaper fallback. Preserving attempted cost and deleting tentative receipts are compatible if fee evidence covers the full meter. The payment and charge must be atomic to observers. Refunding failed work can change the branch that actually runs.

Apply [AST-R01–07](AST.md), [GAS-R03–06](GAS.md), [ASSET](ASSET.md) and [TX](TX.md). Anchors include `protocol/base/src/action_runtime.rs` (child, select, branch and extra_gas), `protocol/protocol/src/actions/{guard/execute,transfer/asset}.rs`, `protocol/protocol/src/params/mod.rs` (budgets) and `protocol/base/src/execution/tx_view/gas.rs`. Discard all candidate identities, gas, reward, transfers, counters and receipts on rejection. Apply BASE once per acceptance including exact gas burn, fee, reward and identity. Use atom and zhu values without floating point.

