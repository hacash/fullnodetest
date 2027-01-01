# ENV · Host reads and transaction outcomes

[42 cases](ENV.tsv) derive each read's type, value, failure stage and consequences from transaction structure, block context and the ledger at the point of execution. No cases were executed. Interface and scope declarations provide explicit rules. Encoding details, call constraints and error layers without an independent specification remain assumptions.

## Reading the cases

- h=812542, an ordinary candidate block with strict current mainnet admission. Each row stands alone in one Type 3 transaction at h. M signs as primary and pays. W is block author. A, B and D are distinct signing accounts separate from M and W. C, L and K are deployed contracts. S is a script address derived from valid proof. Address versions are ordinary 0, contract 1 and script 5. X means issued asset 1025 in atoms. Assume sufficient permissions, signatures, libraries, hooks, funds, capacity and fees. Starting balances precede this transaction.
- Main means ContractMainCall with zero marks. Place unqualified reads there. E, V, P denote Edit, View, Pure. Ext calls a target contract. Use borrows library code. Sel means AstSelect(1,1) attempting candidates in order. Compare each result in place, then return Nil on matching checks unless specified. Ordinary functions can return data. Direct return sends the value unchanged as entry status. Observe frame stack tops, scopes, branches and final ledger without recording intermediate values on chain.
- bₖ(x) means k-byte big-endian, a(x) the raw 21-byte address, ∥ concatenation and ε empty Bytes. qᵢ is the actual diamond name at mint number i. Qₙ lists qₙ through q₁ in reverse. N is number, G life gene and Vg visual gene, from independent mint history and prescribed visual projection. Payloads use hex. Amounts and counts default to decimal. p,q,r,s,t are distinct minted six-byte names transferred in the given order. Initially give Qₙ to A unless overridden.
- BASE includes ordinary records, block reward, fee, net actual gas and statistics. Read-only rows commit BASE alone. Transfer rows add stated business deltas. Rejection leaves zero new fees and state on chain and discards earlier uncommitted transactions of the same block. Follow-ups use the accepted chain or original chain after rejection. B₀, E₀, F, G₀ denote M's starting HAC, maximum gas escrow, fee and final net gas debit. Order is escrow, actions, Deferred, refund, debit F. Without other flows M has B₀−E₀ during actions and B₀−F−G₀ after commit.

## Rules and boundaries

**ENV-R01 · Entry and framing.** All 26 queries require transaction type ≥3 and Call origin. Validate each transaction-tree node including unselected AST children. ACTENV family 07 pushes a value directly. ACTVIEW family 06 replaces one request slot holding the body without kind. Even zero fields require Nil or ε. Accept scalars and a single level of concatenated list items. Consume the body exactly. Unknown IDs fail at code verification. Valid reads trigger no account operation. IDs below are hex.

**ENV-R02 · Whole-transaction projection.** 0701 EnvHeight returns h as U64. 0702 TxMainAddr and 0703 BlockAuthorAddr return M and W as Address. 0704 TxMessageNum and 0705 TxBlobNum return U8. Filter original top-level actions by category in order, including payloads following the call and excluding nested AST actions. 0621 TxMessage(i) returns raw zero-based payload. 0622 TxMessageSingle requires exactly one. 0624 TxBlobSize(i) returns U16. 0623 TxBlob(i,l,r) returns [l,r) for an existing index with 0≤l≤r≤length. Exclude length headers. Messages use W1 and blobs W2, with one- and two-byte lengths. At most 200 top-level items, a business action required and 16 KiB maximum transaction size. Count overflow, a full 65535-byte blob, missing author or absent sibling adapter fall outside this mainnet sample.

**ENV-R03 · Signatures.** 0609 CheckSignature returns Bool for one address using actual valid transaction signatures even under sync shortcuts. 060A SigsetCount returns U8 and 060B SigsetAtLeast returns Bool. For 1–200 distinct, nonzero signing addresses excluding unknown system addresses, count intersection c with the valid signer set. Require 1≤k≤set length and return c≥k. Candidates may be unsigned. Type 3 signatures must cover intrinsic signers and RequiredSigners together. Validate all members even when an early prefix satisfies k.

**ENV-R04 · Ledger representations.** 0601 BalanceCoin yields b₄(diamond count)∥b₈(SAT)∥Amount(HAC). 0602 BalanceAsset reads only the asset segment for nonzero serials. 0603 BalanceFungible maps f(1) to exact zhu, f(2) to SAT, f(3) to diamond count and f(i>10) to asset atoms. Other serials are invalid. Single amounts are U64 with zero on absence. Fractional zhu cannot be truncated. 0604 AssetMeta returns b₁(decimals)∥b₈(supply)∥a(issuer) for issued serials and errors on missing records.

**ENV-R05 · Batches and universal checks.** 0606 BalanceFungibleBatch yields b₁(n)∥successive b₈(f(i)) for 0≤n≤32, preserving order and duplicates. 0605 BalanceTableCheck returns the conjunction of every equality in a valid AssetAmtW1. Empty is true. Continue checking that remaining items are defined even after a mismatch. Serials and expected values use Fold64.

**ENV-R06 · Holdings and inscriptions.** 0614 HacdOwnerAddrs concatenates addresses in request order for at most 50 names. 0611 HacdInscNum returns U8. 0612 HacdInscGet returns zero-based content without type header. Distinguish missing diamonds from existing ones with zero inscriptions.

**ENV-R07 · Mint batches.** 0615 HacdSmelt returns b₈(N)∥Vg∥G per name. 0616 HacdNumberBatch, 0617 HacdVisualGeneBatch and 0618 HacdLifeGeneBatch project individual columns. Like 0614, encode a W1 count and 1–200 valid distinct names, subject to method limits. A missing record fails the batch. With row width w and 1280 bytes per value, deliver at most min(method limit,⌊1280/w⌋).

| Hacd method suffix | w | Deliverable items | Bytes there | One more |
| --- | --- | --- | --- | --- |
| OwnerAddrs | 21 | 50 | 1050 | Host count exceeded |
| Smelt | 50 | 25 | 1250 | 1300 exceeds value width |
| NumberBatch | 8 | 160 | 1280 | 1288 exceeds value width |
| VisualGeneBatch | 10 | 128 | 1280 | 1290 exceeds value width |
| LifeGeneBatch | 32 | 40 | 1280 | 1312 exceeds value width |

**ENV-R08 · Frame permissions.** Main and script roots at depth 0 have contexts M and S and no this contract. Abst root at depth 1 keeps the hook target as context even with inherited code. Ext switches to the target. Use keeps caller context. Ordinary return restores parent frame. NTENV.context_address reads this context. TxMainAddr always reads M.

| Effect | ACTENV, ACTVIEW | NTENV | NTFUNC | NTCTL.intent_bound | NTCTL.memory_init | ACTION |
| --- | --- | --- | --- | --- | --- | --- |
| E | Yes | Yes | Yes | Yes | Yes | Main depth 0 only |
| V | Yes | Yes | Yes | Yes | InstDisabled | ActDisabled |
| P | ActDisabled | InstDisabled | Yes | IntentPureDenied | InstDisabled | ActDisabled |

On Invoke, Main root E calls must switch context. P2SH E calls permit only Use. Abst prohibits Ext. V cannot escalate to E. P can call only P. NTFUNC Concat uses concatenated bytes. Packed uses the original single argument or a Tuple of matching arity for multiple arguments. NTCTL checks effect and owner per operation. Supply Nil for zero arguments. memory_init writes true on first use of a key in the current context and returns true. Existing keys return false. Clear memory for a new transaction.

**ENV-R09 · Reentry and rollback.** Book transfers in the current layer before payer Permit or script authorization, then recipient Payable. Both observe the same tentative changes and Main sees them on return. Synchronous Bool true can cause Revert. Sel skips only Revert, restoring the ledger and volatile state while retaining spent gas. Numeric 1 and query errors are Faults. Authorized payment hooks may defer(Nil) once per contract and scope. Execute in reverse order after actions and read final action state. Deferred true rejects the entire transaction. At most one nested entry is allowed. Frame permissions stop ACTION inside a hook earlier.

**ENV-R10 · Charges and error layers.** Successful costs are components of BASE. Let dₘ(n)=⌈n/m⌉. Per-step pairs are (compute,resource), excluding argument preparation, comparison, other instructions and code loading. Main, script and Abst cost 48, 64 and 80 compute per entry. Each actual AST attempt adds 40. ACTENV costs (28,d₁₂(return length)), ACTVIEW (32,d₁₂(request length)+d₁₂(return length)+list fee). None of these 26 queries uses extra9. Host adds no action encoding length. List fee is d₄(items), zero for flat Bytes. All three native families cost 16 compute and resources for catalog price, prescribed dynamic terms and d₁₆(result size). NTFUNC adds d₁₆(argument payload length) plus Packed item count or Concat list fee. Valid but oversized content raises OutOfValueSize. Ordinary host read errors raise ActCallError. Only unreadable or undecodable local state warrants ABORT without a candidate-invalidity inference here.

## Local references and scope

- Admission and actions use mainnet_actions and TX_ACTIONS_MAX in `mainnet/params/src/lib.rs`, flags_at in `mainnet/exec-params/src/lib.rs`, CALL_ONLY in `protocol/base/src/action/scope.rs`, host and select in `protocol/base/src/action_runtime.rs` and items 34, 46 and 71 of `docs/VM-ARCHITECTURE.md`.
- ABI declarations are in `hvm/wire/src/{action_sets.rs,envfunc/requests.rs,catalog/standard.rs}`. See sibling_messages, sibling_blobs and check_sign_data in `kit/engine/src/context/ledger.rs`, host layouts in `hvm/src/envfunc/{environment,siblings,balances,diamonds}.rs`, check in `protocol/field/src/types/diamond/list.rs` and drop_names in `protocol/field/src/types/diamond_sto.rs`.
- Frames and settlement use `hvm/README.md`, next_after_call in `hvm/src/frame/exec.rs`, `hvm/src/backend/{contract_calls,host_actions,services/native_calls}.rs`, `hvm/src/machine/{transaction,entry/returns,runtime/deferred}.rs` and `protocol/protocol/src/exec/standard.rs`. Prices and widths use `hvm/wire/src/rt/{cap,gas,native}.rs`, `hvm/src/gas/schedule.rs` and `hvm/exec/src/prices.rs`.

ASSUMED rows require confirmation, particularly removal order, empty tables, reserved serials and effect restrictions. No claims apply to other chains or historical heights. Mainnet cases do not substitute missing adapters or damaged state for a legitimate empty result.

## Design review

- **Request capacity can exceed deliverable results.** Under ENV-R06–07, 51 owners would fit in 1071 bytes but fail the host count check. By contrast 26 Smelt names are accepted by the host and fail at 1300 output bytes (ENV-025, ENV-028). A common 200-name input type is insufficient to plan a call. Publish the effective maxima alongside the wire types and split client requests before dispatch. Preserve the two failure stages when comparing implementations.
- **Two balance methods interpret the same serial differently.** ENV-016 gives BalanceAsset(A,3)=0 and unified f(3)=3 for an account with three diamonds and no asset entry 3. ENV-R04 assigns distinct meanings to the serial. Specify the namespace on every balance field and use the unified method for diamond counts. Requiring an explicit namespace in client interfaces would preserve existing calls while preventing accidental substitution.
