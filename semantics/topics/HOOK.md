# Transfers, script authorization and HVM hooks

[Cases](HOOK.tsv) derive who must consent to a payment, which state they see and when another payment can replace it. Limits, error classes and call restrictions reflect current workspace assumptions. These are predictions without execution or replay.

## Inputs and notation

- `h` is height 900000. Each sequence is one strictly validated type 3 transaction with gas_max 99 unless marked otherwise. Type 2 uses 0. Signatures and fees suffice unless varied. Arrows give order or transfer direction. T1 and T2 denote separate transactions.
- M is the main signer, U and V additional version 0 signing addresses. A, B, P, Q and L are deployed version 1 contracts. S and R are version 5 scripts. Addresses are distinct by default. Library indices refer to real table entries. A and B have the receipt hooks needed for initial funding.
- H means HAC, t SAT, X and Y atoms of issued Assets 1025 and 1026. d and e are transferable minted six-byte diamond names, d lexically before e. A first payer starts with 9 units of the relevant asset and a first recipient with 0 unless specified. Diamonds are explicit. M separately funds fees and gas. Changes give business amounts. Diamond transfers update owner, both counts and the ownership index when enabled. Inscriptions persist. Positive SAT endowments are MODEL pending a mainnet funding history.
- W is top-level kind 46 for S with empty library list and path, zero marks, short verifiable code and hex witness aa. Hooks and locks check the stated types and values slot by slot and return Nil on match or a nonzero integer on mismatch unless specified. P55 and Y65, for example, denote Permit and Payable with selector numbers. k is an initially absent one-byte contract key accessed by SPUT/SGET, storing U8. Logs are ordinary contract logs. Traces describe internal order. Compare receipt fields only where capture is enabled.
- F is kind 1 M→V 1H without VM entry. Sel[a,b] means AstSelect(1,1) trying b on a Revert. MC is kind 44 Main returning Nil by default. Parenthesized transfers run via ACTION, HAC kind 1 for M as payer and 14 otherwise. Row details override defaults. REJECT discards the whole candidate block including earlier transactions relative to the parent.

## HOOK-R01 Routing and prerequisites

Address, scope, signature, asset and balance checks precede an AccountOperation. The tentative transfer already applies when the hooks run. A signing payer authorizes at admission. For payer p and recipient q every listed entry must agree in order. Stop at the first failure. The transfer itself requires type 3 if it needs an entry. Asset rules preempt hooks for forbidden self-transfers.

| Payer to recipient | Signing address | Script | Contract |
|---|---|---|---|
| Signing address | None | None | q Payable |
| Script | p lock | p lock | p lock → q Payable |
| Contract | p Permit | p Permit | p Permit → q Payable |

## HOOK-R02 Typed arguments

Contracts receive Address(counterparty) followed by the tail. Locks always receive five slots starting with Bytes(argvkey), U16(actual kind), Address(q), then the tail padded with Nil for a single tail value. Resolve pointers first. M supplies an implicit endpoint. Direction preserves the asset encoding.

| Asset | Kinds from M / to M / both explicit | Permit / Payable | Tail |
|---|---|---|---|
| HAC | 1 / 13 / 14 | 55 / 65 | Bytes(unit, signed length, big-endian magnitude), f80103 for 3H |
| SAT | 10 / 11 / 12 | 56 / 66 | U64(quantity) |
| HACD | 5 single or 7 list / 8 / 6 | 57 / 67 | U32(n), Bytes(6n name bytes concatenated in input order) |
| Asset | 17 / 18 / 19 | 58 / 68 | U64(ID), U64(atoms) |

## HOOK-R03 Witnesses and spending

Kind 46 registers only at type 3 top level. The leaf commits to the encoded library table, codeconf and lock body. Traverse leaf to root with sibling left at 0 and right at 1, excluding self-pairs. The root determines the script address independently of the witness. The address is unique per transaction, even for distinct paths to the same root. Each spend rechecks and runs the lock. Receiving consumes no witness.

Current maxima are 8 path steps, 64 distinct contract libraries, 4096 lock bytes, 1280 witness bytes and 128 registrations. Per-slot bounds allow a 1280-byte witness alongside 1200 name bytes. The outer transaction must still fit 16 KiB when isolating a limit.

## HOOK-R04 Status and rollback

After entry settlement Main, locks and synchronous hooks accept Nil, false, zero integers, empty or all-zero Bytes and an all-zero Address. Only Bool(true) as a return status signals a catchable business Revert. Other nonzero scalars and invalid composite statuses fault. Ordinary function data first goes to its caller. Instruction or resource failure leaves no successful status to classify. An uncaught Revert becomes Fault at the transaction boundary.

Each attempted branch snapshots its own transfers, state, logs, receipts, globals, contract memory, intents and deferred registrations. Restore those on rollback. Witnesses, same-version code warmth, spent gas and log usage last through the transaction. Compare the next branch's reads and the selection bitmap. Selecting only the second child gives first byte 02.

## HOOK-R05 Nesting and signatures

Type 3 takes the union of statically required signers and disjoint RequiredSigners. A dynamic transfer still checks the actual signing payer. Mainnet ACTION needs Main, Edit and function depth 0 together. Each callback returns to the caller before its sibling enters. Active entries before entry may number 0 or 1. Two exceed the limit. Ordinary CALL increases function depth, which must stay below 32, without adding an entry. ACTION from a mainnet callback hits ActDisabled before any third entry.

## HOOK-R06 Calls and inheritance

Look up a reserved selector on the instance then its direct parents in declared order. Stop on first match. Parents have no parents and are update-locked. If any parent uses libraries, parent libraries must belong to the instance inheritance set and parent hooks must be unique. Inherited hooks use the instance for this and state and the implementation for code and libraries. Abst forbids Ext throughout its call chain, even with View. P2SH permits only Use for ordinary Edit calls, retaining the script address without contract storage access for writes. Ext changes context. Only Ext Edit requires external. An ordinary frame cannot expand upstream effects.

## HOOK-R07 Intents and finalization

Main can bind an intent handle returned by a contract function. Synchronous hooks on both sides inherit the scope. Seeing the binding grants no access to another contract's intent. Permit and Payable may register Deferred for their instance. Duplicate (instance, scope) keys fault. Run in reverse order after all top-level actions. Failure cannot reopen an exited AST. A script root lacks a contract this.

## Charges and local anchors

BASE covers standard fees, records, rewards and statistics. Numbers alongside BASE identify components. Entry compute is 48 per Main, 64 per lock and 80 per abstract entry including entered failures and Deferred. Instructions, reads, writes, loading and transaction overhead apply separately. A first cold load per version costs 32 + ceil(encoded bytes / 64) resource units. Each selection attempt costs 40. X9 means 9 × encoded action size for a successful type 3 Asset action. A direct AST child refused by its hook avoids this success surcharge. Count each component once without duplicating nested totals. Rejection leaves 0 on chain.

- Routing and authorization use `mainnet/params/src/lib.rs` VM_ADDRESS_POLICY, `protocol/base/src/action/transfer.rs` AccountOperation, `protocol/protocol/src/actions/transfer/`, `protocol/base/src/corestate/balances.rs`, `protocol/base/src/types/transaction/signing.rs` and `hvm/src/machine/transaction.rs` hook_plan and invoke.
- Arguments and registration use `hvm/wire/src/rt/contract/record.rs` AbstCall, `hvm/wire/src/contract/mod.rs` P2SHScriptProve, `hvm/wire/src/rt/{p2sh,cap}.rs`, `hvm/src/action/p2sh.rs` and `hvm/src/machine/hooks/{mod,p2sh}.rs`.
- Calls and charges use `hvm/README.md` lifetimes and returns, `hvm/src/hosts.rs` spec, `hvm/src/backend/{host_actions,contract_calls}.rs`, `hvm/src/contract/{policy,resolve,admission}.rs`, `hvm/src/frame/exec.rs`, `hvm/src/machine/entry/{scope,returns}.rs`, `hvm/src/gas/schedule.rs` and `protocol/base/src/action_runtime.rs` select and extra_gas.
- Scope and finalization use `hvm/src/machine/host.rs` run_account_op, `hvm/src/native/control/{binding,defer}.rs`, `hvm/src/intent/mod.rs` ensure_owner and `hvm/src/machine/runtime/{volatile,warm,deferred}.rs`. No deployed contract or positive SAT balance on a live chain is presumed.

## Design review

Under HOOK-R04 and HOOK-R07 the same payment policy can have three different outcomes. In Sel[M→B 3H,F], a synchronous Y65 returning true selects F. Returning U8(1) rejects the block. Accepting now and returning true from Deferred also rejects the block because selection has closed. This makes the timing and type of refusal part of the public payment contract. Document the typed status table alongside each entry ABI and reserve synchronous checks for conditions intended to allow fallback. Treat Deferred as a final transaction condition. This recommendation preserves the recorded decisions.
