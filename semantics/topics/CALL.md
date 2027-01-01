# Contract calls, ownership and observable effects

[Cases](CALL.tsv) predict who supplies code, whose state changes, which boundary determines the result and how call modes affect the same arguments. Beyond documented rules, the model relies on current declarations and necessary rule definitions. No node or test output was used to calibrate it.

## Setup and notation

Each row is independent. H is mainnet height 900000. Read subsequent observations at H+1 after acceptance or a replacement H from the original parent after rejection. M is a funded main signer. Each H sequence is one type 3 transaction with sufficient gas, zero marks, valid address table and kind 44 bytecode. Deployment uses kind 40. Main indices use actual transaction table positions. Contract library indices start at 0. Use canonical short calls where available and CALL otherwise. Notation specifies bytecode operations and data independently of optional FitSH header checks.

- Deploy Q,P,L,B,A in that order in earlier blocks. P,Q have no parents and are update-locked. P libraries [Q], Q libraries empty. B inherits [Q], L has no parent, A inherits [P,Q] with libraries [L,B]. Parent libraries belong to the instance parent set. Parent hooks are disjoint. Variants keep only necessary functions and links, using distinct selectors except for matching overrides. D is a deployment candidate only.
- S is the SGET/SPUT table with one-byte key k=0x6b. External initializers set u8 S[k] to A=10, P=20, Q=30, L=40, B=50. M has no contract table. Globals G and address memory Mem start empty per transaction. E(X,v) means LOG1 at X with topic0=u8(7), data=v and other topics Nil. U(v) writes S[k]=v and emits E(current address,v). Event sequences describe generation. Persistent queries depend on receipts being enabled.
- M starts Main by default. A.f is Ext Edit to A's own external wrapper. A.p reaches an external wrapper declared only on P via A. Arrows into code describe its body. Default Invoke effect is Edit, argument Nil. Successful external Edit targets carry external. Callers consume ordinary returns and Main ends with u8(0). External t performs U(11/21/31/41) on A/P/Q/L respectively. Only Q declares external q doing U(32). r reads current S[k]. Row overrides apply. Numbers default to u8, brackets denote lists, parentheses tuples. X/Y means context X with code Y.
- Transfer cases start M,A,B and script Z at 100 SAT each. Z cases register a matching kind 46 proof with library [L] at transaction top level before paying signing address M. Normal callbacks return zero. CALL-047 through CALL-052 are MODEL because positive SAT funding on mainnet is unconfirmed.
- F(X,Y) is AstSelect(1,1) over two Main entries, trying Y only on business Revert. Balances show business changes. No new persistent state excludes successful logs and changes to transaction records, rewards and fees. Compare discarded effects to the initial state and temporary values only at their stated point.

## Rules

**CALL-R01 Implementation lookup.** T is this, C current code owner, K its library table. Search direct parents in declaration order. Choose the first matching implementation O before checking access and ABI. All successful calls switch to O's library table. This and Self inside an inherited function can write the same address using different implementations.

| Call | Candidates in order | New this and context |
|---|---|---|
| This | T then parents(T) | Retained |
| Self | C | Retained |
| Upper | C then parents(C) | Retained |
| Super | parents(C) | Retained |
| Ext i | K[i] then parents(K[i]) | Both K[i] |
| Use i or CODE_CALL i | K[i] | Retained |

**CALL-R02 Admission and visibility.** Deployment checks stored call sites with T=C=candidate. Main has no stored-code review and its root T and C are absent. Only Ext Edit requires external. A visibility failure stops at the first match. RV64IM needs Pure Invoke. Replacement inheriting the current effect cannot substitute. A legal parent contract has no parents and cannot store a function containing Super.

**CALL-R03 Permissions.** Apply entry restrictions then current effect restrictions. Main depth 0 Edit Invoke permits only Ext. P2SH Edit Invoke permits only Use at any depth. Abst forbids every Ext at every layer. Effects can stay level or move right along Edit → View → Pure. Reads of S,G,Mem require Edit or View. Writes and logs need Edit. ACTENV and ACTVIEW forbid Pure. ACTION additionally needs Main, Edit and depth 0. Data operations and container changes follow operand rules separately.

**CALL-R04 Replacement.** CODE_CALL reuses workspace and intent stack, keeps effect and original output constraints, converts the top slot to the target input, switches code owner and libraries, resets PC to 0 and adds one logical call depth. Original execution never resumes. Ordinary Invoke returns must satisfy every layer including final-call forwarding.

**CALL-R05 ABI.** One slot crosses the boundary. Normally pass Nil for zero arguments, the value for one and a tuple for more. Argument tuples allow 15 items and result tuples the container cap of 32. Zero declared types leave the slot unconverted, one converts the whole value and several require an equal-length tuple converted elementwise. Implicit conversions permit same types, lossless unsigned integers and valid Address/Bytes conversions in both directions. Check shape before lookup and types after choosing the target. Functions can pass Compo and Handle. Entry status must be scalar.

**CALL-R06 Workspace.** An Invoke child has separate stack and local limits, each 256 minus all live ancestor usage of that kind. Pop the parent's argument before counting it in the child. Each fresh heap is empty and grows independently in 256-byte segments. Containers may be shared across calls. DUP preserves identity and CLONE makes a copy. An immutable tuple can contain a mutable list. Main and P2SH start at depth 0, Abst at 1. Resulting call depth must stay below 32.

**CALL-R07 Returns and rollback.** Ordinary results are data. Main succeeds on zero values, false or Nil. F can catch true. Integer 1 faults and composite values cannot be statuses. Rollback removes ledger changes, visible events and volatile writes while keeping spent gas, cache warmth and consumed log quota. Total log quota is 9600 bytes of actual topics and data excluding address and encoding prefixes.

**CALL-R08 Reentry.** Synchronous payer authorization precedes receiver notification. Each opens a separate entry, shares transaction resources and volatile state and restores entry depth on leaving. Sibling ACTION callbacks under Main both use reentry level 1. Standard ACTION in callbacks fails permission first. These mainnet restrictions preclude constructing level 2 that way. Entry level is independent of function depth.

## Charges and anchors

Count BASE once. Listed gas quantities are components. Main/P2SH/Abst entries cost 48/64/80. Invoke and replacement add no entry charge. A cold edition costs 32 + ceil(raw_size / 64) resource gas, reusable at the same version. IR costs ceil(original length / 20) each activation. CALL, CALLEXT, CALLEXTVIEW, CALLUSEVIEW, CALLUSEPURE, CALLSELF, CALLTHIS, CALLSUPER and CODE_CALL have base charges 24,24,20,12,12,10,16,16,16 respectively. Storage costs are 8 for a u8 SGET hit, 64 for a one-byte key and u8 write and 2 for the two u8 values in E, totaling 66 for U. Rejection costs 0 on chain.

- Mainnet binding uses `fullnode/mainnet/src/execution/transaction_rules.rs` bind_hvm, `mainnet/exec-params/src/lib.rs` flags_at and `mainnet/params/src/lib.rs` AST_SNAPSHOT_TRY_GAS.
- Lookup and admission use `hvm/wire/src/rt/callsite/mod.rs` candidates, `hvm/src/contract/{admission,static_calls,resolve,policy}.rs` and Cross-contract call checks in `fitshc/CLI.md`. Permissions use `hvm/src/backend/contract_calls.rs` check_call_mode and `hvm/src/hosts.rs` spec.
- Frames and ABI use `docs/HVM-EXECUTOR-ARCHITECTURE.md` CODE_CALL, `hvm/src/frame/{exec,prepare,boundary}.rs`, `hvm/src/backend/driver.rs` settle_return and `hvm/wire/src/rt/{func_argv,value/tag,value/container,cap}.rs`.
- Entries and charges use the three lifetimes in `hvm/README.md`, `hvm/src/machine/entry/{scope,returns}.rs`, `hvm/src/machine/hooks/mod.rs` transfer_call, `hvm/wire/src/receipt.rs` VmLog, `hvm/wire/src/rt/gas.rs`, `hvm/src/gas/schedule.rs` and `protocol/action-derive/src/list/ast_select.rs` ActionDispatch.

ASSUMED details still need formal review, especially the raw zero-type slot, replacement depth and Pure list aliasing. The inputs fix bytecode. Compiler-added argument drops, copies or explicit conversions change those inputs. No extra entry or host policy is injected.

## Design review

CALL-R03 and CALL-R06 allow Pure to affect data observed by a caller. Pass a list [2] through DUP to a Pure function appending 3, then store its original reference's length. The caller writes 2. Adding CLONE makes the caller write 1 instead. A compiler or author treating Pure as preserving all input data could change this result by omitting a copy. Specify that Pure restricts host effects and document container sharing separately, including aliases inside tuples. Preserve explicit copies whenever the original value must survive.
