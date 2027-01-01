# LMR · What does it cost to retry a script payment?

One proof covers two spends. The first payment always loses its selection if execution gets that far. Can the second pay the same receiver, settle its callback or still give way to a plain payment? [81 cases](LMR.tsv) sample [541 inclusive intervals](../hvm/lock-meter.tsv) covering 146424 inputs. These are ASSUMED MODEL predictions. A useful distinction appears at m=57, n=5790. Adding a single byte to a callback that never runs can leave exactly 39 units for a 40 unit alternative.

## Common transaction

Use independent parents on chain 0 at H−1 with H=900000, full mainnet checks, an ordinary reward to M, then one fresh type 3 transaction. P is the sole main signer with 100 HAC. F and M are other ordinary addresses with zero HAC. X is a version 5 script funded with 9 HAC. A is a previously deployed version 1 contract with zero HAC and an empty status map. All addresses are distinct. Use valid times, signatures and commitments, one inline main address, no additional signers and fee 10000 zhu. For each of the eight profiles take m=57, 58 and 99 as the raw gas byte and all integers 0≤n≤6100. Hold other inputs fixed except the resulting identity and signature.

    0   Main(n)       kind 44, BURN(n) END
    1   W             kind 46 for X, witness aa, empty libraries and path
    2   S11[S22[T1,Hg],T2,F]

Sij means kind 25 requiring i successes and stopping at j. T1 and T2 are direct kind 14 actions X→A for 1 and 2 HAC respectively, both addresses inline, with amount bytes `f80101` and `f80102`. Hg is kind 0x0412 with start H+1 and end 0. F as an action means direct kind 1 P→F one zhu, inline, amount `f00101`. All marks and code configurations are zero. X authorizes by its lock. Only P signs. W costs no entry or edge, and none of these actions has extra9. There is no host ACTION wrapper.

### Exact programs

K and Y designate the lock and A.PayableHAC. Indices 1 and 2 refer to the transfer. D is A.Deferred. Substitute x and y as single bytes, d as the byte length of label L, and z as a Bool push. Hexadecimal program bytes follow each instruction sequence. Only Main begins with an empty operand stack.

| Body | Raw instructions | Bytes |
|---|---|---|
| Main | BURN(n) END | `fd [n big-endian u16] ef` |
| Stamp | P1 P2 MONCE | `25 26 74` |
| K | optional Stamp, P3 ITEMGET PBUF(f801x) EQ RET | `[stamp] 27 62 22 03 f8 01 [x] a2 ee` |
| Y | PNIL NTCTL(defer) POP P1 ITEMGET PBUF(f801y) EQ RET | `28 09 01 42 25 62 22 03 f8 01 [y] a2 ee` |
| D | P1 PBUF(L) SPUT z RET | `25 22 [d] [L] 96 [z] ee` |

L is Bytes `504149443032` (PAID02) for d=6 or `50414944303032` (PAID002) for d=7. Use PFALSE `2b` or PTRUE `2a`. Both K and Y return the Bool from exact byte equality. The first operand of K is the tuple (Bytes aa, U16 14, Address A, Bytes amount, Nil). Y receives (Address X, Bytes amount). ITEMGET uses zero-based indices 3 and 1. The programs only inspect amount. They model refusal by amount and leave the other fields for external observation. They do not authenticate a spender or constrain the destination and are unsuitable for protecting funds. D starts with Nil, leaves it below the work operands and stores the label under key byte 01 at A.

| Profile | Stamp | x | y | d | z | Fully funded outcome |
|---|---|---:|---:|---:|---|---|
| LOCK | yes | 1 | 3 | 6 | false | K1 refuses. T2 delivers |
| PAY | yes | 3 | 1 | 6 | false | Y1 refuses. T2 delivers |
| GROUP | yes | 3 | 3 | 6 | false | Hg undoes T1. T2 delivers |
| BARE | no | 3 | 3 | 6 | false | Same without either stamp |
| LATE | yes | 3 | 3 | 6 | true | D rejects the block |
| WIDE | yes | 3 | 3 | 7 | false | T2 delivers with the longer label |
| RESCUE | yes | 3 | 2 | 6 | false | Y2 refuses. F receives one zhu |
| UNUSED | yes | 3 | 2 | 7 | false | Same fallback with a larger uncalled D |

## LMR-R01 · Three ways to lose the first payment

Pay 40 transaction units J before each child mark. Book both HAC legs before K. A settled false from K proceeds to Y. A settled true in either synchronous entry reverts that transfer and skips any remaining hook. In LOCK the first cold load is therefore in Y2. In PAY it is in Y1 even though Y1 refuses. In GROUP the payment and receiver registration merge into S22. Hg then misses at H and S22 falls short. The selection still tries Hg after either earlier refusal because it has yet to reach two successes. Thus every completed route pays edges for the group, T1, Hg and T2.

The first rollback removes the stamp, tentative transfer, conditional transfer receipt and any registration including its uniqueness key. The group loses even a merged T1. W, paid work and the cached edition remain. T2 starts with X=9 and A=0 and uses the same W. Compare LMR-001–003. PAY and GROUP have identical meter boundaries but different surviving state at entry to Hg. In PAY Hg sees 9 and 0. In GROUP it sees 8 and 1. K1 refusal saves a whole receiver body and base, 104C+12R. It postpones the cold charge.

## LMR-R02 · A write, a return and a decision

Each Y registers (A, explicit empty) once before comparing the amount. The Y1 registration disappears before Y2 registers the same key. Only the registration from a selected T2 can reach the reverse drain. Each entry starts from depth zero. D runs after selection closes and cannot reopen it. True there is a Fault. In LMR-015 the write, the Bool push, RET and the 80 base all settle. Nothing publishes. In LMR-016 the base fails first and true is never classified.

An instruction handler can provisionally insert a stamp, register a callback or write status before its charge is tested. Failure adds none of that increment, even when only one component is short. Still attempt the entry base once. An existing step Fault keeps priority over a secondary base Fault. A failed base after a successful body prevents status classification. In GROUP at m=57 the paid prefix before D.SPUT is (428,n+112,0,160). SPUT needs 128C+224S. It fits through n=5475. On failure the separate 80C fits through n=5747. Hence LOCKG-0133 and LOCKG-0134 have the same unpaid write and differ by 80 paid compute. Neither has paid storage.

## LMR-R03 · A refusal can exhaust its own alternative

If Y2 returns true and settles, restore T2 and try the fifth edge. Never invoke D in this path. Both registrations and both transfer events have been lost. F needs no VM charge. With RESCUE, metering through Y2 is n+697. At m=57, n=5790 leaves 40. At 5791 the receiver still refuses but F cannot start. At 5831 Y2 cannot settle its base, so no alternative is attempted. These are three distinct outcomes even with X and A back at parent balances after publication or discard. Compare LMR-030–033. A full R bucket alone allows the fallback at m=58 or 99, n=5989.

## LMR-R04 · A new stamp on a warm retry

MONCE uses key U8(1) and value U8(2) in X's memory. The saved argument tuple stays below both pushes. Both insertions see absence. A duplicate would fault before the new-key charge. BARE removes both stamps without changing either tuple extraction. The two profiles differ by 28C+44R on completion. At m=99 this moves the last accepted n by 44. At m=57 it moves by 72. In GROUP at n=6028 the first receiver finishes with R=6100. The K2 pushes still fit and MONCE reaches a fresh slot. At 6029, Y1.EQ fails before the retry. This comparison requires recording the order of the surviving cache and the lost stamps independently.

## LMR-R05 · Deriving every interval

Let the paid vector be (C,R,S,J) for compute, resource, storage and transaction-only gas. Write R=n+R0 and U=n+C+R0+S+J. Use B=6527, 6984 and 111911 for m=57, 58 and 99 respectively. Caps are 18009C, 6100R and 111911S. All pushes, POP, ITEMGET, RET and END used here have unit base compute. BURN costs 1C+nR, so after Main including its 48 base the vector is (50,n,0,0). Only the four or five attempted edges contribute to J.

| Charge per operation | C | R | S |
|---|---:|---:|---:|
| MONCE after two pushes | 12 | 1+1+20 | 0 |
| ITEMGET of amount in K or Y | 1 | ceil(tuple length / 4)+ceil(3 / 40) = 3 or 2 | 0 |
| PBUF of amount or label | 1 | ceil(bytes / 32) = 1 | 0 |
| EQ of two three-byte strings | 2 | ceil(6 / 24) = 1 | 0 |
| NTCTL defer returning Nil | 16 | 8 | 0 |
| SPUT | 128 | 0 | 32(1+d) |
| Entry base K, Y or D after the body | 64, 80 or 80 | 0 | 0 |

Charge the cold load separately at entry to the first Y, before PNIL. This gives K=(84,27) with Stamp or (70,5) bare. Y=(104,12) excluding load. D=(212,1,32(1+d)). Count two K, one Y in LOCK and two elsewhere, then one D except on fallback. The following limits are for **completing the charges**, including the late fault where specified.

| Profile | C | R0 | S | J | U−n | Last n at 57 | At 58 | At 99 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| LOCK | 534 | 100 | 224 | 160 | 1018 | 5509 | 5966 | 6000 |
| PAY, GROUP, LATE | 638 | 112 | 224 | 160 | 1134 | 5393 | 5850 | 5988 |
| BARE | 610 | 68 | 224 | 160 | 1062 | 5465 | 5922 | 6032 |
| WIDE | 638 | 113 | 256 | 160 | 1167 | 5360 | 5817 | 5987 |
| RESCUE | 426 | 111 | 0 | 200 | 737 | 5790 | 5989 | 5989 |
| UNUSED | 426 | 112 | 0 | 200 | 738 | 5789 | 5988 | 5988 |

For a second calculation, list the increments in program order including each individual push, edge and base. For a prefix through item i write rᵢ for cumulative R0 and uᵢ for cumulative U−n, assuming all its charges settle. Start with h₀=6100 after Main.

    hᵢ = min(hᵢ₋₁, 6100−rᵢ, B−uᵢ)
    first failure at i exactly when hᵢ < n ≤ hᵢ₋₁

On that band record the preceding vector, omitting item i. Check C, R, S before transaction room. C and S cannot bind here. Split at 6100−rᵢ and B−uᵢ to retain simultaneous shortages. For a body or cold load failure split also at B−uᵢ₋₁−base. Add the base to C only on the affordable side. An unpaid edge or base has no further settlement. The residual interval 0 through the final hᵢ has a funded outcome. Independent totals follow by summing inclusive lengths, with only the LATE funded interval counted as LOGIC.

| m | Intervals | Accept | R first | TX first | LOGIC |
|---|---:|---:|---:|---:|---:|
| 57 | 232 | 38706 | 750 | 3958 | 5394 |
| 58 | 165 | 41389 | 840 | 728 | 5851 |
| 99 | 144 | 41979 | 840 | 0 | 5989 |

For example, just before GROUP K2.MONCE the paid vector is (240,n+72,0,160). Its 12C+22R fits R through 6006 and the m=57 budget through 6021. Y1 had to fit first, bounding this path at 6028. At 6022–6028 both would fail. R wins. The remaining 27–33 cannot pay the 64 base. At m=58 the same R failure permits that base. In LOCK the Y2 cold load instead follows (218,n+54,0,160). At m=57 and n=6015 the 33R cannot fit, but 80C exactly fits. At 6016 the same step fails and its base also fails. Compare LMR-062–069.

## LMR-R06 · Pricing even an unused callback

Use only two local abstract records at A, selectors 50 and 65 in that order. Assume a matching revision-zero edition and hash. The zero header has 10 bytes. Empty inheritance and library counts, the abstract count, both empty two-byte list counts and the eight-byte extension add 15. Each record adds 7 bytes for selector, marks, function configuration, code configuration and length. Y has 13 bytes, D has 6+d. Thus raw size is 25+14+13+6+d = 64 or 65. The first load costs 32+ceil(size / 64) = 33 or 34R. A matching hit costs zero, including at D. A failed load installs nothing.

An extra byte in D costs one R before Y1 can run, plus 32S only if the write is reached and paid. Compare WIDE and GROUP at m=57, n=5747. Both lose the write. Only GROUP pays its base. Compare UNUSED and RESCUE at n=5790. Neither executes D. Only RESCUE funds the fifth edge. At m=99, n=5989 the same byte moves the first failure to Y2.EQ in UNUSED, before F eligibility is known.

## Reading the evidence and balances

- `limit` gives the first decisive constraint. `stop` names the unpaid instruction, load, base or edge, or D.status after a paid true return. `request` lists the unpaid C/R/S/J increment. `unwind` is the extra C paid after it, zero for a failed attempt and a dash if none applies. It is already included in C. `tx_short` indicates whether the same increment would exceed B. Failure tokens encode limit and step, with U64 or U80 for a paid unwind and BOTH for simultaneous shortages. A dash elsewhere marks absence.
- `K` and `Y` pair transfer numbers with classified true or false only. `drop` names where T1 was undone. `stamp` and `register` concatenate numbers of handlers that performed the provisional mutation, including an unpaid last step. `cache` lists resolutions in order. The first is cold, ! means unpaid, later names are hits. `queue` gives the origin of the sole callback at drain or empty after F. `Dwrite` describes the local SPUT charge.
- `book` records the provisional ledger at the decisive charge or completed path before any block discard. 1 means X=8, A=1 HAC. 2 means X=7, A=2. open means 9 and 0 before an unpaid F edge. F means 9 and 0 with one zhu paid to F. The first two digits never describe cumulative deliveries. Record each prior booking and restore as well.
- PAY6 and PAY7 publish only T2, outer bitmap 02 and the indicated label. F1 publishes only the one zhu fallback, bitmap 04 and no label. No inner selection succeeds. Temporary keys, callbacks, editions in memory and proofs expire. Compare events only where collected. For each REJECT retain head H−1, all opening balances and absent status, with no new identity, event, fee, burn or reward. The next column compares an independent candidate at H using the indicated bindings.
- On acceptance apply [BASE](../ACCEPTANCE.md) once. Keep the identity at H. The fee is 1000000 u238. Even the signer alone exceeds 20 bytes so the price floor of 500 zhu per gas applies. Reserve 500B zhu before Main, burn 500U and refund 500(B−U) before the fee. Rebate is always zero. P ends with 10000000000−500U−10000−[F1] zhu. M receives 800010000 zhu including the 8 HAC reward. Add 1000000 u238 each to fee paid and credited, no legacy burn and 50000U u238 to gas burn and protocol loss. The largest reservation is 55955500 zhu. Neither liquidity nor fee settlement binds.

## Reach and design review

Bind X to its exact lock before funding it. A change to x or Stamp changes the proof and address. Bind the receiver image and its parent separately when changing y, d or z. The two selection layers, single witness, one edition, one active registration and at most three operands are within the stated limits. The model assumes valid deployment and funding histories, serialized actions and independent access to internal charge evidence. It makes no claim of a live parent, execution result or a safe spending policy.

An application promising a fallback must fund the path through a **settled** refusal and the edge that follows it. A lock decision can save a receiver call, while a callback veto comes after selection closes. Moving a check between these sites changes authority as well as cost. Preserve the first unpaid charge and the separate base outcome in estimates. A single final balance cannot distinguish the two restoration points in PAY and GROUP, or the two failures around the edge in RESCUE.

Compare [LCK](LCK.md), [CBK](CBK.md), [CAP](CAP.md), [DRN](DRN.md) and [GAS](GAS.md). Local anchors include `protocol/base/src/{action_runtime,execution/tx_view/gas,types/transaction/signing}.rs`, `protocol/protocol/src/{actions/guard/execute,actions/transfer/execute,exec/gas,params/mod}.rs`, `mainnet/{params,exec-params}/src/lib.rs`, `hvm/wire/src/rt/{contract/record,bytecode/mod,gas,native}.rs`, `hvm/exec/src/{prices,comparison,builtin/container/read,builtin/logic,builtin/values}.rs` and `hvm/src/{action/p2sh,machine/hooks/p2sh,machine/transaction,machine/instance,machine/entry/scope,machine/entry/invoke,machine/runtime/deferred,contract/loader,backend/services/volatile,backend/services/status,native/control/defer,gas/schedule,gas/settlement}.rs`.
