# INT · HVM intents, volatile state and deferred callbacks

[46 cases](INT.tsv) derive final balances, remaining callbacks and subsequent reads from scope, ownership, return status and metering. All observations are prospective. This topic uses current Type 3. Earlier Deferred examples and return codes do not apply.

The documentary basis is the three lifetimes in `hvm/README.md`, items 25–26 of `docs/VM-ARCHITECTURE.md`, §5 of `docs/VM-INTERFACE-REFACTOR.md` and the call and finalization conventions in `docs/HVM-EXECUTOR-ARCHITECTURE.md`. Interface-only details remain assumptions.

## Edition 03 binding notes

[Revisions](../review/revisions.tsv) specify the extra binding work in INT-013 and INT-043 and the typed result in INT-016. For INT-016 keep all preparation, reads and deletion within one A invocation with x still current. The surviving record alone cannot establish that precondition.

For INT-031 give A direct parents [B,L], with B listing L. Both are immutable, parentless and have disjoint reserved hooks. A declares its own Deferred. In INT-031 and INT-032 bind the new handle explicitly before writing and deferring the current intent. In INT-033 and INT-034 perform use(i) inside the same Payable before destroy, even if defer(i) was explicit. The subsequent creation leaves the earlier registration unchanged. The [VM review](../review/VM-CHALLENGE.md) and [itinerary examples](LIF.md) separate these qualifications from changes to the case fields.

## Reading the cases

Each row stands alone at candidate height H after relevant mainnet activations. Unless specified, transaction T has primary signer P, ordinary recipient U, contracts A, B and L, and script S. All addresses differ and each has 100 HAC. P has extra funds for fees. Configure valid functions, libraries, inheritance and scripts as specified. Ordinary functions need no forced return conversion. Ext Edit functions are externally visible. Include Ext targets in the transaction address list and declare required libraries. Prove S first via a valid top-level kind 46 in T. Volatile state starts empty. Earlier operations in T establish the stated preconditions.

Integers default to u8, literal letters denote ASCII Bytes, ø means Nil and t/f mean Bool true/false. By default i is the handle A receives for creating kind x. A bound i has also passed through use(i). Unless specified, access A via MainCall 44 and Ext A. After handling intermediate values each level ends with f unless indicated otherwise.

P→A uses kind 1, A or S→B uses kind 14. ACTION uses the corresponding mainnet host entry. X→Y n in a commit transfers n HAC, X−n and Y+n. D means Deferred, Q lists registrations in order, and D(A,i) runs A's callback with i as base slot. Pick[x,y] is AstSelect(1,1) and All[x,y] is AstSelect(2,2). Hex bitmaps put the first item in the low bit. Check receipts and recorded paths when enabled. Traces or distinguishing branches can establish internal slots, IDs and queues.

Commit gives net business changes. Apply the common BASE accounting once per transaction. Unspecified persistent fields stay unchanged and temporary values expire at transaction end. For rejection, local charges explain execution only. No block fees or records reach the chain.

## IDs, binding and intent data

**INT-R01** Model live records as I[id]=(this,kind,data), with cumulative creation count n and ID position g. New returns a handle only. A kind must be nonempty Bytes and unique among the owner's live records. Start g=n=0 and increment both on successful creation. Destroy removes a record. Clear empties its data. Neither refunds n. destroy_if_empty deletes only an empty record and returns t on deletion. Limits are 128 creations per T, 32 keys per record, 128 bytes per key and 1280 bytes each for kind and value. Ambiguous lookup of duplicate live kinds is unreachable under this invariant.

**INT-R02** Each new frame inherits the current slot at call time as its base. The frame can push up to 10 more slots. use(ø) pushes explicit empty, use(i) needs a live handle, and use_kind(k) searches this owner's live records. Pop only removes local pushes. Ordinary return restores the caller's stack. CODE_CALL replaces code in the same frame. Destruction leaves slots unchanged. Let A own i, X be the current contract and own mean is_own_handle.

| Current slot | bound | own(i) | Current kind or data | defer_current when X authorized |
| --- | --- | --- | --- | --- |
| Absent or explicit empty | f | t iff i live and X=A | IntentUnbound | DeferredError |
| Live i and X=A | t | t | Accessible | Register (A,i) if unique |
| Live i and X≠A | t | f | IntentNotOwner | DeferredError |
| Destroyed i | t | f | IntentNotFound | DeferredError |

**INT-R03** Keys use raw bytes. Unsigned integers use minimal big-endian bytes with one byte for zero. Empty keys, Bool and Nil are invalid. Values must be non-Nil scalars. A miss returns ø for get and errors for require or take. Take deletes only the key. Consume takes the key then attempts to destroy the empty record. Batch writes first check canonical duplicates and union size. Batch takes require every key and return values in request order. Equal unsigned values can match across widths. A failed take_if returns (f,old value). Inc can start at same-width zero. Add and sub need an existing key. Overflow checks use the wider operand. keys_page indexes current byte order, keys_after excludes its anchor, and open_page lists owned live kinds by ascending ID. Last cursor is ø.

Sources include `hvm/src/intent/{mod,scope,map,data,batch,arithmetic,pages}.rs`, `hvm/src/native/control/{binding,control_args,intent_guards}.rs` and key_view, uint_key_bytes and value_content_eq in `hvm/wire/src/rt/value/{extract,tag,mod}.rs`.

## Frames, temporary state and callbacks

**INT-R04** Main and script roots have no this. Their contexts are P and S respectively. Ext switches this and context. Use preserves both, and inherited implementations keep the state owner. Ordinary calls can pass handles. Main cannot return one to the chain. View permits reads, Pure forbids them and mutation requires Edit. Mainnet ACTION requires Main, Edit and function depth 0 together. Ordinary Edit calls from Main root require Ext, those from scripts require Use, and Abst reserved entries prohibit ordinary Ext including View. Reentry limit 1 measures entry depth. Permit and Payable return in sequence. Permissions stop a second nested ACTION before the depth check.

**INT-R05** Global G has 40 keys across T. Memory M has 24 keys per context. GET misses return ø. PUT of ø deletes. Overwriting keeps count. MONCE requires an absent key and a non-Nil scalar. memory_init tries to insert t and reports whether it created the entry. MTAKE requires a hit and releases its slot. MPATCH compares existing Bytes to expected byte for byte, then applies 1–16 edits in original coordinates. Encode a count byte followed by each edit's big-endian u16 offset, deletion length, insertion length and insertion bytes. Offsets must strictly increase, ranges must be valid and disjoint, encoding must end exactly, and output must fit 1280 bytes. Store the result and return SHA-256(result). Mismatch or invalid edits raise MemoryError.

**INT-R06** Tentatively book the transfer, run payer Permit or script as needed, then recipient Payable. External transfers supply no slot. Main ACTION supplies both ends the same current slot. Only the current contract authorized by Permit or Payable can register. defer(ø) captures explicit empty, defer(i) needs a live owned handle and defer_current needs the current live owned ID. Deduplicate by (address,slot). D gets the captured slot, execution-time live table and argument ø. Destroying the record leaves the registration intact. After all actions and TEX, before settlement, drain surviving Q once in reverse order. Stop at first error. D cannot register.

Sources include `hvm/src/frame/{exec,boundary,prepare}.rs`, `hvm/src/contract/policy.rs`, `hvm/src/backend/{contract_calls,host_actions,services/access,services/volatile}.rs`, spec in `hvm/src/hosts.rs`, `hvm/src/state/patch.rs`, `hvm/src/machine/{transaction,hooks/p2sh,entry/reserved_call,runtime/deferred,instance}.rs` and `hvm/src/native/control/defer.rs`.

## Rollback and metering

**INT-R07** Ordinary t is data. Main, P2SH, Permit and Payable interpret t as Revert. They accept f, ø, integer zero and all-zero Bytes. A nonzero integer or t from D is a Fault. AST skips only Revert. Each rollback removes that level's ledger writes, logs, receipts and rebate increments. Warm marks restore (G,M,I,n,g,Q,deduplication set,authorization). A cold mark restores the initial state under the original limits if the VM was entered. Cache, spent gas, cumulative log bytes and top-level witness persist to T end. Child success merges into the parent, which can still roll back everything. Uncaught rejection ends T.

**INT-R08** C, R and S denote compute, resource and storage gas. J denotes direct snapshot charges. These are components of BASE. Sum the actual path, including ordinary instructions, wrappers, reads, writes and applicable surcharges omitted from individual rows. Let d(n,b)=⌈n/b⌉, W(n)=d(n,28), K(n)=d(n,32), with zero for empty input.

- J=40 times attempted children, charged before marking. Main, P2SH and each Abst cost C48, C64 and C80 respectively, including reverted entries. Count reentry once within the outer delta. First load of the same version L(a)=R[32+d(raw_size,64)]. LOG1 costs C20 and S[total operand bytes], with 9600 cumulative bytes per T.
- Each NTCTL costs C16. Success adds R[NativeCtl price+d(return size,16)]. Prices for new, use, pop and defer are 24, 8, 8 and 8. Handles use 8 bytes and ø uses 0. Failure before native pricing costs only that step's C. ACTION costs C48 plus R[d(body length,12)] for a byte body. Charge list extraction separately and the return surcharge only after all hooks succeed.
- GPUT and MPUT cost C10 each, MONCE C12. R=W(key length)+W(value length)+new key fee, with 32 for G and 20 for M. Deletion counts only the key. GGET and MGET cost C5 each, MTAKE C12, plus R[K(copied size)]. Successful MPATCH costs C12 and R[W(key length)+K(old length)+25+K(expected length+encoded edits length+new length)+W(new length)]. Volatile operations incur no persistent rent.

Sources include child and select in `protocol/base/src/action_runtime.rs`, AST_SNAPSHOT_TRY_GAS in `mainnet/params/src/lib.rs`, `hvm/wire/src/rt/{cap,gas,native,error}.rs`, `hvm/exec/src/prices.rs`, `hvm/src/gas/schedule.rs`, `hvm/src/backend/services/{native_calls,log}.rs` and `hvm/src/state/storage/{mod,write,rent}.rs`. Cases assume no artificial queues, fabricated handles or forced reentry beyond mainnet limits.

## Design review

- **A binding can outlive its record.** In INT-033 and INT-034, A registers ID 1, destroys it and reopens the same kind as ID 2. Under INT-R02 and INT-R06, D still sees bound=t on slot 1. The payment of 1 HAC survives a check of bound alone and fails if D reads kind. Registration captures identity and offers no guarantee of future readability. Keep both outcomes ASSUMED until the specification defines the stale-slot contract explicitly. Document own(i) as the live ownership check and state whether D must tolerate a missing record. Rebinding to 2 would redirect work to a distinct intent.
- **Rollback has two log counters.** Under INT-R07 and INT-R08, eight reverted 1100-byte logs leave zero retained records but only 800 bytes of capacity. A fallback of 801 bytes rejects the entire candidate (INT-044–045). Retaining the cumulative charge accounts for work already performed. Specify separate emitted-byte and retained-record counters so receipt consumers can reconcile the charge.
