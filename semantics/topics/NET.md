# NET · Split payments, rounding and deferred entitlements

[Selected histories](NET.tsv) and [the full table](../hvm/rounding.tsv) cover every ordered split of six atoms into positive integer payments. They distinguish rounding by receipt, by transaction and by cumulative holdings. Each is an explicitly chosen contract. The comparison asks what right the contract actually creates and whether splitting an instruction changes that right.

## NET-R01 · One economic agreement

At H=900000 choose a previously issued serial 1025 with exactly six atoms, all held by ordinary P. P holds 100 HAC and covers all charges. B is a deployed contract with no balance or status key k. C, F and miner M are distinct ordinary accounts with zero HAC. Use current mainnet rules and independent funded, signed type 3 transactions with gas_max=99 and fee 10000 zhu. Use fresh, distinct valid times and identities even for identical payment amounts. All program variants use matching committed code. Transactions in different histories are independently bound.

Order the six atoms. A five-bit string puts a cut after atom i wherever bit i is 1. Thus 00000 means (6), 10000 means (1,5), 00100 means (3,3), and 11111 means six ones. Let x₁…xₙ be the resulting ordered quantities. For each part use kind 17 with B inline. Each has encoded size 26 and a successful type 3 surcharge of 234. P makes all deposits. No payment to B is a self-transfer. No other tokens move.

| Layout | Ordered deposits | Final release transaction Z |
|---|---|---|
| ONE | All n actions in one transaction | Next transaction, same block |
| MANY | One transaction per part, same block | Next transaction, same block |
| BLOCKS | One fresh block per part | Next transaction in the final deposit block |

In all layouts Z uses S11[Main, P→F 1 zhu]. Main obtains the receipt quantity q from B by Ext View. For q>0 Main pays P→C exactly q zhu via ACTION kind 1 and returns Nil. At q=0 return Bool(true) before any debit. Every positive q fits the amount width. This history contains exactly one Z. Its read alone establishes no exclusive payment right. See [CLM](CLM.md) for later independent payment instructions. No withdrawal from B. After success P holds zero atoms and B holds six.

## NET-R02 · Three contracts and five arithmetic policies

The numerical agreement being compared is one zhu per two atoms. Apply FIN3 mul_div to U64(x), U64(1), U64(2). Store q at one-byte status key k as U64, including zero. Missing k as an input means zero. Every PayableAsset checks the serial, amount and payer and sees its credit already staged. Use one of these programs throughout.

| Program | Calculation | Timing |
|---|---|---|
| LEG | Add R(xᵢ/2) to the quantity already stored | SPUT once per successful hook |
| TX | Accumulate xᵢ in B's transaction memory. On the first MGET miss, register B.Deferred once with Nil. At cleanup add R(sum/2) to the old stored quantity | One SPUT for the whole transaction. Next transaction has empty memory |
| TOTAL | Read B's current holding through BalanceFungible, decode the returned count as U64 and replace k by R(holding/2) | Recalculate at every receipt, including intermediate prefixes |

For an integer n=2a+b with b∈{0,1}, Floor gives a, Ceil and HalfUp give a+b, HalfEven gives a+b×(a mod 2), and Exact faults when b=1. Otherwise Exact gives a. An arithmetic fault rejects the current candidate before Z and cannot be used as Bool(true). No threshold or unrelated transfer error is permitted to mask this decision.

## NET-R03 · First failure and final rights

For LEG and for TX across separate transactions the first odd part breaks Exact. TOTAL breaks at the first odd prefix, which must be that same part because all preceding parts are even. TX in ONE evaluates only six and succeeds. For BLOCKS preserve earlier confirmed parts, balances and q. For ONE and MANY any failed part discards the entire block. A failed first part leaves k absent. Preserve a stored numerical zero separately.

On success, C gets q zhu and F gets 0 if q>0. If q=0 the stored quote is U64(0), C gets nothing and F gets one zhu. Compare P's payment, B's key and F separately. Each surviving ordinary transaction publishes its own ID and pays its fee, including Z. M receives 8 HAC per retained block plus those fees. P pays all retained gas and the committed release. The quote is contract state and does not itself mint HAC.

## NET-R04 · Counting and observation

The domain has 32 splits × 3 layouts × 3 programs × 5 policies = 1440 rows. Four splits contain only even parts, corresponding to the independent cuts after atoms 2 and 4. Exact succeeds on these four for all nine layout and program pairs and on the other 28 only for ONE with TX. Hence 224 Exact rejections and 1216 total acceptances.

Local counts include any failing candidate. LEG and TOTAL first compute inside the hook, before an action can settle its surcharge. TX computes during cleanup, after all those actions succeeded. Each entered Payable and Deferred costs 80. Count 234 per successfully returned asset transfer. The Z entry adds 48 and S11 costs 40 or 80. Each SPUT of k and a U64 costs s=32×9=288. Include all SGET, MPUT, MGET, call, FIN3, host and other charges separately under BASE. The table gives gas components independent of a specific wrapper encoding. Charge only retained transactions, with 500 zhu per net gas unit. A successful Z contributes no asset surcharge.

Use the sequence of successful k writes to identify computation times. `local_q_writes` includes provisional values lost to later failure. `fault_leg` is one-based or a dash. `B_q` is the actual retained key, `B_atoms` the retained token balance. `txs` and `blocks` include only surviving work. After a rejection, first read the confirmed prefix. Independently consider combining the remaining amount in a single later receipt. It is even after an even prefix and should settle under Exact. Do not apply that change to the original candidate.

## Design review

A receipt-by-receipt promise and an aggregate entitlement have different economic consequences. Six unit payments yield 0 under LEG Floor or HalfEven and 6 under LEG Ceil or HalfUp. TOTAL ends at 3 for all four. TX is stable against splitting into actions inside one transaction but changes under transaction splitting. Exact can still reject an intermediate prefix even when the final mathematical quote is integral. If the agreement promises one aggregate amount, define the aggregation period, the point at which fractional rights must settle and the owner of the remainder. Using wider integers alone does not answer any of those questions.

See [NUM](NUM.md), [FIN3 kernels](../catalog/FINANCE.md), [INT-R05–06](INT.md), [ENV-R04](ENV.md), [GAS-R03](GAS.md), `hvm/wire/src/rt/fin.rs`, `hvm/exec/src/finance/rounding.rs`, `hvm/src/machine/runtime/deferred.rs` and `protocol/base/src/action_runtime.rs`.

