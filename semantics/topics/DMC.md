# DMC · Can both parties afford a receipt?

[84 primary examples](DMC.tsv) select from [660 accounting intervals](../hvm/drain-meter.tsv). Start with the obligation. A completed shipment must leave **both** acknowledgements. A redirected shipment requires only its sender's acknowledgement. A cancellation leaves no shipment and no acknowledgement. The payer has not agreed to any fallback after final selection. A tentative debit, an executed write handler and even a paid write are each insufficient evidence of delivery.

Use the [round 9 meter](../review/METER9.md), including prepayment, final settlement, an independent parent for every point and the readout on block rejection. All cases are conditional on admissible raw images. These are accounting predictions. There is no claim of an encoded fixture.

## DMC-R01 · The same order routed two ways

P has 100 HAC. Ordinary F and E, miner M and contracts A and B are distinct with no HAC. A holds the entire earlier valid issue of two atoms of serial 1025. No status or rent entries exist. Deploy two local parentless contracts before H, each 449…512 serialized bytes, including any inert, uncalled exports needed for the size class. A accepts earlier setup funding through a separate Payable. Each focal load is cold once at 32+8=40R. No IR. The two accounts have separate local hooks and no common code. No setup branch executes during the focal payment.

Use `Pad(n), S11[X,F]`. X is kind 19, inline A→B one atom. F is a plain kind 1 sending one zhu from P to F. Both possible children are valid in the tree. Pay 40J per tried edge. The direct form uses X as the first child. The host form uses a single kind 44 containing `PBUF(body) ACTION(19) END` instead. The body has 21+21+2+1=45 bytes. Each charge applies once.

1. Book both atom legs. Run A.PermitAsset (58) then B.PayableAsset (68). Each takes the appropriate typed asset arguments and ignores them. Each runs `PNIL NTCTL(defer) POP END`, paying 1C, (16C,8R), 1C and 1C, then 80C entry. A load failure inside an entry also attempts that base. Registration under Nil belongs to the current owner.
2. Direct success now needs 9×47=423J including the kind. A failed hook contributes no surcharge. Host prepays the literal at (1C,2R) before booking. Its ACTION step settles **after** the hooks at (48C,4R) plus 423R only on their joint success. On an unpaid host step the whole increment is absent. A successful step returning an ordinary operation error still propagates that error. END costs 1C on success only. Main attempts its 48C base in every case.
3. After an X selection the bitmap is 01. Drain B then A. Each warm Deferred runs `P1 P2 SPUT END`, paying 1C, 1C, (128C,64S), 1C and 80C. Stamp means present key 01 at the specified owner with typed U8(2). The status key and value each cost 32S. Other keys and the issue are invariant. Both calls accept Nil.

For **stamp**, direct full cost excluding n is (670,96,128)+463=1357. Host adds 98C and 429R and removes 423J, giving 1461. A full direct payment requires n≤min(6004,B−1357). Host requires n≤min(5575,B−1461). All increments are nonnegative and these programs have no rejection vote. The inequalities suffice as well as being necessary. At m=57 the direct limit is 5170. At m=99 both have ample total funds and their 429-unit difference in R remains.

## DMC-R02 · Refuse before closing the selection

In **cancel** and **retry** only, B's synchronous END becomes `PTRUE RET` for one additional compute. The true takes effect after its base. A refusal reaching the selection removes X, the two registrations and their seen keys. It leaves both loads and the charges. F then needs one edge. The host skips END on the refusal but still needs the ACTION step without the surcharge and the Main base. A payment failure at either stops the alternative.

In **retry**, replace F with a direct Y paying A→E the same atom. Y pays its own 423J after a fresh warm A.Permit. E is ordinary. A's second registration survives exactly once and A alone writes. Either second choice has bitmap 02 on success. Full costs excluding n are as follows.

| Route | Cancellation | Redirection |
|---|---|---|
| Direct | (249,96,0)+80=425 | (559,104,64)+503=1230 |
| Host | (346,102,0)+80=528 | (656,110,64)+503=1333 |

The second choice is binding. For example at m=57 direct cancellation can use the full R allowance through n=6004. Redirection still needs a new 40J edge, another Permit, a surcharge and one drain, so its last success is n=5297. A lost registration cannot satisfy that shipment.

## DMC-R03 · Refuse during final settlement

**Bno** and **Ano** change only the specified Deferred's END to `PTRUE RET`. The charged write precedes the vote. Both payments have passed selection. After an affordable Deferred base, the true is a terminal status failure. No fallback can run. On Bno, A is never drained. On Ano, B has already finished. For direct Bno the fully paid failure is (460,96+n,64)+463, direct Ano gives (671,96+n,128)+463. The host difference is again (+98,+429,0)−423J. A resource failure before classification suppresses the vote. All these candidates preserve the same parent despite three distinct receipt histories with zero, one or two paid writes.

## DMC-R04 · Place one rental in the queue

**A5220** or **B5220** changes only the named owner's Deferred to `P1 P2 PU16(p) SNEW END` with p=5220. The rented receipt is exactly (height H, live 2100p, recovery 0, U8(2)) under rent key 01. At H+1 project 21 fewer live units, before any physical rewrite. The other receipt stays a status stamp. Compute is 3+64+1+80=148 for this entry, storage 1024+21p. Full direct demand becomes 1357−211−64+148+1024+21p=2254+21p, leaving exactly 37 units at m=99. Host demand exceeds even the empty-pad budget by 67.

Order leaves the endpoint and required total unchanged **when affordable**. At n=119 and m=99 the direct A5220 has paid the B stamp before trying the rent. B5220 has paid the rent before trying A's stamp. Record the last instruction paid as well as the first one that failed. Both leave the parent without receipts.

## DMC-R05 · Which bound reports failure?

**A5277** and **A5278** increase p. B already charged 64S. At 5277, S would be 111905 and fits alone, but the total fails. At 5278 it would be 111926. Test S before the transaction total. Both failed SNEW increments contribute zero. The remaining 80C base can still fit. Compare the full low-n paid vectors, which are equal within each route. The first reported constraint distinguishes the two terms. A storage threshold in this example cannot be diagnosed from the state or the aggregate burn.

## Reading the evidence

Each interval includes the failed charges in chronological order under `misses`. Prefix M denotes the Main around X and A2 denotes the retry Permit. DB and DA are Deferred. A failed host step can supersede an earlier hook error in the returned diagnostic. The first unaffordable increment remains the chronological `stop`. A paid entry base has + and an unpaid one has ~. Pad always settles and is omitted from these traces.

`booked` lists tentative legs even when restored. `loaded` lists paid cold records. `registered` lists paid Nil registrations before drain or terminal unwind, deleting the first pair on a successful catch. It is a history during drain. `entered` lists attempted callbacks, `wrote` their paid writes. An unpaid put or new may have reached its provisional write handler. Only ACCEPT publishes. AB means A=1,B=1,E=0. AE means A=1,B=0,E=1. F preserves A=2,B=E=0 and credits F a zhu. Absent atom slots stay absent. NONE preserves the parent entirely.

A second arithmetic check uses direct stamp at m=57. At n=5250 A can finish END but cannot pay the base. At 5251 END loses by one. At 5252, SPUT needs 192 with 191 left. Its 80 base still fits through 5363. At 5364 even that base fails. See [DMC-081 through 084](DMC.tsv). No write is published at any of these points.

## Design review

A sender can specify a route, the precise receipt types and a maximum acceptable rent term. Estimating cost from the net quantity alone loses the resource dimension. If cancellation is a promised service, the customer needs to know which refusal is still actionable and whether another selection edge is affordable. An operator reconstructing a failed shipment should retain the gross bill by step and annotate both local and published receipts. The business requirement for two acknowledgements follows from the shipment agreement. Unrelated contracts can choose a different agreement.

Local anchors include [CAP](CAP.md), [CBK](CBK.md), [CLR](CLR.md), `hvm/src/backend/host_actions.rs`, `hvm/src/backend/services/status.rs`, `hvm/src/machine/entry/{invoke,scope,returns}.rs`, `hvm/src/machine/instance.rs`, `hvm/src/gas/{settlement,schedule}.rs` and `hvm/wire/src/rt/gas.rs`.
