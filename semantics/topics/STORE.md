# STORE · Status, rent and contract storage fees

[42 cases](STORE.tsv) derive returns, persistent writes, net fees and next-height rights from a common parent. These are unexecuted expectations under current mainnet parameters unless marked MODEL. Undocumented field, permission and pricing details remain assumptions. Derived figures depend on them.

## Reading the cases

- H=900000, h is the operation height. Default to one Type 3 transaction, primary private-key address M, gas_max=99, fee purity at or below the floor and ample funds. Main calls Ext Edit A, reads support internal branches and entries return Nil unless specified. A, B, L and P are distinct contracts. S is a script address with valid witness. Libraries, visibility, signatures, transfers and parent state meet all other requirements. Pick means AstSelect(1,1) trying two MainCall actions in order. Separate transactions run sequentially in one candidate block. Earlier confirmed history survives candidate rejection.
- Status tables and rented slots start empty. Key k is byte 01. Keys such as 02 and 0001 are hex. Bare status numbers are U8, X is ASCII ABCD, Z(n) means n copies of byte 5a, Y=Z(12). V(h,l,r,v) records last rent charge height, live credit, recovery credit and value. T means V(H,2400,2400,X) after SNEW(k,X,1) then SRECV(k,1) at H with no subsequent touch. When used at H, create T in an earlier transaction of that block. Rejection rows using T consume it at a later height.
- U means full V(H,72000000,7200000,X). At H buy 3000 live periods per transaction ten times, first create then renew. Buy 3000 recovery periods in one more transaction. Each storage increment is at most 73024. Costs exclude preset history.
- BASE includes execution. For listed S* instructions, s is dynamic storage, q extra resource and b effective rebate, omitted terms zero. Compute prices are 28 for SDEL, 32 for SLOAD/SSTAT, 64 for SGET/SNEW/SEDIT/SPATCH/SRENT/SRECV and 128 for SPUT. Main/P2SH/Abst entries cost 48/64/80 and each AST child attempt 40. Add other instructions, loads and actions normally. Compute, resource and storage limits are 18009, 6100 and 111911. Total transaction budget is 111911. Check gross G before settling max(0,G−Σb). Each net gas burns 50000 u238 here. Rejection leaves zero on-chain fees and discards temporary credits, counters, events, precharges and all candidate writes.

## STORE-R01 · Keys and two state domains

Unsigned keys use shortest big-endian, keeping 00 for zero. Bytes and addresses retain their raw form. Length must be 1–128. Bool, Nil and composite keys are invalid. Prefix 0xce holds sorted per-contract status. After every write Σ(key length+scalar payload length)≤128, excluding encoding headers. SPUT Nil deletes, removing the table on its last deletion. Empty Bytes still occupy a key. SPUT costs s=32×(key length+new value length), SGET s=8×returned length, Nil length zero.

For 0xcd concatenate the 21-byte context address and key. For combined length ≤32 prefix raw bytes with 00. Otherwise prefix the protocol digest with 01. Identical names in these domains coexist. Rent accepts non-Nil scalars up to 1280 payload bytes. See key_view, uint_key_bytes and val_size in `hvm/wire/src/rt/value/{extract,tag,mod}.rs`, `hvm/src/state/keys.rs` and `hvm/src/state/status/{mod,operations}.rs`.

## STORE-R02 · Address and permissions

Select state by frame context_addr. Ext switches to its target. Inherited code uses the child's address. Use and CODE_CALL retain context and the latter inherits permissions. Edit permits reads and writes. View permits reads including rent settlement. Pure permits neither. Main root uses M and script uses S. Both may rent slots. Status requires a contract. Main root Edit calls must switch context. P2SH Edit calls require Use. Abst prohibits Ext. See next_after_call in `hvm/src/frame/exec.rs`, `hvm/src/contract/policy.rs`, `hvm/src/backend/{contract_calls,services/access}.rs` and `hvm/src/machine/hooks/p2sh.rs`.

## STORE-R03 · Expiry and renewal

For unit u=20+payload length and elapsed d blocks, spend du from live then recovery. l′=max(0,l−du) and r′=max(0,r−max(0,du−l)). No second charge at the same height. SSTAT returns two U64 values, each credit divided by u rounded up separately. Successful touches write back at h and clear double zero. There is no global per-block sweep. Read-only tip queries simulate the next height, may report a recoverable value and never advance charge.

| After settlement | SSTAT | SLOAD | SNEW | SEDIT/SPATCH | SRENT/SRECV | SDEL b |
| --- | --- | --- | --- | --- | --- | --- |
| l′>0 | Both durations | Value | 560 | Allowed | Allowed | 1024+⌊l′/100⌋ |
| Only r′>0 | Live zero | 559 | 560 | 559 | Allowed | 1024 |
| Absent or both zero | Nil | Nil | Allowed | 553 | 553 | 0 |

For positive unsigned period count p, SNEW buys 100p live blocks at s=1024+up. SRENT and SRECV add 100up credit only to their respective balances at s=up and s=⌊up/3⌋. Round existing remaining blocks up before adding purchased blocks. Caps are 3000000 live and 300000 recovery blocks. Excess gives 556. SLOAD hits cost u. SSTAT has no dynamic charge. See `hvm/src/state/storage/{mod,rent,read,renew,write}.rs`, `hvm/wire/src/rt/cap.rs` and storage in `fullnode/hvm-api/src/query.rs`.

## STORE-R04 · Edits, patches and rebates

Settle at old u, then cap each credit at its maximum block count times new u. Retain credit units and recalculate duration. Charge s=4 times new u and rebate b=⌊trimmed live credit/100⌋. SPATCH compares Bytes with current original content. Supply 1–16 strictly increasing disjoint edits in original coordinates. Encode a one-byte count and for each edit a two-byte offset, deletion length and insertion length followed by inserted bytes. Return SHA-256 of the new string. q=25+⌈(expected length+patch packet length+result length)/32⌉. See `hvm/src/state/patch.rs`, `hvm/src/backend/services/{storage,status}.rs`, `hvm/src/gas/schedule.rs` and `hvm/wire/src/rt/gas.rs`.

## STORE-R05 · Rollback across entries

Boolean true from Main, P2SH, Permit or Payable lets Pick try the next arm. Integer 1 and storage instruction errors are Faults. Child rollback removes state, receipts, queued callbacks and new rebates, preserving gross usage, warm loads and metering. Deferred runs after all branches. Its rejection cannot reopen selection. See the transaction lifecycle in `hvm/README.md`, `hvm/src/machine/{host,instance,entry/returns}.rs`, `protocol/base/src/execution/tx_view/gas.rs` and `protocol/action-derive/src/list/ast_select.rs`.

## STORE-R06 · Opening price and settlement

Raw deploy length n=encoded contract length+64. Update n is encoded edit packet length. Each deploy uses a distinct address and a valid constructor-free contract of that size. Bill m=max(0,n−operation free bytes), with zero free bytes on mainnet. Capacity C=1000R and mainnet refill R=1000 per block. Here B denotes opening budget balance, initially C without a parent record. On expansion add the capacity difference to the parent balance. Lock K=min(B,16384) and discounted periods p=10×max(1,⌈1000(C−B)/C⌉) at block start. For f=max(integer transaction fee purity per byte,50000000000), minimum F(p)=⌈fmp/1000000⌉ u238. Price and opening B stay fixed all block.

Payment ≥F(10000) consumes no allowance. Otherwise require payment ≥F(p) and D+m≤K, where D is discounted bytes already used. Count all m together. M burns the entire payment. Δ counts (deployments,updates,cumulative bytes). Positive-fee deployments count n, zero-fee deployments count only the action, updates always count n. For the budget persist only 0x12=(1,min(C,B−D+R),C) at block end and clear both temporary keys. Rented slots alone consume no D. Unspecified budgets start full, B=C. A successful ordinary mainnet block closes with B≥1000.

See `mainnet/{exec-params,params,mint-params}/src/lib.rs`, `hvm/src/contract_vm/{discount,fees}.rs`, `hvm/src/action/fees.rs`, `hvm/src/budget/lifecycle/` and item 37 of `docs/VM-ARCHITECTURE.md`.

## STORE-R07 · Upgrades and composition

Old Change authorizes replacement. Additions leaving existing resolution unchanged use old Append. Updates share the top level only with guards. Read new code in a separate transaction. Success synchronizes body and edition while preserving address and rented keys. Rejection reverses provisional costs and budget use. Neither deployment nor update can be an AST alternative. See `hvm/wire/src/contract/mod.rs`, `hvm/src/action/{deploy,update}.rs` and `hvm/codegen/src/contract/edit.rs`.

No historical windows are assumed. STORE-041–042 apply only to their parameter models. Future activation and continued raw-length statistics require a decision. Mainnet raw and billed lengths currently coincide.

## Design review

- **Status and tip queries answer different questions.** In STORE-014 at H+99, SLOAD returns X and SSTAT shows one live block. A tip query projects H+100 and may return the same X with active=false. Under STORE-R03 an immediate next-block SLOAD would fail 559. Report the projected height and distinguish recovery visibility from permission to load. Treat a value alone as insufficient evidence of availability.
- **Rounded durations are estimates of separate credits.** In STORE-022 at H+1, l=2376 and r=2400 at unit 32 display (75,75). The 75th debit takes 24 from recovery. Under STORE-R03–04, rounding each balance separately can overstate total lifetime. STORE-027 gives a concrete difference. After patching to six bytes, unit 26 yields (92,93), summing to 185. The combined 4776 credit exhausts after only 184 debits because the last live debit can also draw from recovery. Specify total time as ⌈(l+r)/u⌉ for a constant value size, keeping the two individual indicators for renewal limits.
- **A one-byte tier change affects the entire quote.** For n=128, B=999000 versus 998999 moves the minimum from 64000000 to 128000000 u238 (STORE-036–037, STORE-R06). Locking prices within a block aids reproducibility but leaves quotes sensitive to the parent. Bind estimates to the parent budget and show the full-price threshold separately from remaining discounted bytes.
