# Reserved entries, code owners and return types

[abst.tsv](abst.tsv) contains 176 ASSUMED, MODEL predictions. Of 12 selectors, Change and Append cannot come from an eligible parent because inheritance requires update-locked parents. Vary local and inherited providers for the other ten. The resulting 22 provider cases each use eight typed returns.

## Inputs

Height 900000, one type 3 transaction. Main payer P, counterparty X and fallback payee F are distinct ordinary signing accounts. A is the target instance. U is the only parent, with no parents, libraries or update hooks. A wins a local hit. For inherited cases only U defines the selector. All amounts, authority, fees, programs and budgets meet admission. The examined implementation writes U8(7) to A.k via SPUT before returning the specified value. k is Bytes(6b), initially absent at A. U.k stays U8(9). Address arguments point to X. Byte strings use hex.

- Construct receives one byte aa on deployment. The new object is already visible to it. Change replaces an existing ordinary function. Append adds a selector absent from the entire previous lookup domain. Each update is a separate transaction, moving revision 0 to 1 with approval from the relevant old hook.
- Deferred follows a top-level transfer of 3 HAC from X to A. A's own Payable registers one callback and returns success. Deferred cannot register another. At its execution no AST can select a fallback. All other cases schedule no work. `defer_auth` denotes authority while executing the entry, independent of whether it registers anything.
- Permit sends from A to X. Payable sends from X to A. Move 3 HAC, 3 SAT or 3 atoms of serial 1025 from a holding of 9 to one of 0. Success leaves 6 and 3. Diamond cases move both existing transferable names [D2,D1]. Remove the sender's list, preserve that order at the receiver and update both primary records. Each payment has one active hook. Select(1,1) tries it before P→F for 11 zhu. Positive SAT is conditional.
- Assume all earlier return-shape and settlement checks have succeeded. The tuple contains two U8(0) values. If a concrete return cannot reach this boundary, identify the earlier rejection. Ordinary functions can return such data for their callers to interpret.

## Predicted observations

Nil, false, U8(0) and all-zero bytes each succeed at 22 sites. Boolean true at the 16 synchronous sites restores the transfer and A.k to the pre-attempt state, leaving only the fallback. The other six true values and all 44 nonzero integer or byte results cause invalid exit. All 22 tuples fail status conversion. Thus 104 candidates are accepted and 72 rejected.

Check arguments, ownership, authority restoration, revision, indices, fallback and fee trajectory. Count BASE once with the relevant CODE or HOOK fees, status writes and entry charges. `tries×40` covers only selection attempts. Failed blocks publish no fees, events, revisions or business deltas. Independently read presence and value of k at A and U.

## Design review

The provider changes code and libraries. It must preserve whose payment is being authorized, where state is written and which instance can register cleanup. Typed returns separate voluntary refusal from invalid completion. A numeric success code, a predicate and an entry decision cannot be interchanged without an explicit conversion. Review caller adapters wherever an ordinary function result crosses this boundary.

See `hvm/wire/src/rt/contract/record.rs`, `hvm/src/machine/entry/{reserved_call,returns}.rs`, `hvm/src/contract/admission.rs` and `hvm/src/machine/instance.rs`.
