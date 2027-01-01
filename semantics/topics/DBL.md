# DBL · Can a final count identify who was served?

In [DBL-001 and DBL-002](DBL.tsv), the same club signs off on three places. The sponsor starts and finishes with identical balances in both histories. The meter totals match. All three status keys match. **The two customers exchange allocations.** Only the first history honors their order. A change in the first gas byte determines who receives a pair.

The [82 cases](DBL.tsv) include 32 acceptances, 18 of which fulfill. The [106 local intervals](../hvm/double-reuse.tsv) cover the eight policies below. The [shared-state accounting](../review/SHARED.md) also composes budgets, payments and cuts. Each prediction is ASSUMED MODEL. No deployed or observed transaction is asserted.

## DBL-R01 · Count the named reservations

The signed agreement orders **two places for Ada and one for Bo**, with final approval required. Each request permits the club to record one or two. The earliest recorded successful selection for each name fixes the reservation in this history. No later approval can move a place between them. Meeting the business agreement requires the two selected quantities in order, followed by a successful seal, all published. A failure before approval leaves an unfulfilled order even if the two quantities were recorded. This service creates no independently transferable coin.

Use strict chain 0 at H=900000. P signs three fresh type 3 transactions with address list [P,A], ordinary fee 10000 zhu, zero marks and raw code. M is the separate ordinary miner opening at zero. P starts with exactly x. Keep IDs distinct and resign any change. All profiles use the same roles but separate earlier deployments. Meters start cold each transaction. There is no rebate, other burn, log, application transfer, time read or unrelated work. The only movement of P's cash in the primary cases is reserve, refund and fee. All primary bytes are 57 except the first in DBL-002, which is 58.

For the first two transactions use kind 25 Select(1,1) with two kind 44 Main children. A pair is tried first and a single is the alternative. The third transaction is one direct Main. Use fresh y=P opening−reserve each time. Q means `PBUF(raw21(P) || 01) ACTVIEW(03)` for kind 0603. T(n) means `PBUF(be8(n)) CU64`. Use the following code with decimal relative offsets from the end of BRS. i is selector 1 for Ada, 2 for Bo. The first floor is 2000000 zhu and the second 1500000.

| Main | Body |
|---|---|
| Pair | `Q T(floor) LT BRS(+10) P2 CALLEXT(1,i) P3 GT RET PTRUE RET` |
| Single | `P1 CALLEXT(1,i) P3 GT RET` |
| Seal | `Q T(750000) LT BRS(+10) P0 CALLEXT(1,4) target NEQ RET PTRUE RET` |

Use P3 or P2 for target 3 or 2. Use `PU8(5)` for target 5 and increase the seal branch offset to +11 in that case. The U8 threshold consumes a single byte operand. In the pair and single bodies GT rejects a returned K above three. The single always fits when reached here. The first threshold compares whole U64 zhu, before any final refund. Bookings do not read a balance again during dispatch.

## DBL-R02 · A selector enters itself through a library

Deploy L first, then A with L in slot zero. No parents, other links or other functions. Both have zero HAC, zero revisions and no leases. Use ordinary U8 to U8 descriptors 2120, four-byte big-endian selectors and raw bodies. Mark only A.1, A.2 and A.4 external with configuration 80 hex. All other marks and extension bytes are zero. Zero code configuration throughout. Construct initializes keys 1,2,3 to U8 zero. K at key 1 is the count. The other two store the named quantities.

| Owner | Body | Bytes |
|---|---|---:|
| A.Construct | `P1 P0 SPUT P2 P0 SPUT P3 P0 SPUT END` | 10 |
| A.1 | `DUP P2 SWAP SPUT CALLTHIS(3) RET` | 10 |
| A.2 | `DUP P3 SWAP SPUT CALLTHIS(3) RET` | 10 |
| A.3 | The activation below | 31 or 34 |
| A.4 | The seal below | 12, 15 or 17 |
| L.3 | `P1 RET` | 2 |
| L.5 | `CALLTHIS(3) RET`, or `CALLSELF(3) RET` under SELF | 6 |

For A.3 expand the following body. USE is CALL Edit Use 0 with selector 5, bytes `13 05 00 00 00 00 05`. REFRESH is `POP P1 SGET` for READ, empty otherwise. The BRS offset b is 21 for READ and 18 otherwise.

    P1 LE BRS(+b)
    P1 P1 SGET P1 USE POP
    REFRESH
    P1 ADD SPUT P1 SGET RET
    P1 P1 SGET P1 ADD SPUT P1 SGET RET

An argument of one takes the last line. A pair first saves K below the bridge argument. In READ and SAVE the library uses This, reaching the **already active A.3** with argument one. L.3 supplies its matching static selector. The inner call increments K. The outer drops the return value and either fetches K again or uses its old operand. Its own increment leaves K higher by two under READ and by one under SAVE. A one-unit quote or a saved count has type U8. No numeric data from an ordinary call is itself the Main vote.

## DBL-R03 · Preserve the work of a refused pair

With READ and two high balances the first booking records 2. The second pair records Bo=2 and writes K=3 then 4. The returned four fails Main's cap. Before the single, restore Bo=0 and K=2. The second child enters warm A, writes Bo=1, sets K=3 and closes selection with bitmap 02. The failed writes never justify a fourth place. A cold start for transaction three remains mandatory.

At opening x=5401999 in LEDGER with all bytes 57, the second y is 1499999. A refused front gate followed by the single costs 849 units. Add one zhu to x. Now a pair runs and loses, the single wins, and the cost becomes 1937. The third y falls to 520000 and seal fails. At x=5630500 the third y reaches 750000. DBL-003 through DBL-006 confirm each booking separately so both survive that intervening refusal.

## DBL-R04 · A different owner can mask the same count

Under SELF, L.5 reaches L.3 directly. It returns one without updating K. The outer call uses its saved value. The final count is the same as SAVE on a pair, while only SAVE actually writes the inner increment. Record the code owner and the active selector at each entry. Neither policy changes a status key at L.

## DBL-R05 · Compare before normalizing the records

A.4 runs one expression then the common suffix `P1 P3 SPUT P2 P0 SPUT P3 P0 SPUT RET`. The result remains below all three writes. The suffix records K=3 and erases both quantities by overwriting them with present U8 zeroes. It returns the earlier result. A Main refusal discards those three provisional writes.

| Profile | Method | Proof | Expression | Target |
|---|---|---|---|---:|
| LEDGER | READ | K3 | `P1 SGET` | 3 |
| HOLD | SAVE | K3 | `P1 SGET` | 3 |
| REBASE | SAVE | K2 | `P1 SGET` | 2 |
| RECOVER | SAVE | SUM | `P2 SGET P3 SGET ADD` | 3 |
| OWNED | SAVE | NAME | `P2 SGET P2 MUL P3 SGET ADD` | 5 |
| LOCAL | SELF | SUM | `P2 SGET P3 SGET ADD` | 3 |
| FULL | READ | NAME | `P2 SGET P2 MUL P3 SGET ADD` | 5 |
| SUM | READ | SUM | `P2 SGET P3 SGET ADD` | 3 |

The possible ordered pairs are 11,12,21,22. Their weighted values are 3,4,5,6. Only 21 matches five. This injectivity depends on the restricted input set. A scalar commitment would need independent justification over a broader range.

## DBL-R06 · Recover what was confirmed

Use ROOT for K0.A0.B0. A B prefix records an open booking. Read B21K2 as Ada=2, Bo=1 and counter 2. A single digit means only Ada has booked. S21K3 records the historical assignment with the physical keys now K3.A0.B0. Never infer both quantities from the normalized keys. The table's book retains the history and slots gives the physical pair. The value field is the final numeric return to Main if reached. For a gate refusal the single child's value is shown on booking steps. A dash denotes no call or no bitmap as appropriate.

At x=5263500 the first two y values in LEDGER are 2000000 and 1361500 with 57,57. With 58,57 they become 1771500 and 1565500. The bookings cost 1257 then 849, or 849 then 1257. Both third requests use 57, see 927000 and pass. Both burn 1459500 zhu in gas, pay 30000 in fees and leave P=3774000, M=800030000. The refund totals and signed IDs differ. Compare [MATCHZ-0001](../review/matches-12.tsv) over the whole interval.

## DBL-R07 · Rebuild the charges

Apply [BASE](../ACCEPTANCE.md) for each retained transaction. The first two have 40J for each attempted child. The direct third has no J. Other amounts follow [the live-read prices](../review/READS11.md) and [RDR](RDR.md). Raw A has 25 fixed bytes, one 21-byte link, 17 bytes for Construct, 52 for the ordinary headers and the four ordinary bodies. The range 178..186 costs 35R. L has 59 bytes and costs 33R. Assume full allowance, admissible images, sufficient block space and the exact approvals required for setup.

| Fragment, excluding nested work and loads | C | R | S |
|---|---:|---:|---:|
| Gate and refusal, including Main base | 89 | 5 | 0 |
| Main after a passing gate, including the gate and return | 116 | 5 plus 1 for NEQ | 0 |
| Main single | 77 | 0 | 0 |
| A.1 or A.2 | 148 | 3 | 64 |
| A.3 one including branch | 268 | 0 | 80 |
| A.3 pair without refresh | 294 | 0 | 80 |
| Extra refresh | 66 | 0 | 8 |
| L.5 This | 17 | 0 | 0 |
| L.5 Self and L.3 together | 13 | 0 | 0 |
| A.4 common suffix | 391 | 0 | 192 |
| K, SUM, NAME expression respectively | 65, 132, 137 | 0 | 8, 16, 16 |

One Q and T compare with LT and branch for 39C,5R. Frame settlement adds 48C once per entered Main. A.1 duplicates the quantity and uses SWAP before its write. Hit reads cost 64C,8S and writes cost 128C,64S. A.3's five-unit opening branch is included on each activation. The pair's outer USE costs 24C. Only a reached bridge loads L. Check the per-step gross sum and the precharge independently. The maximum of 1937 fits the smallest byte.

## Design review

An aggregate count only suffices for an aggregate promise. Keep the named reservation record or an independently verifiable receipt through approval if the recipients matter. A correct outer count can still confirm the wrong assignment. A saved count can even conceal the fourth booking. Require the cap at the point of assignment if an overbooking before seal is already unacceptable. The modeled entry points assume the signed itinerary. They do not authenticate arbitrary callers or guarantee one seal for a different sequence.

Local anchors include `hvm/wire/src/{rt/gas,rt/bytecode/mod,rt/contract/record,rt/callsite/codec}.rs`, `hvm/exec/src/{builtin/values,builtin/logic,builtin/control,builtin/stack,prices}.rs` and `hvm/src/{contract/static_calls,contract/loader,machine/entry/returns,backend/services/status,gas/schedule}.rs`. Also compare [RCL](RCL.md) and [RQA](RQA.md).
