# SGX · Which payment uses the grant?

A signed deposit authorizes one script payment. Two requests compete for it. In [SGX-023 and SGX-025](SGX.tsv), changing their order leaves the sponsor and miner with identical balances. In the first history the merchant receives the authorized two HAC on top of the deposit. In the second the merchant receives three instead, and the order for two remains unfilled.

The [74 primary cases](SGX.tsv) sample [404 transaction attempts](../hvm/grant-sequence.tsv) in 144 independent histories. All are ASSUMED MODEL predictions under the local declarations. The agreement is a separate business premise. No node, deployment or execution result supplied an outcome.

## Agreement and setup

Issuer I pays merchant V one HAC to activate a purchase. The deposit is separate consideration. Once activated, V should receive exactly two HAC from script X for order B, by the end of H+1 inclusive. C asks for three HAC on a retired order. No payment on C is authorized. A late B or a C never discharges the two due under this agreement. Count only retained actions, including an accepted prefix of a history whose last block fails.

Use chain 0, H=900000, strict mainnet checks and an independent valid parent at H−1. Ordinary sponsor P has 100 HAC, ordinary issuer I has 2, ordinary miner M starts empty. Deploy V as an immutable version 1 contract with no parents, libraries, ordinary functions, status keys or HAC. Bind its exact edition, then derive the version 5 script X from its specified lock, empty library list and empty path. Fund X with 9 HAC before H. Use distinct addresses. Rebind each profile separately. The lowest possible X balance after a retained draw is six, enough for every attempted provisional debit.

Each letter is one fresh type 3 transaction. Use one inline main address P, raw gas byte m=57, budget 6527, fee 10000 zhu, valid identities, times and signatures, zero marks and raw code configuration zero. Issuer I also signs A as the explicit ordinary payer. P alone signs B and C. All transfers are direct kind 14 with inline source and destination. No host ACTION, extra9 charge, explicit signer declaration or business transfer involving P occurs.

| Letter | Actions in order | Payment | Amount bytes |
|---|---|---|---|
| A | T1 | I→V for 1 HAC | f80101 |
| B | W(aa), S11[S22[G,T2],Z] | X→V for 2 HAC | f80102 |
| C | W as specified, S11[S22[G,T3],Z] | X→V for 3 HAC | f80103 |

W is top-level kind 46 for X with the indicated one-byte witness. Omit the entire action for C in OMIT. Sij is kind 25 with minimum i and maximum j successes. G is kind 0x0412 from H through the profile end. Z is kind 44 with just END. Use all six permutations of ABC and all four cut strings JJ, JC, CJ and CC. The first and second cuts follow the first and second transactions. J joins the next transaction to this block. C confirms this block and advances one height. Each block has its own ordinary reward to M before the listed actions. Stop immediately on a rejection, ignoring later cuts. Confirm the last block on success.

| Profile | Lock | C proof | G end | D comparison byte |
|---|---|---|---|---|
| PIN | Amount check then K | aa | H+1 | 04 |
| TAG | K | bb | H+1 | 04 |
| OPEN | K | aa | H+1 | 04 |
| LOOSE | K | aa | H+2 | 04 |
| VETO | K | aa | H+1 | 03 |
| OMIT | K | absent | H+1 | 04 |

## Exact programs

Substitute the raw 21 address bytes for each bracketed I or V. Substitute the comparison byte for d. Concatenate Y0, YX, YI for PayableHAC Y. Use K alone except on PIN, which concatenates L, K, F in that order. Byte lengths include immediates. BRS counts from the end of its signed operand. Its offsets 0d and 24 skip 13 and 36 bytes respectively.

| Body | Instructions | Hex | Bytes |
|---|---|---|---:|
| L | DUP P3 ITEMGET PBUF(f80102) NEQ BRS(+36) | `40 27 62 22 03 f8 01 02 a3 e4 24` | 11 |
| K | DUP P2 ITEMGET PBUF(V) NEQ SWAP P0 ITEMGET PBUF(aa) NEQ OR RET | `40 26 62 22 15 [V] a3 46 24 62 22 01 aa a3 a1 ee` | 36 |
| F | PTRUE RET | `2a ee` | 2 |
| Y0 | DUP P0 ITEMGET PBUF(I) EQ BRS(+13) | `40 24 62 22 15 [I] a2 e4 0d` | 29 |
| YX | P1 ITEMGET P2 SWAP SPUT PNIL NTCTL(defer) POP P1 SGET TNIL RET | `25 62 26 46 96 28 09 01 42 25 97 38 ee` | 13 |
| YI | P1 P1 SPUT P1 ITEMGET PBUF(f80101) NEQ RET | `25 25 96 25 62 22 03 f8 01 01 a3 ee` | 12 |
| D | P1 PNIL SPUT P2 SGET PBUF(f801[d]) EQ RET | `25 28 96 26 97 22 03 f8 01 [d] a2 ee` | 12 |
| Z | END | `ef` | 1 |

The D literal ends in byte d, either 03 or 04. Status q at byte key 01 is U8(1) when present. Receipt r at key 02 holds the three amount bytes. A missing key reads Nil. Equality between a 21-byte literal and an Address compares the raw address bytes. The lock receives one tuple (Bytes witness, U16 14, Address V, Bytes amount, Nil). Y receives (Address payer, Bytes amount). D starts with Nil and Z starts empty. Indices start at zero.

## SGX-R01 · Issue the grant and observe its use

Book the debit and credit before calling hooks. I's ordinary signature covers A. Y0 recognizes I, jumps over YX and preserves the tuple for YI. YI sets q, checks the exact amount and returns false. No callback is pending. In a later transaction YX can see that q even at the same height. The edition is cold again.

On an admitted script payment YX stores the amount in r, registers defer(Nil) at V, then reads q. TNIL gives true on a miss. Restore both balances, the old r including absence, and the registration and uniqueness record. The failed transfer gives the inner selection fewer than two successes. Z finishes the outer selection with bitmap 02 and does no business work. A later A cannot revive this draw. In SGX-030 both draws lose their writes before A sets q.

When q is present and G passes, Y returns false, the inner and outer selections close with 03 and 01, and D runs at V. It deletes q and compares the new r to its literal. A false vote keeps the deletion and the receipt. In SGX-023 C writes r3 over r2 after B has already cleared q. The receiver declines C and restores r2. The original payment stands.

## SGX-R02 · Decline at the lock

The script address commits to the library list, code configuration and lock. W registers the matching proof for this transaction. Witness bytes are supplied separately. Recheck the registered proof for each spend. PIN branches to F when the amount differs from two. K otherwise tests destination and witness. A true status after settlement loses both HAC legs before Y runs. The failed group still allows Z. Compare SGX-003 and SGX-014. C loses to the amount test in PIN and the witness test in TAG. Both leave q for B. Neither refusal warms V.

## SGX-R03 · Accept the retired order

OPEN changes the C witness from bb to aa. A valid registered leaf and a passing K now admit three as readily as two. V treats any nonissuer in this alphabet as a draw. In ACB it registers C while q exists. D reads f80103 against f80104, accepts and clears q. B's subsequent refusal preserves r3. SGX-025 ends at X=6 and V=4, including the deposit. The ledger of obligations still shows two due. This result depends on both the lock's missing amount test and the receiver's willingness to use the live grant for that amount.

## SGX-R04 · Lose the entire group at the deadline

Pay 40J before attempting each child. Even if G misses, S22 continues to T because two successes have yet to occur. A successful T can merge its staged payment, receipt and callback into a parent which immediately falls short. Restore the group, keep the work charges and run Z. D never sees that payment. If T itself refuses, record its own restoration first. An unsuccessful guard alone cannot establish whether a proof was needed.

In SGX-032 and SGX-043 C fails before A. B reaches a live grant at H+2. OPEN loses the group with q still present. LOOSE admits the same two HAC one height late and deletes q. Both miss the agreement. Compare SGX-031 and SGX-043 as well. The ending HAC balances and physical status keys coincide even though only the former paid on time.

## SGX-R05 · Veto after selection

VETO compares r against f80103 in D. C with a live grant inside the window now fails at D.status after the q deletion, RET and entry base. True in Deferred is a Fault. Z cannot run. In SGX-047 both the issuer deposit and this payment disappear. In SGX-049 the deposit survives at H and a fresh B can still pay at H+1. In SGX-054 G has already missed, so the restored registration cannot trigger the veto.

## SGX-R06 · Require a new proof

OMIT registers no W in C. At W.lookup, X's provisional three HAC have moved but no lock entry has begun. Missing authorization faults before any lock base or receiver load. In SGX-061 B registered the same X at the same height. Its witness expired before C. In SGX-064 even a missed G cannot suppress the lookup. The latter rejection preserves the confirmed delivery. Neither case pays a charge from the rejected block.

## Rebuild the charges

The vector is compute C, resource R, storage S and transaction-only J. Price the following pieces once per visit. The Y pieces exclude the cold charge and base. Read u as one for a q hit and zero on a miss.

| Piece | C | R | S |
|---|---:|---:|---:|
| L | 8 | 6 | 0 |
| K | 15 | 14 | 0 |
| F | 2 | 0 | 0 |
| Y0 | 8 | 6 | 0 |
| YI | 136 | 4 | 64 |
| YX | 217 | 12 | 128+8u |
| D body | 199 | 2 | 56 |
| Z body | 1 | 0 | 0 |

- Count one C per instruction except EQ, NEQ, OR and BRS at two, NTCTL at 16, SGET at 64 and SPUT at 128. Add bases after the body, 64 for the lock, 80 for Y or D and 48 for Z. W has no entry. All reached bodies and bases settle, including D on veto.
- Each PBUF and DUP costs one R, including the eight-byte tuple reference. SWAP costs two. ITEMGET costs the ceilings of tuple arity divided by four and result bytes divided by 40, summed. This gives three R at the lock and two at Y. EQ and NEQ add the ceiling of total operand bytes divided by 24, hence two for addresses and one otherwise. Registration adds eight R.
- SPUT costs 32S per key and value byte. The write to r costs 128 even when replacing it. Deleting q costs 32. SGET costs 8S per returned byte, zero on a miss and 24 for r. No rebate accrues.
- V stores only selectors 50 then 65 at revision zero. The header is ten bytes. The two empty address counts, abstract count, two empty two-byte function counts and eight-byte extension add 15. Each record adds seven framing bytes. Raw size is 25+14+12+54=105. The first Y in each transaction adds 32+ceil(105/64)=34R. D hits the warm edition.
- S22, G and T cost three edges, 120J. Add 40J for Z only when reached. No other action adds J. W, marks, volatile registrations and warmth expire between transactions. Neither budget nor P's balance enters any program.

| Route | C | R | S | J | Gross U |
|---|---:|---:|---:|---:|---:|
| A | 224 | 44 | 64 | 0 | 332 |
| Missing proof | 0 | 0 | 0 | 120 | 120 |
| PIN refusal then Z | 123 | 6 | 0 | 160 | 289 |
| TAG refusal then Z | 128 | 14 | 0 | 160 | 302 |
| K, receiver miss, Z | 433 | 66 | 128 | 160 | 787 |
| K, receiver hit, lost group, Z | 433 | 66 | 136 | 160 | 795 |
| K, receiver hit, D with either vote | 663 | 68 | 192 | 120 | 1043 |

Add 8C and 6R to the last three rows for B in PIN. Each fits 6527 and the independent limits of 18009C, 6100R and 111911S. Both delta and peak are zero because P has no business cash flow. Apply [BASE](../ACCEPTANCE.md) once to the surviving history. For k published transactions using total U in j confirmed blocks, reserve 3263500 zhu per transaction, return 3263500k−500U zhu in all, charge 10000k in fees and leave P with 10000000000−500U−10000k zhu. M has 800000000j+10000k zhu. Fee paid and credited each increase by 1000000k u238, legacy burn by zero and gas burn and protocol loss by 50000U u238 each. The fee floor of 500 zhu per unit binds even on the shortest signed transaction.

## Reconstruct the business ledger

Read `I2X9V0.qn.rn.a0b0c0l0o0` as the opening state. The first three integers are HAC balances. The q and r fields give the complete status map. Here n means absent, q1 denotes the live U8 and r2 or r3 denotes Bytes f80102 or f80103. Follow surviving actions independently of these keys. The last five integers are HAC.

| Field | Business meaning | Update |
|---|---|---|
| a | Paid issuer deposit | Add 1 for A |
| b | Authorized payment | Add 2 for a B paid after A by H+1 |
| c | Retired purchase | Add 3 for any C delivery |
| l | Late delivery | Add 2 for a B paid after H+1 |
| o | Unfilled order | 2a−b |

An unfilled order remains recorded after the deadline even though a future payment cannot meet it. The goal is MET exactly at a=1, b=2, c=l=o=0. **Zero steps give MISS.** I=2−a, X=9−b−c−l and V=a+b+c+l always sum to 11. The receipt and balances cannot determine when the payment arrived.

Each step table row gives the entire state before and after one attempted transaction. The next row in that history takes the previous after even across a cut. A rejection leaves after equal to before and goal describes the accepted local prefix. To recover the published position, remove every step at the rejected height and restore the state before the first such step. Remove all those identities, fees, gas charges, events and the reward too. The case verdict concerns the last attempted block. Each primary observe cell begins with the terminal step ID. The separate next probe submits a fresh B with its own W at the surviving head plus one, even if this repeats an earlier request. Its quoted U and resulting business state are excluded from the case totals.

Read trace left to right. W names the registered witness or its omission. G gives the guard result. The arrows written as `>` show tentative balances. K, Y and D carry t or f for classified true or false. YI selects the issuer path. Cold and warm refer to V. A draw writes r, schedules defer, reads q, then votes. A successful group records 03+01. A lost transfer or group records undoT or undoGroup, followed by 02 and Z. The callback deletes q at `q-` and reads the staged amount at get. Wmiss stops before an entry. Look for skipped hooks, overwritten receipts, registration loss and attempted deletions separately from events that can be collected after publication.

## Independent counts and design review

| Profile | Attempts | Accepted histories | Rejected histories | MET after publication |
|---|---:|---:|---:|---:|
| PIN | 72 | 24 | 0 | 10 |
| TAG | 72 | 24 | 0 | 10 |
| OPEN | 72 | 24 | 0 | 7 |
| LOOSE | 72 | 24 | 0 | 7 |
| VETO | 68 | 17 | 7 | 7 |
| OMIT | 48 | 0 | 24 | 2 |
| Total | 404 | 113 | 31 | 43 |

All four ABC layouts pay on time except when a later fault rolls them back. CAB has three timely third positions. PIN and TAG add the same three in ACB. OPEN and LOOSE let C use the grant there. VETO stops at C in all four ACB layouts and three BAC layouts, skipping B four times. In BAC with CC the deadline prevents drain. OMIT stops at C in each position eight times. Only ABC with JC or CC confirms B before losing C. This explains both rejected histories retaining a fulfilled order. The primary subset contains 53 acceptances and 21 rejections.

For this agreement a public byte aa provides no evidence of who authorized an order. PIN constrains the amount and destination within the alphabet. It still does not authenticate a delegate, verify every asset field or prevent an unrelated payer from entering the receiver's draw path. The receiver relies on a signed issuer payment and one live marker. An application would need to bind the permitted payer, order, asset, amount, deadline and claimant to the authorization. It would also need a policy on repeated deposits. Choose the refusal site with the desired rollback scope in mind. A lock refusal can spare the receiver entirely, an immediate receiver refusal can restore an older receipt, and a deferred veto can erase the issuer action that made the payment possible.

Compare [LMR](LMR.md), [PEN](PEN.md), [GRT](GRT.md), [CAP](CAP.md), [CBK](CBK.md), [RCL](RCL.md) and the [meter review](../review/METER9.md). Local anchors include `protocol/base/src/action_runtime.rs`, `protocol/protocol/src/actions/{guard/execute,transfer/hac,transfer/execute}.rs`, `hvm/wire/src/contract/mod.rs`, `hvm/wire/src/rt/{bytecode/mod,contract/record,value/mod,native,gas}.rs`, `hvm/exec/src/{prices,comparison,builtin/container/read,builtin/control,builtin/logic,builtin/stack,builtin/values}.rs` and `hvm/src/{action/p2sh,machine/transaction,machine/hooks/mod,machine/hooks/p2sh,machine/entry/invoke,machine/entry/returns,machine/entry/scope,native/control/defer,backend/services/status,state/status/operations,gas/schedule}.rs`. The concrete deployed address bytes, proof commitment, parent history, signed encodings and capture of internal evidence remain assumptions.
