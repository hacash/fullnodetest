# PEN · Who can collect after the payer revokes a script grant?

O used a script grant to fund a 2 HAC invoice. Escrow A accepted the payment and owes O those two HAC. The issuer then retires O's grant and names N for the next invoice. Can O still withdraw? Can O initiate another script debit?

In [PEN-012 and PEN-014](PEN.tsv), O can withdraw and cannot spend. In PEN-064 and PEN-068, O spends under N's grant and then cannot withdraw the earlier earnings. P and O sign fresh requests in both constructions. The amounts, direction of payment and contract responsible for each decision matter.

The [80 primary predictions](PEN.tsv) select from [448 single-transaction transitions](../hvm/pending-edges.tsv) over [56 positions](../hvm/pending-nodes.tsv). All are ASSUMED and MODEL. The agreement below is a separate business criterion. A consensus acceptance can preserve a breach, create one or leave a valid position from which fulfillment has become impossible.

## Agreement and setup

Issuer I controls grants on script S. The initial grant let O fund invoice x for 2 HAC just once. That booking has already been confirmed. It gave O a vested claim against A, payable on O's signed request. Revocation retires the grant for future spending. Only N may use the renewal to fund invoice y for 1 HAC. There is room for exactly one y. Under A's receipt terms, **any retained funding of y earns N one HAC**, even if the script accepted an unauthorized originator. That violation remains attributable to the script debit. No invoice can discharge another. A has no power to reassign x, cancel either debt or use its separate reserve to remedy a shortfall.

Use chain 0 with the first candidate at H=900000, full checks and the same rules throughout. Ordinary sponsor P has 100 HAC after setup. I, O, N, fallback recipient F and miner M are distinct ordinary addresses separate from P, initially empty. Deploy immutable, parentless version 1 contracts A with no libraries and L with table [A], in that order. Set L.e to U8(7). Derive version 5 script S with table [L] and the profile's lock before funding S. Bind each profile independently.

Use single ASCII status keys and U8 values except A.b, which is Address(S). For a setup construction fund S with 5 HAC. One prior I-authorized initialization at A binds b and writes e=5 for the original unused grant. Accept 2 HAC from P as a dedicated reserve in a separate setup receipt. Under e=5 the lock accepts a P-sponsored, O-signed S→A payment of 2 HAC with the proof below. Payable checks b, the amount, e and absent x, then writes x=1 and e=1. Disable all setup paths afterward. The start therefore has S=3, A=4, x=1 and e=1, with y, r, s and p absent. The reserve ensures that even a repeated 2 HAC withdrawal reaches Permit. S always retains at least 2 HAC, so every attempted 1 HAC debit can reach the lock.

| A key | Meaning |
|---|---|
| e | 1 for exercised original grant, present 0 for closed, 2 for unused renewal, 3 for exercised renewal |
| x, y | Creditor tag on each funded invoice, 1 for O and 2 for N |
| r, s | Recipient tag retained when x or y respectively was paid by the program |
| p | Temporary withdrawal proposal, absent at every transaction boundary |

| Profile | Who the lock admits to fund y at e=2 | Party tested for an open x |
|---|---|---|
| PIN | N | Creditor stored in x |
| MOVE | N | Name attached to the current grant |
| WIDE | O or N | Creditor stored in x |
| BOTH | O or N | Name attached to the current grant |

For the current name use O on 1, nobody on 0, N on 2 or 3. The name can outlive permission to spend. Every profile uses the creditor in y for that invoice.

## Transactions and boundaries

Each word uses the eight tokens below. Each token supplies one fresh type 3 transaction with main P, table [P,A], fee 10000 zhu, gas_max=99, valid time and short admitted raw programs. The first action is a top-level RequiredSigners with the one additional literal address shown. Supply exactly P and that signer on the actual payload under [SIG](SIG.md). No earlier signature carries over. The next action, when present, is either W or a single top-level kind 1025 message with the indicated byte in hex. End with S11[Main,Fk], an AstSelect(1,1). Fk pays k zhu from P to F by direct kind 1. No account here receives both an invoice payment and Fk in the same transaction.

| Token | Extra signer | Before S11 | Main operation | Fallback |
|---|---|---|---|---|
| revoke | I | — | A.change(0) | F1 |
| renew | I | — | A.change(2) | F2 |
| old | O | W | S→A 1 HAC | F3 |
| fresh | N | W | S→A 1 HAC | F4 |
| takeO | O | Message 00 | A→O 2 HAC on x | F5 |
| lateO | O | Message 01 | A→O 2 HAC on x | F6 |
| lateN | N | Message 01 | A→N 2 HAC on x | F7 |
| collect | N | Message 00 | A→N 1 HAC on y | F8 |

Main is kind 44 with zero marks. For a transfer use one inline kind 14 ACTION at the Edit Main root, with a 45-byte body ending in f80101 or f80102. Follow [CBK](CBK.md) for the provisional debit and credit, sender check and receiver notification. Main is suspended while the lock or reserved hook runs. Only the Edit Main root at function depth zero dispatches ACTION. On transfer success Main resumes and returns Nil. A synchronous Bool(true) refusal restores the first child before Fk runs. Selection 01 denotes Main success and 02 denotes fallback. A failure in Deferred occurs after selection and bypasses Fk.

For a primary case, treat the witness as prior confirmed transactions, one per block. Judge an independent candidate with the reward and the indicated transaction. Each follow-up starts independently at its predicted surviving head. For a grouped candidate feed each locally accepted transaction's successor into the next transaction, including the agreement ledger. A REJECT edge returns its own source for a standalone trial. **Stop a grouped candidate at that edge and restore its block parent**, including every change to the ledger and validity since the block began. The source of the failed transaction can itself be provisional.

## PEN-R01 · Retire the exercised grant

Main invokes external A.change(U8) via Ext.Edit at slot 1. A verifies TxMainAddr=P and CheckSignature(I), reads e once and accepts request 0 only at 1. Write e=0 on success. Return Bool(false) on success or Bool(true) on refusal without a write. The ordinary value becomes a status only when Main forwards it. An accepted retirement leaves x and r intact. At PN-002 a repeated retirement selects F1. The zero is a value, distinct from a missing key.

## PEN-R02 · Authorize the next booking

The same function accepts request 2 only on e=0. Write e=2, preserving every invoice and marker. No renewal resets a spent grant. The first 2 HAC debit exhausted the old allowance but did not close the grant. Compare PEN-002 and PEN-009. In MOVE the first loss of a compliant completion occurs earlier than an actual diversion. After PEN-022 the unpaid O already has no route back to the current role. In PEN-021 O collects before that loss.

## PEN-R03 · Recheck O at the script

W is one top-level kind 46 with witness aa, no siblings, zero marks and library [L]. Register the proof for this transaction. The spend rechecks it and enters S with (Bytes aa, U16 14, Address A, Bytes f80101, Nil). Require TxMainAddr=P and this exact tuple.

1. The lock calls Use.View slot 0, L.gate(U8(1)). The frame retains context S and has no contract this. Its code and library table belong to L. It checks O and N with CheckSignature in that order and calls Ext.View slot 0 **of L** to read A.grant() with packed Nil.
2. That call changes context and this to A and returns U8 from SGET e. L.e=7 remains unread. Resume in S. For old the signature bits are 10. Require e=2 and the wider rule WIDE or BOTH. The helper returns Bool(false) on approval or Bool(true) on refusal. S forwards it as lock status. No ordinary helper issues an ACTION.
3. A refusal restores S and A and skips Payable. On approval A.PayableHAC receives Address(S) and Bytes f80101. Read b, e and y in order. Require the bound payer, exact amount, e=2 and absent y. Write y=2 then e=3 and return Nil. The escrow trusts the lock on origination. No registration occurs.

PEN-044 records a stale debit even though both the proof and O's fresh signature pass. N's new invoice is fully funded. An additional fresh attempt in PEN-048 cannot overwrite the origin of this booking.

## PEN-R04 · Exercise N's renewal

Use the same proof construction, body, lookup and receipt. For fresh the bits are 01. Every profile admits N exactly on e=2. Refusal selects F4. Compare PEN-044 and PEN-045. The resulting PN-029 and PN-030 agree on every program field. Both give the same response to any further sequence since the lock and escrow never consult the earlier funding signer. Only the signed history establishes whether N exercised the grant.

## PEN-R05 · Collect with a synchronous vote

On withdrawal the sender is A. There is no script proof. A.PermitHAC receives the recipient Address and Amount Bytes. Check P, the permitted recipient and amount combinations and the signed mode via TxMessageSingle. Encode p as 100 times the mode plus ten times the requested party tag plus the face amount. Write p and register defer(Nil) once on A before any vote. The recipient is ordinary and has no Payable.

The vote checks the proposed recipient's own signature, reads e, the selected invoice and its marker, even on refusal, and applies this precedence. A missing invoice gives `absent`, a present marker gives `closed`, a vacant role gives `noHolder`, a different eligible party gives `other`. Otherwise return `approve`. The signature check always passes on these inputs. The chosen profile supplies the party comparison. A reads its own status directly.

For takeO (p=12) and collect (p=21), vote in Permit. Refusal returns Bool(true). Reverse both legs, p, the registration and its uniqueness record. F5 or F8 succeeds. No Deferred runs. Approval returns Nil. After selection, A.Deferred enters with Nil, reads p, writes r=1 or s=2 as requested, deletes p via SPUT Nil and returns Nil. Only A's synchronous hook can register this work. A new transaction cannot inherit its authorization.

## PEN-R06 · Vote after selection

For lateO (p=112) and lateN (p=122), Permit returns Nil after registration. A.Deferred reads p and performs the vote there. Write the requested tag to r and delete p even on refusal. Return Nil for approval and Bool(true) otherwise. The latter is a Fault at Deferred and rejects the candidate. F6 and F7 are unreachable.

Compare PEN-023 and PEN-024 from PN-012. The immediate refusal removes p12 and the registration and costs P five zhu in fallback plus ordinary charges. The late refusal attempts r=1 and deletion of p112, loses all candidate effects and leaves P's balance unchanged. In PEN-031 the late vote approves N on x before y even exists. The program credits N two and closes x. The agreement still owes O two.

For a grouped example start at PN-041 in BOTH. PENDING-0323 (old) introduces a stale debit at the first accepted transaction boundary. PENDING-0342 (lateO) then rejects from PN-043. Together they retain PN-041, valid and still funded for x. Confirming old first instead retains PN-043, invalid with y also funded. From that head lateN and collect can give N three in all, leaving the two-HAC reserve in A and the entire original obligation unpaid.

## Deriving the successor independently

Read the program fields from e through n_hac. The fixed bindings are b=S and L.e=7. Follow the published issuer commands and actual deliveries separately, starting with phase old and two owed to O. A retirement enters closed, a renewal enters renewed. The sole authorized future signer is N while renewed with y unfilled. Record the actual y originator, O or N, in funder on the first retained S debit. That single invoice exhausts capacity. It adds one owed to N and, for O as originator, one to stale_hac.

Subtract two from O's due only for a retained x payment to O. A retained x payment to N instead adds two to diverted_hac. Subtract one from N's due only for a retained y payment to N. The edge labels close and grantN record the two issuer actions. The labels staleBook and bookN distinguish O and N as originators of y. The payments are payX for x to O, divertX for x to N and payY for y to N. A keep leaves the ledger untouched.

Check actual operations at each accepted transaction boundary. Set valid to zero on either stale funding or diversion and keep it zero. Denial alone leaves outstanding debt. Goal requires both x paid to O and y paid to N, regardless of who funded y. PN-036 and PN-037 are both goals. Only the latter is valid.

- Check S+A+O+N=7 HAC. Subtract the reserved two from A to obtain available escrow. Combined dues minus available escrow equals diverted_hac. F, P and M never discharge an invoice.
- Each profile has two original and two closed positions, split by whether O was already paid. On renewal, x can be open or paid to O. MOVE and BOTH also allow payment to N. For each such x position count one unfunded y and two states per admitted funder, before and after collection. Thus the count is 4 plus 2 or 3 times the quantity (1 + twice the number of funders).
- Each profile has two successful retirements and two renewals. Every renewed unfunded position permits fresh. Only the wide locks also permit old. Count collect once per funded state with y open. For an open x, count two O withdrawals if the party comparison names O or one N withdrawal if it names N. Every other late request rejects. Remaining operations select 02.

| Profile | Positions | Invalid | Goals | Changes | Accepted fallback | REJECT |
|---|---:|---:|---:|---:|---:|---:|
| PIN | 10 | 0 | 1 | 18 | 47 | 15 |
| MOVE | 13 | 3 | 1 | 15 | 67 | 22 |
| WIDE | 14 | 4 | 2 | 26 | 65 | 21 |
| BOTH | 19 | 9 | 2 | 23 | 97 | 32 |
| Total | 56 | 16 | 6 | 82 | 276 | 90 |

The witnesses give one route to every position. A dash is the empty route, commas separate transactions. Every operation has a successor at every position. The primary subset has 47 changes, 21 fallbacks and 12 rejections. This closure assumes unchanged rules, fresh valid identities and adequate P funds and block capacity throughout. One hundred transactions fit P's endowment even at full precharge plus fee and largest fallback each. Longer walks require independent funding evidence. No program queries height, layout, earlier payments to F, miner credits, identity history or previous transaction warmth.

## Charges and evidence

Read slash-separated `reads` and `tried_puts` in order within each column. A suffix dash denotes a miss on read or deletion on write. A lone dash means inapplicable. The registration bit counts even a discarded registration. Local reads, writes, entry returns, selection, callback and attempted F include discarded work. The retained amounts and retained_status_s assume publication of the successful standalone transaction. Drop them on enclosing block loss.

| Operation | Entry compute C | Dynamic status S |
|---|---:|---:|
| Change | 48 | 8 + 64 per effective write |
| Funding | 112 + 80 if Payable runs | 8 + 304 if Payable runs |
| Withdrawal | 128 + 80 if Deferred runs | 72 + 8 per invoice or marker hit + 104 if Deferred runs |

Each attempted AST child costs 40 separately. Entry bases are Main 48, lock 64 and reserved hooks 80 each. Reading e or another U8 adds S8, reading b adds S168, a miss adds zero. Writing a U8 adds S64 and deleting p costs S32. Funding success adds 168+8+0+128 beyond the lock read. On withdrawal count p's write and the e read even for PEN-007. A reached Deferred adds the p read, marker write and deletion, 8+64+32. Thus PEN-023 has AST 80, C128 and S80. PEN-024 has AST 40, C208 and S184, all discarded.

These are subtotals. Add [CBK](CBK.md) PBUF and ACTION C49 R6 per attempted transfer inside Main, SGET C64 per read including misses, SPUT C128 per write including deletion and registration C16 R8 per reached Permit. Add actual call, instruction, host, argument, result and remaining charges once. Include each reached contract's first load per transaction at R=32+ceil(encoded bytes/64). Restoration preserves spent gas and warmth within the transaction. Bind lengths and gross usage g independently. Require C, R and S within 18009, 6100 and 111911 respectively, and total within 111911. No extra9 or rebate applies.

Expand [BASE](../ACCEPTANCE.md) once. For each published transaction P prepays 55955500 zhu, recovers the excess above 500g zhu, pays 10000 zhu fee and covers retained F. M receives those fees and one reward of 8 HAC per confirmed block. Include existence height, fee posting, burn, counters and reconciliation. A failed block publishes none of them. Use [HVM evidence](../hvm/evidence.tsv) for the proof commitment, signed roles, frame bindings, typed values, status attempts, restoration, final vote and actual ledger. Keep probes separate from candidates.

## Design review

Bind funding permission to the grant and collection to the original receipt. A spent marker cannot explain which delegate originated a booking. Keep the signed funding action and its publication boundary with the receipt. A current role lookup on withdrawal can strand a fully funded obligation even before any mispayment. Decide explicitly whether a refused request should pay a fallback or invalidate the candidate. The distinction can determine whether an earlier grant change takes effect at all.

The scope extends [GRT](GRT.md) with outstanding claims and [MND](MND.md) with a script payer. It assumes two unique face amounts, no partial payment, no recourse and no further grants. Local anchors include `protocol/protocol/src/actions/{guard/signers,transfer/hac,transfer/execute}.rs`, `protocol/base/src/action_runtime.rs`, `hvm/src/action/p2sh.rs`, `hvm/src/machine/{hooks/mod,hooks/p2sh,entry/returns,runtime/deferred}.rs`, `hvm/src/contract/{policy,resolve}.rs`, `hvm/src/backend/{contract_calls,services/status}.rs`, `hvm/src/native/control/defer.rs`, `hvm/src/state/status/operations.rs` and `hvm/src/gas/schedule.rs`. No deployment or execution is asserted.
