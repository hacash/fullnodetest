# OBS · Which observation actually stops the title transfer?

The five checks in [64 predictions](OBS.tsv) run after a diamond transfer. Four host queries had only conditional contrasts in the ledger inventory. A fifth compared two successful contexts. This product gives each a concrete negative control, then makes every earlier and later failure compete for priority. All cases are ASSUMED MODEL. The four positive query types and the fifth identity query are specified in [ENV](ENV.md).

## Inputs and agreement

Use strict chain 0 at H=900000, parent 899999, sufficient space, one ordinary reward to W, one type 3 signed by sole main P with fee 10000 zhu and gas byte 57. Use distinct ordinary addresses P, W and B. P has 1 HAC and only p. B has only q. W and B have zero HAC. Both minted names have six bytes. p has two inscriptions with contents 61 and 6263 hex. q has none. Use another well-formed unminted name u. Bind prior histories and fresh valid times and signatures independently. No other activity, rebates, special charges or hooks. The order requires B to receive p with both inscriptions intact. An empty fallback does not fulfill it.

The mask reads left to right as N,I,M,A,B. Its ordinal is N+2I+4M+8A+16B with each component 0 or 1. Case ID is ordinal+1 for LINE and ordinal+33 for RETRY. A letter in the action sequence denotes a check. B elsewhere denotes the recipient. Every sequence begins with top-level kind 1026 Blob(00) and ends with Blob(ff), top-level for B=0 or under S11 for B=1. Payloads each contain one byte, preceded by the two-byte length. Blob and message projections examine the original top-level tree.

T is kind 5, P to B for p. LINE runs T,N,I,M,A,B in order at top level. RETRY runs `S11[S66[T,N,I,M,A,B],Z]`. Sij is kind 25 seeking at least i and stopping at j successes. Z is kind 44 Main END. All five checks are independent raw kind 44 Main bodies with zero marks and zero code configuration. Each successful query is followed by the given comparison operand and `NEQ RET`. False passes. True is a recoverable refusal. A failed host lookup faults before the comparison.

| Check | Query instructions | Comparison | Gross C,R on reply |
|---|---|---|---|
| N | `PBUF(name) ACTVIEW(11)` | P2 | 85,4 |
| I | `PBUF(p ∥ index) ACTVIEW(12)` | PBUF(6263) | 85,5 |
| M | `ACTENV(02)` | PBUF(raw21(expected main)) | 80,5 |
| A | `ACTENV(03)` | PBUF(raw21(expected author)) | 80,5 |
| B | `ACTENV(05)` | P2 | 80,2 |

## Which check is decisive?

- **OBS-R01**. N=0 supplies p and gets U8(2). N=1 supplies u and faults. A missing diamond differs from a present empty q returning zero. Restore p to P, including the ownership index.
- **OBS-R02**. I=0 supplies the one-byte index 01 and gets Bytes 6263. I=1 supplies 02, equal to the list length. Reject with no value even under RETRY.
- **OBS-R03**. The main is always P. M=0 compares P, M=1 compares W. An incorrect comparison produces a true vote from the caller after receiving the correct Address.
- **OBS-R04**. The author is W. A=0 compares W, A=1 compares P. On a rejected candidate remove the author's reward with the transfer. Under RETRY the author may receive reward and fee despite the lost sale.
- **OBS-R05**. B=0 gives count two even before the trailing payload executes. B=1 gives one. Under RETRY the nested Blob can still execute after Z, with a fresh 40J child charge. LINE stops before reaching it on a mismatch.
- **OBS-R06**. With all bits zero the checks pass. LINE keeps B's list [q,p] and clears P's holding. RETRY keeps the same and closes the inner and outer selections with 3f and 01. The transferred item's two contents never change.

## Costs and publication

Each Main settles 48C. PBUF adds 1C and 1R at these widths. ACTVIEW costs 32C plus one R each for the request and short reply. A failed N or I costs 81C,2R with no reply or suffix. ACTENV costs 28C, with two R for the address result and one for the count. NEQ costs 2C, and comparison costs ceil(total scalar bytes/24) R. Compare Address against its exact raw Bytes. The last RET costs 1C. No storage units. Z costs 49C. Charge 40J per attempted child including S66 itself and any reached trailing selection child. T and the guards have no other charge.

Under RETRY a true vote loses one child. S66 continues over the remaining children and ultimately misses six, restoring T before Z. A host fault instead escapes immediately. For example, OBS-037 reaches both A and B despite M refusing. OBS-049 loses the transfer and then runs the nested payload. The product has 9 accepted histories, only two fulfilling the purchase. Apply [BASE](../ACCEPTANCE.md) to the retained transaction. P locks 3263500 and recovers 500(6527−U) on acceptance. W receives 800010000. Rejection preserves the parent.

## Design review

Distinguish the query result from the frame that chooses what to do with it. A host returning a different valid value can lead to an authorized fallback. A missing record can prevent every fallback. Check the first absent reply, selected votes, final membership and the right to the item separately. Local anchors include `hvm/src/envfunc/{diamonds,environment,siblings}.rs`, `hvm/src/backend/host_actions.rs`, `hvm/wire/src/{rt/gas,rt/value/mod,envfunc/requests}.rs` and `protocol/action-derive/src/list/ast_select.rs`.
