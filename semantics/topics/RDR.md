# RDR · Which quote survives a warm retry?

A customer ordered exactly two admission passes. Two tariffs quote quantities according to the sponsor's available cash. At **4000000 zhu after reserve**, the first tariff offers three and the second offers two. [RDR-010](RDR.tsv) dispatches two. RDR-049 invokes both tariffs in the same order and dispatches one. RDR-077 faults before the second quote. RDR-078 dispatches three.

[78 primary predictions](RDR.tsv) sample [69 inclusive intervals](../hvm/resume-reads.tsv) across 11 profiles. The 33 primary acceptances include 17 exact fills. All predictions are ASSUMED and MODEL. Prior deployments, identities, funding, signatures and authority for the rules are premises. No node execution or deployment is claimed.

## RDR-R01 · Price a pair after reserving gas

Use chain 0 at H=900000 with strict current checks, valid time, ordinary reward to M and one fresh type 3 transaction. P is the sole signer and transaction main. M starts at zero, P at x zhu. L and A are deployed contracts with zero balances. Use distinct accounts exclusive to this model except for a shared sponsor or miner when explicitly composing profiles. Start after setup with a full storage allowance, fresh execution state and no unrelated transfers, prior dispatch, lease, log, pending work or callback. The same construction at 900001 has identical behavior for the same opening facts. No program reads height or miner.

Let y be **every integer from 0 through 10000000000**, in zhu, and x=y+500B. The primary cases use m=57. The same interval table applies at all three budgets when x is adjusted as shown.

| Gas byte m | Budget B | Reserve in zhu |
|---|---:|---:|
| 57 | 6527 | 3263500 |
| 58 | 6984 | 3492000 |
| 99 | 111911 | 55955500 |

The sole action is S11[first,second], an AstSelect requiring one success and closing at one. Each child is a kind 44 Main. The address list is [P,A]. The nested code always queries the literal address P. Before actions the ledger has already debited the reserve. A balance read sees y, even at zero. There is no per-instruction change to spendable HAC. Both attempts observe the same y. Refund and the 10000 zhu ordinary fee come later. A fixed x can therefore move to another tariff band when m changes.

### Two independent schedules

The signed order requires a **single dispatch of exactly two passes** under either tariff. Publication of a positive dispatch instruction is the delivery event in this model. Count only the surviving instruction. Rejecting the entire candidate delivers zero. No HAC transfer pays for a pass. The agreement fixes the quantity before any sponsor read and never changes with a quote, a fallback, or a vote. Compare that quantity with the delivered number to obtain MET or MISS.

The tariff's quote q is the count of its three thresholds at or below y. The nested call tests them in increasing order and stops on the first strict less-than. Thus q=0,1,2,3 uses 1,2,3,3 reads respectively. Each test issues a new 0603 query.

| Tariff | First pass | Second pass | Third pass |
|---|---:|---:|---:|
| a | 10000 | 250000 | 3500000 |
| b | 100000 | 4000000 | 56000000 |

DIRECT tries a then b, taking the new quote and requiring two on each attempt. Exactly two come from a for 250000≤y<3500000 and from b for 4000000≤y<56000000. These disjoint windows give **55250000** accepted integers. In the gap a offers too many and b too few. REVERSE exchanges the attempts. The winning tariff in each window stays the same, but only the first choice can avoid paying for a retry. Compare RDR-008 with RDR-033 and RDR-010 with RDR-035.

Hold P's opening cash fixed at **59480000 zhu** for three independent DIRECT candidates. Re-sign for each gas byte. At m=57 the reserve leaves 56216500 and both tariffs overfill. At m=58 it leaves 55988000 and b ships the pair. At m=99 it leaves 3524500, in the gap. Only the middle budget publishes, with P closing at 58445500. All three candidates can afford the entire attempted work.

## RDR-R02 · Read the status again or retain the operand

P previously deployed L then A with distinct four-byte nonces 00000001 and 00000002 and empty constructor inputs. Both contracts have revision zero, no parents and no update hooks. L has no libraries or status. A has library [L] and two present status keys. Key 01 is the provisional quantity Q, initially U8(1). Key 02 is the dispatch quantity D, initially U8(0). The initial one is an estimate. Both slots stay present even when zero. Only A owns either slot.

An attempt such as aRE chooses tariff **a**, resume policy **R** and vote **E**. Main calls A by Ext. A requires D≤0, saves D's key and the old Q on its stack and calls L by Use. The library calls This, which reenters A and writes the live quote to Q. The inner return and the bridge return are both U8(0). Both calls are ordinary Invokes. On resumption the outer A discards the returned zero.

* R pops the saved quantity and fetches Q again. It therefore observes the nested PUT before deciding whether to write D.
* K retains the old operand from below the bridge argument. The new Q stays in storage. Only the decision and dispatch use the earlier value.

If the selected quantity is zero, branch past the D write and return U8(0). Otherwise write the selected quantity to D, read D back and return that U8. CACHED uses K followed by the flexible policy. At y=0 a nested PUT sets Q to zero, yet the saved one takes the nonzero branch. RDR-001 publishes (Q,D)=(0,1). In HIDDEN the same saved one fails the exact vote. Even an offer of two on a is then unusable.

### Exact raw programs

Use the same stored images throughout. Selectors below are hex, with list elements ordered by increasing selector. Every ordinary function has one U8 input and one U8 output, descriptor 2120. Set the function configuration to 80 hex for A's four dispatch functions and peek, 00 otherwise. Zero all marks, reserved fields, code configuration, metadata extensions and unused lists. No implicit instructions, IR or splices. The single function argument may remain below working operands. RET returns the top value.

| Selector | Owner and job | Body | Bytes |
|---|---|---|---:|
| 00 | A.Construct | `P1 P1 SPUT P2 P0 SPUT END` | 7 |
| 00000001 | A.aR | Dispatch with bridge a, R | 33 |
| 00000002 | A.aK | Dispatch with bridge a, K | 30 |
| 00000003 | A.bR | Dispatch with bridge b, R | 33 |
| 00000004 | A.bK | Dispatch with bridge b, K | 30 |
| 00000005 | L.bridge a | `CALLTHIS(00000007) RET` | 6 |
| 00000006 | L.bridge b | `CALLTHIS(00000008) RET` | 6 |
| 00000007 | A.quote a | Quote with thresholds a | 137 |
| 00000008 | A.quote b | Quote with thresholds b | 137 |
| 00000007, 00000008 | L local targets for admission | `P3 RET` each | 2 each |
| 00000009 | A.peek | `P1 SGET PU8(10) MUL P2 SGET ADD RET` | 9 |

Each dispatch uses this body. Insert `POP P1 SGET` at REFRESH for R and no bytes there for K. The CALL is Edit Use at slot 0, encoded `13 05 00` followed by the four-byte bridge selector. The initial AST is the assertion opcode. Its condition holds on every attempted path because each starts with D=0.

    P2 SGET P0 LE AST
    P2 P1 SGET P1 CALL(Use 0,bridge) POP
    REFRESH
    DUP P0 LE BRS(+4)
    SPUT P2 SGET RET
    POP POP P0 RET

Each quote uses the following bytes by mnemonic. BAL expands to `PBUF(raw21(P) || 01) ACTVIEW(03)`, encoded `22 16` then P's raw 21 bytes then `01 06 03`. The suffix 01 is Fold64 serial one. There is no kind inside the request body. T(v) is `PBUF(be8(v)) CU64`, encoded `22 08` then eight unsigned big-endian bytes then `33`. Substitute the three decimal tariff thresholds in table order. The offsets are decimal relative to the first byte after the branch operand. The four exits begin at byte offsets 121, 125, 129 and 133.

    P1
    BAL T(first)  LT BRS(+92)
    BAL T(second) LT BRS(+48)
    BAL T(third)  LT BRS(+4)
    P3 SPUT P0 RET
    P2 SPUT P0 RET
    P1 SPUT P0 RET
    P0 SPUT P0 RET

The first LT compares U64 y with a U64 constant. The other tests do the same. Body length is 1+3×(26+11+1+2)+16=137. Each bridge has a compatible local target in L when its This site is validated. At runtime Use retains A as this and status owner. Executing the constant three in L would leave Q untouched and consume no balance reads.

## RDR-R03 · Distinguish a submitted quantity from a match

Every Main starts with `P1 CALLEXT(1,dispatch)`, encoded `25 14 01` then the selector. Append exactly one suffix.

| Vote | Suffix | Total body bytes | Meaning |
|---|---|---:|---|
| E | `P2 NEQ RET` | 10 | Refuse anything except two |
| F | `P0 LE RET` | 10 | Refuse zero only |
| X | `DUP P2 GT BRS(+3) P2 NEQ RET POP P1 RET` | 18 | Fault on excess, otherwise vote as E |

The F policy and a false Bool vote are different uses of the letter F. A positive ordinary result is data. A false Main vote succeeds after settlement. A true Main vote reverts its child. A numeric one at Main faults. The AST action starts with `0019 01 01 02`. Each child starts with `002c 000000 00` then the two-byte length and body. The signed action therefore occupies 41 bytes, or 49 with one X. Both children are checked before execution, even if the first wins.

Use the two-address marker 16 hex, a 5-byte timestamp, fee Amount `f4 01 01`, one canonical signature, the chosen gas byte and zero trailing mark. Billing size is 1+5+43+3+2+41+99+2=196 bytes, or 204 with X. The ordinary fee gives 1000000000000 u232, below 50000000000 u232 times either size. The binding floor gives exactly 50000 u238 per unit, or 500 zhu. No pricing remainder, extra9 or fee burn occurs.

OPEN permits any positive a quote. This closes selection even if b could meet the order exactly. FLEX checks a strictly first, then tolerates one or three from b. In RDR-017 and RDR-018 the same bill buys either two or three. The last balance test flips, both results take the positive branch and the flexible vote accepts both. Only the pair satisfies the order.

## RDR-R04 · Reuse code after restoring the initial estimate

Each entered child costs 40J. Selection restores all its tentative writes on true and keeps the paid work and warm editions. The next child must see D=0 and Q=1 even if the first wrote both as three. A surviving child closes selection with bitmap 01 or 02. Two true votes give no success and the uncaught selection failure at Select.min1 rejects the block. On every rejection restore the entire parent.

At y=4000000, aRE writes Q=3 then D=3 and returns true from Main. Standby b reads both restored values, obtains a quote of two and sets Q=2. The next actions separate three outcomes.

| Profile | Resumed quantity | Second D | Vote | Published Q,D | Order |
|---|---:|---:|---|---|---|
| DIRECT | 2 by R | 2 | false | 2,2 | MET |
| RIGID | 1 by K | 1 | true | 1,0 | MISS |
| STALE | 1 by K | 1 | false | 2,1 | MISS |

RDR-049 makes all six balance reads and dispatches one after two successful ordinary calls into the tariff code. A failure to restore D would trip the opening assertion. Restoring D alone would let K incorrectly retain three. Both observations matter even when the same party owns both slots and both contracts stay warm.

## RDR-R05 · Return numeric one at the entry boundary

X checks for more than two after dispatch. If that comparison holds it drops the quantity and returns U8(1). This is a settled Main fault. No ancestor may continue selection. Main1.U8_1 in STOP1 prevents b from running, even at a balance where b could have succeeded. Main2.U8_1 in STOP2 and SWAP follows a restored first attempt. Neither stop is a local storage failure.

At y=56000000 compare DIRECT and STOP2. Both attempt three twice, pay both bases and restore the same parent. In DIRECT the second true leaves the selection short. STOP2 skips NEQ and faults earlier. At y=4000000 SWAP accepts on b alone. Its excess check on a is unreachable at that point.

### Exhaustive interval construction

For each row below, compare y with the thresholds of the first tariff. Split each interval where a test changes. Split again on the second tariff's thresholds **only when the first vote is true**. Keep strict upper boundaries one zhu below the next threshold. Within each resulting interval every executed comparison, call, write, vote and charge is constant. The value y itself remains symbolic. The counts cover 10000000001 possible balances independently for each profile and budget.

| Profile | First | Second | Intervals | Accepted balances | MET balances |
|---|---|---|---:|---:|---:|
| CACHED | aKF | bRE | 4 | 10000000001 | 0 |
| DIRECT | aRE | bRE | 7 | 55250000 | 55250000 |
| FLEX | aRE | bRF | 7 | 9999900001 | 55250000 |
| HIDDEN | aKE | bRE | 7 | 52000000 | 52000000 |
| OPEN | aRF | bRE | 4 | 9999990001 | 3250000 |
| REVERSE | bRE | aRE | 7 | 55250000 | 55250000 |
| RIGID | aRE | bKE | 7 | 3250000 | 3250000 |
| STALE | aRE | bKF | 7 | 10000000001 | 3250000 |
| STOP1 | aRX | bRE | 5 | 3250000 | 3250000 |
| STOP2 | aRE | bRX | 7 | 55250000 | 55250000 |
| SWAP | bRE | aRX | 7 | 55250000 | 55250000 |

An independent count follows from the agreement. Fresh exact matches occupy 3250000 balances on a and 52000000 on b. K can never fill a pair. A flexible first vote on a preempts all exact b matches. An X vote on a before b prevents every b match because the lower end of the b window already exceeds a's top threshold. The same X after b preserves every match. These arguments need no reported gas or observed counters.

### Charged work

A serialized ContractSto has 25 bytes excluding list elements. Add 21 per library, 7 per hook header and 13 per ordinary header. Thus A has 25+21+7+7+7×13+2×(33+30)+2×137+9=560 bytes. L has 25+4×13+2×6+2×2=93. Bind each edition to its entire encoded record, including address links. A cold load costs 32+ceil(size/64)R. Pay 41R at Ext A and 34R at Use L exactly once per transaction. Both This and any retry are warm. No ordinary function has an entry base.

| Component | C | R excluding loads | S |
|---|---:|---:|---:|
| Main E including 48 base | 77 | 1 | 0 |
| Main F including 48 base | 77 | 0 | 0 |
| Main X including 48 base, Boolean exit | 83 | 2 | 0 |
| Main X including 48 base, numeric exit | 82 | 1 | 0 |
| A dispatch K | 361 | 1 | 88 |
| A dispatch R, positive | 427 | 1 | 96 |
| A dispatch R, zero | 237 | 1 | 24 |
| L bridge | 17 | 0 | 0 |
| A quote after k balance tests | 132+39k | 5k | 64 |

Each balance literal costs 1C and ceil(22/32)=1R. ACTVIEW costs 32C and ceil(22/12)+ceil(8/12)=3R. The flat call has no list cost. The host filters the action's encoded size through extra9, giving zero additional charge. Thus **BAL costs 33C and 4R**. T adds 2C and 1R, LT and BRS add 4C. The quote also pays for a key, a quantity, a 128C PUT and the zero return.

For dispatch, each SGET hit costs 64C and 8S. Each SPUT costs 128C and 64S, including a repeated value. The opening assertion costs 69C. Pushing the key, reading Q, passing the argument, calling Use and dropping the result add 92C. R adds 66C and 8S. DUP and the zero test through BRS add 6C and 1R. The positive suffix adds 194C and 72S, the zero suffix 4C alone. This yields the three dispatch vectors. The bridge pays 16C for This and 1C to return.

Main pays 25C through Ext, 48C at settlement and 4C for E or F. Only NEQ adds ceil(2/24)=1R. X adds 6C and 1R for its prefix, then pays either the E suffix or 3C for the numeric exit. All bases precede vote classification. Ordinary returns, selection exhaustion and restoration add no other costs. Sum each attempt's four components, add both cold loads once and include 40J per attempt. No rebate applies.

For BACKR-0010 each attempt needs 77+427+17+249=770C, 17R and 160S. Both together need (1540,109,320)+80=2049 units. Changing only the second policy to X in BACKR-0061 adds 6C and 1R. The largest gross is thus 2056. Every component fits the caps (18009,6100,111911), and even at m=57 the minimum successful refund is (6527−2056)×500=2235500 zhu. Fee collection fits at y=0 as well. A rejection here always follows a business decision or typed status.

### Publication and observation

On acceptance with u=C+R+S+J, refund 500(B−u) before charging the fee. P closes at x−500u−10000 zhu. M receives 800010000 zhu with reward. Apply [BASE](../ACCEPTANCE.md) once, including the ID at the focal height, paid and credited fees of 1000000 u238 each, 50000u u238 of gas burn and the corresponding protocol loss. A and L keep zero HAC. No separate business burn, price, rebate or monetary dispatch arises. On rejection keep the preceding head, x, zero miner balance, original status and all prior counters. Publish no ID, fee, burn, refund, reward or selection event. The attempted gas remains evidence only.

In the [interval table](../hvm/resume-reads.tsv), slash separates attempts. The first token gives attempt number and selector combination. D and Q mark real status reads. `ylt10000T` reads P as U64 y and finds y<10000 true. The suffixes le, gt and ne likewise give the predicate, right operand and truth. put records a physical write. The first ret0 is the inner result forwarded by the bridge. R records the resumed Q read, K the saved operand. The final ret gives the ordinary dispatch result. T, F or U1 records Main's typed vote. The bases column lists the individual paid entries. The select bitmap is given only for a winning selection.

The kept token names A's physical Q and D, including both presence bits implicitly set. L stays empty. Lost writes carry attempt number and tariff. Omission of D in a lost token means it was never written. Effect counts retained passes only. Delta excludes fee and gas. In the [primary table](RDR.tsv), k×y denotes k separate balance reads. The first 69 cases use each interval's lower endpoint. RDR-070 through RDR-076 take DIRECT's upper endpoints and RDR-077 through RDR-078 complete the comparison at 4000000.

For an independent follow-up use a distinct funded ordinary signer Z with 100 HAC, m=57, the same fee and [Z,A]. At the surviving head plus one use an unwrapped Main `P1 CALLEXT(1,00000009) POP END`. Observe the U8 return before POP. Expect 10Q+D, including 10 on a sibling after rejection. The probe costs 75C for Main, 138C for peek, 41R for A and 16S for the hits. Its work is outside every candidate. Inspect the two typed keys separately and confirm the absence of any L status, including after a discarded attempt.

## Design review

A current quote, the selected operand and the dispatch are three separate observations. RDR-049 preserves a quote matching the order even as it dispatches only half the pair. Checking the quote alone would miss that breach. RDR-018 shows the converse risk of accepting any positive amount after a fresh read. A service that must supply a pair can bind the ordered quantity independently and compare the actual proposed delivery before accepting. Return type also matters. Using a numeric refusal for a repairable excess blocks the alternative that could supply the pair. The examples assume the specified signers and do not establish general caller authorization.

See [ENV](ENV.md), [RCL](RCL.md), [EDT](EDT.md), [AST](AST.md) and [GAS](GAS.md). Local declarations include `protocol/base/src/{action_runtime,types/transaction/billing}.rs`, `protocol/protocol/src/exec/{standard,gas}.rs`, `hvm/wire/src/{envfunc/requests,catalog/standard,rt/callsite/codec,rt/bytecode/mod,rt/contract/record,rt/gas}.rs`, `hvm/exec/src/{prices,comparison,builtin/values,builtin/control,builtin/logic,builtin/stack}.rs` and `hvm/src/{envfunc/balances,backend/host_actions,backend/services/status,backend/driver,contract/static_calls,contract/loader,machine/entry/returns,gas/schedule}.rs`.
