# Economic effects across topics

Bind all roles, units and charges afresh in each group. DERIVED, MODEL. Use distinct valid transaction identities, full authorization and strict type 2 execution. Each transaction pays 1 HAC. Ignore unrelated economic activity. Rejecting the focal block restores its parent. Block unresolved premises before treating the result as normative.

## X · Reward step, asset issuance, channel principal and transfer

A, B, C and miner M are distinct ordinary accounts holding a, 4, 0 and 10 HAC respectively. Serial 1101 is available. B and C have no other assets and K is unused. Issue 100 atoms of TK, Token, precision 2.

1. A sponsors I, paying q to issue to B. A and B then sign a first-round channel lock of 3 and 1. A pays the ordinary fee last. Admission requires q equal to reward r and a≥r+4. After I, A has a−r−4, B has 3, K holds 4 and B owns 100 atoms.
2. B sponsors J. Transfer 40 atoms to C, check C has at least 40, close K with both signatures and pay the fee. B's HAC goes from 3 to 4 on principal release, then 3. B retains 60 atoms and C holds 40. K records agreement closure, status 2, version 1. Count one open and close, returned volume 4, no net lock and no interest. Check registry, supply and both serial indices.
3. I pays the miner 1. J includes an asset transfer, paying 0.1 to the miner and burning 0.9. M ends with 10+r+1.1. A ends with a−r−1. Charge q once as protocol burn. Total fees 2, miner share 1.1. Net change r−q−0.9=−0.9. Keep issuance and reward separately in the journal.

| ID | Height, a, q | Variation and implication |
|---|---|---|
| X1 | 1599999, 12, 8 | I just pays its fee. Accept. A=3, B=3, M=19.1. Serial cannot be reissued. |
| X2 | 1600000, 9, 5 | Both prices fall. Accept. A=3, B=3, M=16.1. C can pay 40 atoms next block. |
| X3 | 1600000, 12, 8 | Overpayment differs from required price. Reject. Serial and K unused. |
| X4 | 1600000, 8.99999999, 5 | I one zhu short after locking. J cannot finance I. Reject. |
| X5 | X2 | Require 41 after delivering 40. Reject including issuance, lock, payment and fees. |
| X6 | X2 | J first sees an unregistered asset. Reject. |
| X7 | X2 | Confirm I, then J as in X5 next block. Reject only J. A=0, B=3, M=16. K open, B holds 100 atoms. Original J can still run. |
| X8 | X2 | Append a signed close to I, leave J intact. J tries to close status 2. Reject with no double refund or temporary version. |

See ASSET-R01–05, CHN-R01–06 and GAS-R02. X7 leaves 10+5+1 with the miner. Convert relevant HAC counters to u238 by multiplying by 10¹⁰.

## Y · Diamond ownership, clearing, dropping and reinscribing

H=1000000. A, B, M hold 12, 3 and 10 HAC. A's list is [x,y,z], B holds w. Diamond x carries one entry p, last touched at H−200, with average burn 10. Other names and number mappings remain unchanged. T is kind 5, A transfers x to B. Successful delivery leaves [z,y] and [w,x] respectively. Verify primary owners, counts and lists. C clears x for 10, D drops the only entry for 0.2 and N appends n to empty x for zero protocol fee. Brackets group one transaction. Slash separates transactions in a block.

| ID | Ordered actions | Prediction and evidence |
|---|---|---|
| Y1 | A[C,T] / B[N] | C resets height to 0. Transfer preserves the empty list. B can write immediately. Accept A=1, B=2, M=18.2. Burn 1.8 from fees and 10 separately. x=[n]@H, active count net zero. |
| Y2 | A[D,T] / B[N] | D sets height H even on empty. N fails cooldown. Reject, original lists, p and old height persist. No 0.2 burn. |
| Y3 | A[D,T] | Accept A=10.8, B=3, M=18.1. x empty@H, active count −1. B cannot inscribe H+199 but can at H+200. |
| Y4 | A[C,T] | Accept A=1, B=3, M=18.1. x empty@0, active count −1. B can inscribe H+1. |
| Y5 | A[T,C], B also signs | Main no longer owns x. Extra signature does not satisfy C. Reject, no transfer. |
| Y6 | A[C,N,T] | Accept A=1, B=3, M=18.1. Lists and x match Y1 with one fewer fee. Transfer preserves cooldown. |
| Y7 | A[T] / B[C,N] | B cannot afford 10 after receipt. Reject including A's transfer. |
| Y8 | Y7 with initial B=11 | B retains exactly 1 for the fee. Accept A=11, B=0, M=19.1. T contributes 1, second transaction 0.1. x=[n]@H. |

Y1, Y6 and Y8 each clear once, remove one entry and append one. The active count falls then rises. Apply the reduced miner share once per qualifying transaction. Ownership transfer must not duplicate inscription counters. Y3 and Y4 produce identical empty lists but different future permissions. Check height and the next allowed write. See DIA-R07, INS-R01–05 and GAS-R02.
