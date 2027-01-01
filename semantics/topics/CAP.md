# CAP · Which HVM limit stops a payment?

The [55 case predictions](CAP.tsv) follow individual gas charges through ordered payments. They separate the transaction meter from the three HVM limits, available rebates, contract cache space, volatile keys and log volume. A payment can move before its instruction settles. A refusal can consume the resources its fallback needs.

## Parent, units and evidence

At H=900000 take an independent parent on chain 0 with the current mainnet rules. Ordinary signer A has 10 HAC. B, E, D and the miner M are four other distinct ordinary addresses with zero HAC. Serial 1025 has an earlier valid issue of 100 atoms. A holds a=100, B holds the remaining 100−a, with row overrides. All signatures, timestamps, account versions, transaction identities and unrelated prerequisites are valid. All HAC transfers use exact zhu. No transfer in this topic needs a hook. A comma orders actions in one type 3 transaction. A vertical bar starts another transaction in the same candidate block with a new ID and fresh meter. Each transaction uses the indicated raw gas byte m and ordinary fee 10000 zhu (1 at unit 244). The price floor binds for these sizes.

- P and Q pay 3 zhu A→E and 5 zhu A→D via kind 1. X(x) pays x atoms A→B via kind 17. Inline recipients throughout. B floors refer to atoms, D and E floors to zhu. A/B always lists atom holdings in that order. Keep only listed business changes. On acceptance apply [BASE](../ACCEPTANCE.md) once, including the ID at H for each transaction. For k accepted transactions, A closes at 1000000000−3·#P−5·#Q−10000k−500ΣN zhu and M at 800000000+10000k zhu. Count only committed deliveries. Each transaction prepays 500Bₘ, burns 500N and refunds 500(Bₘ−N) zhu. Add 50000N u238 to gas burn and record the same loss in reconciliation. There is no fee split.
- On REJECT the head stays H−1, with old balances, bytes, credits and identities. No candidate charge, reward, receipt, burn, new key or earlier transaction from the rejected block survives. Costs then describe local work only. A follow-up after rejection is an independent sibling at H. After acceptance use H+1 unless the row specifies a second transaction at H. Floors in probes use independent funded transactions with a business leaf. Preserve attempts and tentative observations separately from surviving events, conditional on collection.
- `(C,R,S)+J` gives the paid HVM compute, resource and storage vector plus transaction-only charges. U=C+R+S+J, b is the surviving rebate, N=max(0,U−b). Unless shown, b=0. Failure rows report actual deductions through entry unwinding, omitting unpaid increments. Numerical outcomes are derived from the stated schedule. Priorities and snapshot details marked ASSUMED depend on current declarations. MODEL rows stipulate admissible deployed sizes and bindings without a serialized deployment witness. MAIN describes constructions under the stated premises, with no claim of historical occurrence.

| m | 1 | 11 | 16 | 17 | 18 | 19 | 30 | 40 | 50 | 56 | 57 | 58 | 63 | 64 | 65 | 72 | 73 | 99 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Bₘ | 147 | 290 | 407 | 435 | 466 | 499 | 1050 | 2066 | 4065 | 6100 | 6527 | 6984 | 9796 | 10481 | 11215 | 18009 | 19270 | 111911 |

### Shared evaluation order

Main means kind 44, zero marks, codeconf 0 and precisely the listed bytecode, with no compiler additions. Each immediate is part of its opcode. t and f are Bool true and false. The suffix `v RET` pushes PTRUE or PFALSE and returns it. Z is a Main with only END. Each Main settles its body, then its 48C base, then interprets the status. Body errors also incur the base attempt. END returns Nil. Main t is a Revert, f and Nil succeed. Z costs 49C.

Sij selects minimum i and maximum j successes. The cases use two nested selections.

    K(u)      = S11[S22[P,u],Q]
    Pair(u,w) = S11[S22[P,u],S22[Q,w]]

Pay 40J per attempted child edge before marking. Both charge 120J to reach u, before any charges inside u. A Revert at u causes its group to fall short and undoes P. If affordable, K then pays 40J to try Q. Pair pays 120J to try the second group, Q and w. A successful first group selects bitmap 01, a successful fallback selects 02. Only a surviving S22 has bitmap 03. A Fault ends every selection. Restore scoped writes and b on Revert, preserve U, C, R, S, cache and cumulative log volume. A new transaction starts these counters and all volatile state afresh.

The limits are (18009,6100,111911). For a step, execute the handler, accumulate costs including any dynamic components already determined, check nonnegative increments, their sum and cumulative additions, then C, R, S in that order. Direct charges such as load, IR activation and entry base check additions and limits per component before summing. Both then charge the whole increment against Bₘ−U. A VM limit or transaction shortage at one of these charges is a 401 Fault. A failed edge or direct X surcharge is a transaction error. A step posts its rebate, even zero, before installing new bucket totals. In the stated range rebate recording cannot overflow. A failed limit or debit adds none of that charge. The separate entry base can still fit. A step settlement Fault supersedes an ordinary handler error. When body and base both fault, preserve the body fault as primary. A base Fault outranks a body Revert and precludes scalar classification. Fatal backend errors lie outside these candidates.

## CAP-R01 · Where the asset surcharge lands

Families **CAP-route** and **CAP-width** compare an ordinary payment and the same bytes driven from Main. F(n) is `BURN(n) END` for a u16 n. It costs (50,n,0). BURN adds R=n and C=1, without a separate HAC burn. Y(n,x) is `BURN(n) PBUF(body) ACTION(17) END`. Body is the kind 17 wire payload excluding the two kind bytes. Let d be its length and z=9(d+2). The charge for X is zJ after a successful transfer. For Y, PBUF copies the body at ⌈d/32⌉R. The host step costs 48C plus ⌈d/12⌉R and adds zR on success. Count it once.

| x | d=21+2+width(x) | z | X after F | Successful Y |
|---|---:|---:|---|---|
| 31 | 24 | 234 | (50,n,0)+234 | (99,n+237,0)+0 |
| 32 | 25 | 243 | (50,n,0)+243 | (99,n+247,0)+0 |

Increasing x by one therefore raises the direct cost by 9 and the host cost by 10. At n=5863 a funded Y(5863,31) uses exactly 6100R. The maximum n for Y(n,32) is 5853. If ACTION settlement fails, the paid prefix is BURN and PBUF, plus the base if affordable. Prove the provisional atom delivery separately from the final ledger.

## CAP-R02 · When the business refusal can reach Q

Families **CAP-refusal** and **CAP-precedence** use K(Y(n,31)). With a=30 the transfer reverts before returning a surcharge. END is skipped. C=1+1+48+48=98 and R=n+3 if the failed action and base both settle. The cumulative demands are

    through PBUF             n+123
    through attempted ACTION n+173
    through Main base        n+221
    through Q edge           n+261

At m=11 these leave n≤117 for the ACTION, n≤69 for the base and n≤29 for Q. At n=118 the unpaid ACTION costs 50 while a separate 48 base still fits. At n=120 neither fits. At m=57 the R cap instead allows n≤6097 on refusal, versus 5863 on success. One additional atom at the source can therefore turn an accepted fallback into rejection, even with identical transaction bytes.

## CAP-R03 · Compute left after a reverted Main

Families **CAP-compute** and **CAP-collision** use W(p,v). Emit ⌊p/16⌋ copies of `P1 P1 P1 MULDIV POP`, then p mod 16 NOPs, then v RET. Each group returns 1 internally and empties the stack at cost 3+12+1=16C. These bodies fit in 5627 bytes, use three working slots and need no R or S. Including the base W costs p+50. A following Z requires another 49 and a following F begins with a single (1,n,0) step.

At p=17959 no more compute fits, even after an AST restoration. The catchable status still allows a plain Q payment if 40 transaction units remain. At p=17910 a later Z exactly fits. Raising p by one allows its END but loses the payment at base settlement. Compare the first failed component of BURN with any later failure settling its entry. Equal OutOfGas codes cannot identify that distinction.

## CAP-R04 · Ordinary functions, IR and cache slots

Families **CAP-edition**, **CAP-activation** and **CAP-capacity** use previously deployed contracts Cᵢ, all distinct and listed in the transaction address table. Use direct external Edit functions without parents, conversions, additional calls or effects. For each unchanged contract the ledger edition and body agree on revision, raw size r=128 unless varied, and hash. Other admitted bytes make up that size. A fresh load costs L(r)=32+⌈r/64⌉R. Charge before inserting. A matching address and edition reuse the cached object, even at the 20-slot cap. Different addresses require distinct slots. All of these rows are MODEL pending concrete contract encodings.

V(i,v) is `PNIL CALLEXT(i,f₀) POP v RET` inside Main. f₀ uses [IR-R04](IR.md) with serialized length l=20 or 21, taking k=l−8 skipped NOPs and returning U8 zero. The ordinary call executes P0, JMPSL and RET. The caller consumes that value and returns its own Bool. Each callee activation charges I=⌈l/20⌉C even on a warm hit. Only one Main base applies. Hence

    C(V) = 1+24+1+2+48+3+I = 79+I
    U(Pair(V(1,t),V(i,f))) = 240+2(79+I)+L(r)·(1+[i≠1])

The caller resumes without a second activation. At l=20 and r=128 the same-edition fallback costs 434. One extra encoded contract byte adds 1 once. One more skipped IR byte adds 1 twice. In the F prefix cases even the first cold load can exceed R. After paid PNIL and CALLEXT but before entering f₀, failed resolution leaves only the base attempt, giving 25+48=73C for that Main.

T₂₀ is S(20,20) over V(1,f) through V(19,f) followed by V(20,t). It falls one short and loses all nineteen successes. In Pair(T₂₀,V(i,f)), 26 edges cost 1040J. The first twenty activations use 1600C and 680R. A hit can still win the second group. A miss fails 408 before any new load debit. Neither the paid activations nor their rollback update a contract edition.

## CAP-R05 · Storage and the last affordable instruction

Families **CAP-storage** and **CAP-last** start with A's rent key 01 absent. For all rent cases here and in CAP-R06, compare physical keys `cd || 00 || A || key` with A encoded in 21 bytes. A record lists charge height, live credit, recovery credit and value in order. N(p,k) is Main `P1 P2 PU16(p) SNEW NOP^k END`. The key and stored U8 value each occupy one byte. SNEW generates s=1024+21p storage units and writes the provisional value 2 with charge height H, live credit 2100p and zero recovery. No status table changes. C through SNEW is 67, through END 68+k, after the base 116+k.

At m=99 the S limit alone allows p≤5280. With no earlier charge the SNEW step also requires 67+s≤111911, or p≤5277. Completion needs 1140+21p+k≤111911. At p=5274 this leaves 17 NOPs. Failure after the write removes it just as completely as a failed SNEW step. The S limit equals the largest transaction budget. With positive compute, it cannot be the only failed bound on a transaction starting from zero. At p=5281 it wins the error ordering despite the simultaneous total deficit.

## CAP-R06 · The scope of a deletion rebate

Families **CAP-rebate** and **CAP-order** start instead with keys 01 and 02 at A, both created by SNEW(U8 key,U8 2,1) at H−1. Each is physically (H−1,2100,0,2). Dᵢ(v) is Main `Pi SDEL v RET` for key i. At H, 2079 live units remain. Each effective deletion adds 1024+⌊2079/100⌋=1044 to b. The entry costs 1+28+2+48=79C even on a miss. A rolled-back deletion restores the earlier height and all 2100 units. Its projected live balance at H+1 is 2058.

    A₀ = D₁(f), K(D₂(t))
    U(A₀) = 79+160+79 = 318       b(A₀) = 1044
    U(A₀,F(n),X(31)) = 602+n     N = max(0,n−442) if admitted

With this operation order at m=30, n≤448 fits. At n=449 the order decides whether the first unpaid item is the 234J surcharge or the 48C base. No surviving rebate expands execution capacity. In a split, settle each N independently. A zero net gas charge still requires reservation, a fee and a new transaction identity.

## CAP-R07 · Attempted log volume and late settlement

Families **CAP-volume** and **CAP-log-order** use Pair(L(7,1200,t),L(1,d,f)). L(j,d,v) writes the global U8 pair (1,2) via `P1 P2 GPUT`, emits j copies of `P1 PBUFL(d−1 data bytes) LOG1`, then v RET. The data bytes are 5a. An optional BURN(n) goes at the start of the second L only when explicitly supplied. First insertion costs 12C and 34R including pushes. The first write is restored, so the second is new too. Each successful log costs 22C, ⌈(d−1)/32⌉R for the literal and dS, measuring topic and data. All logs use A as context. Count attempted bytes that passed the volume check even on rollback, independently of log collection.

The first L consumes (216,300,8400). At d=1200 the second consumes (84,72,1200). With 240J the total is 10512. Just before its LOG1 the total is 9242. At d=1201 the literal copy still costs 38R. The handler refuses 9601 bytes before adding storage or appending the final event. Its 20C step still requires payment. At m=63, a BURN(533) prefix adds 534 gross, leaving exactly 20 at LOG1. A BURN(534) leaves 19. This separates a 411 handler fault followed by a failed base from a 401 step fault superseding the handler.

## CAP-R08 · Volatile capacity and priced failed inserts

Families **CAP-global** and **CAP-global-order** use G(j,v), a Main emitting `PU8(i) P2 GPUT` for each i=1…j then v RET. An optional initial BURN(n) is explicit. Every new pair costs (12,34,0) with two pushes, writes priced separately at one R each and a 32R new-key charge. The global cap is 40. Reverting to the original empty table frees all forty slots while retaining the charges. On the 41st new key the handler computes 34R before reporting 406. There is no v RET. If the step settles, count that charge and then attempt the base. With BURN(4706), 4706+41·34=6100. One more R replaces the ordinary key error with 401 and leaves only the two paid pushes of that last insertion. In every outcome the global namespace disappears at transaction end.

## Design review

- **Quotes must identify the execution route.** CAP-006–007 keep the asset payment fixed and move it across the host boundary. Tracking only U hides the change in R. CAP-014–015 make the difference observable by changing the available atoms. Require component costs and the operation order in a quote.
- **Preserve the failed charge and the unwind separately.** The same paid prefix can precede a transaction shortage or a component violation. A handler can already have changed provisional state and an entry base can be collected after a failed step. Report attempted deltas, the first unpaid item, primary error and the independently paid unwind. Optional diagnostics can discard a superseded cause.
- **Different scopes reset different rights.** A branch drops a global key, a log record and a rebate. It keeps code warmth, prior usage and consumed log volume. A transaction boundary resets all of those and closes the rebate. CAP-032–033, CAP-044 and CAP-046 show why a fresh transaction can change both eligibility and price. Check actual rent bytes before a later read settles them.
- **Evidence limits.** A matching balance or final receipt alone cannot distinguish an unreached instruction, an unpaid step and a charge later lost with the block. Use the [HVM evidence fields](../hvm/evidence.tsv), including per-entry deltas and action paths. Bind the contract layout in MODEL rows and confirm the declaration-dependent order before assigning normative verdicts. No executions were used to derive the table.

## Source anchors

- [GAS-R03–08](GAS.md), [AST-R03–07](AST.md), [ASSET-R04–05](ASSET.md), `mainnet/{params,exec-params}/src/lib.rs`, `protocol/protocol/src/{params/mod,exec/gas,actions/transfer/execute}.rs`, `protocol/base/src/{action_runtime,execution/tx_view/gas,corestate/balances}.rs` and `base/field/src/types/fold64.rs` establish the common meters, prices, asset widths, edges and transfer rules.
- `hvm/README.md` under Gas settlement, `hvm/wire/src/{contract/mod,catalog/standard}.rs`, `hvm/src/{backend,backend/driver,backend/host_actions,gas/settlement,gas/schedule}.rs`, `hvm/src/machine/entry/{scope,invoke,returns}.rs`, `hvm/wire/src/rt/{gas,error,cap,bytecode/mod}.rs`, `hvm/exec/src/{prices,run}.rs` and `hvm/exec/src/builtin/{values,arithmetic,stack,control}.rs` establish opcode, failure and entry ordering for CAP-R01–03 and the later rows.
- [CALL-R01–07](CALL.md), [IR-R04](IR.md), `hvm/src/{contract/cache,contract/loader,frame/prepare,machine/transaction,machine/runtime/warm}.rs` give load identity, warm state and activation boundaries for CAP-R04.
- [STORE-R01–05](STORE.md), [INT-R05–08](INT.md), `hvm/src/state/keys.rs`, `hvm/src/state/storage/{write,rent}.rs`, `hvm/src/backend/services/{storage,log,volatile}.rs`, `hvm/src/machine/runtime/volatile.rs` and `hvm/wire/src/receipt.rs` give the write, volume and rebate order for CAP-R05–08.
