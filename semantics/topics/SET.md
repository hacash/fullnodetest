# SET · Can a later contract release rely on an earlier deposit?

[Primary contrasts](SET.tsv) and [384 complete histories](../hvm/settlement.tsv) join issuance, script authorization, transfer hooks, a mutable price provider, deferred state, a second payment and several publication boundaries. They derive what remains spendable from the parent even if the last attempted block fails. The result is conditional on address-based library lookup and the stated mainnet assumptions. No node output is evidence for these judgments.

## SET-R01 · Independent histories

Start at height 900000 with the previous block confirmed, mainnet rules and chain ID 0. Use separate ordinary addresses P, C, F, G and miner M. P holds 1000 HAC and covers fees, burns and gas. C, F and G start empty. S is a valid script with library [L] and a short fixed witness. B is a deployed contract with library [L], status keys q, d and r absent. L revision 0 has no parents, a successful Change and ordinary local function f returning U8(1). The ABI stays fixed. Both independent consumers can call f. Serial 1025 has never been issued. No other token balances or movements exist. Keep independent identities, compatible times, sufficient storage payment and all required signatures. Never combine transactions in an update.

Each history orders four transactions. Each pays 10000 zhu to M. I uses type 2. U, T and W use type 3, gas_max=99 and floor pricing. All named guards, quotes, argument checks and recipient acknowledgments are explicit business premises. Use an independent pre-state and matching code/address bindings for every changed program.

| Role | Transaction and required effects |
|---|---|
| I | Kind 16 issues six indivisible atoms to S as issuer, ticket TK, name Token. Burn 8 HAC at this height. Issuance is a direct credit without a lock or Payable call. S does not sign I. |
| U | A versioned update replaces L.f by a local function returning U8(2). Approve with the old Change before publishing revision 1. No other attribute changes. Pay the full undiscounted price for the bound update packet. |
| T | Register S's witness, then S11[Main, P→F 11 zhu]. Main ACTION kind 19 transfers four atoms S→B. Its script, receiver and cleanup are specified below. |
| W | S11[Main, P→G 13 zhu]. Main first reads B's balance of serial 1025. If below four return Bool(true) before dispatch. Otherwise ACTION kind 19 transfers three atoms B→C. C has no hook. |

The three orders IUTW, ITUW and ITWU exhaust positions of U after issuance under T before W. I always comes first. Between adjacent transactions, 1 in the three-bit cut string means confirm this block before the next transaction, 0 means continue in the same block. Every later block starts with a valid reward transaction to M. For example ITUW 010 groups I,T in one confirmed block and U,W in another. Stop immediately at the first unrecovered failure. Judge the final attempted block only.

## SET-R02 · The quote and its lifetime

When T executes, t=2 if U has already succeeded and 1 otherwise. S checks its witness, kind 19, destination B, serial and quantity, then calls Ext View L.f. Accept if t≤limit where limit∈{1,2}. Otherwise return Bool(true), discard the staged transfer, pay F and skip B entirely. If accepted, B.PayableAsset sees S, U64(1025), U64(4), verifies its balance is four and obtains t through Use View of L. It writes B.q=t and registers B.Deferred. The latter reads q and copies it to B.d before returning Nil. Keys hold U8. Charges include both writes. Finish cleanup before the next transaction.

In W with four deposited atoms, B.PermitAsset sees C, U64(1025), U64(3) and B's tentative remaining one atom. Read the confirmed or preceding B.d and current quote w from Use View L.f. Write B.r=w before the decision.

- In **recorded** policy require a completed receipt d∈{1,2}. The current quote is informational.
- In **live** policy also require w=d. Return Bool(true) on mismatch. This restores B's four atoms, removes the temporary C credit and r, retains the earlier q and d and pays only G in W.
- On success retain r and the delivery. A later U cannot retroactively alter either receipt. On a skipped W payment there is no Permit call.

Thus ITUW at limit 1 always deposits four under quote 1. A release at quote 2 sends C three under recorded policy, or G 13 zhu under live policy. Even if T and W share a block they do not share their VM cache, volatile data or cleanup queue.

## SET-R03 · Competing failure times

Vary only one status in each independent construction.

| Mode | Change | First decisive event |
|---|---|---|
| ok | None | As above |
| update | L's old Change returns Bool(true) | Reject U, skip every later operation |
| cleanup | B.Deferred returns Bool(true) after writing d | Reject T when reached. If the script refused, cleanup was never registered |
| permit | B.PermitAsset returns U8(1) immediately after writing r instead of deciding by policy | Fault in W when reached, even on a policy mismatch. When B received nothing, W declines before calling it |

If IUTW uses limit 1, U succeeds and the lock refuses, both cleanup and permit variations are masked. The accepted T and W have two distinct fallback recipients. This history says nothing about how either changed function would behave if entered. Confirm entry count independently.

## SET-R04 · Publication and accounting

Suppose the first failure occurs at position j with positions numbered from 1. Find the last 1 in cuts strictly before j. Only the prefix through that cut survives. Without such a cut, no new identity or reward survives. If nothing fails, keep the entire history. Count one reward per committed block. A U earlier in a failed block can have supplied a value seen in that block even though final L is back at revision 0.

In the matrix, t and w are quoted only when actually read. The path is local. The persistent columns are evaluated on the surviving prefix. `S_atoms`, `B_atoms` and `C_atoms` are all zero when the registry is absent. Otherwise their sum is exactly six. Check issuer, registry, atom slots, key types, version, identities, burns and fallback amounts. For any role i retained, its existence height is 900000 plus the count of preceding cuts. Keep B.q and B.d equal on successful settlement. B.r exists exactly when W delivered.

Let n be surviving transaction count and k surviving blocks. M gains 8k HAC plus 10000n zhu. P loses the ordinary fees, fallback zhu, 8 HAC if I survived, update price if U survived, and 500 zhu per net gas unit of each retained type 3 transaction. Apply [STORE-R06](STORE.md) to the full-price update and actual bytes. No discount consumption. Add actual instruction, transfer, deployment-independent code access and resource costs. T uses entry bases 48+64 and, on reaching the receiver, 80 each for Payable and Deferred. W uses 48 and, on dispatch, 80 for Permit. A reached old Change costs 80. Each attempted child costs 40. Count successful one-byte status writes at s=64, including those later unwound. Include ordinary transaction and block accounting once.

## Design review

The stored quote and the live policy answer different business questions. A recipient can honor the terms observed at acceptance, or require current authorization at release. Avoid silently choosing a policy because the dependency address is unchanged. Settled status, independent approval of upgrades, exact quote use and a new transaction's fresh lookup all matter to the entitlement. Even a complete final snapshot cannot establish that an unentered callback would have failed.

Read [ASSET](ASSET.md), [HOOK](HOOK.md), [LNK](LNK.md), [CBK](CBK.md), [ENV](ENV.md) and [the library comparisons](../hvm/LIBRARY.md). Bind the operations against `protocol/protocol/src/actions/transfer/asset.rs`, `hvm/src/action/p2sh.rs` and `hvm/src/contract/{policy,resolve}.rs`. The business policies here are deliberately chosen program behavior. They do not impose an additional network rule.

