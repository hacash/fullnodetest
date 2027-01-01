# DUE · Who owns the last five atoms after the delivery record expires?

P deposits eight atoms with contract B. The carrier C has earned three. A timely delivery filing earns the other five for supplier D. A late filing makes those five refundable to P. The agreement fixes timeliness **when the filing succeeds**. It permits later collection, imposes no further deadline and gives the record keeper no power to change the beneficiary.

In [DUE-002 and DUE-006](DUE.tsv), the filing arrives on the last eligible block. Settlement follows one block later. Both contracts pay C three, distribute the remaining five and close the account. One pays D and the other refunds P. All eight atoms balance in both histories. The second still owes D five with no collateral left.

The [80 primary comparisons](DUE.tsv) select from [720 histories](../hvm/due.tsv). All are ASSUMED, MODEL. The two obligations, the signal handling and the four alternative programs are business premises. An accepted block can violate the agreement. No deployed contract or observed execution is claimed.

## DUE-R01 · Filing determines the entitlement

Use chain 0 and H=900000. A prior issuance supplies exactly eight atoms of serial 1025 to P. P, C, D, fallback recipient F and miner M are distinct ordinary addresses. B is a separate immutable contract without parents or libraries. At H a confirmed kind 17 pays all eight P→B. Its PayableAsset verifies the deposit, stores U8(0) at status key r and creates rented key k with one live and one recovery period. Use single-byte ASCII keys. The value K is Bytes(01030564), encoding order 1, carrier amount 3, supplier amount 5 and final filing age 100. B also knows those terms in code. There are no further deposits or intervening touches. The opening physical slot is K@900000(2400,2400), with charge height and raw live and recovery credits. The deposit and its charges belong to established history.

Take the complete product in the following column order, last input varying fastest. Each policy has its own deployed B. Hold its code fixed throughout each history.

| Input | Domain | Meaning |
|---|---|---|
| age | 99, 100, 101, 199, 200 | Filing transaction X at H+age |
| care | PASS, RENT, SAVE | What X does with the rented record |
| gap | 0, 1, 100, 101 | Blocks from X to settlement V |
| policy | STAMP, CLOCK, LIVE, LOAD | Which evidence V uses |
| signal | go, park, late | Ordinary completion, postponement, final refusal |

P has 100 HAC after setup and signs each transaction as sole main. Use distinct valid identities, full checks, type 3, gas_max=99, fee 10000 zhu, floor pricing, sufficient capacity and valid short programs. No unrelated work, hooks, upgrades or logs. Every modeled block has its own valid reward to M. Gap zero puts X and V in order in one candidate. A positive gap confirms X first, with gap−1 intervening reward-only blocks. Judge the block containing V.

X supplies one top-level kind 1025 Message, K followed by 00, 01 or 02 for PASS, RENT or SAVE, then a direct inline kind 19 B→C for three. This is P's signed filing. Its bytes identify the order. EnvHeight supplies the date. PermitAsset at B checks TxMainAddr=P, the exact Message through TxMessageSingle, Address(C), U64(1025), U64(3) and SGET(r)=U8(0). C already has its provisional credit and B has five left. Apply care, then SPUT r=10 for age≤100, else 20. Return Nil. C keeps the three whenever X survives, including a late filing.

All r values are U8. The tens digit records the original entitlement, 1 for D or 2 for P. A terminal units digit of 1 records delivery to D and 2 a refund to P. Thus 11 and 22 honor the promise. **12 and 21 are closed under the program but still short five to D or P respectively.** The U8 zero at setup differs from absence. Repeated filings after X and repeated settlements after closure are ineligible. No fresh funding or reallocation is allowed.

## DUE-R02 · Extending storage does not extend the filing window

At a constant unit of 24 each intervening block consumes 24 live credits, then recovery. Write K@h(l,q) for a physical slot and ∅ for no slot. SSTAT projects (l/24,q/24) as two U64 counts here, or Nil at zero total. Every credit is an exact multiple of 24. An actual SSTAT settles the charge height or removes the exhausted slot. A mathematical projection has no such effect. See [STORE](STORE.md) and [LSE](LSE.md).

| Filing age | Projected before X | RENT after X | SAVE after X |
|---:|---|---|---|
| 99 | 1,100 | 101,100 | 1,200 |
| 100 | 0,100 | 100,100 | 0,200 |
| 101 | 0,99 | 100,99 | 0,199 |
| 199 | 0,1 | 100,1 | 0,101 |
| 200 | Nil | 100,0 | Nil |

PASS makes no touch. RENT and SAVE each start with SSTAT. RENT buys one live period with SRENT on any occupied record. If absent, create a new copy by SNEW(k,K,1) from the checked filing. SAVE buys one recovery period with SRECV on any occupied record and stops after SSTAT on absence. Both operations keep the original filing date. In DUE-030 the new K has identical bytes and 100 live blocks, yet the filing is 100 blocks late.

For V, spend another gap×24 on the projected result at X. If the starting credits are a,b, then L=max(0,a−24gap) and R=max(0,b−max(0,24gap−a)). This also works for PASS using the pre-X projection. The physical record just before V is still `x_physical`. No sweep runs in the intervening blocks.

## DUE-R03 · The first decision that can differ

V supplies a single Message 00, 01 or 02 for go, park or late. Main on normal resumption and Deferred on entry read that signal via TxMessageSingle. Run S11[Main(D), Main(P), P→F 1 zhu] after the Message. Each Main issues one depth-zero Edit ACTION kind 19 B→target for five atoms with both endpoints inline. Use one explicit 45-byte body. The ordinary F payment is kind 1. All actions and entries have sufficient resources. No receiver hook runs.

B.PermitAsset sees the tentative debit to zero and credit of five. It checks P as main, the exact counterparty, U64(1025), U64(5) and one SGET of r, which must be 10 or 20. The target is D on the first attempt and P on the second. The following rule determines which target the program will allow.

| Policy | Choose D when | Otherwise |
|---|---|---|
| STAMP | r=10 | P |
| CLOCK | V's EnvHeight≤900100 | P |
| LIVE | SSTAT shows positive live time and SLOAD returns K | P, skip SLOAD on Nil or zero live time |
| LOAD | Unconditional SLOAD returns K | Nil chooses P, recovery alone faults 559 |

K is the only possible non-Nil value. The two slot policies check the bytes before use. A projected V status is recorded even for programs that never call SSTAT. In the matrix `promised` comes from X, `basis_read` names the decisive observation and `choice` records the first Permit decision. A false refund or false release in `first_gap` is already observable here even if the signal later suppresses delivery. Fault 559 stops the first child before any winner and blocks an otherwise eligible continuation. No fee to F, deletion, status write or registration follows that read. The failed load's tentative rent settlement and asset movement disappear with V.

DUE-034 through DUE-036 follow one timely filing. LOAD stops at the first and last recovery blocks. One block further, it obtains Nil, successfully refunds P and leaves D unpaid. Applying the same argument to a late filing in DUE-043 and DUE-044 yields a blocked refund followed by a proper refund. A later accepted block advancing time is needed to move between those dates.

## DUE-R04 · Both alternatives must start with the same five

After a successful policy evaluation, **before** accepting or refusing the target, SDEL k, SPUT r to the opening mark plus 1 for D or 2 for P, and register B.Deferred with Nil and no bound intent. These are tentative receipts for the attempted destination. Return Bool(true) on a mismatch and Nil on a match. A mismatch interrupts Main. A matching ACTION returns normally and Main returns Nil except on park, when it returns Bool(true).

- `D.no>P.yes` means the first Permit refused, undoing D's credit, the deletion, provisional receipt, rebate and callback membership. The P attempt must again see five in B, the original mark and exactly the same physical slot. On success only the P registration drains. `D.yes` skips both alternatives. The selection bytes are 02 and 01 respectively.
- **park** always loses both transfer arms when the policy evaluation succeeds. One refusal comes from Permit and one from resumed Main (`undo`). Only the order changes. The selected byte is 04. Keep P→F one zhu, r=10 or 20 and the literal X slot. Neither Deferred runs. P's small HAC payment never offsets an atom liability.
- `local_r` lists attempted writes in order, separated by >. The second value starts from the restored X receipt. `V_reg_restored` counts registrations removed before the next selection child. `V_reg` also counts a winning registration later lost with the block. Paid work and warm loads survive child restoration. X and V have independent transaction meters and caches.

DUE-049 and DUE-050 have identical atom balances, receipt, selection, current choice and renewed record. At the next height 900101 STAMP still pays D, while CLOCK refunds P. In DUE-053 and DUE-054 the next height is 900100. LIVE changes to P while LOAD faults. The parked instructions give the parties another chance to settle, with no assurance that a program recomputing eligibility will preserve their rights.

## DUE-R05 · What remains collectible

The single winning B.Deferred reads the terminal r once and checks its shape. It performs no independent entitlement audit. It returns Nil for go and Bool(true) for late, after selection closes. A late refusal rejects V's block. It cannot pay F. If LOAD already faulted, the signal is never reached. Compare DUE-065 and DUE-066, which reject at different stages and restore identical opening balances, receipt and rented record.

| Outcome | Surviving r | B,C,D,P in atoms | Obligation left |
|---|---|---|---|
| HONORED | 11 or 22 | 0,3,5,0 or 0,3,0,5 | None |
| MISPAID | 12 or 21 | 0,3,0,5 or 0,3,5,0 | D or P still owed five, with B empty |
| PENDING | 10 or 20 | 5,3,0,0 | D or P still owed five, fully funded |
| UNFILED | 0 | 8,0,0,0 | C owed three, five subject to a successful filing |

The atom sum stays eight. On acceptance retain both IDs at `x_height` and `v_height`. A go settlement removes k, including any expired physical record. A park keeps the X record. Rejection with a positive gap keeps X, its record and all confirmed intervening blocks. Rejection at zero gap restores even the original charge height at H and the original eight. Keep every unmentioned business key unchanged.

The surviving head is V's height on acceptance and one less on rejection. `physical` is the literal final slot. `next_live`, `next_recovery` and `next_stat` project it at exactly head+1 **before** any new operations. Probe a fresh go at that height independently. Where X was lost, repeat X with the same care then V in the same sibling block, shown as X>result. A pending claim repeats V alone. A closed claim has zero available and a terminal receipt, even if mispaid. Check those before attempting a replay. `next_go` gives the predicted destination, 559, or closed. No probe enters the ledger. DUE-057 and DUE-058 both project Nil and still owe P. Only PASS retains the expired bytes.

Of 213 accepted postponements, the next go would pay the proper party in 154, misdirect five in 56 and fault in three. Six CLOCK offers cross the filing deadline and three LIVE offers lose their last live block. The same three records under LOAD become unreadable. All 60 STAMP postponements preserve the correct next payment.

## DUE-R06 · Charges, conservation and independent totals

Use [GAS](GAS.md), [HOOK](HOOK.md), [RBT](RBT.md) and [BASE](../ACCEPTANCE.md). Each retained transaction charges P 10000 zhu plus 500 zhu per net gas, with gross precharge 55955500 zhu before refund. Count 50000 u238 gas burn per net unit. Add the one zhu to F only on a retained fallback. M earns those ordinary transaction fees plus 8 HAC per retained block. Starting at X's parent there are gap confirmed blocks before V's verdict, plus one if accepted. No reward, fee, gas, rebate or identity from a rejected block survives. X's committed costs cannot use any V rebate.

- X has one Permit entry at 80 compute and direct kind 19 extra gas 9×47=423. X dynamic storage is 8+64 for r plus 24 for SRENT, 1048 for SNEW, 8 for SRECV or zero otherwise. The established deposit had SNEW and SRECV plus the initial 64 status write. Exclude it from X.
- V has 128 entry compute per Main and Permit pair combined, plus 80 if Deferred starts. Charge 40 per attempted child, including F. Each issued ACTION body contributes 4 resource for 45 bytes. Only a successfully returned ACTION adds 423 resource for extra9. Count that even when resumed Main then returns true. A Permit refusal or 559 misses this surcharge.
- Each V attempt uses 8 storage for SGET, 24 more for a hit on SLOAD and 64 for the receipt write if reached. A reached Deferred adds 8. `X_S` and `V_S` include local work. `published_S` includes all such work in retained transactions, even in their restored arms. Add actual code loads, dispatch, native reads, host and instruction costs to the partial charges before deriving gross gas. Include SGET 64, SPUT 128, SSTAT and SLOAD 32 apiece, SDEL 28 and each purchase 64 in instruction compute. No full gas total is claimed for an unbound program.
- The provisional rebate per deletion is 1024+⌊L/100⌋ for an occupied slot and zero for absence. A dash in `b_each` means no deletion. `b_selected` survives child selection and `b_kept` survives publication. A restored deletion cannot reduce gross admission. Settle each retained transaction separately at max(0,gross−retained rebate). DUE-073 through DUE-075 each reach two deletions worth 1048 apiece. One, zero and zero respectively survive publication.

For each policy there are 60 triples of age, care and gap. Twenty-four owe D and 36 owe P at X. CLOCK still sees a timely height for only three age-gap pairs times three care choices. LIVE has seven timely live records and six late live ones. LOAD meets the same 13 live records, 20 absent and 27 recoverable. The latter split as 7 PASS, 6 RENT and 14 SAVE. Each nonfaulting triple admits go and park, then rejects late. Each recoverable LOAD rejects on all three signals.

| Policy | ACCEPT | REJECT | Correct closing payments | False refunds | False releases | Accepted postponements |
|---|---:|---:|---:|---:|---:|---:|
| STAMP | 120 | 60 | 60 | 0 | 0 | 60 |
| CLOCK | 120 | 60 | 45 | 15 | 0 | 60 |
| LIVE | 120 | 60 | 37 | 17 | 6 | 60 |
| LOAD | 66 | 114 | 24 | 3 | 6 | 33 |
| Total | 426 | 294 | 166 | 35 | 12 | 213 |

The 294 rejected histories include 81 storage faults and 213 final refusals. All 60 joined late histories lose X, including six that stop at the load. Those same six also lose X on go and park. This gives 72 with no surviving filing and 222 keeping X. Adding 213 accepted postponements gives 435 funded pending claims. The 47 mispayments leave 175 atoms owed to D and 60 to P summed across independent examples. These totals describe the chosen inputs without frequency weighting.

## Design review

STAMP preserves the promise here because P authenticates the filing, X writes the entitlement in the same transaction as the first payment, and every future decision consults that historical fact. Deleting or buying storage can affect costs and availability without changing who earned the money. A lease would be suitable evidence of an ongoing subscription only under a different agreement. For these two invoices, a useful receipt must retain both the original beneficiary and the actual destination. Checking that the final receipt matches the payment alone accepts all 47 mistakes. An independent check before delivery can still select another target. A check in Deferred can only block publication.

This model covers one order and one trusted filer. It gives no rule for replacing the order, disputing a filing, collecting compensation after a wrong payment or waiting indefinitely. The single pending mark works only because the next deposit cannot overwrite it. See [SET](SET.md) and [CLM](CLM.md) for earlier examples of recorded terms and cumulative rights.

Local declarations include `hvm/src/state/storage/{mod,read,renew,write}.rs`, `hvm/src/state/status/operations.rs`, `hvm/src/backend/{host_actions,services/storage,services/status}.rs`, `hvm/src/machine/{hooks/mod,entry/returns}.rs`, `hvm/src/gas/schedule.rs`, `hvm/wire/src/catalog/standard.rs`, `protocol/protocol/src/actions/transfer/asset.rs` and `protocol/base/src/action_runtime.rs`.
