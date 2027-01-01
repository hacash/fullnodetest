# RLY · Moving a decision through a payment

These [82 selected cases](RLY.tsv) follow one probe to its consequences for a script, inherited hook, deferred receipt, competing transfer and attempted reentry. The [110 placements](../hvm/relay.tsv) extend the single-operation [permission tables](../hvm/PERMISSIONS.md) through publication. All are MODEL. Bind the precise program, admitted dependencies, input and return conventions and resource limits before promoting a prediction. A program rejected at admission supplies no runtime evidence.

## RLY-R01 · One probe per independent program

H=900000, chain 0. P signs and funds a type 3 transaction, gas_max=99, fee 10000 zhu. P has 100 HAC. A is a deployed empty receiver. The script S holds 9 HAC. D and F are empty ordinary recipients. Miner M and all other named addresses are distinct. Use the proof and inline encoding of [CBK](CBK.md), W with its own library list [L]. Rebind S, its setup funding and the proof whenever the script changes.

- In order deploy B, L with [B], U with [L] and A inheriting [U,L,B]. Each of B,L,U has no parents and no approval hooks. No shared reserved selectors. This closes U and L's library dependencies. A inherits Payable and Deferred from U. L declares external probe(), B declares external ping(). Use distinct ordinary selectors. No other functions participate. Both ordinary functions declare zero parameters and a Bool result. At invocation supply packed Nil, consumed by the body. No parameter is declared with type Nil. Ping returns false with no writes. For Main the transaction table T starts [P,L,B]. Use actual table indices. Stored code and script library indices start at 0. Only the indicated observer runs a probe.
- W precedes S11[Main, P→F 1 zhu]. Main makes X by ACTION kind 14 S→A 2 HAC with inline body and exact amount f80102. S checks proof, kind, destination and amount. A checks payer and amount, writes U8(1) at A.k and registers A.Deferred once with Nil. Deferred writes U8(2) at A.z. Both one-byte keys begin absent. Start with empty status maps. No other A writes. Each entry returns Nil when no decision was assigned to it. A payment updates both balances before sender and receiver checks. The lock and Payable run sequentially with Main suspended. Deferred runs after Main and selection.
- One of the following six locations makes a decision. In HOOK and FINAL it occurs **after** the listed write and any registration. In ROOT, TAIL and AFTER it occurs after X returns, before Main exits. An ordinary caller passes the probe result to its own entry exit, unless policy is ignore. A direct program or replacement supplies the entry result itself.

| Stage | Operation | Entry, logical depth at probe | Context and library bindings |
|---|---|---|---|
| ROOT | Execute the probe inline | Main, 0 | P with T |
| TAIL | Main pushes Nil then CODE_CALL to L.probe | Main, 1 | P with L's table. No return to Main's old body |
| AFTER | Main invokes Ext L.probe | Main, 1 | L with L's table |
| LOCK | S invokes Use L.probe | P2sh, 1 | S with L's table |
| HOOK | U's Payable invokes Use L.probe | Abst, 2 | A with L's table |
| FINAL | U's Deferred invokes Use L.probe | Abst, 2 | A with L's table |

ROOT and TAIL run at Edit. At each other site select Edit, View or Pure for the call into L. The surrounding entry still runs at Edit. The table counts active entries **before** the current entry opens. There is one during lock and Payable and zero during Main or cleanup. Depth 2 in FINAL hence coexists with zero prior entries. All helper calls are ordinary Invokes unless explicitly replaced. Pass Nil for each. Ensure well-typed bodies with no fallthrough or extra stack operands.

## RLY-R02 · Who interprets the vote?

PASS returns false, STOP true. Forward at every stage. At the twelve ordinary invocation positions also compare STOP with an ignore wrapper. It consumes the Boolean and makes its entry succeed. Immediate forwarded true reverts the first child and pays F, removing X and all enclosed effects. LOCK stops before Payable. An early refusal after registration removes that registration. FINAL true rejects the block after both writes and never tries F. Ignoring the same value permits both writes to survive.

## RLY-R03 · Read permission and ACTION authority

HEIGHT reads ACTENV EnvHeight and returns whether the result differs from U64(900000). SEND attempts a kind 1 ACTION P→D 3 zhu with inline bytes, then returns false. P has signed. No new permission is inferred from that signature. HEIGHT fails at the four Pure positions. SEND runs only at ROOT. TAIL retains P yet loses depth zero. LOCK and HOOK have an active suspended entry but cannot start another transfer. At all thirteen forbidden SEND positions expect ActDisabled before the body reaches the transfer handler. No second transfer callback, no caller return and no fallback follow that fault.

## RLY-R04 · Two gates on the same call

XV and XE request Ext.View and Ext.Edit of B.ping. Resolve B through T at ROOT and L's own table otherwise. Return the callee Boolean normally. The six Abst positions reject both calls with CallInAbst. All three LOCK positions reject XE with CallOtherInP2sh. At the remaining positions Pure cannot invoke either non-Pure effect. View may invoke XV only. This predicts a different first failure for LOCK Pure with XE than for AFTER Pure with XE. Both are denied before invoking B, even though no writes would have occurred.

## RLY-R05 · Use versus Ext

UE requests Use.Edit of B.ping, retaining context. The outer Main cannot make this Edit invocation, giving CallOtherInMain. TAIL can make it at depth 1. This is the reverse of their ability to dispatch SEND. At the other twelve sites the four Edit variants succeed. Each View or Pure fails the attempted increase with CallLocInView or CallInPure respectively. Probe and target are separate calls. Record this, context, code owner, table source and effect at both, then restore the caller on ordinary return.

## Settlement and design review

- The domain has two direct positions with seven bodies each and twelve ordinary positions with seven bodies plus an ignored STOP. There are 51 successful deliveries, 11 paid fallbacks and 48 rejections. Three of those rejections are late refusals. The other 45 are gate faults. A successful delivery leaves S=7 and A=2 HAC, k=1, z=2. Only ROOT SEND also pays D. Every other result leaves S=9 and A=0 with both keys missing. Only fallback pays F.
- `action1` counts successful SEND dispatches alone. Lock, Payable, registration, Deferred, SPUT storage and selection attempts count local work. D as a recipient always means the ordinary address. The callback is A.Deferred. Count 48 per Main, 64 for the lock, 80 per Payable and Deferred, 64 storage per successful SPUT and 40 per attempted child. Add actual instruction, load, dispatch and argument costs. On acceptance P pays 10000 zhu, net gas at 500 zhu per unit and its own surviving business payments. M receives 800010000 zhu. Apply [BASE](../ACCEPTANCE.md) once. Rejection publishes no candidate cost, ID, receipt or edit.
- Context preservation and permission preservation are separate claims. Moving a final operation to a code replacement can disable an ACTION while enabling a Use.Edit request. Returning true as ordinary data can be harmless. Returning the same value at an entry can cancel work after registration. A decision to reject all such programs statically would also have to specify how admission treats a routine called from different entry kinds and effects.

See [CALL-R01–04](CALL.md), [CALL-R08](CALL.md), [HOOK](HOOK.md), `hvm/src/backend/host_actions.rs`, `hvm/src/backend/contract_calls.rs` and `hvm/wire/src/rt/verify/instruction.rs`.
