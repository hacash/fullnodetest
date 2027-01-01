# SIG · Consent before, during and after a dynamic debit

The [paired cases](SIG.tsv) and [authorization table](../hvm/consent.tsv) distinguish static coverage of the full action tree, the identities actually supplied, a quorum chosen by the program and a dynamic payer's own authorization. The same threshold at different sites leads to different publication outcomes.

## SIG-R01 · Bindings and full-tree admission

Height 900000, chain 0, strict execution. Use an independent fresh type 3 transaction by M with gas_max 99, fee 10000 zhu and sufficient funds in each row. M, U, V, F and miner P are distinct ordinary signers. M starts with 100 HAC, U, V and script S each with 9, F and contract B with zero. Identities, versions, commitments, time, proof, flags, inputs and ordinary balances meet unrelated prerequisites. Full roles are address identities. Use valid signatures in canonical role order on the correct payloads, with no repeated keys. A voter appears at most once in each list. Each changed body must be independently signed. Rebuild script bindings for changed predicates.

For U and V independently choose one mode. Entries are listed in U,V order.

| Mode | In skipped transfer list H | In extra declaration E | Consequence |
|---|---|---|---|
| N | No | No | Absent from required set |
| I | Yes | No | Inherent signer |
| E | No | Yes | Explicit signer |
| X | Yes | Yes | Invalid overlap |

First emit one top-level RequiredSigners if E is nonempty. Then if H is nonempty emit S00[one kind 13 transfer of 1 HAC from each listed signer to M]. The selector attempts zero children. Its complete action tree still contributes the signers. No H transfer or hook executes. For LOCK include a valid top-level registration for S before the payment selection. Finish with S11[Main, ordinary M→F 1 zhu]. S00 and S11 specify exact success counts. Every transaction has at least one business leaf.

Let R={M}∪H and D=R∪E. Declared overlap R∩E rejects before any entry. Independently choose the supplied signatures {M} plus a subset of {U,V}. Require exact equality with D at admission. A skipped obligation cannot be ignored. An otherwise valid extra signature cannot repair the absence of its declaration. Record both sets, the overlap flag and whether any entry ran.

## SIG-R02 · Quorum and custody

Query SigsetCount and SigsetAtLeast for [U,V] and t∈{1,2}. Count c is the cardinality of the intersection with the transaction's valid signatures. Compare individual CheckSignature readings too. Where specified, write U8(c) to B.k, initially absent. A successful query authorizes a policy decision in its own frame. It does not by itself grant control of U's funds.

- **MAIN** checks the quorum in Main. If it misses, Main returns Bool(true) before dispatch. Otherwise Main requests kind 14 U→B 3 HAC by ACTION. B.Payable checks the same count, writes B.k and returns Nil. Main returns Nil.
- **PAY** requests U→B directly from Main. Only B.Payable checks quorum. B writes B.k before accepting with Nil or refusing with Bool(true). A missing U cannot be detected first by this callback because debit authority comes earlier.
- **LOCK** requests S→B 3 HAC from Main. The lock checks the quorum. It accepts with Nil or refuses with Bool(true). B.Payable runs only after success, reads the same count, writes B.k and accepts. No independent U debit occurs.

All dispatches use Main Edit at function depth zero. Never place the ACTION in the script or callback. On a dynamic U debit with missing U signature, the attempted host action faults before B is called. There is no fallback. A synchronous Bool(true) refusal selects F and removes every provisional debit and B write. Payer and receiver checks use the same admitted transaction. An admitted voter count does not change as skipped obligations or successful work disappear.

## SIG-R03 · Coverage and accounting

The 384 cells are 4² origins × 4 supplied voter sets × 2 thresholds × 3 sites. For each site and threshold, seven origin pairs contain X. For each of the nine remaining pairs only one supplied set matches. Thus exactly 54 reach Main. In those, voter sets ∅, U, V, UV have multiplicities 1,2,2,4 per site and threshold. Expected decisions follow without running a program.

| Site | t | Delivery | Fallback | Dynamic authority failure | Static failure |
|---|---:|---:|---:|---:|---:|
| MAIN | 1 | 6 | 1 | 2 | 55 |
| MAIN | 2 | 4 | 5 | 0 | 55 |
| PAY | 1 | 6 | 0 | 3 | 55 |
| PAY | 2 | 4 | 2 | 3 | 55 |
| LOCK | 1 | 8 | 1 | 0 | 55 |
| LOCK | 2 | 4 | 5 | 0 | 55 |

`eligible_count` is the mathematical count after static admission. `observed_count` is absent if no query was reached. `attempted_write` distinguishes PAY refusing after a write from LOCK or MAIN refusing before the receiver. All accepted deliveries set B.k=c. No U, V or S credit can arise from the skipped list. Compare F in zhu, other business accounts in HAC. V stays at 9. On acceptance debit M for fees, charged gas and any fallback amount. Credit the miner 8 HAC and the ordinary fee. Include the ID, accounting and any enabled receipts. On rejection discard the entire candidate.

Count 48 per Main, 64 per lock and 80 per entered Payable. Attempt costs are 40 per child in S11, none in S00. A successful SPUT of the one-byte key k and U8 value costs 64 dynamic storage even on a path later restored. Include host dispatch, query, argument, invocation and code costs once per actual operation. A failed candidate has local work and zero on-chain charges. `selection` refers to the payment selection only.

## Design review

Changing a skipped action can change both admission and which script conditions a transaction satisfies. This is coherent when a signature expresses consent to the complete transaction. A different promise, that a signer explicitly endorsed a particular callback, would need a separate purpose-bound rule. A count cannot convey the purpose or role of its members. Keep payer verification independent. In the V-only case with t=2, MAIN can refuse without a debit, PAY must reject before the receiver runs, and LOCK can refuse without a U debit. Restricting consent to the reached path would change observable payments.

Review [TX-R04](TX.md), [ENV-R03](ENV.md), [HOOK-R03–05](HOOK.md), [AST-R01–04](AST.md), `protocol/base/src/types/transaction/signing.rs`, `protocol/protocol/src/actions/guard/signers.rs`, `protocol/base/src/action_runtime.rs` and `hvm/src/backend/host_actions.rs`. Distinguish the scope of the signer requirement from the validity of externally supplied proof material. No cryptographic behavior is inferred from these predictions.

