# TIL · Which ticket price survives the audit?

In [TIL-002 through 007](TIL.tsv), a sponsor's available cash crosses three limits in the same signed offer. The buyer first pays 3 HAC, then loses the entire purchase, then pays the promised 2 HAC, then pays 3 again. The seller can read a price limit in a message **after** the payment in the transaction. Moving the very same limit into a nested group **before** the payment can make it invisible.

The [38 intervals](../hvm/message-reads.tsv) cover every integer balance from 0 through 10000000000 zhu in each of 12 profiles. The [74 primary cases](TIL.tsv) take both ends, once for a singleton. All are ASSUMED MODEL predictions derived from the agreement and local declarations. No deployment, test or node observation supplied a result.

## Agreement and parent

Buyer I has a written offer for one ticket from vendor V at exactly **2 HAC**. The price promise requires that precise delivery from I to V, a matching amount receipt and a completed audit stamp. Assess the retained payment from the transfers themselves. A retail payment of 3 HAC is authorized in the signed tree but misses the promise by one HAC. A rejected block leaves the order unfilled. The ticket is a business description of the stamped purchase. It creates no separately transferable on-chain asset.

V's discount program serves sponsors with enough liquid funds to qualify and less than the retail cutoff. The auditor can impose a stricter floor. This eligibility policy and the buyer's fixed price promise are independent. Even a correctly enforced cutoff can cost I an extra HAC.

Use strict chain 0 checks, an independent parent at 899999, candidate H=900000, one ordinary reward to M and one fresh type 3 transaction. The same derivation applies at H+1 from a parent with the same positions. I, sponsor P, miner M and probe recipient O are distinct ordinary signing addresses. V is a separate, previously deployed version 1 contract. I starts with 5 HAC, V, M and O with zero. V has empty status, revision zero, two local abstract entries and no parents, libraries, user functions, calc functions or other application state. Bind the matching edition separately per program. Supply valid ancestors, block context, fresh times, signatures and ample space.

P is the sole inline main address. Supply exactly two signatures. P signs the fee-inclusive hash and I signs the transaction ID, covering both possible debits. Re-sign every changed body. No explicit signer declaration, host ACTION, additional transfer, rebate, action surcharge, protocol charge beyond ordinary gas, or height or miner query participates. Use zero marks and fee 10000 zhu (`f40101`). Fix each program's P literal to that same sponsor.

| Raw gas byte m | Budget B | Precharge in zhu |
|---:|---:|---:|
| 57 | 6527 | 3263500 |
| 58 | 6984 | 3492000 |
| 99 | 111911 | 55955500 |

Open P at **x = y + 500B** zhu. Every balance query sees y. Gas work consumes units while the reserve stays out of P's balance until refund. The buyer funds both ticket alternatives. P has business delta and peak zero. Primary rows use m=57 and H. The intervals also apply at either other budget with the same y and adjusted x.

## Wire and program bindings

T2 and T3 are direct kind 14 actions, encoded `00 0e [I] [V] f8 01 02` and `00 0e [I] [V] f8 01 03`. Brackets around an address stand for its raw 21 bytes. Sij is kind 25 AstSelect with minimum i and maximum j. Encode `00 19`, one byte each for i, j and child count, then children in order. K is `S11[T2,T3]`. N is `S11[S33[U,Q,T2],T3]`. The upper-case symbols in the next table denote Message actions, each `04 01 08` followed by the specified eight bytes. The length byte is outside the returned payload.

| Letter | Big-endian bytes | zhu |
|---|---|---:|
| Z | `0000000000000000` | 0 |
| A | `0000000000000001` | 1 |
| L | `00000000000f4240` | 1000000 |
| Q | `00000000005b8d80` | 6000000 |
| T | `00000000005b8d81` | 6000001 |
| U | `000000012a05f200` | 5000000000 |

For each hook concatenate its prefix, the indicated sequence of checks from left to right, then the common tail. Use raw bytecode with zero configuration. The first offset in each column fills the prefix's b byte. Each remaining offset fills the next check's d byte. Offsets are hex, measured from the end of their BRS. A match against retail skips directly to false. A failed condition jumps over all remaining checks and the two-byte false return to true. Each balance fragment P below is the same 26 bytes.

| Fragment | Instructions | Raw hex | Bytes |
|---|---|---|---:|
| Y prefix | P1 ITEMGET DUP P1 SWAP SPUT PNIL NTCTL(defer) POP PBUF(f80103) EQ BRS | `25 62 40 25 46 96 28 09 01 42 22 03 f8 01 03 a2 e4 [b]` | 18 |
| D prefix | P2 P1 SPUT P1 SGET PBUF(f80103) EQ BRS | `26 25 96 25 97 22 03 f8 01 03 a2 e4 [b]` | 13 |
| Balance P | PBUF(P∥01) ACTVIEW(03) | `22 16 [P] 01 06 03` | 26 |
| 0 | Balance P, P0 ACTVIEW(21) CU64 LT BRS | Balance P, `24 06 21 33 a4 e4 [d]` | 33 |
| 1 | Balance P, P1 ACTVIEW(21) CU64 GE BRS | Balance P, `25 06 21 33 a7 e4 [d]` | 33 |
| 2 | Balance P, P2 ACTVIEW(21) CU64 LT BRS | Balance P, `26 06 21 33 a4 e4 [d]` | 33 |
| c | ACTENV(04) P3 NEQ BRS | `07 04 27 a3 e4 [d]` | 6 |
| L | Balance P, PBUF(L) CU64 LT BRS | Balance P, `22 08 00000000000f4240 33 a4 e4 [d]` | 40 |
| U | Balance P, PBUF(U) CU64 GE BRS | Balance P, `22 08 000000012a05f200 33 a7 e4 [d]` | 40 |
| s | Balance P, PNIL ACTVIEW(22) CU64 LT BRS | Balance P, `28 06 22 33 a4 e4 [d]` | 33 |
| Tail | PFALSE RET PTRUE RET | `2b ee 2a ee` | 4 |

Y means PayableHAC, selector 65 decimal. It receives one tuple (Address I, Bytes amount). D means Deferred, selector 50 decimal. Its initial Nil stays below the operands. For example, AFTER has Y of length 18+66+4=88 and D of length 13+33+4=50. The Y lower test jumps 35 bytes on failure, clearing the entire ceiling test plus the false return.

| Profile | Top level in order | Y checks | Y offsets | D checks | D offsets | Edition bytes |
|---|---|---|---|---|---|---:|
| AFTER | L K U Q | 01 | 42 23 02 | 2 | 21 02 | 177 |
| COUNT | L N | 0c1 | 48 29 23 02 | 2 | 21 02 | 183 |
| DOUBLE | Q K Q | LU | 50 2a 02 | s | 21 02 | 191 |
| EARLY | L K U Q | 012 | 63 44 23 02 | 2 | 21 02 | 210 |
| HOLE | L K U | 01 | 42 23 02 | 2 | 21 02 | 177 |
| INSERT | L K U L Q | 01 | 42 23 02 | 2 | 21 02 | 177 |
| LATE | L K U Q | 0 | 21 02 | 12 | 42 23 02 | 177 |
| NEST | L N | 01 | 42 23 02 | 2 | 21 02 | 177 |
| POINT | L K T Q | 01 | 42 23 02 | 2 | 21 02 | 177 |
| SINGLE | K Q | LU | 50 2a 02 | s | 21 02 | 191 |
| SWAP | L K Q U | 01 | 42 23 02 | 2 | 21 02 | 177 |
| ZERO | K Z A Z | 01 | 42 23 02 | 2 | 21 02 | 177 |

## TIL-R01 · Two prices and one surviving registration

Book I3 V2 before Y2. The prefix extracts the three amount bytes, stores a copy as r under status key 01, registers defer(Nil) under V and the explicit empty slot, then compares the retained copy to retail. On a discount attempt each numbered check calls BalanceFungible (0603) for live U64 y with Fold64 serial 1, then TxMessage (0621) for the indexed Bytes from the **original top-level message list**. CU64 gives the unsigned big-endian limit. A floor fails on y below it. A ceiling fails on y equal to or above it. Stop at the first failed comparison.

True from Y2 restores the transfer, r, the pending callback and its uniqueness entry. Retain the consumed work and V's warm edition. T3 can now book I2 V3, write r3 and register the same key again. Its retail match returns false immediately. On a successful selection finish all trailing actions, then D stamps key 02 with U8(1) and reads r. Seeing r3 bypasses every D check. Seeing r2 starts the audit. A true D status faults after RET and base settlement. Selection is closed. Neither T3 nor a second D can run.

| AFTER balance | First determining check | Published business result |
|---|---|---|
| y < L | Y2 index 0 | I2 V3, r3 and stamp, MISS |
| L ≤ y < Q | D index 2 | Parent, MISS |
| Q ≤ y < U | All pass | I3 V2, r2 and stamp, MET |
| U ≤ y | Y2 index 1 | I2 V3, r3 and stamp, MISS |

## TIL-R02 · Timing changes the buyer's bill

With EARLY the buyer pays retail for L ≤ y < Q because Y2 applies the auditor's floor itself. When the discount does win, D reads index 2 again against unchanged y. With LATE the ceiling first runs in D. From U upward the purchase fails after stamping. The floor at index 2 is then unreachable. Compare TIL-003 with 021, and 007 with 045. At Q, TIL-005 and 043 have identical cost vectors and settlement. Only a trace locating the read of index 1 separates them.

## TIL-R03 · An extra limit changes the quote

SWAP places Q at index 1 and U at index 2. Discount selection requires y < Q and the audit requires y ≥ U. The intersection is empty. INSERT puts L in slot 2 as well as slot 0. The signed Q in slot 3 never governs any comparison. At y=L, TIL-035 fulfills the price promise even though the intended audit floor would have vetoed the sale. Meeting the price alone gives no assurance that the right limits were consulted.

## TIL-R04 · Missing limits can remain unobserved

HOLE lacks index 2. Outside the discount window the retail match in D bypasses the query. Inside it, D writes the stamp, reads r2 and P, then faults on 0621 before conversion or comparison. In NEST, U and Q already ran under S33 but neither is top-level. For y ≥ L the first missing index is 1 inside Y2. The query fault escapes both selections before any audit. At y < L the lower test returns true first. S33 counts two successes, misses its minimum, and restores the group. T3 can still win the outer selection.

## TIL-R05 · Count before indexing

COUNT uses exactly NEST's action tree. At y ≥ L the TxMessageNum (0704) result U8(1) differs from U8(3). This synchronous vote allows the same group rollback and retail payment as the low-balance case. TIL-011 and 049 begin with identical transfer, receipt and registration. Only COUNT reaches the warm second hook and its eventual stamp.

## TIL-R06 · A unique message is a separate requirement

SINGLE and DOUBLE encode both Y limits as constants. D reads P before calling TxMessageSingle (0622) with a Nil request. The one Q following K in SINGLE works. The two byte-identical copies in DOUBLE still give a count of two. The call faults without a value, even for y=Q. At and above U neither program attempts 0622.

## TIL-R07 · Single admissible balances

POINT intersects y ≥ Q with y < Q+1. TIL-054, 055 and 056 progress from rejection to discount to retail on successive zhu. ZERO puts every message after K. A balance of zero, including an absent coin position after the reserve, satisfies both zero floors. One zhu already reaches the ceiling. TIL-072 has x=3263500, y=0, a refund of 2734000 and P closing at 2724000 after the fee.

## Reconstruct the meter

Use C for compute, R for resource, S for storage and J for transaction-only gas. Store D then Y. The framing adds 10 header bytes, two address counts, one abstract count, two two-byte function counts, eight extension bytes and seven bytes per abstract record. This adds 39 to the two code lengths. The first Y pays 32+ceil(edition bytes/64) R, or 36 in EARLY and 35 elsewhere. Even a lost first attempt supplies the only cold load.

| Reached fragment | C | R | S |
|---|---:|---:|---:|
| Y prefix | 156 | 15 | 128 |
| D prefix | 200 | 2 | 88 |
| Either return pair | 2 | 0 | 0 |
| Base on each entered Y or D | 80 | 0 | 0 |
| Complete numbered check | 71 | 6 | 0 |
| Complete literal check | 39 | 5 | 0 |
| Complete s | 71 | 5 | 0 |
| Complete c | 33 | 2 | 0 |
| Numbered check through failed host lookup | 66 | 5 | 0 |
| s through failed host lookup | 66 | 4 | 0 |

The Y prefix uses eight unit operations, 128 for SPUT, 16 for NTCTL and two each for EQ and BRS. Its R is 2 for ITEMGET, 1 for DUP, 2 for SWAP, 8 for registration, 1 for PBUF and 1 for comparison. D uses four unit operations, SPUT, 64 for SGET, EQ and BRS. Only PBUF and EQ add R there. Price writes at 32S per key and value byte and the three-byte read at 8S per byte. A faulting lookup still settles the instruction, request and entry base. Omit the remaining operations including RET.

Balance P alone costs **33C and 4R**. The 22-byte PBUF costs one of each, ACTVIEW costs 32C, the request costs ceil(22/12)=2R and the eight-byte result 1R. A numbered message adds 33C and 2R for its one-byte request and eight-byte reply including the push. Nil removes the request R for s. A failed lookup removes only the reply R from that pair. A literal costs 1C and 1R. CU64, LT or GE, and BRS together add 5C. Ordered comparisons carry no equality surcharge. The count path costs 28+1+2+2 C and one R each for output and NEQ.

Charge 40J per attempted child. K pays 40 for T2 and another 40 only on retry. N pays 160 through T2 including the group and both messages, then 40 if T3 runs. No other J applies. AFTER on the full discount path has C=156+200+3×71+4+160=733, R=35+15+2+18=70, S=216, J=40. The same 1059 units precede either D result. NEST on its fault pays C=156+71+66+80=373, R=35+15+6+5=61, S=128, J=160. COUNT on the count mismatch and EARLY on a failed third check both cost 1481 with different vectors.

Gross g=C+R+S+J is at most 1481. The separate maxima 971C, 86R and 344S fit 18009, 6100 and 111911. The signed size for pricing is 230 bytes before actions, including the three-byte fee and two required signatures. T2 and T3 each add 47, K totals 99 and N totals 126. Add 11 for each top-level message. Even the shortest size 340 makes 10000 divided by size less than 500 zhu, so the floor binds.

On acceptance expand [BASE](../ACCEPTANCE.md) once, including the identity at the candidate height. Refund 500(B−g) zhu, then deduct 10000. P closes at x−500g−10000 and M at 800010000 zhu including reward. Paid and credited fee each add 1000000 u238, gas burn and corresponding protocol loss each 50000g u238, legacy burn zero. On rejection all candidate effects disappear, including provisional accounting, reward, identity, stamps, transfer events and reserve. The vectors on rejected rows are local work only. P keeps x.

## Evidence and coverage

Each interval uses inclusive lo and hi. In reads, a2 and a3 are Y's tuple values, r2 and r3 are the matching D reads of Bytes f80102 and f80103. eq3 compares with retail. P=y precedes each threshold, i gives its zero-based index, k a literal and single the sole message. Values after conversion are decimal. lt, ge and ne3 give the actual comparison followed by T or F for Bool true or false. An exclamation marks a failed lookup. Read the trace alongside the top-level sequence. q2 and q3 include the queue and seen record, undo2 restores the first attempt, group includes the lost S33 scope, sel gives the local outer bitmap, and s1 records the provisional stamp. Missing selection means no completed bitmap. The trace includes attempts erased by final rejection.

In kept, I and V give whole HAC, r the receipt and s the stamp. Suffix n denotes absence. Parent means I5V0.rn.sn. The paid suffix gives the retained HAC delivery. Every row conserves five HAC between I and V. Compare other business keys byte for byte. Inspect the discarded transfer and callback epochs independently of any retained events.

As a separate next-block observation, let I alone sign a fresh type 2 kind 1 payment to O of 299990000 zhu (`f402752f`) with a 10000 zhu fee and zero gas byte. It requires exactly 3 HAC in all. A discount leaves just enough, retail fails at the transfer, and a sibling after rejection leaves 2 HAC. Read V's keys again. Exclude this independent candidate and its charges from every total.

For an independent partition, split only at reached thresholds. AFTER, EARLY, LATE and SINGLE each admit the discount for U−Q inputs, INSERT for U−L and POINT and ZERO for one apiece. Rejections come from five bands of Q−L (AFTER, LATE, SINGLE, SWAP, POINT), the additional LATE band from U through the endpoint, two bands of U−L (DOUBLE, HOLE), and NEST from L through the endpoint. All remaining inputs pay retail.

| Per budget and height | Discount MET | Retail MISS | Rejected MISS | Total |
|---|---:|---:|---:|---:|
| Profile and y pairs | 24975000002 | 70003000008 | 25022000002 | 120000000012 |
| Primary points at m=57 and H | 12 | 44 | 18 | 74 |

## Design review

Require an application-level agreement on which message supplies each limit, its encoding, permitted duplicates and the response to a missing value. An indexed read can silently use the wrong limit. A uniqueness check can instead stop the sale after selection. A synchronous count check can permit a more expensive fallback. The buyer must understand both signed amounts. If the promised price is binding, omit the retail debit or obtain a separate decision on it.

The program trusts the transaction layout and fixed address P. It does not validate payer identity, enforce the whole offer against arbitrary callers or protect subsequent tickets from receipt replacement. A balance measured during reserve can also vary with the signed gas budget at fixed opening funds. For example, x=9263500 in AFTER gives y=6000000 at m=57 and 5771500 at m=58. The first publishes the discount. The second loses it at D despite enough budget for every instruction.

Compare [ENV](ENV.md), [CBK](CBK.md), [CLR](CLR.md), [SGX](SGX.md) and [GAS](GAS.md). Local anchors include `kit/engine/src/context/ledger.rs`, `protocol/action-derive/src/list/ast_select.rs`, `protocol/base/src/action_runtime.rs`, `protocol/protocol/src/{actions/guard/payload,actions/transfer/hac,exec/standard}.rs`, `hvm/wire/src/{envfunc/requests,rt/contract/record,rt/bytecode/mod,rt/gas,rt/native,rt/value/cast}.rs`, `hvm/exec/src/{prices,builtin/container/read,builtin/logic,builtin/control,builtin/stack,builtin/values}.rs` and `hvm/src/{backend,backend/host_actions,backend/services/status,contract/loader,envfunc/balances,envfunc/siblings,gas/schedule,machine/transaction,machine/entry/scope,machine/entry/returns,machine/runtime/deferred}.rs`. The concrete parent, signed bytes, edition commitments, rule approval and trace evidence remain unbound.
