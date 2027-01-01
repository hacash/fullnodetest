# RDM · Can a cash payout replace a refused asset withdrawal?

In [RDM-038, RDM-056 and RDM-062](RDM.tsv) the first withdrawal returns five atoms to the vault on rollback. The cash alternative succeeds, its callback writes a receipt and gross gas exactly fills the budget. One payer closes with 511999 zhu, one block fails for a single zhu and the last payer closes with zero. Separating those outcomes requires the old record, the key chosen on retry and the amount actually received before fee collection.

The [136 intervals](../hvm/redemption.tsv) cover every integer n from 0 through 6100 for each of seven profiles and three gas bytes. The 82 primary cases are points in those intervals. All predictions are ASSUMED, MODEL under current local mainnet declarations. No deployed instance, historical parent or execution is asserted.

## RDM-R01 · Redeem the asset and replace the old record

Fix chain 0 and candidate height 900000. P is the only signer and main. M is a separate ordinary miner starting empty. V is an immutable version 1 contract with 10000 zhu and five atoms of serial 1025. P has zero atoms and **exactly 500B zhu** where B is the decoded budget. Compare independent parents when m changes. Use one fully checked type 3 transaction after the valid reward, fresh identity, ordinary fee 10000 zhu (1 at unit 244), zero marks, no other work and valid timestamps, signatures, issuance and account versions. The floor price binds even at the smallest billing size here. The precharge takes P to zero.

| m | B | P opening zhu |
|---:|---:|---:|
| 57 | 6527 | 3263500 |
| 58 | 6984 | 3492000 |
| 99 | 111911 | 55955500 |

An independent funded signer previously sent V its HAC via kind 1 and the five atoms via kind 17. Place the latter at height 900000−age with 02 absent and 01 never previously written. Both setup transactions have m=99, sufficient funds and ordinary fees. Include their confirmed costs in the parent. The separate cold HAC receipt costs 81C+34R and the asset receipt costs 148C+34R+1045S+234J. No intervening touch. OLD is the literal record (900000−age,2100,0,U8(3)) at 01. NEW is (900000,2100,0,U8(2)). The tuple gives charge height, live credit, recovery credit and value. Physical keys are cd || 00 || V || key with V in 21 bytes and key a single byte.

    F(n), S11[T, H(q)]
    F(n)    kind 44 Main, BURN(n) END
    T       kind 18, V to P, five atoms of serial 1025
    H(q)    kind 13, V to P, q zhu

These are direct AST children after an independent top-level Main. S11 is AstSelect(1,1). Both sources are inline, P implicit. The active Permit receives (Address(P),U64(1025),U64(5)) or (Address(P),Bytes(amount)). Amount bytes are f002270f for 9999 and f40101 for 10000. The contract gives authority via the relevant hook. P's signature covers the tree. No lock, receiver hook, extra caller, library, log, intent handle or status access occurs in the candidate.

| Profile | age | T return | H key k | D key d | q in zhu |
|---|---:|---|---|---|---:|
| TOKEN | 99 | false | 01 | 01 | 9999 |
| LAPSE | 100 | false | 01 | 01 | 9999 |
| CASH | 99 | true | 01 | 01 | 9999 |
| COPY | 99 | true | 02 | 02 | 9999 |
| TOPUP | 99 | true | 02 | 02 | 10000 |
| CLASH | 99 | true | 02 | 01 | 9999 |
| REUSE | 100 | true | 02 | 01 | 9999 |

Use raw bytecode with codeconf zero. F is fd followed by n as two big-endian bytes then ef. Use precisely the following five local reserved bodies in selector order. Pi means P1 or P2 for U8 key i. The corresponding opcode byte is 25 or 26. For T use v=PFALSE (2b) or PTRUE (2a). NTCTL defer is 0901. The bodies deliberately ignore incoming arguments. They model only the stated transfers and would require additional authorization checks in a deployed vault.

    50  Deferred D     Pd P2 P1 SNEW END
    55  PermitHAC      Pk SDEL PNIL NTCTL(defer) POP PFALSE RET
    58  PermitAsset    P1 SDEL PNIL NTCTL(defer) POP v RET
    65  PayableHAC     END
    68  PayableAsset   P1 P3 P1 SNEW END

Assume an admitted revision zero with matching edition and no other functions, parents, libraries or extensions. ContractSto contributes 10 bytes of metadata, 7 bytes of list counts and 8 trailing bytes. Each reserved record adds 4 header bytes, 1 configuration byte and 2 length bytes before its code. Total size is 25+5×7+(5+8+8+1+5)=87. One cold load costs 32+⌈87/64⌉=34R. Bind the encoded deployment, funding and validity of all hooks separately before promoting this model.

Each U8 value costs 21 live credits per block. SDEL on 01 at age 99 finds 21 live credits, so returns 1024+⌊21/100⌋=1024. At age 100 it still removes physical bytes but returns zero. A miss on 02 also returns zero. With T accepted its 234J surcharge must settle before selection closes at bitmap 01. Only T's registration drains. D creates a new one-period record at 01 for 1024+21=1045S. The deletion rebate affects only final pricing.

## RDM-R02 · A second hook uses the same registration key

The transfer moves both legs before calling Permit. T performs its deletion and registers a Deferred with explicit Nil scope before returning true in the five cash profiles. Once the entry base settles, this Bool is a catchable Revert. Restore all five atoms, OLD with its exact charge height, zero accumulated rebate, and an empty registry including its uniqueness set. The edition stays warm. No 234J is charged. H now pays P before its own Permit. It can register the same (V, explicit empty) pair. H returns false, giving bitmap 02. Only the new registration runs after selection. D receives Nil. In the cases D(01) and D(02) identify the literal key in its code.

- CASH deletes the restored live 01 a second time. Exactly one rebate survives to settlement. D creates NEW there.
- COPY and TOPUP delete absent 02. D writes NEW at 02 while 01 keeps its original bytes. In RDM-037 and RDM-055 both cash payouts are 9999 and both use 6526 gross units. Changing the key pair costs P 512000 zhu in lost refund.
- CLASH and REUSE also miss 02. D instead tries 01. Whether this succeeds turns on the **restored** record's age. An unconditional removal of 01 during rollback would allow a spurious cash payout in CLASH.

## RDM-R03 · Resource limits before cleanup

Use paid compute C, resource R=n+R0 and storage S plus transaction-only J. Gross U=C+R+S+J. Check component limits (18009,6100,111911) before charging each complete VM increment against B−U. Failed charges add nothing. Attempt the separate entry base even on body failure. F always pays 1C+nR, 1C, then 48C. Each AST edge costs 40J before its mark. A successful Permit costs 1+28+1+16+1+1+1+80=129C plus 8R for defer and any first load. A refusal costs the same through its return. Nil adds no byte charge. T's size is 2+21+2+1=26, hence its success charge of 9×26. H has none.

| Through this charge | Gross including n | Cumulative R |
|---|---:|---:|
| T edge and cold load | n+124 | n+34 |
| T SDEL and PNIL | n+154 | n+34 |
| T NTCTL | n+178 | n+42 |
| T base after POP, v and RET | n+261 | n+42 |
| T succeeds, extra9 paid | n+495 | n+42 |
| T reverts, H edge, SDEL and PNIL | n+331 | n+42 |
| H NTCTL | n+355 | n+50 |
| H base after POP, PFALSE and RET | n+438 | n+50 |

Read the last two lines as continuing from the T base on refusal. R first fails at T.load for n≥6067, at T.NTCTL for 6059…6066 and at H.NTCTL for cash retries with 6051…6058. Each such base fits even at m=57. Inspect the transient registration on a failed NTCTL debit. No drain follows. At m=57 the successful asset route also requires n≤6032 to pay extra9. RDM-014 leaves 233 against 234. A charge fault cannot select H.

## RDM-R04 · A written receipt can fail at four different charges

At selection exit the paid (C,R0,S)+J is (179,42,0)+274 for T or (308,50,0)+80 for H. Set x=B−n−p with p=495 for T or 438 for H. This is the gross room at D entry. For a free or exhausted target the following partition accounts for every D charge. Use only the part reachable after RDM-R03.

| x | First failure | D paid C | D paid S | Evidence |
|---:|---|---:|---:|---|
| 0, 1, 2 | key, value, period push respectively | x | 0 | No SNEW |
| 3…82 | SNEW | 3 | 0 | NEW staged, base also fails |
| 83…1111 | SNEW | 83 | 0 | NEW staged, base fits |
| 1112 | END | 67 | 1045 | SNEW paid, base fails |
| 1113…1192 | base | 68 | 1045 | END paid |
| ≥1193 | none | 148 | 1045 | Ready for refund |

SNEW performs its handler before the combined 64C+1045S debit. A missing debit discards both components. RDM-008 and RDM-009 differ only in whether 80C of unwind still fits. At n=4920 in RDM-006 the full write is paid but END cannot settle. None of these local writes publishes after a fault.

## RDM-R05 · Which error wins at an occupied key?

CLASH has x=B−n−438. Every reached D can push three operands. SNEW fetches 01, provisionally writes back the settled (900000,21,0,U8(3)) and reports StorageKeyExists 560. It requests 64C and **zero S**. No END runs. With x≥147 both step and base settle. With 67≤x≤146 the step settles and the later base fault leaves 560 primary. With x<67 the unpaid step supersedes 560 with 401 and the base also fails.

At m=57 those ranges end at n=5942, 6022 and 6050 respectively. The next n loses H registration before D. At n=6023 compare RDM-071 and RDM-080. Both have paid (311,6073,0)+80 with the same primary 401. One handler found an occupied key. One cleared the exhausted record and provisionally wrote NEW. The failed debit was 64 in one and 1109 in the other. Only a trace before step settlement separates them.

## RDM-R06 · Solvency and the cost of counting a restored rebate

A fully funded noncolliding asset path has U=n+1688 and a cash path U=n+1631. Let b be the selected rebate and y the HAC inflow to P, zero or q. Net N=max(0,U−b). Refund 500(B−N) zhu before collecting the fee. Thus P needs N≤B−⌈(10000−y)/500⌉. Retain the independent gross and R checks. Each successful range begins at zero.

| Profile | Max n at 57 | Max n at 58 | Max n at 99 |
|---|---:|---:|---:|
| TOKEN | 4839 | 5296 | 6058 |
| LAPSE | 4819 | 5276 | 6058 |
| CASH, TOPUP | 4896 | 5353 | 6050 |
| COPY, REUSE | 4895 | 5352 | 6050 |
| CLASH | none | none | none |

At m=57 and n=4896, COPY has U=N=B. P receives 9999 and the fee fails. TOPUP changes only the payout to 10000 and closes at zero. CASH pays 9999 and retains 1024, closing at 9999+512000−10000=511999. If the first rebate leaked through restoration, COPY would also close at 511999 and publish an otherwise invalid payment. The incorrect extra refund at settlement is 500×min(N, first lost rebate). For CASH it is 303500 at n=0 and reaches 512000 at n=417. Compare RDM-033…036. Among actual fee failures only COPY at the two smaller budgets would change verdict under that error. REUSE has no first rebate and LAPSE has no retry.

On acceptance apply [BASE](../ACCEPTANCE.md) once. V loses only the selected leg. P keeps the five atoms or the HAC payment and closes with y+500(B−N)−10000 zhu. Add 50000N u238 gas burn and the same protocol loss, fee paid and received 1000000 u238 each, zero fee burn. M gains 800010000 zhu. Publish the ID at 900000, the new record and only the indicated changes. On rejection keep head 899999, opening balances and original keys, no ID, fee, gas burn, reward, receipt or rebate. A fee failure also loses the provisional refund. Unmentioned business keys are unchanged.

## Reading the evidence

The interval bounds are inclusive. C, R0, S and J include paid unwind. The columns `b_T` and `b_H` are local SDEL postings. `cash_retry` records entry to the second child. `bitmap` and `b_selected` describe selection exit even on a later fault. `rebate` is published only. `D_write` gives SET for a paid write, STAGED for a handler write without debit, EXISTS for the collision and a dash if unreached. `last_base` shows the last entry and the compute paid for its base. A dash elsewhere means absent or inapplicable. On acceptance `result` names the surviving payment and, for cash, its receipt key. On rejection use `limit` and `stop` together with `result` and `last_base`.

The lo and hi suffixes pair values with the input endpoints in that order. N, pre_fee and leak apply only when the refund stage runs. Use RDM-R06 for interiors, including the cap on the hypothetical excess refund. All money columns use zhu. P_zhu, P_atoms, slot01 and slot02 are published or restored positions. Inspect raw records before probing. At 900001 NEW projects 99 live blocks. A surviving OLD projects Nil despite its physical presence. A rejected case permits an independent sibling at 900000. Keep transient events and selection bytes separate from any enabled receipts.

| m | Intervals | ACCEPT | TX | R | FEE | LOGIC |
|---:|---:|---:|---:|---:|---:|---:|
| 57 | 63 | 29246 | 7082 | 334 | 22 | 6023 |
| 58 | 47 | 31988 | 4312 | 334 | 22 | 6051 |
| 99 | 26 | 36322 | 0 | 334 | 0 | 6051 |
| Total | 136 | 97556 | 11394 | 1002 | 44 | 18125 |

These counts weight each interval by hi−lo+1, for 128121 independent candidates. C and S cannot bind in this domain. R accounts for 2×42+5×50 refusals per m. CLASH contributes 6051 potential collisions per m, of which 28 at m=57 lose even the 64C step. The 82 point cases add no new candidates.

## Design review

A payout quote needs two checks after a refused transfer. The first concerns the resources still available for the new registration, write and unwind. The second concerns who can pay the fee once the refund actually arrives. An apparently ample refund can be entirely attributable to a deletion that selection has already restored. For audit, record the owner, key, physical age, each local rebate, restore boundary and final selection together. An occupied-key failure can prove the old record came back even when the discarded deletion has no visible balance effect. A receipt created at another key leaves the original record independently observable. These deliberately minimal hooks give no general assurance against unrelated callers or repeated claims.

## Local declarations

- Meter and accounting follow [GAS](GAS.md), [CAP](CAP.md), `mainnet/{params,exec-params}/src/lib.rs`, `protocol/protocol/src/{params/mod,exec/gas,exec/standard,actions/transfer/asset,actions/transfer/hac,actions/transfer/execute}.rs` and `protocol/base/src/{action_runtime,execution/tx_view/gas}.rs`.
- ABI, bytes and lifecycle follow [HOOK](HOOK.md), [CBK](CBK.md), `hvm/wire/src/rt/{contract/record,code,bytecode/mod,native,gas,error}.rs`, `hvm/exec/src/builtin/control.rs`, `hvm/src/{contract/loader,machine/transaction,machine/hooks/mod,machine/runtime/deferred,machine/entry/reserved_call,machine/entry/scope,machine/entry/invoke,machine/entry/returns,native/control/defer}.rs`.
- Rent and error ordering follow [STORE](STORE.md), [RBT](RBT.md), `hvm/src/{state/keys,state/storage/mod,state/storage/read,state/storage/write,state/storage/rent,backend,backend/driver,backend/services/storage,backend/services/native_calls,gas/schedule,gas/settlement}.rs`.
