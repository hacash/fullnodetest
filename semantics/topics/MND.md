# MND · Who is owed after a change of beneficiary?

A holds 4 HAC already earned by O. O and N agree that **future** bills go to N. A receives another 2 HAC. A transaction signed by the sponsor and two trustees then requests 4 HAC for N. [MND-004 and MND-005](MND.tsv) predict acceptance in both cases. One contract refuses the payment. The other pays N and records the old bill as closed, leaving 2 HAC to cover 6 HAC of unpaid bills.

The [84 primary cases](MND.tsv) select from [960 histories](../hvm/mandates.tsv). All are ASSUMED and MODEL. The agreement, checks and remedies are application choices. The HVM questions concern signer visibility, authority of the paying contract, status, callback timing and publication. These predictions need independent bindings for the parent, programs, charges and activation window.

## MND-R01 · Preserve the creditor of each bill

Start each history at H=900000 on chain 0 with full validation. Ordinary P sponsors all three transactions. O and N are beneficiaries, X,Y,Z are trustees, F receives fallback payments and B mines each block. All are distinct ordinary signers, with valid nonzero addresses. A is a separate deployed contract with no parents, edits or libraries. P has 100 HAC, O,N,F and the trustees have zero. Before H, P funded A with 4 HAC through a one-time PayableHAC path that initialized b and x to 1 on an empty table. This prior confirmation survives every outcome.

All status keys are single ASCII bytes and every value is U8. Tag 1 identifies O, tag 2 identifies N. Only b and x exist at the start.

| Key | Meaning |
|---|---|
| b | Beneficiary of the next booking |
| x, y | Creditor at booking of the old 4 HAC bill and the new 2 HAC bill respectively |
| p | Last proposed payment retained by A, encoded as ten times the requested party tag plus the face amount in HAC |
| r, s | Party actually paid on x or y respectively. Absence leaves an existing bill open in the program |

Order three separate type 3 transactions **M, J, T**, with fresh identities, valid times, gas_max=99 and fee 10000 zhu each. P is always main. Place a top-level RequiredSigners with exactly the listed extras before the selection in M and T, and none in J. Supply exactly the full required signatures on each independently bound body. All voter profiles pass admission. [SIG](SIG.md) covers origin and static admission separately. Use short admitted raw programs, adequate resources, zero marks on kind 44 Main and inline transfer addresses. No rents, rebates, logs, intents or unrelated effects. S11 means AstSelect(1,1) with two children tried in order until one succeeds.

1. M attempts to change b under the joint approval below. A successful change never edits x.
2. J is a direct kind 1 P→A 2 HAC. PayableHAC checks Address P and Bytes f80102 after credit. Read b and the absent y, then write y=b and accept with Nil. A now holds six. J needs no new signature from either beneficiary. Its creditor comes from the surviving state of M, even in the same block.
3. T selects one bill by its unique face amount. O4 and N4 ask for x, O2 and N2 ask for y. The letter is the proposed recipient. Neither beneficiary signs T. Settlement requires a fresh trustee quorum on T and payment to the creditor of that particular bill.

Under a retained change, the valid requests with quorum are O4 and N2. Without the change they are O4 and O2. O's two claims in the latter case are separately payable. Cash delivered on one bill cannot be credited against the other.

## MND-R02 · Consent in M and its lifetime

M uses address table [P,A] and S11[Main, direct P→F 1 zhu]. Main calls Ext.Edit slot 1, A.rotate(), an external ordinary function of zero declared inputs taking packed Nil and returning Bool. Require TxMainAddr=P and SGET b=1. Query CheckSignature for O then N, SigsetCount on [X,Y,Z] and SigsetAtLeast on that list with threshold 2. Evaluate all four even on failure. Always check count and threshold for consistency.

| Mandate | Extras in M | O,N | Count | A.rotate result | Surviving M effect before any later block loss |
|---|---|---|---:|---|---|
| joint | ONXY | 11 | 2 | Write b=2, return false | b=2 |
| veto | ONXY | 11 | 2 | Write b=2, return false | b=1 and F gets 1 zhu |
| short | ONX | 11 | 1 | Return true | b=1 and F gets 1 zhu |
| noO | NXYZ | 01 | 3 | Return true | b=1 and F gets 1 zhu |
| noN | OXYZ | 10 | 3 | Return true | b=1 and F gets 1 zhu |

The ordinary return is data. Main forwards the Bool as its own exit, except in veto where Main deliberately returns true after the successful call. A true Main exit restores the whole first child before paying F. Thus MND-013 and MND-014 book y=1 and later pay O two in both cases. Only 013 made and lost a write to b. It adds C128 S64 for that write. In 015 and 016 the greater trustee count still cannot supply the missing beneficiary's consent.

The active b is the durable instruction. The individual signatures, signer count, call result, registrations and volatile state of M are unavailable as votes in later transactions. This remains true with no intervening confirmation. A program may choose to rely on b for another purpose. Review that choice independently.

## MND-R03 · Fresh authority to pay

T uses S11[Main, direct P→F 2 zhu]. In Edit at depth zero Main issues exactly one kind 14 ACTION from A to the proposed recipient. Use one 45-byte body ending in f80104 or f80102. After the provisional debit and credit, A.PermitHAC receives the destination Address and exact Amount Bytes. It verifies TxMainAddr=P and the two allowed addresses and amounts, writes p, then registers A.Deferred with defer(Nil) once. There is no recipient hook. Neither an ordinary function nor a callback dispatches an ACTION.

Run one eligibility check per T at the point chosen below. Read b, the selected booking tag and its payment marker. Require the booking present and marker absent. These conditions hold for every focal T. Count [X,Y,Z] and independently query its threshold 2 again, using the same layouts as in M. The two release profiles YZ and Z give (2,true) and (1,false). Neither result depends on M, J or the active creditor.

| Program | Party tested against the request | Quorum used to decide |
|---|---|---|
| LOT | Tag of the selected bill | T threshold |
| LIVE | Current b | T threshold |
| CARRY | Tag of the selected bill | T threshold **or** b=2 |

Compare the party first, then the effective quorum. Compute both even if one fails. Require both. LOT expresses the agreement. In MND-029 and MND-031 the count in T is one in both cases. LOT refuses and CARRY releases four to O because an earlier change survived. No stale signature needs to appear in the host result for this to happen. In 038 and 040 the same choice changes a payment of two to N.

## MND-R04 · Can a refusal still select a fallback?

- **NOW** checks in Permit after registration. On failure return Bool(true). Undo both balance legs, the write to p and the registration. Main cannot finish normally. S11 pays F two zhu and no D runs. Retain the attempt costs. On success Permit returns Nil.
- **FINAL** always returns Nil at Permit. Under either timing, after a successful ACTION Main returns Nil and the first selection child wins. A.Deferred (D) runs with Nil and reads p to reconstruct the requested bill and recipient. Only FINAL performs the eligibility check here. Under NOW a reached D already has approval.
- Every reached D writes the proposed tag to r for four or s for two. Do this even on a failed FINAL check, after computing the vote. Return Nil for approval and Bool(true) otherwise. A late refusal rejects the block. The provisional marker, p, payment and selection disappear. F cannot receive a T fallback at this point.

Compare 004 and 044. Both provisionally pay N four and write p=24. In 004 the registration is lost and F gets two zhu. In 044 D writes r=2, rejects and leaves F empty. Both retain b=2, x=1, y=2 and all six HAC in A. In 045 the same late site accepts an actual diversion under LIVE.

## MND-R05 · Locate the first difference

Independently reconstruct the creditor from booking order and M's disposition, then intersect T's own signer set with the trustee list. Compare the program with LOT at the **same** check time and cuts. The matrix records the first changed eligibility input as `first_difference`, even if the final route agrees. A dash means equal inputs. `ideal_T` is the agreement's path. A denial of an eligible claim gives `denied`, payment to a different creditor gives `divert`, and payment without fresh quorum gives `stale`. These labels describe the application.

- MND-053 and MND-054 reject the same request for O. LOT finds the right party, LIVE the wrong one. Both lack quorum. In 056 and 058 the wrong party masks CARRY's extra authority. Collect the actual operands and both checks before combining them.
- In 055 and 064 CARRY pays the creditor in full despite missing approval. Count the bill as discharged and record the entire unapproved amount separately. A compliance failure and an unpaid debt have different remedies.
- In 005 the payment marker r=2 attests to a payment on x to N. N is still owed two on y and O is still owed four on x. No right of recovery from N is assumed. The cash shortfall is four even though A+O+N equals the full six. There is no second four in custody to pay O.

For each retained bill, add its face amount to its booked party's dues unless that same party received the face amount **on that bill**. Verify actual transfers as well as markers. The matrix shows the resulting O and N dues and their sum less A's HAC as the shortfall. Exclude F, fee and gas from the bills. A recovered or rejected request discharges nothing.

## MND-R06 · Confirmation and recovery

The first cut bit controls the boundary after M and the second the boundary after J. A one confirms the block and advances a height. A zero continues the same candidate. An accepted T confirms the last block. Otherwise retain only the prefix through the last 1. For any retained transaction use H plus the number of preceding ones for its existence height. Every confirmed block has one independent reward. Compare the same FINAL refusal on a request for N4 under LOT.

| Case | Cuts | Retained | Blocks | b,x,y | A in HAC | O,N due in HAC |
|---|---|---|---:|---|---:|---|
| 065 | 00 | None | 0 | 1,1,∅ | 4 | 4,0 |
| 067 | 01 | MJ | 1 | 2,1,2 | 6 | 4,2 |
| 069 | 10 | M | 1 | 2,1,∅ | 4 | 4,0 |
| 044 | 11 | MJ | 2 | 2,1,2 | 6 | 4,2 |

From the actual surviving head, make independent follow-ups at H plus the retained block count. Use fresh P,Y,Z signatures and two external View readers at A, one per bill, each called through Main with packed Nil. Return U8(0) for unbooked, U8(3) for closed, otherwise the policy's eligible party tag with fresh quorum. Inspect the result as ordinary data, then exit Main successfully. These are `x_probe` and `y_probe`. A closed bill can be observed even when insufficient cash would prevent a direct retry from reaching Permit.

Where y is absent, a fresh J on an independent continuation books y=1 after 065 but y=2 after 069. After 077, J is already confirmed. Retry O4 with YZ and a fresh identity. The veto left b=1, so this time the real quorum succeeds, leaving A=2 HAC, O=4 HAC, F=1 zhu and s absent with two still owed to O. After 079 the same retry starts with F=3 zhu. Neither fallback pays a bill. In 005 a fresh YZ view of x reports closed despite the shortfall. Retrying that request cannot cure the diversion.

## Matrix and independent recount

File order is mandate (joint, veto, short, noO, noN), policy (LOT, LIVE, CARRY), claim (O4, N4, O2, N2), release (YZ, Z), gate (NOW, FINAL), cuts (00, 01, 10, 11) with cuts fastest. The six inputs give 5×3×4×2×2×4=960 coordinates. The M and T choice bytes are local, including the first child in a failed FINAL. `M_stop` distinguishes the missing role, vote or veto. `T_reason` gives the failed conditions, with both recorded when both fail. `D_write` joins the key and U8 tag. A dash means absent or inapplicable. Retained fields start at `retained`. A zero-block history preserves the parent.

For each mandate and program there are eight pairs of request and release signers. Four mandates leave b=1. Each of the resulting twelve combinations of mandate and program can pay only O4 and O2 with YZ. Under joint, LOT pays O4 and N2 with YZ. LIVE substitutes N4 for O4. CARRY pays O4 and N2 under both signer sets. Thus 12×2+2+2+4=32 of 120 pairs pay. Each has eight gate and cut combinations. Each of the remaining 88 has four synchronous recoveries and four late rejections.

| Scope | Pay | T fallback | ACCEPT | REJECT |
|---|---:|---:|---:|---:|
| joint | 64 | 64 | 128 | 64 |
| Each other mandate | 48 | 72 | 120 | 72 |
| Matrix | 256 | 352 | 608 | 352 |
| Primary subset | 26 | 28 | 54 | 30 |

On joint, LIVE changes the party for two old requests under both release sets. CARRY changes the quorum for all four requests under Z. This gives 32 changed checks per program. Half in each group are masked. The other 32 consist of eight diversions, eight denials and sixteen payments without fresh quorum. Of the 352 rejections, 88 preserve nothing new, 88 preserve M and 176 preserve MJ. No additional history is implied by a comparison or follow-up.

## Charges and evidence

Apply [BASE](../ACCEPTANCE.md) once. For n retained transactions in k confirmed blocks B gains 8k HAC and 10000n zhu. P pays those fees, F's zhu, 2 HAC if J survived and 500 zhu per gross gas unit of retained transactions. Precharge 55955500 zhu each and return unused gas before charging the fee. No rebate applies. Check A+O+N=4 plus two if J survived. An unconfirmed block publishes no fees, gas, fallback, identity, reward or status change.

Let w=1 on joint or veto, f=1 on any M fallback, d=1 when D runs. Each is zero otherwise. The four subtotals in the cases and matrix include all local attempts. Sum only retained transactions for the second set of columns, keeping lost work within those transactions.

| Transaction | Partial compute C | Partial resource R | Status S | AST |
|---|---:|---:|---:|---:|
| M | 292+128w | 22 | 8+64w | 40(1+f) |
| J | 336 | 0 | 72 | 0 |
| T | 605+272d | 30 | 80+72d | 40(2−d) |

- Use [ENV](ENV.md) with flat host bodies. TxMainAddr costs C28 R2 once in M and once in Permit. Each CheckSignature takes 21 bytes, C32 R3. The trustee requests are a count byte and three raw 21-byte addresses, with an additional threshold byte for AtLeast. Each query costs C32 R7. Count both queries once per M and once per T.
- M adds Main C48, Ext.Edit C24, one SGET and the optional SPUT. J adds Payable C80, two reads including a miss and one write. T adds Main C48, Permit C80, the ACTION with its buffer C49 R6 and registration C16 R8. Count two status hits and a miss for eligibility, plus the p write. D adds C80, one p read and one marker write. A hit costs C64 S8, a miss C64 S0 and a write C128 S64.
- Add other reached instructions, comparisons, argument construction, copies, return handling and one cold A load per transaction at R=32+ceil(encoded bytes/64). Bind the remaining work before billing. Record the signer queries, provisional transfers, child restoration, status writes, registration, typed returns, selected edges, retained IDs, block boundaries and actual balance deltas independently.

## Design review

State the effective date of a mandate and the precise obligations it can change. A change affecting earlier earnings would need a separate agreement about those bills. If a release requires a fresh vote, read that vote in the releasing transaction. A durable booking is evidence of a party's claim. It cannot establish who authorized today's debit. Keep the payment marker tied to both bill and recipient so a reconciliation can detect an unpaid creditor even after the program reports closure.

The model fixes one old bill, one change, one later booking and one request. It uses the two distinct face amounts as bill identifiers. Equal amounts, partial payments, multiple changes or an agreement allowing netting require separate identifiers and settlement rules. [SET](SET.md), [CLM](CLM.md) and [PRV](PRV.md) supply related payment, accrual and approval comparisons. Local declarations include `protocol/protocol/src/actions/{guard/signers,transfer/hac}.rs`, `hvm/wire/src/envfunc/requests.rs`, `hvm/src/envfunc/environment.rs`, `hvm/src/backend/host_actions.rs`, `hvm/src/machine/{entry/returns,runtime/deferred}.rs`, `hvm/src/state/status/operations.rs` and `hvm/src/gas/schedule.rs`.
