# A hand-derived ledger and nine counterfactuals

This conditional example fixes the economic intent independently of any node output. Actual keys, times, block identifiers and the global parent remain to be bound.

## E0

Mainnet height 810001. A, B, C and miner M are distinct ordinary signing accounts outside reserved ranges. A has 5 HAC, M has 10, B and C have no balance record. No other economic events. Two fresh type 2 single-address transactions use gas_max=0, each paying 10,000 zhu (1:244), with full authority, valid time and no extra burn. I sends 3 HAC from A to B. J checks B's floor of 3 and then sends 2 from B to C. Each payer pays its ordinary fee after its actions. The reward is 8 HAC in zero-based tier 8. Only the final miner balance is needed here.

| Point | A in zhu | B | C | M | Identities |
|---|---:|---:|---:|---:|---|
| Parent | 500000000 | 0 | 0 | 1000000000 | Neither |
| After I inside block | 199990000 | 300000000 | 0 | Omitted | I in scope |
| J transferred, before J fee | 199990000 | 100000000 | 200000000 | Omitted | Provisional |
| Published | 199990000 | 99990000 | 200000000 | 1800020000 | Both at 810001 |

Total rights increase from 1,500,000,000 to 2,300,000,000 zhu. Declared and received fees each sum to 20,000 zhu or 2,000,000 u238. Fee burn, gas burn, black-hole amounts and miner rounding loss are zero. Create B and C records, update A and M, account for the reward, statistics and transaction identities. No other business writes. A correct total alone cannot identify who received the funds.

## Vary one condition

| ID | Change | Predicted result and discriminator |
|---|---|---|
| E1 | J before I | B starts at 0. Floor cannot pass. Distinguish any prior admission failure. Neither B nor C record nor identity persists. |
| E2 | J transfers before checking | Only 1 remains. Uncaught Revert rejects the block. No C credit or I effect survives. |
| E3 | J sends 3 | Floor passes but there is no fee balance. Reject during settlement. |
| E4 | J sends 299990000 zhu | Exactly 10000 left before fee. Accept, B liquid 0 and C 299990000. A zero amount does not imply key deletion. |
| E5 | J sends 299990001 zhu | One zhu short at fee time. Reject, no partial payment or I marker. |
| E6 | C is A | Both fees still apply. A ends at 399990000 zhu. B and M match E0. No distinct C. |
| E7 | I confirmed one block earlier than J, using E2 order for J | Keep I only. A=199990000, B=300000000, M=1800010000. J cannot undo the parent. |
| E8 | E0 as sibling of E3 | Accept exactly E0. The rejected candidate occupied no identity and paid no reward. |
| E9 | J floor 300000001 zhu | Miss by one. No transfer by J and no published I. |

Rebind signatures and identities when inputs change. I and J denote transaction roles. See [PAY](../topics/PAY.md), [BLK](../topics/BLK.md), `protocol/protocol/src/exec/standard.rs` and `kit/engine/src/engine/block.rs`.
