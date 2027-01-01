# Round 4 · When can the next charge be collected?

[The case review](cost-reach.tsv) covers 138 edition 03 cases in [BUD](../topics/BUD.tsv) and [RBT](../topics/RBT.tsv). Each row names a prerequisite, the first useful distinction along the path, the prediction, a competing interpretation or input and the evidence needed to distinguish them. The PRICE and CREDIT numbers locate coordinates in the larger tables. Bare case numbers in comparisons stay within the same topic.

In BUD, D has 2001 bytes from case 009 onward. U offers LOW for 001–012 and 049–058, alternates NEAR and FULL for 013–024 and offers HIGH for 025–048. RBT amounts are zhu unless marked otherwise. Cash defaults to 5 in its review rows.

| Primary cases | Reach | Supported | Conditional | Revise | Open | Accept | Reject |
|---|---|---:|---:|---:|---:|---:|---:|
| BUD | MODEL | 0 | 58 | 0 | 0 | 32 | 26 |
| RBT | MAIN | 80 | 0 | 0 | 0 | 40 | 40 |
| Total | | 80 | 58 | 0 | 0 | 72 | 66 |

The BUD rejections split into 9 price, 8 Change and 9 Deferred stops. RBT has 23 failed surcharges and 17 failed fees. SUPPORTED means the result follows under the stated history and rules. CONDITIONAL requires a further premise for reach. None of these statuses ratifies a policy or supplies observations from execution. The two larger matrices include the primary examples.

## Which balance is available?

At H=900000 the ordinary 10000 zhu fee is 10¹² u232. The mainnet floor of 5×10¹⁰ u232 per billing byte binds from 20 bytes onward. Even the canonical signature list for one signer occupies 2+97 bytes. Thus each gas unit costs 50000 u238 or 500 zhu throughout. Gas reservation precedes the actions. Refund follows finalization and precedes the ordinary fee debit. The miner gets that entire fee on each surviving type 3 transaction, plus one 8 HAC reward per confirmed block.

In BUD, three maximum reservations of 111911 units, three fees, D at 2001 bytes, U at FULL and the larger T payment total at most **1117901500 zhu**. P starts with 10000000000. This conservative bound covers even a branch that has provisionally transferred 3 HAC. On fallback that amount returns before P pays F. Cash cannot explain a BUD price refusal. In RBT the reservation is 525000 zhu. Requiring the fee at reservation would incorrectly exclude all the low-cash candidates.

## BUD · Reach the old authority before reasoning about the new one

Under [BUD-R01](../topics/BUD.md), A must be deployed before B links to it. Use A as an ordinary library, since a parent with Change would violate the inheritance rule. Start with revision 0, an existing Change hook and an f taking no arguments and returning U8. Make each replacement a separate top-level kind 41 with a matching selector, successor revision and zero marks. Check the proposed record and its links before applying the pricing argument.

A possible edit has 11 fixed bytes for the revision and seven list lengths. A single user function adds 4 selector bytes, 3 marks, 1 flag, 1 type descriptor, 1 code configuration and 2 length bytes. That leaves body lengths **1976, 1977, 1978 and 105**. A raw ordinary body can consume its Nil argument, run one-byte NOPs and push the specified U8 before returning. With POP, a one-byte push and RET the padding lengths would be 1973, 1974, 1975 and 102 respectively. These sizes fit the function cap. The padding also costs compute when the body runs. Exact records, compatible call sites, signed transactions and complete meter bounds still need binding. The lengths alone cannot prove successful execution.

1. D replaces f structurally. Old Change can pass Nil to CALLSELFVIEW, retain the returned byte for its decision and write the value under A.g in the resumed Edit frame. It sees 0. If U reaches Change, this call sees 1. In the veto variant compare with 1 and return Bool(true) only on a match. Returning the ordinary byte directly would change the entry status.
2. B.Payable can use CALLUSEVIEW on library slot 0 without switching B's state context. It sees 2 in DUT or 1 in DTU. Check B's tentative balance in exact units, for example BalanceFungible serial 1 must give 300000000 zhu. A synchronous true restores the payment, q and the registration before F is tried. A true after Deferred copies q to d fails the transaction after selection.
3. Count 80 per attempted entry and 40 per attempted edge. Read the original matrix's storage subtotal as **writes only**. Each one-byte SPUT costs 64S. With an actual SGET of q add 8S per attempted Deferred and its 64C opcode under the remaining execution costs. In BUD-025 four writes total 256S, or 264S with the read, all lost on rejection. BUD-026 has three writes and no read. These figures exclude other body and load charges.

### Derive the price from the deficit

Let x be capacity less opening balance. For a confirmed block with d discounted bytes, the next deficit is max(0,x+d−1000). The current quote uses 10 periods up to x=1000 and 20 from 1001 through 2000. All opening deficits here fit those bands. The smallest remaining quota after D in a shared block is 16384−2001=14383, more than enough for U. No case demonstrates quota exhaustion.

For 128 bytes each period costs 6400000 u238. LOW and HIGH buy 10 and 20 periods respectively. FULL buys 10000 and bypasses discount consumption. On that path `U_periods` is a reference quote, without implying that the discounted minimum was evaluated. NEAR falls short by 100 u238 and consumes all 128 bytes. Both pay their whole offers. On a veto the staged debit and byte counters disappear with the block.

In [the 384 histories](../hvm/budget.tsv), 2001 bytes followed by one refill leaves x=1001. With LOW, DUT cuts 10 and 11 stop before Change in all four modes. DTU cuts 01 and 10 expose that price in only three modes each because late T stops first. These 14 stops remove four otherwise successful paths in each order, four vetoes and two late failures. Hence **184 acceptances, 14 price refusals, 92 vetoes and 94 late failures**.

Count confirmations independently. Of 200 rejections, 72 retain no ID, 79 keep D, 23 keep DU and 26 keep DT. Including accepted histories gives 312 surviving D edits, 207 U edits and 210 T payments. The latter split into 117 payments to B and 93 to F. D survives 104 times per length. U survives 54 times each at HIGH, NEAR and FULL, and 45 at LOW. Thus all histories together bill 624000+207×128=650496 bytes, of which 624000+153×128=643584 consume discount. Compare each tip's record `0x12=(1,b,1000000)`, the absence of both transient keys, all ID heights, the last old vote and active f. A minimum-price probe must still pass the surviving authority if submitted.

## RBT · Prove the earlier slot and the remaining cash

The earlier [slot creation](../topics/CAP.md) can use an independently funded transaction at H−age. A one-byte value gives unit 21 and one period buys 2100 credits. Creation uses 116C and 1045S, so it requires 1161 gross. Gas bytes 30 and 31 cover only 1050 and 1124. **Gas byte 32 suffices for creation** with a budget of 1202 and a reservation of 601000 zhu. At the same fee the refund is 20500, leaving a total debit of 590500. Starting A with 1115505 or 1125505 zhu before creation produces the required 525005 or 535005 at H. Use another miner for that history and previously issued serial 1025. The earliest creation here is 899900, past asset activation and the opcode pause. Leave the slot untouched until H.

At H use gas byte 30. The two nested selections fit the depth bound. After D1 and P, A has cash−3. A true Vote reverses its own child, then two successes miss S33's minimum. Restoring the **whole group** leaves A with cash, E with zero, the original key bytes and no rebate. Only then can Q pay 5 in the low-cash case. SAME deletes 01 again at H. MISS deletes absent 02. Gross work through the failed group remains charged.

| Path | Compute through F | Edges | Paid before X | Largest n funding X | X stops | Fee stops | Accept |
|---|---:|---:|---:|---:|---:|---:|---:|
| KEEP | 79+50+50 | 4 | 339+n | 477 | 8 | 2 | 62 |
| SAME | 179+79 | 7 | 538+n | 278 | 40 | 3 | 29 |
| MISS | 179+79 | 7 | 538+n | 278 | 40 | 12 | 20 |

Each deletion entry costs 1+28+1+1+48 including a miss. BURN contributes n resource units in F. The inline X is 2+21+2+1 bytes for kind, recipient, serial and 31 atoms. Its 9×26=234 surcharge follows provisional delivery of 31 atoms. All component caps admit even the longest prefix. With only 233 left, none of the surcharge posts and no fee or refund stage follows. Record A/B temporarily at 69/31 and restored to 100/0 on rejection.

The [216 histories](../hvm/rebates.tsv) use n in {258,259,272,278,279,457,458,477,478}. Four ages and two balances give 8×(8+4+4)=128 funded paths. For these, subtract the surviving rebate from paid gas and clamp at zero to get N. Cash 5 requires a refund of at least 9998 on KEEP or 10000 on retry. Both require 20 whole gas units, so N≤1030. At cash 10005 even N=1050 fits. The 17 fee failures all occur with cash 5 and zero surviving rebate. Thus **111 accept and 105 reject**.

At ages 4, 5, 99 and 100 the live balances are 2016, 1995, 21 and 0. Dividing by 100 before adding the 1024 key rebate gives 1044, 1043 and 1024 for the live slots. The expired slot pays zero. Among accepted histories 91 remove 01 and 20 MISS histories retain it. All 105 rejections restore it. Inspect raw `cd || 00 || A || 01` before any later touch. An untouched original projects to 1995, 1974, 0 or 0 credits at H+1. Rejection leaves the tip at H−1, so reaching that projection requires an independent intervening block.

## Design consequences and references

An edit quote should carry its parent allowance, remaining block quota and full-price threshold. A deletion estimate should show gross limits, eligible credit and the post-refund balance separately. Awarding the 1024 key rebate on expired cleanup would admit five more histories, the two age-100 KEEP and three SAME fee failures. It would leave all MISS outcomes and surcharge failures unchanged. Letting a discarded live rebate leak into MISS would admit nine different fee failures across ages 4, 5 and 99. These alternatives distinguish expiry policy from restoration policy.

- [Acceptance and evidence](../ACCEPTANCE.md), [pricing and expiry](../topics/STORE.md), [call rules](../topics/CALL.md), [payment hooks](../topics/HOOK.md), [rebate cases](../topics/RBT.md) and [matrix boundaries](MATRICES.md) specify the shared assumptions.
- Billing and timing use `mainnet/{params,exec-params}/src/lib.rs`, `protocol/base/src/types/transaction/billing.rs`, `protocol/protocol/src/{params/mod,exec/actions,exec/gas,exec/standard}.rs` and `protocol/base/src/{action_runtime,execution/tx_view/gas}.rs`.
- Edit lengths and authorization use `hvm/wire/src/rt/{contract/record,func_argv,code,cap}.rs`, `hvm/codegen/src/contract/edit.rs` and `hvm/src/{contract/admission,backend/contract_calls,action/update,action/fees,contract_vm/discount,budget/lifecycle/settlement}.rs`.
- Charges and return handling use `hvm/wire/src/rt/gas.rs`, `hvm/src/{gas/schedule,backend/services/status,machine/entry/returns,state/storage/write,state/storage/rent}.rs` and `protocol/protocol/src/actions/transfer/asset.rs`.
