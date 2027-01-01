# HLD · Short-lived custody and a sponsored inscription

A product of [100 histories](../hvm/custody.tsv) changes ownership twice, schedules a callback while custody is temporary, and edits the same diamond before, during or after that custody. The [primary cases](HLD.tsv) specify the observations that distinguish timing and authority.

## HLD-R01 · Parent, identities and payment

H=1000000. Use mainnet with the holding index active. A, B, P, F and the miner are distinct ordinary signers. C is a deployed contract. Bind five distinct previously minted, transferable names a,x,b,y,d. Holding lists start A=[a,x,b], B=[y] and C=[d]. All primary owners, numbers, smelt records and counts match. Only x matters for inscription. It has one type 1 ASCII entry `ol` and last inscription height H−age with age 199 or 200. Its average mint price is 10 HAC. P starts with 100 HAC. F starts at zero. The owner changes never change the identity of x or refresh its inscription height.

Each transaction uses type 3, gas_max=99 and ordinary fee 10000 zhu from P. Use fresh identities, signatures and valid times. Declare A, and also B when column `B_signed` says yes, using one top-level RequiredSigners in **each** transaction. Supply exactly those signatures and P. All transfers of x in this example are dynamic, so they add no further inherent voter. No actor is duplicated in the declaration. Rebind the signature payload when the program or declarations change.

T contains S11[Main, P→F 1 zhu]. Main at Edit depth zero performs X = kind 6 ACTION [x] from A to C, followed by Y = kind 6 ACTION [x] from C to B. Neither payment moves HAC. Use true counts and the six name bytes. The authorized initial source A signs. B need not sign to receive. C authorizes Y with its own hook. If both survive, lists are A=[a,b], B=[y,x], C=[d]. Slot x in A is filled by b. This final count for C cannot reveal temporary custody.

## HLD-R02 · Observer at each transfer

C begins with an empty status map. Its keys i, o and z need six bytes in all. An unrelated payload over 122 bytes can mask a later decision. See the [ledger review](../review/LEDGER-REACH.md). Each is a one-byte key receiving U8. Record 0 for `ol` and 1 for `ok`. Return Nil normally. Use host owner and ordered name queries plus inscription count and zero-based content before each write.

| Step | Observation required | Side effect |
|---|---|---|
| X, C.PayableHACD | Counterparty A. Owner C, C=[d,x], A=[a,b]. One entry | Write i and register C.Deferred once with an empty binding |
| Y, C.PermitHACD | Counterparty B. Owner B, C=[d], B=[y,x]. One entry | Write o |
| C.Deferred | Owner B. Current content after Main. C still owns d alone | Write z |

Deferred is a pending transaction operation. Losing ownership before it runs does not cancel this registration under the stated model. A later, separate transaction cannot change the earlier observations. For source and receiver arguments use selectors 57 and 67 as appropriate. HacdInscGet supplies content without its type header. No other writes are permitted.

## HLD-R03 · E, the sponsor's edit

E edits index 0 of x to type 1 `ok`. Declare 10 at unit 246, exactly 0.1 HAC. The complete three-byte encoding meets both interpretations of the width bound. Charge 144 extra gas on success, namely 9×(2+6+1+3+1+1+2). Burn 1000000000 u238 and increment the edit counter once on publication. Keep the number of inscriptions, live count, move counter, smelt data and mint indices unchanged. A successful edit at h next permits editing at h+200. Use the same cost and explicit payload everywhere.

| Position | Order in T | Independent transaction J |
|---|---|---|
| BEFORE | E, X, Y | None |
| HELD | X, E, Y | None |
| AFTER | X, Y, E | None |
| SAME | X, Y | E in the same block after completion of T |
| NEXT | X, Y | E in the following block after confirmation of T |

In T, E uses ACTION 0x22 at the outer Main site. In J it is a top-level kind 34 action. The owner **at E** must be eligible, then the index and cooldown must pass, then that owner must have signed. C is ineligible even when it can authorize a diamond transfer. At H the age must be 200. At H+1 both starting ages qualify. A always signs. B's signature matters only if B owns x when E actually executes. Treat the owner-class check, cooldown and missing signature as faults. None selects fallback.

## HLD-R04 · First refusal, latest surviving write

The five modes independently vary one exit. **ok** does nothing. **receive** returns Bool(true) after writing i and registering. **permit** returns Bool(true) after writing o. **resume** has Main return Bool(true) after its last prescribed action. **late** has C.Deferred return Bool(true) after writing z. A fault or earlier refusal masks any later variation. Both synchronous refusal and Main refusal restore T's first child and pay F. No C key survives. A late refusal rejects the whole T block. A rollback that undoes a successful BEFORE edit also undoes that burn, event and cooldown. The gross attempted surcharge remains spent within the fallback transaction.

For SAME and NEXT, J still runs after a successful fallback. A then owns x and can authorize E. For SAME any later failure erases T's result, including F. For NEXT a failed J leaves the previously confirmed transfer or fallback untouched. Late refusal in T prevents J from being submitted in either layout. If J succeeds, C's previously published keys remain a historical observation and need not equal the new inscription.

Read `path` as provisional. i/o/z are final, ∅ means absent. In the matrix `next_eligible` is the physical cooldown threshold last_height+200. The earliest independent follow-up is `first_probe_height` = max(threshold, H+blocks), where blocks counts retained blocks. If H has already been published, a threshold of H permits the next candidate only at H+1. `ids` and `blocks` count only surviving ordinary transactions and blocks. Debit P 10000 zhu per surviving transaction plus the surviving fallback, protocol fee and net gas. Credit the miner 8 HAC per surviving block plus ordinary fees. Local entry bases are 48 for T's Main and 80 each for reached hooks and Deferred. Each attempted child costs 40. Successful SPUTs cost 64 storage each, including reverted writes. The 144 surcharge applies once per successful E before restoration. Include actual argument, dispatch, observation, activation and remaining instruction costs in BASE. Discard charges from a rejected block.

## Design review

A signature for the prospective destination is unnecessary for mere receipt. It becomes material when an edit follows that receipt. Transient contract ownership also grants transfer authority without implying inscription authority. The time at which an owner is selected is as important as the identity being verified. If historical observations in i, o or z are interpreted as a fresh proof of ownership or content, SAME and NEXT will give misleading answers. Retain an explicit operation height and provenance outside the scalar in future evidence.

See [DIA-R07](DIA.md), [INS-R01–08](INS.md), [ENV-R06](ENV.md), [HOOK-R01–07](HOOK.md), [SIG](SIG.md), `protocol/protocol/src/mainnet/inscription/execute/edit.rs`, `protocol/protocol/src/mainnet/inscription/mod.rs`, `hvm/wire/src/catalog/standard.rs` and `kit/engine/src/context/ledger.rs`. This topic assumes independently available historical diamond data. It requires no new mining.

