# CLM · Which part of a cumulative quote has been paid?

[NET](NET.md) fixes one withdrawal after all deposits. Here there are three independently signed payment instructions, with a second deposit between instructions. [84 comparisons](CLM.tsv) and the [3120 histories](../hvm/claims.tsv) separate the business agreement, status tags, callback result, selection rollback and confirmation boundary.

The agreement being evaluated pays C one zhu per two cumulative atoms, rounded down. An accepted settlement should never pay more than the cumulative award. After the final deposit and a sufficient opportunity to settle all unpaid rights, C should hold three zhu. F receives separate one-zhu payments for unsuccessful selections. These do not reduce the award.

## CLM-R01 · One ledger, three agreements

H=900000 on chain 0. Use the [NET](NET.md) six previously issued atoms at serial 1025, ordinary P with 100 HAC, empty receiver contract B, separate ordinary F and miner M. Here C is also a deployed contract, with zero HAC. Both status maps start entirely empty. Neither contract inherits or upgrades. No other balance of these atoms exists. Every transaction is type 3 with P as sole signer, gas_max=99, fee 10000 zhu. Use distinct valid times and identities even where business amounts coincide. Allow enough space, schedule availability and activation headroom for the short straight-line programs. No first-use charge or status read carries to another transaction except through actual persistent state.

The sequence is I,1,J,2,3. I pays a atoms P→B, J pays 6−a, using direct kind 17 and inline endpoints. a=1…5. Each deposit invokes PayableAsset, checking P, U64(1025) and the U64 amount. Read the new balance by BalanceFungible. Compute k=⌊balance/2⌋ with FIN3 Floor and write U64(k) to B.k even for zero. Leave B.g unchanged. B never releases the atoms.

Each numbered transaction first supplies one kind 1025 Message, then S11[Main, P→F 1 zhu]. Main calls the ordinary external B.claim() with no declared parameters and a packed Nil. It checks TxMainAddr=P and reads k. Choose one implementation for the whole history.

| Policy | Effect | Amount v returned as U64 | Status before returning |
|---|---|---|---|
| READ | Ext.View | k | No marker and no g read |
| FLAG | Ext.Edit | k if g is absent, else 0 | On positive v write g=k |
| DELTA | Ext.Edit | k−g, missing g means 0 | On positive v write g=k |

For the latter two read g once even at k=0. Use single-byte keys and U64 throughout. No withdrawal, application counter, identity check or other effect occurs inside B. Main resumes at Edit depth zero. A positive return chooses the exact inline kind 1 ACTION payload P→C for 1, 2 or 3 zhu (Amount f00101, f00102 or f00103). No other amount occurs. B states the amount and P pays it. Never treat B's ordinary numeric result as the Main exit status.

## CLM-R02 · Empty quote and skipped refusal

On v=0 Main immediately returns Bool(true). The alternative pays F one zhu. No C entry is attempted, regardless of the nominal signal. A present U64 zero in B.k must stay distinct from missing g, s and d. For a=1 all three programs have this route on the first claim. With FLAG or DELTA and all successful positive claims, the third offer is also zero.

## CLM-R03 · Reversing two contracts' provisional effects

For a positive v the receiver sees P and the exact Amount bytes after its credit. Match v by those three literals. It reads C.s once, treating absence as zero, writes s=old+v and registers C.Deferred once with Nil. C.Deferred, when reached, reads s and writes C.d=s. Both are U64. Each of Main, Payable and Deferred may read the unique Message via TxMessageSingle with Nil input. Use 00 for a normal instruction and the single byte 01,02,03,04 respectively for s,m,h,l. The Message is on the numbered transaction itself. Use the same deployed code in all variations of a policy.

- `ok` means all three Messages are 00. Otherwise a digit selects the single claim with a changed Message, followed by the corresponding letter. All other claims use 00. The normal path returns Nil from each entry.
- **s** returns Bool(true) from C.Payable after registration. **m** returns Bool(true) in resumed Main after Payable succeeded. Either must undo any B.g write, C's credit and C.s write, and the registration at C. No Deferred runs. Retain attempted gas and pay F. A later claim sees the original g, even if it is the next transaction in this block.
- If claim 1 fails softly and J has since completed, DELTA offers all three zhu at claim 2. If claim 2 fails softly after a successful claim 1 with a=3, DELTA offers two at claim 3. A read of B.k alone cannot show the unpaid amount.

## CLM-R04 · Status type before cleanup

**h** returns U8(1) from Payable after its write and registration. This is a status fault. No fallback, no C.Deferred and no subsequent transaction in this history. Capture the typed receiver result before the outer ACTION error. Compare the same positive amount at **s**. C's provisional credit and status write occur on both.

## CLM-R05 · Late refusal and surviving rights

**l** runs normal Payable and Main. C.Deferred returns Bool(true) after writing d. The winning selection cannot be reopened. Both **h** and **l** reject their own block if v was positive. Preserve only the complete earlier blocks. Cuts are four bits in order after I,1,J,2. A one confirms that block and advances one height. On an attempted block that fails, apply no cut and discard even earlier successful transactions in that block. A late stop in claim 2 can therefore leave k absent, zero, partially accrued or fully accrued depending on a and the last completed boundary.

In `claim_path` the first digit is the claim, followed by o for normal, F for a zero offer, or the reached signal. Last digit is v. Thus 2m2 means claim 2 attempted two zhu and Main refused on resumption. The amount was restored. The stored g is the last surviving marker. `excess_zhu` is C's balance minus the award on surviving atoms, including outstanding rights on an interrupted history.

### Independent totals

There are 5 splits, 3 policies, 13 message schedules and 16 layouts. Check the refusal count without enumerating layouts. For each split use the otherwise-normal history. A single hard or late signal can reject only a positive claim. READ has 2+4×3=14 such claims across the five splits. FLAG has five. DELTA has 1+4×2=9. Each position rejects for two signals and sixteen layouts. This gives 448,160,288 rejections respectively, 896 in all. The other 2224 histories finish all five transactions.

- Count 80 per deposit hook, 48 per entered Main, 80 per positive receiver entry and 80 per attempted Deferred. Add 234 per successful asset transfer and 40 per attempted S11 child. Every U64 SPUT contributes 288 storage, each U64 SGET hit 64 and a miss zero. Include the deposit writes and all rollback work. `local_status_s` covers every reached step, `retained_status_s` only surviving transactions. Include actual numeric work, message access, dispatch, activation, loads and remaining instructions before computing net gas.
- Debit P the surviving C and F balances, 10000 zhu per retained transaction and 500 zhu per net gas unit. M gets those ordinary fees and 8 HAC per confirmed block. Publish [BASE](../ACCEPTANCE.md) for each retained identity. Check P+B=6 atoms and C.s=C.d=C's paid zhu whenever C has received payment. Empty maps have absent keys. Prior claims alone cannot justify a positive status without the matching receipt.

## Design review

With a=3 and no refusals, k advances 1→3. READ pays 1+3+3=7, FLAG pays 1+0+0=1 and DELTA pays 1+2+0=3. Each program is internally consistent. Only DELTA satisfies the stated cumulative agreement for every completed history here. The independent argument is that successful payment advances the paid marker by exactly v, refusal restores both, and deposits can only increase k. At most one claim is disturbed, leaving at least one unaffected opportunity after J. The argument would need new premises for decreasing entitlements, changing recipients or multiple independent authorizers.

Of complete histories, READ exceeds the award in 528 of 592 and FLAG falls short in 576 of 880. All 752 completed DELTA histories pay exactly three. These are features of the stipulated application logic. They establish no finding about a deployed contract.

Use [NET](NET.md), [ENV-R02](ENV.md), [CALL-R03](CALL.md), [HOOK](HOOK.md), [INT-R07](INT.md), [XIT](XIT.md), `hvm/wire/src/catalog/standard.rs`, `hvm/src/backend/services/status.rs` and `protocol/base/src/action_runtime.rs`.
