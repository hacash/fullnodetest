# GRT · Does a renewed grant revive the old delegate?

An issuer closes O's authority to pay a merchant 1 HAC from a script. The next grant lets N pay that merchant 2 HAC. In **CURRENT**, only N can exercise the renewal. In **UNION**, O can still spend it. Both programs accept a correctly signed request from N while the renewal is unused.

Compare [GRT-024 and GRT-025](GRT.tsv) with GRT-064 and GRT-065. In the batch, honoring O's stale request prevents N from reaching a mandatory final review. The candidate that publishes a payment breaks the agreement. The other candidate rejects and leaves N free to try again.

The [90 primary predictions](GRT.tsv) correspond one for one to [90 transitions](../hvm/grant-edges.tsv) on [18 states](../hvm/grant-nodes.tsv). All are ASSUMED and MODEL. The business agreement is a separate criterion from acceptance of the candidate under its actual program.

## Agreement and initial conditions

Issuer I authorizes O to place a single order for 1 HAC. Closing this grant cancels any unused right and leaves completed payments intact. Only after closure can the issuer grant N the single renewal. It authorizes one 2 HAC order, with the same merchant B and payer S. A payment against the wrong order never reduces N's right. The issuer cannot close the second grant or open a third in this model. A refusal or failed candidate consumes no right.

For each profile start on chain 0 with the first candidate at H=900000. Use strict checks, fresh type 3 transactions, zero marks, valid short raw code, fee 10000 zhu and gas_max=99. Each operation proposes one block with an ordinary reward followed by one transaction. An accepted candidate becomes the next parent. A rejection preserves the previous parent. Witness prefixes in the states table describe prior confirmed operations. Each primary prediction concerns the next candidate alone.

P sponsors the series with 100 HAC. I, O, N, fallback recipient F and miner M are distinct ordinary accounts, separate from P. S is a version 5 script holding 5 HAC. Merchant B and library L are immutable, parentless version 1 contracts with zero HAC. Other named accounts start empty. Deploy B with no libraries, then L with table [B]. Derive S from its lock and table [L] before funding it. An issuer-authorized one-time setup after derivation binds B.s to Address(S), sets B.e to U8(1) and cannot run again. Give L.e the sentinel U8(7). Keys are one ASCII byte. These are the only status keys. Bind setup and addresses separately per profile.

Use the admission distinction in [SIG](SIG.md). P is the sole intrinsic signer. The address table is [P,B]. Each transaction starts with one RequiredSigners declaration for the additional ordinary signers below, using literal addresses. Supply exactly the required signatures on the complete fresh payload. No signature is reused. **Old** refers to the first grant, which may have expired. A valid signature by O today still expresses O's current request.

| Operation | Additional signers | Actions after declaration |
|---|---|---|
| revoke | I | S11[Main change(0), F4] |
| renew | I | S11[Main change(2), F5] |
| old | O | Message 00, W, S11[Main O1, F1] |
| fresh | N | Message 00, W, S11[Main N2, F2] |
| batch | O and N | Message 01, W, S11[Main O1, F1], S11[Main N2, F2] |

Messages are single top-level kind 1025 payloads in hex. W is top-level kind 46, witness aa, no siblings. Fk is a direct kind 1 transfer of k zhu from P to F. S11 tries its second child only after a catchable first refusal. Record bitmap 01 for first success and 02 for fallback. The command, orders and final review mode are fixed by the signed construction. Changing the program, supplying other messages or moving a payment to another action site leaves the domain.

## GRT-R01 · Close the first grant

Main is kind 44. It invokes external B.change(U8) by Ext.Edit from the transaction table. B checks P via TxMainAddr and I via CheckSignature, then reads B.e once. A request for 0 on 1 or 3 writes U8(0) and returns Bool(false). Any other opening value for this request gives Bool(true) without a write. Main forwards the result as its entry status. The ordinary return alone cannot select F4.

Here and below 1 and 3 denote the first grant unused and used respectively. Zero is a present closed marker. Closure on 1 cancels O's right. Closure on 3 preserves the prior 1 HAC receipt. Both closures enable renewal. For example GN-001 and GN-002 reach GN-003 and GN-004 respectively. Their matching B.e values hide the prior use, which remains visible in S and B.

## GRT-R02 · Issue the second grant

The same function on request 2 accepts exactly B.e=0. It writes U8(2) and returns Bool(false), opening N's right to the full 2 HAC. Otherwise it returns Bool(true) without a write and Main's refusal selects F5. In particular payment of O cannot substitute for closure. Neither a duplicate renewal on 2 nor a later renewal on used marker 4 resets that grant.

Thus GN-003 and GN-004 reach GN-005 and GN-006. GN-002 stays at GN-002 under renew even though O has no right left. These rules also apply in UNION, where neither issuer command can repair a stale payment once the renewal is marked used.

## GRT-R03 · Authorize the old order

Use the [CBK](CBK.md) transfer encoding and the repeated proof boundary of [LCK](LCK.md). Each payment Main dispatches ACTION kind 14 in Edit at function depth zero. O1 means S→B 1 HAC, N2 means S→B 2 HAC, both addresses inline. After both legs are provisionally booked the lock checks P and the tuple (Bytes aa, U16 14, Address B, Bytes f80101 or f80102, Nil). The precise amount selects O or N. The supplied signature set never changes that assignment.

1. S invokes Use.View at slot 0, calling L.check(U8 amount). The helper has S as context, no contract this and L's code and library table. It checks the designated signer through CheckSignature and calls Ext.View at **its** slot 0, B.read() with packed Nil, returning U8 from SGET e. This switch gives B as context and this. The helper resumes in S. It never reads L.e.
2. For O, CURRENT admits only 1. UNION admits 1 or 2. For N both admit only 2. Each signature check passes. L returns Bool(false) on admission or Bool(true) on refusal. The lock forwards that ordinary value as status. A refusal restores the provisional pair, skips Payable and selects the matching F leg. No ordinary helper sends an ACTION.
3. After a successful lock, B.PayableHAC receives Address(S) and the amount Bytes. It reads s to check the payer, validates the amount as one of the two encodings, reads e and requires an unused grant. It writes e+2, trusts the lock's delegate choice and returns Nil after any required registration. Main resumes and returns Nil. The receiver never writes L or S. Amount 1 needs no cleanup.

At 1 a retained O1 uses the old right and advances 1→3. At 2 a retained O1 advances 2→4 and debits 1 HAC under UNION. The issuer granted N a different order. Record a stale payment of 1, no N payment and **2 HAC still open**. GN-013 reaches GN-017 this way in GRT-063. At GN-005 the same signed operation merely credits F one zhu under CURRENT.

## GRT-R04 · Exercise the renewed right

Fresh uses N2. On 2, Payable writes 4 and registers defer(Nil) on B. B.Deferred enters with Nil after selection, reads e=4 and obtains the sole payload through TxMessageSingle. It returns Bool(false) for 00, Bool(true) for 01. Standalone success moves 2 HAC to B and exercises N's right. The same request on 0, 1, 3 or 4 ends at the lock with F2, no registration.

After GRT-063, GRT-084 therefore leaves GN-017 unchanged even though S still has 4 HAC and N has signed. Compare GRT-064, which starts before the stale payment and reaches GN-015. Both 4 markers prevent further use. Only the second history fulfilled the renewed order.

## GRT-R05 · Recheck within a batch

W remains registered across both selections. Each spend rechecks the lock. Inspect the two B.read results in order. The table gives the provisional selections and F credits before final review.

| Opening B.e | Profile | Reads | Selected | F in zhu | Result |
|---|---|---|---|---:|---|
| 1 | Both | 1/3 | 01/02 | 2 | Keep O1 and F2, consume O |
| 0, 3 or 4 | Both | Same value twice | 02/02 | 3 | Both locks refuse, keep F1 and F2 |
| 2 | CURRENT | 2/2 | 02/01 | 1 | Deferred true rejects the whole block |
| 2 | UNION | 2/4 | 01/02 | 2 | Keep stale O1 and F2, N remains entitled |

In the third row, the first refusal restores S and B before F1. N then reaches Payable and registers the only callback. Message 01 requires a final veto of this combined request for a 2 HAC order. Both selections have closed. Discard F1, N2, the write of 4, the registration and all block effects. There is no F2. In the fourth row N never reaches Payable. A final review registered only by a 2 HAC payment cannot catch a 1 HAC substitution.

## Closed projection and independent counts

Read the states as confirmed boundaries. The program data are `status_b` (B.e), `script_hac`, `receiver_hac`, `bound_script` (B.s) and `library_sentinel` (L.e). The fixed profile selects L's rule. Independently follow I's effective commands and the retained payment orders, beginning in phase old. A successful close moves to revoked and a successful renewal to renewed. Record current `holder` and `open_hac`. Sum authorized old, authorized fresh and unauthorized old deliveries separately in `old_hac`, `fresh_hac` and `stale_hac`. Their sum equals B's balance. S+B=5 HAC. A stale receipt sets valid to 0 forever. Goal means N actually exercised the renewed right. A canceled first grant is allowed.

There are two positions before closure, two closed positions and two renewed unused positions, split by the earlier authorized 0 or 1 HAC. Each renewed unused position can produce one valid paid state. UNION also permits one stale state from each. This gives 8 CURRENT and 10 UNION states. Their comma-separated witnesses use only the five operations above, with a dash for the empty prefix. The transition rules produce every witness. A retained payment either consumes the unused marker or cannot run. Each paid renewal is final. Refused commands and locks leave all listed fields unchanged unless a sibling selection pays. Both late failures return to their exact sources.

All five operations apply at every state. The four old-phase states across profiles permit closure. Four closed states permit renewal. The two unused first grants permit both old and batch. The four open renewals permit fresh. Two of those also admit old and batch under UNION. This accounts for 20 state changes, 68 accepted transitions back to the same state and two rejections, all on CURRENT batches. Four transitions introduce a breach. Ten more begin in a breached state and cannot repair it.

Closure is conditional on the same era and fresh, independently funded candidate inputs. Even the smallest script balance, 2 HAC, permits the largest provisional leg. O1 can survive before another attempted leg only from at least 4 HAC. P, F, M, identities, heights and cumulative statistics remain in the full ledger. The programs never query their changing values. No other action spends S, touches these keys or contributes a callback. W, registrations and code warmth expire at the transaction boundary. For a concrete bound, 100 operations from the stated endowment stay within P's funds even charging the full budget and largest fallback every time. Use fresh valid times and identities and unchanged policy in that window. Longer abstract walks require renewed evidence of these external conditions. A state that repeats here may still have paid fees, F or a block reward.

## Evidence and accounting

Read slash-separated entries in attempted order. `admin_return` and `lock_returns` are ordinary Bool values forwarded unchanged. `lock_reads` are merchant values seen through L. `payable_hac`, `tried_b`, `selection`, `deferred` and `attempted_f_zhu` include provisional results. Zero for tried_b is a real PUT. A dash indicates absence. Compare `retained_f_zhu` and `paid_hac` only after publication. The rights effects cancelO, closeOld, grantN, useO, useN, breachO and keep respectively cancel an unused grant, retire a spent one, grant N, honor O, honor N, record a stale debit or preserve the previous agreement ledger.

- Confirm parent and head, signed orders, exact signer set, script commitment, proof checks, frame identities, ordinary results, entry statuses, reads, writes, registration, rollback boundaries and receipts where available. Reconstruct the published authority from the issuer instructions, amounts and surviving actions independently of B.e. Follow each case's probe from a separate copy of its predicted parent or successor. Use [HVM evidence](../hvm/evidence.tsv) for discarded work.
- Charge 40 per attempted AST child. Entry compute is 48 per Main, 64 per lock and 80 per Payable or Deferred. Ordinary calls add no entry base. Each B.e read costs 8 dynamic storage. Each B.s read costs 21×8=168. Each e write costs 64. Thus GRT-025 has 3 attempts, entry compute 2×112+160=384 and storage 2×8+168+8+64+8=264. All are local. GRT-065 instead retains 3 attempts, entry compute 304 and storage 256.
- Add other costs once, including [CBK](CBK.md) PBUF and ACTION costs per attempted 45-byte body, opcode bases, actual calls, host requests and returns, native registration, arguments and the first load of each reached version per transaction. Warmth and charges survive synchronous restoration. Bind remaining byte lengths and gross usage g independently. Require compute, resource and storage within 18009, 6100 and 111911 respectively, and total within 111911. No rebate or extra9 applies.
- Expand remaining [BASE](../ACCEPTANCE.md) once per accepted operation. Precharge P 55955500 zhu, refund the excess above 500g zhu, then charge the 10000 zhu fee. P also covers retained F payments. M receives 8 HAC and the fee. Record the identity, actual burn, counters and reconciliation. A rejected block contributes none of these effects.

## Design review

GN-015 and GN-018 both have S=3 HAC, B=2 HAC and B.e=4. The former followed revoke,renew,fresh. The latter followed old,revoke,renew,old. Every further operation in this alphabet gives the same program responses from those two positions. Only the history identifies which 2 HAC total includes a stale debit. A system promising this rotation needs a grant-specific authorization check and a way to attribute retained receipts to orders. An endpoint balance, a current signature or a spent bit alone cannot establish that promise.

For local declarations see [HOOK](HOOK.md), [ENV](ENV.md), [frame permissions](../hvm/PERMISSIONS.md), `protocol/protocol/src/actions/guard/signers.rs`, `hvm/src/action/p2sh.rs`, `hvm/src/machine/hooks/p2sh.rs`, `hvm/src/backend/contract_calls.rs`, `hvm/src/contract/{policy,resolve}.rs`, `hvm/src/backend/services/status.rs`, `hvm/src/native/control/defer.rs` and `hvm/src/gas/schedule.rs`. These predictions assume the stated program bindings. They make no claim about an existing deployment.
