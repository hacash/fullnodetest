# HVM calls across successive contract revisions

[Cases](LNK.tsv) follow the same selectors through multiple approvals, library changes and payments. They predict outcomes from the stated rules and input programs. No execution result supplies a premise. [CODE](CODE.md), [CALL](CALL.md), [STORE](STORE.md) and [HOOK](HOOK.md) supply the underlying rules. All account and program bindings here are local.

## Reading a history

- Start each row independently at H=900000 under strict mainnet rules with a valid parent and reward transaction. Each slash separates transactions. A double slash advances one block, confirming everything to its left. Judge only the final block. An arrow joins ordered actions within a transaction. Brackets in Main group successive calls in one kind 44 action. Use fresh identities, valid signatures, zero reserved marks, actual address table indices and well-formed bytecode. Each type 3 transaction uses gas_max 99, fee 1000000 u238, adequate block space and budgets. M and N are distinct ordinary signers with 1000 HAC each. M pays unless the transaction starts with N or is a standalone C call. The miner and ordinary recipient F are distinct from them and each other.
- Before H deploy Q,P,L,K,A,B,C in this order using kind 40 with M and four-byte nonces 1 through 7 respectively. All start at revision 0. Omit A,B,C when A itself is the deployment candidate. Use empty constructor arguments. No constructors or deferred work. Any changed fixture is built in its own history. Give each ordinary selector a four-byte big-endian unsigned number starting at 1 in the order set, t, m, v, th, sh, up, su, tag, b, c, n, g, cut, take, tail, end. Use the shortest call encoding where available. Bytecode descriptions specify the operations, independent of compiler conveniences. Bind the precise encoding and its size before final metering.
- Single-letter state keys are one-byte ASCII in the SPUT/SGET status table. Values default to U8. All keys start absent except s. An external set(U8) on each contract writes its own s and returns Nil. Use earlier calls to initialize Q,P,L,K,A,B,C respectively to 11,41,21,31,51,61,71. Keep status separate from code. Changes to s never change a constant m. A bare k,y,z,h,p or j in a result belongs to A unless qualified. Assignment lists identify the last write per key. Preserve all other keys and balances outside BASE. Inspect intermediate writes even when final bytes equal opening bytes.
- U(X,e) is a top-level kind 41 update of X to its immediately following revision using edit e. Multiple edits in one U are merged once. D(A) is a kind 40 deployment. Xr such as A2 in commit means the record resulting from all stated edits and its matching edition (revision r, raw size, digest). Status writes of A's Change and Append are abbreviated G(h,p) and J(j). Earlier successful writes survive until overwritten. A failed block leaves its parent intact, including earlier confirmed transactions. A next observation starts independently from that surviving head. A probe that would fault cannot publish its attempted writes.

## Contract bindings

All ordinary functions below are external bytecode unless marked internal. A call with no argument passes Nil. Functions with input x take U16 by default. Ordinary functions declare U8 output unless stated otherwise. The set function leaves output undeclared. The selectors b and c return the same value they store. Child data are consumed by Main, which returns Nil unless explicitly forwarding a status. Root calls use Ext.Edit through the actual transaction address table unless marked otherwise. Slot numbers in stored bodies start at zero.

| Contract | Parents | Libraries | Initial behavior |
|---|---|---|---|
| Q | none | none | t(x) returns SGET(s). m() returns the constant 11. No hooks. |
| P | none | Q | v(x) forwards Ext.View 0.t(x). th, sh and up call v(x) with This.View, Self.View and Upper.View respectively, write the answer to k and return it. PayableHAC writes Use.View 0.m() to y and returns Nil. |
| L | none | Q | t as on Q. m() returns 21. Both update hooks return Nil. |
| K | none | L | t as on Q. m() returns 31. Both update hooks return Nil. |
| A | P,Q | L | su(x) calls Super.View.v(x), writes the answer to k and returns it. Internal tag() returns 1. Both update hooks as below. No local v or PayableHAC. |
| B | none | A | b(x) calls Ext.Edit 0.v(x), writes B.k and returns the result. Only Append, returning Nil. |
| C | none | A | c(x) calls Ext.View 0.v(x), writes C.k and returns the result. Only Append, returning Nil. |

A's Change, called G, writes h from Self.View.tag(), then p from Use.View 0.m(), then returns Nil. Append, called J, writes j from Self.View.tag() and returns Nil. Both receive Nil. A changed approval result follows these writes unless specified otherwise. B(x) means Main invoking B.b(x), C(x) similarly invokes C.c(x). The default x is U16(256), including calls written without arguments. N can also call B. UseView(X.f) is a direct Main Use.View of that selector. V(X.f) means a direct Main Ext.View. Set(X,i) invokes X.set with U8(i).

| Edit on A | Contents |
|---|---|
| a | Add or replace external v(x) forwarding Ext.View 0.t(x). |
| b | Replace library slot 0 with K and change tag to 2. |
| c | Replace slot 0 with L and change tag to 3. |
| d | Append K and add external n(x) forwarding Ext.View 1.t(x). |
| e | Add or replace external v(x) forwarding Ext.View 1.t(x). |
| swap | Replace slots 0 and 1 with K and L respectively in one edit. |
| i, u, iu | Body as in a. In i make v internal. In u declare U8 input. In iu apply both changes. |
| gate | Install G as above returning Bool(p equals 31), using the value just written. |
| gv | Install G that performs the two writes, calls This.View.v(255), drops the answer and returns Nil. |
| Y, Ytrue | Install PayableHAC that writes Use.View 0.m() to y, then returns Nil or Bool(true) respectively. |
| Yv | Install PayableHAC that writes This.View.v(255) to y and returns Nil. |

On any address +g adds an unrelated external g() returning 7. On B, view replaces b's inner Ext.Edit with Ext.View and otherwise leaves b unchanged. On L, bool changes m to take one Bool while returning 21. plain restores m() returning 21. On L or K, relay replaces t(x) with Ext.View 0.t(x) and base restores t(x) reading s. Expressions such as slot0=K denote only that replacement. A plus joins changes in one edit, so view+g also adds g. An edit preserves all unlisted fields.

## Rules

**LNK-R01 Parent closure.** P has no parents and neither update hook. Because P lists Q, A has to inherit Q as well. The same restrictions therefore apply to Q. Parent reserved selectors must be disjoint. A's library list has no bearing on this requirement. Changing P or Q after deploying A would require an unavailable prior hook, even to introduce the first such hook. Changing A's parents is itself inadmissible. An upgradable L can instead be a direct library of A.

**LNK-R02 Frame selection.** Choose the first implementation in candidate order, then check access and arguments. Use the selected implementation's library table. Ext sets context and this to the target address. This, Self, Upper, Super, Use and CODE_CALL keep context and this. On ordinary return restore the caller's bindings. With unchanged s the table gives the complete dispatch comparison for five sites over three revisions. Entries show code supplying v, address supplying t and the result. Each th, sh, up or su writes A.k, even if P supplied both wrapper and v. B and C instead write their own k.

| Site | A0 | After a | After a then b |
|---|---|---|---|
| B.b or C.c via Ext | P Q 11 | A L 21 | A K 31 |
| A.th via P, This | P Q 11 | A L 21 | A K 31 |
| A.sh via P, Self | P Q 11 | P Q 11 | P Q 11 |
| A.up via P, Upper | P Q 11 | P Q 11 | P Q 11 |
| A.su via A, Super | P Q 11 | P Q 11 | P Q 11 |

**LNK-R03 New slots.** Apply replacements within the old bounds and append after replacement. Check uniqueness on the merged list. Validate all stored bodies, even unused ones, against that list. An existing body cannot point at a future slot that is out of bounds today. Adding a library and an unrelated selector using it can invoke J. Shadowing P.v moves an existing implementation and invokes G even when every local selector in the edit is new. Replacing any slot or function also invokes G. Exchanging two slots in one edit may pass even when either replacement alone duplicates an address.

**LNK-R04 Ordering and editions.** Within one block transactions see the latest successful writes. They start with separate runtime caches. At every lookup check the whole edition against the ledger before reuse. Repeated executions in one transaction share code warmth and read current status. An approval and a subsequent caller can observe two editions in consecutive transactions. An edit cannot intervene between two calls in a single Main, between attempts in an AST or while a caller is suspended. Kind 41 allows only guard siblings at top level. A rejected block publishes no prefix.

For the two ordered edits a before b and the two ordered observations B before C, exactly six orders exist. Below, each letter is a separate transaction. All accept with A2, h=1 and p=21. No final read of A alone identifies the order.

| Order | B.k | C.k | v providers at B,C |
|---|---:|---:|---|
| B C a b | 11 | 11 | P,P |
| B a C b | 11 | 21 | P,A |
| B a b C | 11 | 31 | P,A |
| a B C b | 21 | 21 | A,A |
| a B b C | 21 | 31 | A,A |
| a b B C | 31 | 31 | A,A |

**LNK-R05 Approval.** Validate the new image and its links, then provisionally charge and count the edit. Run exactly the chosen old hook with the current contract, its old table and its old functions. Other addresses already see any previous transactions. Run the hook as Abst, with Ext forbidden at every depth. A true status faults. On approval publish record and edition together, retaining hook writes. Candidate code can repair a stored call site and still leave old authorization unable to execute. For a,b,c in succession G reads (1,21), (1,21), (2,31). After c the next G would read (3,21).

**LNK-R06 Access and argument order.** Choose the first matching selector before checking external visibility on Ext.Edit, then convert the packed input. The tested unsigned scalar values pass initial shape checks. A failed access or conversion precludes any call to t. An internal match never exposes the shadowed external P.v as a fallback. The complete table below varies A's first override. Numbers are stored results. X means CallNotExternal and T means CallArgvTypeFail. C's outer call remains Edit.

| Override | B(255) | B(256) | C(255) | C(256) |
|---|---:|---:|---:|---:|
| a | 21 | 21 | 21 | 21 |
| u | 21 | T | 21 | T |
| i | X | X | 21 | 21 |
| iu | X | X | 21 | T |

**LNK-R07 Readmission.** A revision check covers the merged local bodies and hooks, including old uncalled sites. It does not automatically readmit contracts linking to the changed address. A statically existing and accessible target may start failing when given the actual value. An Append-only caller can add another selector only if its remaining sites pass review. It cannot replace its broken body without old Change. When the dependency itself regains compatibility, the original caller can resume without a revision of its own.

**LNK-R08 Misses and recursion.** Ext includes parents. Use and CODE_CALL stop at the chosen slot address. A miss in Main faults even inside a selection. Deploying a caller with a stored miss fails earlier. After an override the same direct lookup may find the newly local selector. No edit removes a selector. Distinguish a missing selector from a present target that eventually runs out of depth. Links may close a cycle through another address without a direct self-reference. A depth of 31 is legal and entering 32 fails before the next lookup.

**LNK-R09 CODE_CALL.** For the splice cases add the following ordinary functions in the respective initial deployments. A.cut(x) declares U8 output. It prepares local 0=3, grows one heap segment, writes byte 4 at offset 0 and leaves stack [U8(2),x] bottom first. CODE_CALL 0.take replaces its body. A trailing return of U8(99) must never run. Internal L.take and K.take are U16→U16. First obtain m() by Use.View 0, then compute x + local 0 + first heap byte + m as U16. Leave the lower marker untouched. Write the sum to z and return the same U16. The replacements use Q.m or L.m respectively. The sums at L and K are x+18 and x+28. A's output declaration applies to the return. The child's output declaration does not add another conversion. An ordinary Invoke outside the splice still checks its own output.

- wide changes only A.cut's output to U16. narrow changes only K.take's input to U8. small changes only K.take's output to U8. Explicitly widen operands before addition. Keep the original input at the outer site. Each replacement converts the top argument, retains entry, effect, original output, workspace and intent stack, switches code and table, restarts at PC 0 and adds one logical depth. RET pops the answer and exits the frame.
- In the chain variant A.cut instead splices to 0.tail. Both K.tail and L.tail are internal U16→U8. K.tail splices to 0.tail on L. L.tail splices to 0.end on Q. Internal Q.end is U16→U16 and writes and returns U16(x+local 0+first heap byte). These slots are valid in dependency deployment order. No ordinary invocation intervenes. This variant uses the same outer workspace and marker.

**LNK-R10 Payment boundaries.** S is the version 5 address for library list [A], zero codeconf, the stated lock and no Merkle siblings. Pre-fund it with 9 HAC. A and F start with zero HAC. W registers kind 46 at top level with witness aa. T is W followed by AstSelect(1,1) over direct kind 14 S→A 3 HAC and kind 1 M→F 11 zhu. The lock receives (Bytes aa, U16(14), Address A, Bytes f80103, Nil). It calls Ext.View 0.v(U16(255)) and returns Bool(answer differs from 11). Use the identical lock and fresh W on every T in one row. A changed lock means an independently funded S. PayableHAC receives (Address S, Bytes f80103). No callback enters before lock approval. P2SH permits Ext.View, and only Use for an Edit Invoke. Abst allows Use but forbids Ext even in a nested View frame.

**LNK-R11 Rollback after selection.** D is one delivery, ΔS=−3 HAC and ΔA=+3 HAC with first child selected. Fallback R is ΔM=−11 zhu and ΔF=+11 zhu with second child selected. Sum business effects over the focal block, then apply BASE. Bool(true) from a lock or Payable restores that attempted transfer and all its writes, retaining spent gas and warm loads. Fault skips fallback. Earlier completed transactions in the same block survive only if the whole block accepts. A matching balance after a rollback cannot establish whether Payable ever ran.

## Costs, evidence and scope

- In cost fields +(...) includes BASE once, one scheduled reward per accepted block and full-price edit charges. !(...) publishes zero for the rejected focal block. Inside parentheses list distinct cold loads in order per attempted transaction of that block, with / resetting warmth and a dash for none. A failed lookup that reaches an existing contract still incurs its cold charge. A static review incurs none. A warm hit adds no cold charge. Probes and previously confirmed blocks are excluded.
- Per edit b is the encoded ContractEdit length. Pay exactly 500000000 × b u238, from the purity floor 50000000000 × b × 10000 / 10⁶. Choose canonical representable amounts and compact bodies. This raises the update count by one, bytes by b and contract burn by the payment on publication. No discount bytes. For deployment use encoded ContractSto length + 64 and the deployment counter. The full budget remains full. Include each provisional debit and its disposition in the evidence.
- At this fee the gas price is 50000 u238. Precharge 111911 units, refund 111911 minus actual metered units per accepted transaction. No rebates here. Include Main 48, P2SH 64 and Abst 80 per entry including entered failures. Each attempted selection child adds 40. Cold resource cost is 32 + ceil(raw size / 64). Compute includes Ext.Edit 24, Ext.View 20, Use.View 12, Self.View 10, full CALL 24, CODE_CALL 16, SGET 64 and SPUT 128. Dynamic storage adds 8 per U8 read, 64 per U8 write and 96 per U16 write for these keys. Include all other reached instructions and action costs. Entry and load expressions identify components of that sum. T with delivery has entry and attempt component 184. A lock refusal has 144. A Payable refusal has 224.
- In each row collect the admission and execution order, transaction and branch indices, visited and skipped candidates, selected selector, old and proposed editions, approval status, frame bindings and typed arguments and results. Compare every storage and balance change, rejected prefix, retained resource charge, records, fees and head. The observe field specifies an additional discriminator. A local trace alone never establishes publication. See [acceptance](../ACCEPTANCE.md) and [evidence](../hvm/evidence.tsv).
- MAIN means a construction at the stated parameters. Reach does not assert historical deployment. The static scan boundary, access and ABI precedence, visibility of internal View targets, replacement output rule, depth accounting and absence of a transitive library cycle prohibition are current assumptions. DERIVED predictions inherit any uncertainty in their premises. No row adopts a prospective requirement to keep dependencies compatible forever.

For example, LNK-016 has three Main entries and two approvals, giving 304 units of entry compute. The five transactions load 1+4+2+3+2=12 cold records. Count status storage separately. J writes one byte under a one-byte key for 64. B reads Q.s and writes B.k for 72. G writes h and p for 128. C reads K.s and writes C.k for 72. The last call reads K.s for 8. The sum is 344 storage units. M pays for both edits, B's invocation and A.n. N pays for C's invocation. The two payload lengths, reached bytecodes and version-specific record sizes are still needed for total charges.

## Source anchors

- Contract declarations and admissible updates use `hvm/wire/src/{contract/mod,rt/contract/record}.rs`, `hvm/codegen/src/contract/{admission,edit,load}.rs`, `hvm/src/contract/{admission,static_calls}.rs`, `hvm/src/action/{deploy,update,fees}.rs` and Contract updates and snapshots in `hvm/README.md`.
- Frame rules use `hvm/wire/src/rt/{callsite/mod,verify/stack,cap}.rs`, `hvm/src/contract/{policy,resolve,loader}.rs`, `hvm/src/backend/{contract_calls,driver,services/status}.rs`, `hvm/src/frame/{exec,prepare,boundary}.rs` and `hvm/exec/src/builtin/control.rs`.
- Approval and payments use `hvm/src/machine/entry/{reserved_call,returns,scope}.rs`, `hvm/src/action/p2sh.rs`, `hvm/src/machine/hooks/{mod,p2sh}.rs`, `hvm/src/machine/transaction.rs` and `protocol/action-derive/src/list/ast_select.rs`.
- Charges use `hvm/wire/src/rt/gas.rs`, `hvm/src/gas/schedule.rs`, `hvm/src/contract_vm/discount.rs`, `mainnet/{exec-params,params}/src/lib.rs`, [GAS-R03–05](GAS.md) and [STORE-R01,06](STORE.md).

## Design review

Two independent checks matter before a migration. First, can the current approval still run against today's dependencies? A replacement for a newly incompatible library can pass every candidate check yet never reach publication when G uses the old slot. Second, can existing callers and inherited callbacks still execute after publication? An unchanged This site can start dispatching into a different body. A payment can pass its lock and then fault because the same implementation invokes Ext under Abst. Record both call paths, the input widths they accept and a viable order of repairs. Keeping a dependency's old entry points usable through the migration is one way to preserve that order.

A script committing to a library address can change its payment decision twice with identical program inputs. A status write can even restore an earlier quote while the edition and the approval decision remain different. Review code identity, status reads and transfer authority separately. The closed comparisons above concern only the listed bindings and histories.
