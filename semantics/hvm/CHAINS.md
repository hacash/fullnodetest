# Upgrade order, payments, reentry and deferred settlement

[132 predictions](chains.tsv) combine revisions, inherited code, libraries, script authorization, AST selection and deferred execution. They are conditional on current policy (ASSUMED, MODEL). Bind the exact programs and charges before comparison.

## Shared setup

The focal block is at height 900000 under strict mainnet validation. P pays fees and the fallback, F receives it, M mines. These are distinct ordinary accounts. S is a script. A, B, Q and L are distinct contracts. Sender X is either S or A with 9 HAC. B and F start at 0. P can cover all costs. Use distinct short nonempty byte keys and U8 values. B.k, B.done, A.permit and A.done are absent. L.k=77 and Q.done=88 must never change. Allow sufficient budget. No other economic events or callbacks occur.

U is a separate type 3 update. B revision 0 has a successful Change, inherits only Q and lists library L. Q has no parents, update hooks or external links. It supplies Deferred. Replace B's PayableHAC and pay the required costs. Obtain approval G0 from old Change, then publish B and its edition together at revision 1. Preserve the other hooks, slots and state keys. Old Payable passes 11 to its library, new Payable passes 22.

T is a separate signed type 3 payment. For S register a valid witness W at top level first. Select(1,1) tries one of two alternative first children. DIRECT uses kind 14 to move 3 HAC from X to B. MAIN uses MainCall to perform the same payment through ACTION at depth 0. The second child always pays P→F 11 zhu. Unless specified, entries return Nil.

| Timing | Position | Revision T reads | If T fails beyond recovery |
|---|---|---|---|
| U/T | Upgrade then payment, same block | 1 | Discard U and its fees too |
| T/U | Payment then upgrade, same block | 0 | U never runs |
| U&#124;T | U confirmed in previous block | 1 | Preserve earlier revision, costs and marker |

U/T and T/U contain the same business transactions. An update does not reinterpret an earlier stored 11 as 22. A successful fallback leaves all three timings at revision 1, so only earlier evidence identifies the version used.

## Derivation by first divergence

1. The provisional ledger has X=6, B=3. S uses Use(Edit) in its own library table to check arguments and return data to the script without changing contract state. For A, PermitHAC sets A.permit=7 and registers A. auth.true and auth.one return Bool(true) and U8(1) respectively from the authorizing entry.
2. B.PayableHAC sees the credit. Use(L,Edit) writes B.k=v with code from L. The instance registers B. pay.true and pay.one use the same two return types. pay.ext attempts Ext(View) from Abst. pay.action attempts a transfer host. Both violate the relevant permission before the new operation runs.
3. DIRECT has no active Main. In MAIN both sides enter sequentially while Main is suspended, with one active entry before each. Library calls add function depth only. On resumption main.true and main.one return those two values. main.child.action first invokes a public function via Ext(Edit) on L, then tries ACTION there. It still has Main entry kind but no longer has depth zero.
4. Of these return values only synchronous Bool(true) allows fallback. Restore the payments, writes and registrations made by child 0. Retain the enclosing witness and spent resources. If Main returns true after both callbacks succeed, neither registered cleanup runs. If child 0 succeeds, skip child 1.
5. Complete the actions and ledger finalization. Pop the most recent VM registration first. Deferred from Q reads B.k and writes B.done to that value. If registered, A then writes A.done=33. B.defer.true and B.defer.one fail after the B write and prevent A from running. With A.defer.true the earlier B cleanup already ran. Undo it too. There is no active selector left for recovery. ok means all stages succeed.

Only the first deviation is varied. DIRECT with S yields nine branches. A adds its own cleanup. MAIN adds three post-resumption branches per sender. Each timing gives 9+10+12+13=44 rows. Across all timings 12 primary payments and 30 fallbacks commit, 90 candidates fail.

## Accounting and probes

Final revision includes the retained parent on rejection. X_hac, B_hac and F_zhu are closing business balances. ∅ denotes absence. Only X→B survives the primary path, only P→F the fallback. A rejected T leaves neither. Read the stored revision, keys and recipients again from the surviving head. Witnesses expire with T.

U carries one update charge and the stated protocol payment. T carries BASE. Bind edit size, discount, T price, warm and cold loads, storage, logs, byte charges and refund separately. Each accepted block receives one reward. A discarded block has zero net charge including its earlier work.

T_entry_base = 48×Main + 64×P2SH + 80×Abst. Count reentered callbacks once and exclude ordinary Use or Ext calls. T_ast_gas is 40 per attempt. Reached G0 adds 80 in U's own block. These are meter components, not HAC.

- CHAIN-044 reaches Main, two synchronous hooks and both cleanups. Base 368, attempts 40.
- CHAIN-038 reaches both hooks but no cleanups. Base 208, attempts 80.
- CHAIN-043 has the same base and attempts as 044, yet nothing from that candidate is billed on chain.

Bind each row to admissible contracts, scripts and arguments. Record W, edition, entry stack, this, code, context, hook parameters, restore point, remaining work and order, payer and miner deltas. See [permissions](PERMISSIONS.md), [HOOK](../topics/HOOK.md), [CODE](../topics/CODE.md), [INT](../topics/INT.md) and [GAS](../topics/GAS.md).
