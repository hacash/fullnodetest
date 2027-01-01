# Entry reach and the point of refusal

[Row review](entry-reach.tsv) follows the original [60 LIF histories](../topics/LIF.tsv) and [82 RLY placements](../topics/RLY.tsv) in order. It includes all 46 DERIVED histories and 96 ASSUMED cases. Each row names a prerequisite, a distinguishing observation, the predicted consequence and a competing reading. The letters in the evidence column point to derivations below. Addresses and letter names are local to [LIF](../topics/LIF.md) or [RLY](../topics/RLY.md).

| Primary histories | Accept | Reject | Supported | Revise |
|---|---:|---:|---:|---:|
| LIF, MAIN | 27 | 33 | 58 | 2 |
| RLY, MODEL | 36 | 46 | 82 | 0 |
| Total | 63 | 79 | 140 | 2 |

SUPPORTED means the selected consequence follows under the stated premises. REVISE identifies an error in the reviewed wording, even after correction. No additional case-specific premise or unresolved choice required a CONDITIONAL or OPEN label. Exact deployment, bytecode validity, quotas, signatures, full meter totals and the independent approval of provisional protocol choices remain conditions for use. This paper review covers functional behavior under the local declarations. It supplies no execution evidence and leaves all RLY predictions at MODEL reach.

Two observations need revision. Neither changes acceptance.

- **LIF-008** has two debits before the first receipt. At S the first transaction follows 32 → 31 → 29. Only then can D(b), D(a) produce 2. The next transaction debits another 3.
- **LIF-021** opens with M(a). M(bb) is the first child of K and the **second** booking Main. Undoing the first Main would lose the reservation that the final callback must check.

## W · Establish that a payment can run

In strict transaction preparation inspect every action, including each unselected descendant. A kind 41 must be top level with only guard companions. A 46 must be top level but can occur twice. Thus 055–057 fail before escrow, whereas 054 can reach a second registration. Match the script root to the library list, code, path and separate setup funding. The witness belongs to this transaction. Reusing W for several spends issues a new authorization request each time.

The ordinary payer signs as main. The host resolves kind 14's explicit source, but the signature check applies to signer addresses. S is authorized by its lock. Write both HAC legs provisionally, run the sender lock, then the receiver hook. A missing W can therefore have a local debit and credit without a lock entry. In RLY the kind 1 fallback is a direct AST payment from P to F, independent of any permission to execute the SEND opcode. Keep the 45-byte kind 14 and 24-byte kind 1 bodies separate from their two-byte kind tags.

For a binding, order LIF deployments Q,L,N,R,A,B. First determine addresses from creator and nonces. Build the script using the venue addresses and L, then insert the resulting S in R. The lock has five packed fields including U16(14), encoded amount bytes and final Nil. Payable receives two, S and the same bytes. Receiving setup funds at S runs no lock. For RLY, resolve B before L, L before U, and U before A. Bind the final script to its own funded S whenever the lock changes.

References from the workspace root include `hvm/wire/src/action_sets.rs`, `protocol/protocol/src/validation/level/mod.rs` (visit and check_top_rule), `protocol/base/src/execution/runtime/mod.rs` (Dispatcher::admit), `protocol/protocol/src/actions/transfer/{hac,execute}.rs`, `hvm/src/action/p2sh.rs`, `hvm/src/machine/transaction.rs` (hook_plan) and `hvm/src/machine/hooks/{mod,p2sh}.rs`.

## I · Separate the state owner from the code provider

A parent must have no parent or update hook. Every library of a parent must also be a direct parent of the instance. When any parent lists libraries, reserved selectors must be unique among parents. LIF closes R → N by including both. The independent library L can have Q as a parent and an update hook because L is outside this parent set. In RLY both links U → L → B must be covered, which accounts for all three parents. Only U contributes reserved selectors there.

LIF Payable selects R's table [N]. Use.Edit reaches N.book with the venue as this and context. For a one-byte kind, new checks the owner's live kinds before assigning a number. Pass the resulting handle to use, put the pair (k,U8(n)) on that binding, and supply Nil to the zero-argument defer_current control. Each NTCTL consumes one packed operand and leaves a result. Consume each unused Nil. The binding is frame-local and the record is transaction-local. A registration contains the venue and explicit bound scope. The native require in D returns the actual stored value. A successful new alone would leave the frame unbound.

In RLY, Payable can call defer with Nil directly. Its key is (A,Some(None)), an explicit unbound scope. The earlier write, authorization to register, queue item and seen key belong to different parts of the transaction state. The inherited implementation changes neither the recorded address nor the status owner. There is no need for an intent in RLY.

See `hvm/src/contract/{admission,resolve}.rs`, `hvm/src/machine/entry/reserved_call.rs`, `hvm/src/frame/exec.rs`, `hvm/src/intent/mod.rs` (create), `hvm/src/native/control/{binding,intent_data,intent_guards,defer}.rs`, `hvm/src/backend/services/native_calls.rs` and `hvm/src/machine/runtime/deferred.rs`.

## J · Restore the right prefix

Charge 40 before opening a child. Count a merged child as one success at its parent. Stop at the maximum or at list end, then compare with the minimum. Failing the first of two required children still leaves the second to attempt. A Revert restores that child's opening ledger and volatile state, including subtotal, global, live records, number generation, queue and seen keys. A later ancestor Revert can erase a successful child. W, paid gas and loaded editions remain outside this snapshot. A Fault stops traversal. A new transaction starts a fresh VM. Label each reused ID by transaction and attempt.

For the default tree on empty venues, spend 1 before K. Each restored alternative starts again at 1. The table lists the actual lock subtotals after that prefix. A parenthesized last number exceeds the cap. A star means voluntary refusal after successful authorization.

| Cap | cb | bc | Floor reads A | Outer alternatives | Paid edges | Registrations attempted successfully | D entered |
|---|---|---|---:|---|---:|---:|---:|
| 6 | 4,6* | 3,6 | 4 | neither | 5 | 5 | 3 |
| 5 | 4,(6) | 3,(6) | 1 | d=5 | 6 | 4 | 2 |
| 4 | 4,(6) | 3,(6) | 1 | d=(5), b=3 | 7 | 4 | 2 |
| 3 | (4) | 3,(6) | 1 | d=(5), b=3 | 7 | 3 | 2 |
| 2 | (4) | (3) | 1 | d=(5), b=(3) | 7 | 1 | 0 |

Add the opening A balance to the floor column on later bookings. With A initially 4 a floor of 4 is true even in the last four rows. The paired selection still has too few successes. At cap 6 and floor 5 on an empty parent, All instead loses a completed bc. In 013, b2 and d2 are both B registrations for the same numeric scope in different epochs. This separates restoration of the seen set from restoration of the callback list.

References include `protocol/base/src/action_runtime.rs` (child and select), `protocol/base/src/execution/exec_session/session.rs` (run_ast), `protocol/protocol/src/actions/guard/execute.rs` (BalanceFloor), `hvm/src/machine/transaction.rs` (begin_scope and end_scope) and `hvm/src/machine/runtime/{mod,volatile}.rs`.

## D · Derive the receipt and the exit

After all top-level actions finish, traverse the surviving registration list backwards. A service appends its digit to g. The reservation records the g at that point. Its coverage therefore consists of the suffix **after** a in registration order, read backwards. The six permutations abc, acb, cab, bac, bca, cba give 32, 23, 2, 3, 0, 0 at the checker. Only the first three pass. In cab the older c adds to x and g afterwards. In bac the older b never runs. A missing g becomes zero, and writing U8(0) still consumes a write before refusal. Omitting a leaves any old r intact.

An ordinary Bool is data. At a successful entry settlement, a forwarded true in Main, P2sh or Payable produces Revert, catchable inside an active selection. In Deferred or Change the same return faults. The drain occurs after selections finish and before refund. A failed callback cannot reopen selection. Record invocation, local writes, entry settlement and the returned status separately, especially when a later block rejection erases them all.

See `hvm/src/machine/entry/{invoke,returns,scope}.rs`, `hvm/src/machine/instance.rs` (drain_callbacks), `hvm/src/backend/services/{volatile,status}.rs` and `hvm/src/state/status/{mod,operations}.rs`.

## U · Predict the edition before judging approval

Check the next revision, merged code and stored calls before pricing. A local Deferred addition selects Change even when the old body was inherited. Adding a local cap moves an existing ordinary selector's owner from Q to L and also selects Change. Replacing a local body selects Change directly. Price the edit provisionally, invoke the **old** approval hook, then save the new record and edition. A candidate read at admission incurs no runtime load. In 060, admission is during the update action, after transaction gas initialization.

Ext.View in S searches L then Q. Use.View in the stored B body searches only L, so mark is always available but an inherited-only cap is insufficient. X and Y change independent fields. The service order c,b gives 32 under old digits and 36 after Y with the original mark. Reversing it gives 23 and 63. X changes only which codes a accepts. Z restores the old digits without reversing Y. A later cap edit keeps the current mark. Distinguish B's execution of its own D from L's ownership of the mark body in 048.

See `hvm/codegen/src/contract/edit.rs`, `hvm/src/action/{update,fees}.rs`, `hvm/src/contract/{admission,static_calls,loader}.rs` and `hvm/wire/src/rt/callsite/mod.rs` (anchor_semantics).

## V · Locate the reader

In a reader transaction use indices 1 and 2 of [P,A,B]. Each external read runs in the venue's context. Distinguish a missing status from U8 zero before applying the reader projection. All five observations occur, including the two exact U64 zhu conversions for serial 1. Whole HAC amounts here have zero residue. Within the booking transaction the balances lead x and r. Across a transaction boundary the drain has finished. Across a confirmation boundary the previous results are protected as well.

A non-strict mismatch still succeeds after paying F two zhu. A strict mismatch pays nobody and returns true. In 029 the second booking's D(a) is its third callback. Even a byte-identical r rewrite costs 64. In 051 and 052 the single mismatch is at r, yet the latter retains two rewards and five ordinary transactions.

See `hvm/wire/src/envfunc/requests.rs`, `hvm/src/envfunc/balances.rs` (fungible_balance_of), `hvm/src/backend/host_actions.rs` and `protocol/protocol/src/exec/standard.rs`.

## G · Derive each relay gate

Read the [110 placements](../hvm/relay.tsv) independently of which primary rows selected them. Build probe() and ping() with **empty parameter lists** and a Bool output. Pass one packed Nil operand and consume it. A declared parameter of type Nil is illegal. A Main starts with no argument. An ordinary forwarder can explicitly return the Bool. An ignore wrapper must resume, consume the Bool and succeed. A tail invocation with no remaining instructions cannot implement ignore. CODE_CALL replaces the body and keeps the old return constraint, so the replacement must itself produce the intended Bool.

A stored call needs an admitted target and a recognized instruction even when a dynamic gate will deny it. In particular the host scan recognizes action 1, and stored Ext.Edit to B can resolve its external ping. The scan does not decide a future frame's entry kind, current effect or depth. For ROOT, keep the probe inline. For the other sites use L's own table [B] once L begins. Name the state owner, code owner and library table separately at every transition.

| Probe | Route to probe | Logical depth | Entries active before current entry | Context, this | Runtime cold loads up to probe |
|---|---|---:|---:|---|---|
| ROOT | Main resumes | 0 | 0 | P, absent | A,U |
| TAIL | CODE_CALL T[1] | 1 | 0 | P, absent | A,U,L |
| AFTER | Ext T[1] | 1 | 0 | L,L | A,U,L |
| LOCK | Use S[0] | 1 | 1 | S, absent | L |
| HOOK | Use U[0] in Payable | 2 | 1 | A,A | A,U,L |
| FINAL | Use U[0] in Deferred | 2 | 0 | A,A | A,U,L |

The load column ends **before** any probe operation. B loads only on an admitted ping, at T[2] for ROOT and L[0] otherwise. LOCK delivery subsequently loads A,U. Resolving inherited Payable or Deferred stops at U. An ordinary call increments logical depth, preserving entry kind. The splice also increments logical depth. Active-entry accounting only changes on chain entry and exit. Payable and the lock each run with Main suspended, sequentially.

For host instructions, Pure gives ActDisabled before policy lookup. Otherwise ACTENV is permitted and SEND requires Edit in depth-zero Main. A denied SEND never reaches body extraction or ledger dispatch. For a user call, first forbid Ext in Abst, non-Use Edit in P2sh and context-preserving Edit Invoke at the outer Main. Then forbid increases from Pure or View. An allowed Ext changes state context to B. An allowed Use changes code and table while retaining the previous this and context. These checks yield the following partition.

| Stage | Deliver | Retry | Gate fault | Late true | Total |
|---|---:|---:|---:|---:|---:|
| ROOT | 5 | 1 | 1 | 0 | 7 |
| TAIL | 5 | 1 | 1 | 0 | 7 |
| AFTER | 12 | 3 | 9 | 0 | 24 |
| LOCK | 11 | 3 | 10 | 0 | 24 |
| HOOK | 9 | 3 | 12 | 0 | 24 |
| FINAL | 9 | 0 | 12 | 3 | 24 |
| All placements | 51 | 11 | 45 | 3 | 110 |
| Selected primary cases | 31 | 5 | 45 | 1 | 82 |

For each ordinary site the seven additional placements are View PASS, both View STOP policies, View HEIGHT, Pure PASS and both Pure STOP policies. They add five deliveries per site. The two forwarded votes add two retries per synchronous site and two late refusals at FINAL. These are RELAY-023–026, 031–033, 047–050, 055–057, 071–074, 079–081, 095–098 and 103–105. The matrix is a larger domain containing the selected rows.

The 45 gate faults split into 17 ActDisabled (13 SEND, four HEIGHT), 12 CallInAbst, three CallOtherInP2sh, one CallOtherInMain, five CallLocInView and seven CallInPure. For example, Pure XE from AFTER reaches the effect rule. At LOCK the script rule stops it. At HOOK and FINAL the reserved-entry rule stops it. Equal ledgers across these four sites cannot establish which gate ran.

- **Deliver** retains S=7 and A=2 HAC, A.k=1 and A.z=2. F gets zero. Only ROOT SEND also pays D three zhu.
- **Retry** means the first child reverted and the second paid F one zhu. S=9, A=0, both keys absent. There are two attempted edges. Every other placement attempts one.
- **Reject** retains the opening state and pays neither recipient. LOCK stops before k. FINAL stops after z. At other denied sites only k has been written. A single early Revert and a gate fault at the same point have different fees and fallback effects.

See `hvm/wire/src/rt/{func_argv,value/tag,verify/instruction}.rs`, `hvm/src/frame/{boundary,prepare,exec}.rs`, `hvm/src/backend/{driver,contract_calls,host_actions}.rs`, `hvm/src/hosts.rs`, `hvm/src/hosts/bridge.rs` and `hvm/src/contract/{policy,resolve,static_calls}.rs`.

## M · Check the cost of reaching the claimed step

Keep separate counts for entered Mains, locks, Payables, Deferred, approvals, dispatched ACTIONs and paid edges. Their bases are 48,64,80,80,80 compute, 49 compute per literal PBUF and ACTION pair, and 40 direct per edge. Add the reader Main separately where applicable. For a 45-byte body the resource charge is ceil(45/32)+ceil(45/12)=6. For a 24-byte body it is 3. A forbidden SEND can execute PBUF and attempt the opcode without paying body extraction or making a transfer. Successful ordinary HAC actions carry no extra9. Count instruction bases, resource charges and nested entries once. A complete LIF booking helper uses four controls costing 64 compute and 52 native resource before returned sizes. A failed new has no successful native return price. D adds a require costing 16 and 6 before returned size.

Each one-byte key and U8 status write costs 32+32 storage. Each successful U8 read adds 8. A miss adds zero dynamic storage. The first subtotal key costs 20 resource, the first global key 32, plus normal copy costs. Charge each transaction's first runtime contract resolution 32+ceil(raw bytes/64) resource. The LIF standard route loads L,Q,A,R,N,B. Its first lost cb already pays for B. The local cap removes Q. A reader in a fresh transaction loads A and B anew.

For LIF-046 the three bookings supply 11 Mains, 17 locks, 14 Payables and eight D. Add one reader Main and four approvals. Entry compute is 12×48 + 17×64 + 26×80 = 3744. The edges cost 17×40 = 680 direct. The 17 booking letters contribute 833 compute and 102 resource. The successful reader payment adds another 49 and 3. Cold counts by transaction are 6,1,1,1,5,1,5,2. Eleven status writes plus eleven hits give 704+88=792 storage. These are component totals, with the remaining instructions and actual byte sizes still to be priced.

Using the explicit LIF activation ceilings gives compute at most 6×70 + 7×49 + 7×1200 + 3×750 + 1300 = 12713. Resource is at most 6×8 + 7×6 + 7×380 + 3×140 + 300 + 6×96 = 4046. With 312 storage and 400 direct the total bound is 17471. The separate 18009, 6100 and 111911 bucket limits and total 111911 all hold under those ceilings. At budget 147 in 058 the fourth edge is requested and unpaid. Its target never opens. Record the request separately from the three paid edges.

For RLY, each placement has one Main and one lock. Thirteen LOCK stops precede Payable. Thus 97 of 110 placements reach k and register. The 51 deliveries plus the 15 FINAL rejections reach z, for 66 drains. This gives 64×(97+66)=10432 attempted storage and 121 edges across independent placements. The primary subset has 71 Payables, 44 drains, 7360 storage and 87 edges. Summing independent work is a counting check only. No individual transaction carries that aggregate bill.

See `hvm/wire/src/rt/{gas,native,cap}.rs`, `hvm/exec/src/{prices,builtin/values}.rs`, `hvm/src/gas/{schedule,settlement}.rs`, `protocol/base/src/action_runtime.rs` and `mainnet/{params,exec-params}/src/lib.rs`.

## P · Check the surviving head

The canonical signer field alone takes 99 bytes. A 10000-zhu fee divided by more than 20 billing bytes lies below the 500-zhu floor. Thus escrow is 55955500 zhu at byte 99 and 73500 at byte 1. No rebates apply. For each surviving transaction with gross gas u, refund escrow less 500u after drain, then charge the 10000-zhu fee. At full price an edit of b bytes costs 500×10000×b zhu. It consumes no discount quota. Keep counters, identity, exact edition and burn events separate from the owner's debit.

For t retained ordinary transactions, h surviving blocks, total gross gas u and total edit bytes e, P loses 10000t + 500u + 5000000e zhu plus surviving P payments. M gains 800000000h + 10000t zhu. In 046, t=8 and h=5, C gets one zhu and M receives 4000080000 zhu. Four edits of at most 2048 bytes cost at most 409.6 HAC. Even adding eight maximum escrows and fees leaves P solvent. In RLY, S funds X separately and P can cover the entire escrow plus either small ordinary payment. A rejected block preserves only the last confirmed prefix, even where the rejected transaction had a provisional identity, precharge or completed edit.

See `protocol/base/src/types/transaction/billing.rs`, `protocol/protocol/src/exec/{standard,gas,accounting}.rs`, `hvm/src/action/fees.rs`, `hvm/src/contract_vm/discount.rs` and [BASE](../ACCEPTANCE.md).

## Design conclusions and future checks

1. If the receipt must cover every payment, specify a booking identity, the required members and the point when membership closes. Compare 003, 008 and 030. The current checker can certify a suffix, and a fresh sale can preserve an unrelated earlier receipt.
2. Check intermediate provider combinations when approving edits. A passing gate establishes a fact about old state. It cannot guarantee that a later dependency still produces an accepted digit. Among 035–045, retain the provider of each result even if its numeric value is unchanged.
3. Record the entry kind, depth, active-entry count, effect, state owner, code owner and table before each relay decision. Compare ROOT and TAIL on SEND and UE in both directions. A payment signature alone cannot explain either difference.
4. Compare each attempted write, registration, balance and fee with its parent checkpoint, then with the published head. A missing final key alone cannot distinguish a skipped write, a restored write or a rejected block. Preserve the first failed gate even when multiple rules would independently bar the operation.
