# RSP · Can a second proof spend a confirmed grant?

In [RSP-014 and RSP-032](RSP.tsv) the merchant receives 8000 zhu, P receives 2000, both contract keys show the promised 8000, and even the gas bills agree. Only RSP-014 fills the order. The first attempt in each case lost its entire group. One retry names the purchase and the other names a competing order.

The [82 histories](RSP.tsv) and [154 local intervals](../hvm/grant-reuse.tsv) are **ASSUMED MODEL** predictions. They use the local declarations, an independent agreement and conditional funding and byte bindings. No deployment, run or historical match is claimed.

## The grant and its evidence

Grant exactly one purchase B. Either transaction may deliver it. One delivery comprises an 8000 zhu transfer from script X to merchant V, an associated 2000 zhu reimbursement from X to sponsor P and a confirmed receipt at V for that payment. No other draw or reimbursement is authorized. Use the retained request, transfer and callback history to assess fulfillment. A repeated B is an overpayment. A payment against a rival request leaves B due even at the same face value. In this alphabet the witness byte and amount identify the request in the agreement. It supplies no independent proof of authority.

Use chain 0 and full checks at H=900000 with an independently valid parent at 899999. P and miner M are ordinary addresses. M starts at zero. V is an existing version 1 contract with revision zero, no parents, libraries, ordinary functions, other abstract entries, status keys or opening HAC. X is a version 5 script funded with 30000 zhu. All four principals differ. Fix P and V, commit the lock below to X once and **reuse that X and that edition of V throughout each history**. Start every history from its own parent. Even the two largest draws together leave X with 10000.

Use two fresh type 3 transactions, one inline main P and its valid signature in each, distinct valid times and identities, zero marks, raw code configuration zero, fee 10000 zhu (`f40101`) each, ample block capacity, no extra9, rebates, explicit burns or unrelated actions. Rebind signed fields when changing the input. Each block starts with its own valid reward to M. A J cut joins both transactions at H. A C cut confirms the first at H and attempts the next at 900001. Stop on first failure. No program reads height, miner, transaction identity or gas.

Each request expands to top-level **W, S11[S22[T,A],Z]** in that order. W is kind 46, empty library list and proof path, the same lockbox bytes and the request's one-byte witness. Omit W entirely on step 2 of OMIT. Sij is kind 25 with minimum i and stopping count j. Use direct actions with inline addresses. T is kind 14 from X to V. A is kind 13 from X to implicit P for 2000 zhu (`f30102`). Z is kind 44 Main with only END. A is attempted even after a recoverable T refusal.

| Request | Witness | T amount in zhu | T bytes | Agreement |
|---|---|---:|---|---|
| B | aa | 8000 | f30108 | Authorized once |
| C | bb | 8000 | f30108 | Rival at the same face value |
| F | bb | 6000 | f30106 | Smaller rival |

Every step 1 requests B. Every profile uses its own fixed entries for both steps. K is the script lock, Y is PayableHAC, D is Deferred. Local window L is [500000,4500000], wide window W64 is [4294967296,4298967296] and star means the literal [0,10000002000]. Bounds are inclusive. A star still executes a full read and two comparisons.

| Profile | Step 2 | K window | Y body | Y window | D body | D window |
|---|---|---|---|---|---|---|
| ONCE | B | L | GateY | * | CopyD | * |
| DRAIN | B | L | PlainY | * | GateD | * |
| REPLAY | B | L | PlainY | * | CopyD | * |
| RIVAL | C | L | GateY | * | CopyD | * |
| BLOCK | F | W64 | GateY | * | CopyD | * |
| REPLACE | F | W64 | PlainY | * | CopyD | * |
| FREEZE | F | W64 | PlainY | * | FirstD | * |
| OMIT | B without W | L | GateY | * | CopyD | * |
| EARLY | B | L | PlainY | [1000000,2500000] | CopyD | * |
| VETO | B | L | PlainY | * | CopyD | [1002000,2502000] |

## Bind the programs

Use the exact [PIV pieces](PIV.md#exact-programs) named Read, Outside, Other, Receive and Confirm. Substitute the same 21-byte P and V wherever called for. Each Read pushes the 22-byte request P followed by Fold64 serial 1 and calls ACTVIEW 03, kind 0603 BalanceFungible. Expect exact U64 zhu. In each Outside replace the two eight-byte unsigned big-endian literals with that entry's bounds. For W64 the low literal is `0000000100000000`. Outside gives the Bool (balance < low) OR (balance > high). Other uses tuple item 2 and returns true only for a destination different from both P and V.

Define **Spent** as P2 SGET TNIL NOT (`26 97 38 a8`). V owns one-byte keys 01 for receipt r and 02 for confirmation d. A missing key gives Nil. Spent returns true iff d is present. Receive extracts the exact T amount bytes, puts them in r, registers defer(Nil) for V with explicit empty scope, and pops the result. Call that registration Q. Confirm copies r to d with P2 P1 SGET SPUT. Concatenate in the following order with OR = `a1`, RET = `ee`. The FirstD branch `e4 04` consumes the Bool and on true skips exactly Confirm's four bytes from the end of its operand.

| Body | Program | Bytes |
|---|---|---:|
| K | Other Read Outside OR RET | 108 |
| PlainY | Receive Read Outside RET | 63 |
| GateY | Receive Spent Read Outside OR RET | 68 |
| CopyD | Confirm Read Outside RET | 58 |
| GateD | Spent Confirm Read Outside OR RET | 63 |
| FirstD | Spent BRS(+4) Confirm Read Outside RET | 64 |
| Z | END (`ef`) | 1 |

K receives (Bytes witness, U16 kind, Address destination, Bytes amount, Nil). Neither kind, witness nor amount affects its vote. Y receives (Address X, Bytes amount). D starts with Nil under the operands. In GateD the original spent Bool stays below both copy operands. The final OR uses that earlier answer even if Confirm has just replaced d. FirstD consumes the answer in the branch. It never treats a hit itself as a refusal. Z starts empty and returns Nil.

## RSP-R01 · Consume the grant in the receiver

Reserve before actions. Let y be P's balance just after this transaction's reserve. Book both HAC legs before each hook. Every spend from X first looks up its transaction's W. K on T reads y. On false invoke Y, which also reads y, after writing r and placing Q. A true K or Y vote after settlement reverts the child. Restore its debit, credit and tentative event, including the previous r, Q and uniqueness record if Y ran. False merges the child into S22. A's K sees y+2000 including its own provisional credit. There is no receiver at P.

Both successes close S22 and S11 with 03 then 01. Skip Z. Only a surviving Q reaches D, where P still has y+2000. A false D confirms the pair. With fewer than two successes undo S22 including any previously merged child, then select Z with outer bitmap 02. No callback runs. W predates selection. It remains available for A even after T refuses. Already charged work survives each local reversal.

At y1=1218500 ONCE pays B and records d. For equal reserves the next opening is y2=500000. In RSP-012 the retry overwrites r and registers Q on a newly cold V. The old d makes GateY vote true despite an in-range read. Restoring the old r also removes Q. A qualifies at 502000 but cannot keep the group. Both transactions settle and exactly one purchase stands. At y1=4498001 in RSP-014, the very first A sees 4500001. Losing T at group exit removes its registration before d can be written. The second B pays at y2=3973501.

## RSP-R02 · Move the quota check to Deferred

DRAIN moves Spent from Y to D. Compare RSP-012 and RSP-018. In the latter, both second transfers succeed. GateD reads the first d, copies the new r over it, reads P at 502000 and returns true. A true Deferred vote is a Fault at D.status after RET and the entry base. The selected branch and provisional bitmap disappear. Z cannot reopen.

In RSP-019 and RSP-020 both attempts cost 1421 then 1445 gross units. With J the second fault removes the paid invoice and restores P to 5263500. With C the first invoice remains confirmed, P holds 4545000 and M holds 800010000. The local second transition is GRANTY-0028 in both cases. Its after state B describes the surviving local prefix, which still requires the block decision.

## RSP-R03 · Reuse a confirmation

REPLAY ignores d at admission and copies r on every drain. At y1=1183499 the second T sees 499999. One more zhu reaches the lower bound and permits both payments in RSP-024. The two writes leave one r and one d with their original bytes. Reconstruct X=10000, V=16000 and reimbursements of 4000 independently. Both attempts used fresh proofs and distinct identities. Copying an identical amount supplies no count of payments.

## RSP-R04 · Use a rival order of the same size

At y1=4498001 the lost first group in RIVAL leaves d absent as in ONCE. In RSP-032 the rival witness bb is registered. The lock checks only destination and balance. V accepts the available grant, collects 8000 and sets both keys to f30108. The published principal balances, receipt bytes and work match RSP-014, including P=6518501 and M=800020000. Only the retained request tells NB apart from NC. In RSP-031, one less opening zhu would have kept the first payment and blocked C.

## RSP-R05 · Restore, replace or keep the earlier confirmation

Take x=4299230796 with both gas bytes 57, giving y1=4295967296. The first request pays in each policy. The next transaction attempts F with witness bb. Its receiver writes f30106 over f30108. These outcomes use J.

| Case | Policy | y2 | Gross 1,2 | Published X,V | r,d in thousands of zhu | Order |
|---|---|---:|---|---|---|---|
| RSP-039 | BLOCK | 4295248796 | 1421,1053 | 20000,8000 | 8,8 | BN MET |
| RSP-045 | REPLACE | 4295283796 | 1351,1351 | 12000,14000 | 6,6 | BF MISS |
| RSP-051 | FREEZE | 4295248796 | 1421,1099 | 12000,14000 | 6,8 | BF MISS |

BLOCK reads d at Y. Undo F restores r and V before A begins, so the provisional debit of A leaves X at 18000. Losing A at group exit restores 20000. REPLACE admits F and copies its receipt. FREEZE admits F but branches over the copy. The 8000 confirmation still looks valid beside the new 6000 receipt. In RSP-054 the earlier B instead loses its group. The same FirstD body finds no prior d and must copy 6000.

## RSP-R06 · Lose the proof at the transaction boundary

OMIT has no second W. Neither cache warmth nor a previous successful script authorization can supply it. At y1=718499 the second reserve is one zhu short. At 718500 it fits exactly. In RSP-056 the debit and credit of T precede W.lookup. The missing registration faults before the lock can reject on the zero balance. Record only two paid edges. Skip A, Z and all entries. The earlier confirmation survives the cut. Compare RSP-057 and RSP-058 for a joined and split loss at a fully funded second opening.

## RSP-R07 · Place a balance refusal before or after fallback

EARLY and VETO require the same y for a completed draw. The Y window applies to y and the D window to y+2000. At y1=2500001, EARLY writes r and registers before Y refuses. A qualifies alone, loses its group and Z closes the first transaction. At y2=2010501 a fresh B can pay. VETO at that first opening instead confirms provisionally then faults at 2502001. No second attempt follows. Compare RSP-069 and RSP-080.

In RSP-077 a confirmed B survives a second D veto at 1001999. In RSP-078 one more opening zhu gives the exact lower bound at that read. Both draws now persist. An accepted second block can change a fulfilled grant into a duplicate payment.

## Reconstruct the local meter

C, R and S count compute, resource and storage. J in the meter is a transaction charge independent of the cut symbol. Add all four for gross U. Entry totals include bases before cold load. Let q=1 for a present d and 0 for absence when Spent runs.

| Entry | C | R | S |
|---|---:|---:|---:|
| K | 124 | 21 | 0 |
| PlainY | 276 | 21 | 128 |
| GateY | 346 | 21 | 128+24q |
| CopyD | 320 | 9 | 152 |
| GateD | 390 | 9 | 152+24q |
| FirstD miss | 390 | 9 | 152 |
| FirstD hit | 196 | 9 | 24 |
| Z | 49 | 0 | 0 |

- Count one C per instruction except logic, ordered comparisons, equality and BRS at two, NTCTL at 16, ACTVIEW at 32, SGET at 64 and SPUT at 128. Add 64 for K, 80 for Y or D and 48 for Z after each body even on a classified refusal.
- Read costs 33C and 4R including 1R for PBUF and 2+1R for request and reply. Outside adds 12C and 5R. Other adds 12C and 12R. Receive adds 150C and 12R. Each DUP and PBUF costs 1R, SWAP 2R, ITEMGET 3R on the lock tuple or 2R on the receiver tuple, each address NEQ 2R and Q 8R. See [PIV](PIV.md) and [the balance review](../review/READS11.md).
- SPUT charges 32S per key and value byte, hence 128S even for the same three bytes. SGET charges 8S per returned byte, hence 24S on a hit and zero on Nil. Confirm adds 194C and 152S. Spent adds 1+64+1+2=68C and 24q S. Add 2C for its OR or branch. FirstD on a hit skips all of Confirm.
- V stores Deferred then PayableHAC (decimal 50 and 65). Header, list counts and extension take 10+7+8 bytes. Two records add seven framing bytes each. Add the two body sizes to obtain 160, 165 or 166 bytes. First Y per transaction adds 32+ceil(size/64)=35R. D hits the warm edition. K and W incur no load.
- Each attempted selection edge costs 40J before the child mark. No top-level edge is charged. Two edges reach W.lookup, three reach D, four include Z. Budget, warmth, W, Q and the seen set are transaction-local.

| Local path | C | R | S | J | U |
|---|---:|---:|---:|---:|---:|
| Missing W | 0 | 0 | 0 | 80 | 80 |
| No Y, Z | 297 | 42 | 0 | 160 | 499 |
| PlainY, Z | 573 | 98 | 128 | 160 | 959 |
| GateY miss, Z | 643 | 98 | 128 | 160 | 1029 |
| GateY hit, Z | 643 | 98 | 152 | 160 | 1053 |
| PlainY, CopyD | 844 | 107 | 280 | 120 | 1351 |
| One Spent miss, D copies | 914 | 107 | 280 | 120 | 1421 |
| GateD hit, veto | 914 | 107 | 304 | 120 | 1445 |
| FirstD hit, no copy | 720 | 107 | 152 | 120 | 1099 |

All paths fit 18009C, 6100R and 111911S. Even 500(6527−1445)=2541000 zhu of unused reserve covers the fee after refund. No path debits P for a purchase.

## State and trace dictionary

ROOT has empty history. Append N for a successful Z or B, C or F for a paid request. Only N and B can feed step 2. On rejection append nothing. Keep the ordered history even when physical fields coincide. The table gives persistent business state outside P and [BASE](../ACCEPTANCE.md). Each 8 and 6 in status denotes Bytes f30108 and f30106 respectively. A dash means absent.

| State | X | V | Cumulative business credits to P | r | d | Goal |
|---|---:|---:|---:|---|---|---|
| ROOT, N, NN | 30000 | 0 | 0 | - | - | MISS |
| B, BN, NB | 20000 | 8000 | 2000 | 8 | 8 | MET |
| NC | 20000 | 8000 | 2000 | 8 | 8 | MISS |
| NF | 22000 | 6000 | 2000 | 6 | 6 | MISS |
| BB | 10000 | 16000 | 4000 | 8 | 8 | MISS |
| BF in REPLACE | 12000 | 14000 | 4000 | 6 | 6 | MISS |
| BF in FREEZE | 12000 | 14000 | 4000 | 6 | 8 | MISS |

X + V + cumulative business credits to P = 30000. Derive each grant use from retained paired transfers with their request. One B needs one confirmation and no rival, duplicate or extra reimbursement. No other key changes. Assess the order again at publication.

Read [grant-reuse.tsv](../hvm/grant-reuse.tsv) as follows.

- Fix profile, step and before. Choose the inclusive [lo,hi] containing **this step's y**. Substitute y in every formula. State never carries numeric y. Look up step 2 only after step 1 accepts and the next reserve succeeds.
- Book gives provisional X, V and P's gain above y before each authorization lookup. KT and KA are separate lock entries. The labels lo, in and hi in reads mean comparison results (true,false), (false,false) and (false,true). Spent can also refuse an in-range balance.
- Edges TA, T, A and Z give tried children with TA naming S22. Bitmap 03+01 records the selected pair before drain and 02 the surviving fallback. Cache c and w mean cold and warm. Status records puts, gets, Q+ registration, Q- drain and the skipped copy. Drain gives the actual D Bool. Capture selection and transfer events where enabled.
- Lost lists undo order. Each transfer includes both legs and its event. TrQ includes receipt and registration. The suffix after @ identifies the lock K, receiver Y, group TA, missing W or late D. TrQAd@D loses both transfers, writes, drained callback effects and provisional selections. Restore prior bytes including absence.
- Effect identifies payment, fallback, missing proof or veto. Delta is only the retained increment to P from this request. Kept gives X, V, r, d at after. Goal describes that local history, including the earlier payment on a rejected retry. A rejected block also loses every earlier transaction at that height.

## Derive the bands and cash positions

For K window [l,h], T checks y and A checks y+2000. Cut at l−2000, l, h−1999 and h+1. Below the first both votes are low. Then A alone qualifies. The pair can pass on [l,h−2000]. Next T alone qualifies at the lock and finally both votes are high. EARLY and VETO each add 1000000 and 2500001 after shifting D by 2000 where relevant. Every comparison is fixed on each band, and the only old-key predicate depends solely on before. W omission stops earlier. Keep distinct restoration orders and comparisons. Outer cuts 0 and 10000000001 complete the partition of all integers 0 through 10000000000 per local state.

Seven profiles each contribute 5 bands for each of ROOT, N and B. OMIT contributes 5+1+1. EARLY and VETO each contribute 7+7+7. Of 154 intervals, 145 accept, seven reject at D.status and two reject at W.lookup. Some second intervals require different funding conditions from the primary cases.

For m=57,58,99 independently use allowances 6527,6984,111911 and reserves E=3263500,3492000,55955500 zhu respectively. Every signed bill exceeds 20 bytes and the 500 zhu floor applies. For opening x before step 1 use

    y1 = x − E1
    cost = 10000 + 500U − delta          on local acceptance
    y2 = y1 + E1 − E2 − cost1           with no intervening activity

Negative y stops that step at reserve with zero VM or selection work. Restrict local lookups to the stated domain. Primary cases use 57 twice. Observe starts with attempted trace IDs, opening and cut. RESERVE replaces the second ID for a shortfall. First rejection gives only one ID. Next refers to an independent comparison from its own parent.

These ranges use any **equal** byte pair with no intervening activity. Let w=4294967296. Both columns give inclusive y1 intervals. The last adds only split histories where second rejection preserves the confirmed purchase. No joined rejection can retain a purchase.

| Profile | Both accept and published MET | Additional split MET on rejection |
|---|---|---|
| ONCE | 718500–4757500 | 500000–718499 |
| DRAIN | 718500–1218499, 4498001–4757500 | 500000–718499, 1218500–4498000 |
| REPLAY | 683500–1183499, 4498001–4757500 | 500000–683499 |
| RIVAL | 718500–4498000 | 500000–718499 |
| BLOCK | w through w+3998000 | - |
| REPLACE | w through w+683499 | - |
| FREEZE | w through w+718499 | - |
| OMIT | - | 500000–4498000 |
| EARLY | 1000000–1683499, 2500001–2989500 | - |
| VETO | 1000000–1183499 | 1183500–1683499 |

For each accepting first band [a,b], a second band [c,d] for its after state intersects on [max(a,c+cost1), min(b,d+cost1)]. Below cost1 the second reserve fails. The first B costs 718500 under GateY or GateD. The retry can first reach T's floor at 1218500. DRAIN then vetoes through 4498000. Above this the first group falls away. A Z with PlainY costs 489500 and a Z without Y costs 259500, so a retry first exceeds its paired ceiling at 4498000+259500+1. EARLY loses the first draw through Y just above 2500000 and can retry through 2500000+489500.

## Publication

For k retained transactions in j confirmed blocks using total retained work U, P closes at x + sum(delta) − 500U − 10000k. Return sum(E) − 500U before the respective fees. M closes at 800000000j + 10000k. Add 1000000k u238 each to fees paid and credited, zero legacy burn and 50000U u238 each to gas burn and protocol loss. Apply BASE once. Record each surviving identity at its actual height. A dropped block loses all its IDs, transfers, keys, events, reward, refunds, charges and totals. A cut leaves earlier confirmed records intact. The retained head is 899999+j. Check that P+M+X+V+500U equals x+30000+800000000j. The primary cases comprise 59 acceptances with 28 MET and 23 rejections with seven MET after publication.

## Design review

A spent marker can suppress a duplicate in this two-step alphabet. A rival can still use the grant when the first attempt leaves no marker. The application needs an authenticated order binding the permitted source, recipients, quantities, asset and request. A single amount slot cannot prove how many transfers survived or which order consumed a grant. Record that association durably and choose the refusal site to match the desired recovery scope. Immediate refusal lets Z settle. A late fault can erase a sound payment at the same height. These programs illustrate the distinction and are unsuitable for custody.

Compare [SGX](SGX.md), [PIV](PIV.md), [AST](AST.md) and [the evidence standard](../ACCEPTANCE.md). Local anchors include `protocol/base/src/action_runtime.rs`, `protocol/protocol/src/{params/mod,actions/transfer/execute,exec/standard,exec/gas}.rs`, `hvm/wire/src/rt/{contract/record,bytecode/mod,gas}.rs`, `hvm/exec/src/{prices,builtin/logic,builtin/control}.rs` and `hvm/src/{action/p2sh,envfunc/balances,backend/services/status,state/status/operations,gas/schedule,machine/transaction,machine/hooks/mod,machine/hooks/p2sh,machine/entry/invoke,machine/entry/returns,machine/runtime/deferred,native/control/defer}.rs`. Actual address bytes, deployment and funding history, proof commitments, signed encodings, rule version and capture of discarded work require independent evidence before any mainnet verdict.
