# PIV · Which balance authorizes a split payment?

One script funds two invoices. The sponsor P should receive 2000 zhu for expenses and the merchant V should receive 8000 zhu for goods. V should record and confirm the amount it received. In [PIV-003 and PIV-008](PIV.tsv) the merchant receives the correct amount at exactly the same cost. Yet one first receipt was approved and lost with its group. The other was refused by the merchant. The balances inside those hooks differ by 6000 zhu.

The [83 intervals](../hvm/script-reads.tsv) cover 13 independent policies, each over every integer 0 through 10000000000 in **spendable zhu after reservation**. The [83 primary cases](PIV.tsv) bind selected balances with gas byte 57. They include 44 acceptances, 39 rejections and 15 fulfilled orders. These are ASSUMED MODEL predictions from the following premises. No node result, deployed fixture or historical example is claimed.

## Parties and transaction

Use chain 0, strict mainnet validation, independent parent at 899999, H=900000, valid times, ample block capacity and an ordinary reward to M, then one fresh type 3 transaction. M starts at zero. P and M are distinct ordinary addresses. P is the sole main address and only signer. Use a single inline main, valid identity and signature, zero marks and raw code configuration zero. The fee is 10000 zhu, bytes `f40101`. No extra9, rebates, explicit business burns, logs, unrelated guards or outside calls. A stand-alone binding at H+1 has the same local results for the same opening. No program reads the height, miner, budget or transaction identity.

Bind a distinct, previously deployed version 1 receiver V for each policy with no parents, library links, ordinary functions, balance or status keys. Bind a version 5 script X to this V, the specified P and the exact lock below. X starts with 20000 zhu. All roles are distinct. Each profile uses fresh business accounts and independent funding. The transaction does not introduce any other signer for X.

The top-level list is **W, S11[profile alternatives]**. Register W once by kind 46 with empty libraries and proof path, the given lockbox and witness byte aa. Keep this registration outside the selection until transaction end. Use kind 25 selections Sij with minimum i and stopping count j. Each pair in the profile column expands to one S22 with those two direct transfer children, in the indicated order. A single letter is one direct child. Use inline fields throughout. T repeats G in a separate position and R repeats B.

| Letter | Kind | From and to | Zhu | Amount bytes |
|---|---:|---|---:|---|
| A | 13 | X to implicit P | 6000 | `f30106` |
| B, R | 13 | X to implicit P | 2000 | `f30102` |
| F | 14 | X to V | 4000 | `f30104` |
| G, T | 14 | X to V | 8000 | `f30108` |
| N | 14 | X to V | 10000 | `f40101` |
| Z | 44 | Main returning Nil | 0 | No transfer |

All amounts and balances hereafter use zhu unless otherwise marked. Let x be the opening of P, B(m) the decoded gas allowance and y=x−500B(m). The letter B in a transfer list always means the reimbursement. Reserve 3263500, 3492000 or 55955500 for m=57, 58 or 99 respectively. Those allowances are 6527, 6984 and 111911. For each table balance y choose x=y+500B(m). The upper limit applies to y. To use a fixed x instead, check the reservation first and look up y only on success. Rebind the ID and signature on changes.

## Policies

Every entry has an inclusive window for P's live HAC balance. K is the script lock, Y is V.PayableHAC and D is V.Deferred. A star means the literal pair 0 and 10000006000. Even a star runs the full read and both comparisons.

| Profile | Alternatives | K | Y | D |
|---|---|---|---|---|
| OFFER | AF BG N | 12000–21000 | * | * |
| QUOTE | AF BG N | * | 12000–21000 | * |
| PRIOR | BG AF N | 12000–21000 | * | * |
| REVIEW | AF BG N | 12000–21000 | * | 16000–19500 |
| CHECK | AF BG N | 12000–21000 | 16000–19500 | * |
| EARLY | FA GB N | 12000–21000 | * | 16000–19500 |
| BOTH | FA GB N | 12000–21000 | 16000–19500 | 16000–19500 |
| EXACT | AF BG N | 0–5999 | * | 2000–2000 |
| PARK | AF BG N Z | * | 300000–2000000 | 305000–2000000 |
| WIDE | BG AF N | 4294967296–10000000000 | * | * |
| BRIDGE | BG AF N Z | 300000–53700000 | * | * |
| ADVANCE | AF BG R | * | 12000–21000 | * |
| DIRECT | AF BG T | 12000–21000 | * | * |

## Exact programs

Concatenate the pieces in the second table. Hex includes all fixed immediates. Bracketed P and V stand for exactly 21 address bytes including version. Encode l and h as the entry's respective lower and upper bounds, each in **eight unsigned big-endian bytes**. For example 12000 becomes `0000000000002ee0` and 4294967296 becomes `0000000100000000`. Use only the indicated raw instructions.

| Piece | Instructions | Hex | Bytes |
|---|---|---|---:|
| Read | PBUF(P ∥ 01) ACTVIEW(03) | `22 16 [P] 01 06 03` | 26 |
| Outside | DUP PBUF(l) CU64 LT SWAP PBUF(h) CU64 GT OR | `40 22 08 [l] 33 a4 46 22 08 [h] 33 a5 a1` | 27 |
| Other | P2 ITEMGET DUP PBUF(P) NEQ SWAP PBUF(V) NEQ AND | `26 62 40 22 15 [P] a3 46 22 15 [V] a3 a0` | 53 |
| Receive | P1 ITEMGET P1 SWAP SPUT PNIL NTCTL(defer) POP | `25 62 25 46 96 28 09 01 42` | 9 |
| Confirm | P2 P1 SGET SPUT | `26 25 97 96` | 4 |

| Entry | Raw body | Bytes |
|---|---|---:|
| K | Other Read Outside OR RET, last bytes `a1 ee` | 108 |
| Y | Receive Read Outside RET, last byte `ee` | 63 |
| D | Confirm Read Outside RET, last byte `ee` | 58 |
| Z | END, byte `ef` | 1 |

K starts with (Bytes aa, U16 kind, Address destination, Bytes amount, Nil). Other extracts index 2. Both address comparisons use the raw 21 bytes, so the conjunction is false on all modeled transfers. Read supplies the U64 value v. Outside retains v under the first comparison, swaps, then compares again, giving (v < l) OR (v > h). K returns this Bool OR the destination violation.

Y receives (Address X, Bytes amount). Receive takes item 1, writes its exact three bytes as a Bytes value to V's one-byte key 01, then registers (V, explicit empty scope). Call the key r and the registration Q. D starts with Nil under its operands. Confirm reads r and copies the value to key 02, called d, before the final balance check. Both Y and D return the Bool from Outside. Z starts empty. No other code or state lookup is implicit in these bodies.

## PIV-R01 · Authorize the tentative credit

Pay each transfer **before** calling K. Both legs are now visible. Kind 13 therefore presents y+6000 or y+2000 to its own authorizer. No receiver runs on P. For kind 14, call K then Y only if K accepts. Each reached lock rechecks W and sees the current balance in its own execution. A settled false accepts. True from K or Y reverts the child, including both payment legs, tentative events and any r and Q. A successful child merges into its group. Even if the first child refused, S22 tries the second. Restore the entire group on fewer than two successes. This removes prior merged changes and any registration uniqueness key. The earlier proof, consumed gas and loaded edition survive.

Take y=15001. In OFFER, A sees 21001 and refuses. F sees 15001 at K and Y and writes r. AF has one success, so lose that receipt and Q. In QUOTE, A succeeds and F sees 21001 at both entries. Y refuses after writing and registering, then AF loses A. In either case B now sees 17001, G writes a fresh r and registers the same key on a warm edition, and D sees 17001. In QUOTE a spurious surviving A would move G to 23001. Recording only P's final balance would miss the earlier distinction.

## PIV-R02 · Stop on the first complete alternative

With the OFFER window, the first AF pair qualifies on 6000–15000. BG would qualify on 10000–19000 and N on 12000–21000. Subtract all earlier wins before assigning a later one. PRIOR reverses the two pairs. At y=10000 the accepted split changes from 6000 and 4000 to 2000 and 8000. The gross bill stays 1351. If no alternative qualifies, the outer minimum itself rejects the transaction. No earlier caught refusal is decisive.

In REVIEW, intersect each **already selected** band with the D window shifted by the surviving credit. This gives three separate acceptance bands, 10000–13500 for AF, 15001–17500 for BG and 19001–19500 for N. Only the middle band fulfills the order. A true D vote after the copied receipt, RET and entry base is a Fault. Lose the entire candidate, including prior selection events. No untried alternative can reopen.

## PIV-R03 · Move the restriction to the immediate receiver

In CHECK the narrow window enters each pair's qualification **before** subtracting earlier wins. AF qualifies on 10000–13500, BG on 14000–17500, and the remaining N on 17501–19500. At 17501 PIV-032 thus pays N where PIV-021 loses BG to D. Even within BG distinguish PIV-029 through PIV-031. The first F refuses after A, the second refuses without A and the third succeeds without A but loses its group. All three leave the same amount and marker, with the same gross charges.

## PIV-R04 · Ask V before paying the sponsor

In EARLY and BOTH, F or G now sees y at both K and Y. Even a successful A or B attempted after a refusal cannot retroactively change the vote. If the pair succeeds D sees the increased balance. At 15001 EARLY registers G on 15001 and confirms on 17001. In BOTH the early check itself requires 16000. At 17501 BOTH admits G and B but D sees 19501. Its identical window fails. At 19001 B cannot pass, the G registration disappears and N sees 19001 twice at V. Compare PIV-041, PIV-050 and PIV-052–053.

## PIV-R05 · Separate an empty sponsor from an empty selection

EXACT admits the promised payment only at y=0. A sees 6000 and refuses. F's provisional receipt at zero disappears with AF. B and G pass at 2000. D observes the unique admitted value. The first zhu above this opening changes only the deferred verdict among those votes. At 4000 even B fails. N then reaches D with 4000. At 6000 no receiver runs.

PARK keeps an empty Main as a final alternative. For y=293999, F sees 299999, G sees 295999 and N sees 293999. Each Y votes low. Z keeps the transaction and publishes no payment. With one more zhu, F qualifies, AF closes and D vetoes on 300000. Z cannot save the block. At 299000 the final check passes. At 2000001 all three Y votes go high and Z can again publish the transaction without a delivery.

## PIV-R06 · Use the entire balance and bind the reserve

WIDE crosses 2³². At 4294961295 even A gives only 4294967295. At 4294961296 it reaches 4294967296. At 4294965296 even B reaches this value and takes priority. The final 2000 openings exceed the upper bound with either reimbursement. The comparisons admit N alone after both groups disappear. All reads fit U64, including the largest provisional balance of 10000006000.

BRIDGE demonstrates the effect of the raw gas byte at fixed x=56963501. Changing m adjusts the escrow before the first lock.

| m | y | First B read | Selected | U | P close | Goal |
|---:|---:|---:|---|---:|---:|---|
| 57 | 53700001 | 53702001 | Z | 1094 | 56406501 | MISS |
| 58 | 53471501 | 53473501 | BG | 1351 | 56280001 | MET |
| 99 | 1008001 | 1010001 | BG | 1351 | 56280001 | MET |

At fixed y instead, m changes the prefunding and refund and leaves every read unchanged. For a second control take EXACT at x=3492000. With m=57 all locks refuse on y=228500. With 58 the sponsor has precisely the required escrow and the split succeeds. With 99 no action can start. That last reservation failure is outside the interval table.

## PIV-R07 · Check each obligation separately

Reconstruct the surviving transfers from the confirmed action paths. Compare the following three postconditions in order. The three letters in `checks` use Y for satisfied and N for unmet.

1. X paid P exactly 2000 in business receipts.
2. X paid V exactly 8000.
3. V received a positive payment and both r and d retain its exact Bytes value, with confirmation from the same successful route.

The agreement requires all three. A missing delivery cannot confirm an absent receipt. On rejection restore the opening and record NNN. On acceptance also check X=20000−P receipts−V receipts, unchanged contract edition and no other business mutations. The only fully compliant routes are BG and GB. This conclusion follows from the obligations and retained transfers.

PIV-081 places ADVANCE at the first balance that pays the merchant. PIV-082 and PIV-083 place DIRECT one zhu outside the two ends of its acceptance range. Each interval now has a primary example.

PIV-077 and PIV-080 both have y=19001. In ADVANCE, R alone pays P after the grouped B was undone. X keeps 18000 and V has no keys, giving YNN. In DIRECT, G writes 8000 and loses its group. The identical T receives a new registration and leaves the same 8000 confirmed, with X=12000 and no reimbursement. This gives NYY. Even observing both merchant keys and V's balance cannot distinguish that last outcome from full delivery.

## Rebuild the charges

The Read fragment dispatches BalanceFungible, kind 0x0603, with Address P and Fold64 serial 1. Its 22-byte request reads the current ledger and returns exactly eight big-endian bytes interpreted as U64 zhu. Zero or a missing balance yields zero. There is no fractional zhu in this model. The bridge passes through only the extra9 surcharge, zero here. The encoded action size is therefore excluded. PBUF adds 1C and ceil(22/32)=1R. ACTVIEW adds 32C and ceil(22/12)+ceil(8/12)=3R. Each successful read including construction costs **33C and 4R**.

| Piece | Compute C | Resource R | Storage S |
|---|---:|---:|---:|
| Outside | 1+1+1+2+1+1+1+2+2 = 12 | 1+1+2+1 = 5 | 0 |
| Other | 1+1+1+1+2+1+1+2+2 = 12 | 3+1+1+2+2+1+2 = 12 | 0 |
| Receive | 1+1+1+1+128+1+16+1 = 150 | 2+2+8 = 12 | 128 |
| Confirm | 1+1+64+128 = 194 | 0 | 24+128 = 152 |
| K including base | 12+33+12+2+1+64 = 124 | 21 | 0 |
| Y including base | 150+33+12+1+80 = 276 | 21 | 128 |
| D including base | 194+33+12+1+80 = 320 | 9 | 152 |
| Z including base | 1+48 = 49 | 0 | 0 |

- Each DUP or PBUF costs one R for these operand lengths. SWAP moves two items. ITEMGET charges ceil(tuple arity/4)+ceil(result bytes/40), giving 3R at K and 2R at Y. NEQ costs ceil(42/24)=2R each. Ordered uint comparisons have no comparison byte charge. Defer costs 8R and its Nil input and output contribute no bytes.
- SPUT charges 32S per key or value byte, hence 128S. SGET in D always finds three bytes at 8S each. The first Y loads V before Receive. Assume revision zero and exactly the two local reserved records in decimal selector order 50 then 65. A ten-byte header, seven bytes of list counts, eight-byte extension and seven framing bytes per record give 25+14+58+63=160 serialized bytes. Load once for 32+ceil(160/64)=35R. Later entries hit the same edition, even after lost registrations. K requires no contract load.
- Each attempted parent-to-child edge, including an edge into S22, costs 40 transaction units J before the child mark. The top level and W cost no edge or entry base. All reached entries settle their base once before classifying the return. A discarded attempt retains its paid work. No secondary charge or unpaid step occurs.

For counts k, a, b, z of K, Y, D, Z entries and e tried edges, sum

    C = 124k + 276a + 320b + 49z
    R = 21k + 21a + 9b + 35[a>0]
    S = 128a + 152b
    J = 40e
    U = C+R+S+J

The largest gross vector by total is (1768,212,536,280) for five locks, three receivers, one drain and seven edges. Its 2796 units fit even B(57). Across the table J reaches 320 and C, R, S stay below 18009, 6100, 111911. The minimum unused escrow on any completed action path is 500(6527−2796)=1865500. The ordinary fee always fits after refund. No P debit occurs in the action list.

## Reproduce the intervals

Start each profile at y=0. For each possible window [l,h] and possible P credit t in {0,2000,6000}, place boundaries at l−t and h+1−t if in 1 through 10000000000. Add endpoints 0 and 10000000001. From one boundary to one before the next, the two comparisons at every possible read have fixed results. Follow the ordered selections with credit t initially zero, restoring on each refused transfer or lost group. No path can retain two sponsor credits. The only variable used by any entry is y+t. Thus the entire trace remains fixed between these boundaries by induction over the reached actions. Join adjacent bands if all recorded fields other than ID and bounds agree. Preserve an additional boundary for a changed comparison even when the charge and publication agree.

A separate count uses qualifying windows for individual routes. Let K, Y, D now denote sets of balances and let L−a shift set L down by a. Intersect all results with the domain. For a sponsor-first pair with amount a, the candidate set is (K ∩ Y)−a. For a merchant-first pair it is K ∩ Y ∩ (K−a). A lone V transfer uses K ∩ Y. R uses K−2000. Z uses the entire domain. Subtract the union of **earlier candidate sets** from each. For each residual set with a receipt, intersect with D−a for acceptance, taking a=0 on an unpaired merchant transfer. The excluded part is the deferred veto count. Openings in no candidate set fail at the outer minimum. Count MET only for retained exact splits.

| Profile | Intervals | ACCEPT | Outer minimum | Deferred veto | MET |
|---|---:|---:|---:|---:|---:|
| OFFER | 5 | 15001 | 9999985000 | 0 | 4000 |
| QUOTE | 5 | 15001 | 9999985000 | 0 | 4000 |
| PRIOR | 5 | 15001 | 9999985000 | 0 | 9001 |
| REVIEW | 9 | 6501 | 9999985000 | 8500 | 2500 |
| CHECK | 11 | 9002 | 9999990999 | 0 | 3501 |
| EARLY | 10 | 4501 | 9999991000 | 4500 | 2500 |
| BOTH | 10 | 2001 | 9999996500 | 1500 | 1501 |
| EXACT | 4 | 1 | 9999994001 | 5999 | 1 |
| PARK | 6 | 9999995001 | 0 | 5000 | 4000 |
| WIDE | 4 | 5705038705 | 4294961296 | 0 | 5705032705 |
| BRIDGE | 5 | 10000000001 | 0 | 0 | 53400001 |
| ADVANCE | 4 | 10000000001 | 0 | 0 | 4000 |
| DIRECT | 5 | 15001 | 9999985000 | 0 | 4000 |
| Total | 83 | 35705115718 | 94294858796 | 25499 | 5758471710 |

Counts are profile and y pairs for one fixed m. The three decision columns sum to 130000000013. MET is a subset of ACCEPT. Do not multiply the number of distinct traces by the number of possible y values.

## Read the evidence and settle

- `reads` lists entry plus action letter, live balance and comparison in execution order, including all discarded attempts. For the two predicates LT and GT, lo means true and false, in means both false, hi means false and true. All modeled destinations pass Other. Hence lo and hi give a true status, in gives false. `book` gives tentative X, P gain over y and V immediately before each K. `edges` lists the tried children. A path ends when a selection closes or the list is exhausted.
- `route` is the selected child before drain. Local `bitmap` gives the successful inner 03 if any, then the outer selection. Record events only when collected. On a veto these events are provisional. In `cache` suffix c is cold and w warm. `writes` lists the origin letters of all r writes and registrations. `queue` gives the sole survivor entering D. `vote` describes its confirmation attempt. A dash denotes absence.
- `lost` names the restored effects in undo order. Each letter includes its debit, credit and associated events. Suffix rQ includes the status write and registration with its uniqueness key. The suffix after @ names K, Y, the enclosing pair or the final D rejection, where +d includes the confirmation copy. For example `A@K/FrQ@AF` loses A immediately and a successful F only at group exit. For a veto, Q already drained and the whole selected route disappears.
- `kept` gives the complete persistent business projection outside P and [BASE](../ACCEPTANCE.md). X and V are closing balances. The r and d fields give exact Bytes values or a dash for absence. `delta` counts only P receipts. `effect` uses retained P and V amounts, with suffixes for an empty Main, failed selection or vetoed route. Compare the stated postconditions with the retained transfer record independently. The `next` column in the primary cases binds a separate neighboring opening with the same policy, or a changed m at fixed x when stated. It adds no work to the case.
- On ACCEPT publish the ID at H. Refund 500(B(m)−U) before charging 10000. P closes at x+delta−500U−10000. M closes at 800010000 including the 8 HAC reward. Add 1000000 u238 each to fees paid and credited, zero legacy fee burn and 50000U u238 each to gas burn and protocol loss. The 500 zhu floor applies even at the smallest signed size, which exceeds 20 bytes. Apply BASE once. On REJECT keep head H−1, P=x, M=0, X=20000, V=0 and both keys absent. Lose the ID, fees, burn, reward and candidate events. Local work remains evidence. W, cache and temporary registrations expire independently of publication.

## Design review

A sponsor can change this result by choosing the reserve even when every path is affordable. The lock reads a balance that includes its own tentative payment. A rule intended to assess prior need must specify exactly when to measure it and how to treat earlier credits. An independently agreed reimbursement cannot be proved by a merchant receipt. The DIRECT variant demonstrates this even with the right amount and a successful late confirmation.

The lock restricts two destinations but ignores amount, asset kind and witness content. The receiver records any admitted payer in this alphabet. These short programs illustrate timing and restoration and would be unsuitable for custody. A payment policy would need explicit authority for the named order, source, asset and quantities. Choose the receiver's refusal point according to whether fallback should remain available.

Compare [AST](AST.md), [LMR](LMR.md), [SGX](SGX.md), [GAS](GAS.md) and the funding assumptions in [round 10](../review/CASH10.md). Local anchors include `protocol/base/src/action_runtime.rs`, `protocol/protocol/src/{actions/transfer/hac,actions/transfer/execute,exec/standard,exec/gas}.rs`, `hvm/wire/src/{envfunc/requests,rt/bytecode/mod,rt/contract/record,rt/gas,rt/value/cast,rt/value/mod}.rs`, `hvm/exec/src/{prices,builtin/container/read,builtin/logic,builtin/stack,builtin/values}.rs` and `hvm/src/{action/p2sh,backend/host_actions,backend/services/status,envfunc/balances,gas/schedule,machine/transaction,machine/hooks/p2sh,machine/entry/invoke,machine/runtime/deferred,native/control/defer}.rs`. Actual address bytes, valid deployment and funding histories, committed proofs, signed wires and capture of discarded intermediate evidence remain assumptions.
