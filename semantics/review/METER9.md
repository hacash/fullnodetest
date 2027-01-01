# Deriving and reading a meter interval

[Round 9](ROUND9.md) has one varying instruction operand shared by all four models. It also fixes what each successful transaction must publish. Reconstruct a row from its **topic**, **profile**, **raw gas byte m** and **n**. The profile includes the prior state, order, code, signers and business agreement. An m change can require a different parent in RDM. Treat every point as an independent candidate.

## Domain and ledger

Chain 0, H=900000, full contemporary mainnet checks. Start after valid deployments and funding, with an independent empty ordinary miner. Use a valid reward followed by one fresh type 3 transaction with valid signatures and time, no unrelated work, zero marks, ordinary fee 10000 zhu and the floor price of 500 zhu per gas unit. Include the transaction main and the topic's specified addresses. Initial ordinary sponsor balance is 100 HAC unless RDM fixes it exactly to the reserve. No trusted replay, deadline, collection-specific charge or exceptional backend condition.

| m | Budget B | Initial gas reserve in zhu |
|---|---:|---:|
| 57 | 6527 | 3263500 |
| 58 | 6984 | 3492000 |
| 99 | 111911 | 55955500 |

The unwrapped first kind 44, called Pad, Main(n) or F(n), contains `BURN(n) END` in raw bytecode. BURN takes an unsigned two-byte operand and uses 1C and nR. END adds 1C and Main adds 48C. Nothing else uses the operand. This prefix succeeds for every integer 0≤n≤6100 at each listed budget. Its gas use does not send a separate monetary burn. Every later charge sees its effect.

For an accepted transaction with total paid gas U, retained rebate b and N=max(0,U−b), collect 500N zhu for gas. Return 500(B−N) from escrow before collecting the 10000 zhu ordinary fee. P's closing zhu are opening zhu plus net business receipts less 500N and 10000. M receives 800010000 zhu including the 8 HAC reward. Apply [BASE](../ACCEPTANCE.md) once. Publish the transaction identity at H, fee paid and credited 1000000 u238 each, no legacy fee burn and 50000N u238 of gas burn and corresponding protocol loss. Reconcile the asset balances and actual records named in the guide. No proof, cache, pending callback or transient map survives the transaction.

A rejection preserves head H−1 and the entire parent. It publishes no transfer, reward, gas charge, rebate, fee, ID or event. Record local work separately. An observation on a rejected block uses a fresh sibling at H. On a success use a fresh transaction at H+1. Compare values and presence, physical rent records and projected credits separately. All traces are requirements for future observation where available. A receipt alone cannot establish the meter path.

## Read the common fields

Each source has the following first fifteen columns. The remaining columns distinguish local events, failed debits, balances and attempts. Consult the individual guide for their exact meaning.

| Fields | Meaning |
|---|---|
| id, profile, m, budget, lo, hi | Stable interval ID and inclusive range. One row represents hi−lo+1 integer operands. |
| decision, limit, stop | Expected block verdict, first decisive constraint and its site. A dash means no terminal constraint. |
| C, R0, S, J | Paid compute, resource **in addition to n**, storage and transaction-only units including unwind. U=C+R0+n+S+J. |
| rebate, result | Published rebate and a topic-local result token. A rejection can retain a local diagnostic token. No such token changes the parent. |

J includes attempted selection edges that were paid and successful direct asset surcharges. The analogous host surcharge is part of R. Failed increments post no partial debit. An actually paid write may later be restored. A staged handler can also have changed a provisional record before an unsuccessful debit.

For each cumulative VM request check C≤18009, R≤6100, S≤111911 in order, then U≤B. A J request checks U only. Processing a returned status can occur after the entry base. A failed body still attempts its base, which can fit after a larger debit fails. A fee shortfall after refund is FEE. A late vote or occupied rent key can give LOGIC. An unpaid step can supersede an error in its handler. Treat the winning step error as the event for that step. After a terminal charge failure `stop` tracks chronology through the surrounding calls. Preserve any further missed charges and the primary returned error separately. In particular an unpaid base does not turn an earlier body fault into a paid vote. See [CAP](../topics/CAP.md) and [RDM-R05](../topics/RDM.md).

## Reconstruct the partition by inequalities

At a fixed point in the transaction, write the amounts already paid as (c,n+r,s)+j. The next VM charge is (a,b,d), possibly zero in some dimensions. A pure transaction charge has amount e and zero VM components. After the C and S constants have been checked in their proper order with R, the bounds contributed by this step are

    resource      n ≤ 6100 − r − b             for a VM charge
    transaction   n ≤ B − c − r − s − j − a − b − d − e

Intersect with the incoming interval. Keep the complement at the failed step and derive its unwind from the **previous** paid vector. Where both bounds fail, distinguish which one is checked first. A failed TX increment can become a failed R increment as n rises even though no additional instruction executes. When a child refuses, retain paid amounts and warm editions, restore its scoped state, then price the next edge. At final fee collection in RDM use the restored rebate and actual cash receipt.

The other programs never inspect n or the gas already spent. Before the first terminal constraint, lower n on any successful path keeps every payment affordable. In RDM lowering n weakly increases the refund. A fully charged business veto still vetoes. Consequently each of these 204 series has an empty acceptance set or exactly one prefix starting at zero. This conclusion is specific to the fixed programs. A contract branching on a meter reading would need a new argument.

For example, [DMC](../topics/DMC.md) direct stamp before the last SPUT has paid (461,n+96,64)+463. The put needs 128C+64S. At m=57 it fits through n=5251. After a failed put, the separate 80C fits through n=5363. After a paid put the one-unit END needs n≤5250, and the final base needs n≤5170. The same equations predict a surviving shipment at 5170 and complete restoration starting at 5171.

## Second derivation of the acceptance prefix

Let C*,R*,S*,J* be the full planned bill excluding n and let V be their sum. Compute it from the following components **without consulting interval stops**. For a payable outcome at or below the C and S caps, start with h=min(6100−R*, B−V). Negative h means empty. Apply the topic's business and fee conditions as well.

- [LMR](../topics/LMR.md) adds two locks, one or two Payable entries, exactly one cold load and four or five edges to Pad. On a surviving shipment add D. K costs (84,27,0), bare K (70,5,0), Y (104,12,0), cold 33 or 34R and D (212,1,224 or 256). LATE always rejects.
- [DMC](../topics/DMC.md) counts two 40R loads. Each synchronous registration costs (99,8,0), with 1C more for the refusal. Retry adds a third registration at a warm owner. Account for each 40J edge. Charge 423J per successful direct leg. Host adds (98,429,0) on success or (97,6,0) on refusal. Each status receipt adds (211,0,64), a rent receipt (148,0,1024+21p). Neither late-vote profile can publish.
- [RDM](../topics/RDM.md) adds one load of 34R, one or two (129,8,0) hooks and a (148,0,1045) callback. J is 274 for the token or 80 for the cash route. CLASH always fails. For incoming zhu y=0,9999 or 10000, also require h≤B+b−V−ceil((10000−y)/500). This follows by solving y+500(B−N)≥10000. Here U always exceeds any retained rebate.
- [RCL](../topics/RCL.md) uses two outer attempts. Each costs 76C for Main, 225C and 72S for work, another 66C and 8S for read, and 13C for a Self branch or 216C and 72S for a This branch. Add 40J each and the distinct load charges from the owner table. Include W for the nine specified high-compute points. Also check the business total of 6 at the winning account.

For every series the [thresholds](thresholds-09.tsv) agree with this calculation including the empty sets. This cross-check concerns acceptance, the accepted paid vector and the last possible n. It does not independently validate every attempted instruction or certify the source declarations.

## Derived tables and reproducibility

1. Group the four sources by topic, profile and m. Sort by lo. Require first lo=0, each next lo=prior hi+1 and final hi=6100. Check all paid vectors at both ends, including U≤B. Locate each [primary row](../catalog/round9.tsv) by the interval ID and n at the start of observe. Require matching topic, decision and unique pair.
2. The [204 summaries](thresholds-09.tsv) count operands under each limit. `last_n` is empty for a constant rejection. The last accepted bill includes n and the retained rebate. `first_bad_n` is zero on an empty series. `first_stop` describes that one point.
3. The [3563 changes](boundaries-09.tsv) join each neighboring pair in a series. Subtract the paid vector at left hi from that at right lo, including the added 1 in dR. In priority order CLOSE ends acceptance, LIMIT changes the terminal constraint, STEP changes its site, BILL changes one of C,R0,S,J,rebate, TRACE changes only other evidence. A negative delta_gross compares two local bills. It is never a reimbursement.
4. The [381 paired comparisons](contrasts-09.tsv) take two named series at the **same n**. For every interval intersection use weight max(0,min(hi₁,hi₂)−max(lo₁,lo₂)+1). Both, left only, right only and neither sum to 6101. Among joint acceptances count different result tokens and unequal net gas units separately. The latter excludes the ordinary fee and reserve. Among joint rejections count changes in (limit,stop) and changes of paid vector with the same (limit,stop). The sample is the first operand of the first available class in this order, left only, right only, result, charge, same stop with changed bill, changed stop, both, neither. A matching result token can hide a different opening, transfer amount, earlier vote or record. Verify the domain-specific ledger too.
5. The budget comparisons cover three pairs for each of the 65 common profiles. The rest cover named script, redemption, transfer-route, queue, resumption and edition changes. Each profile comparison fixes m. The nine W profiles are exclusive to m=99. Never add comparison weights to source coverage or primary counts.

Local accounting declarations include `protocol/protocol/src/exec/{standard,gas}.rs`, `hvm/src/gas/{schedule,settlement}.rs` and `hvm/src/machine/entry/{invoke,scope,returns}.rs`. Additional declarations are listed in the guides. The [source boundary](BASELINE.md) and four [OPEN cases](open.tsv) remain unchanged.

## Reprice each terminal event

[Charges before and after each stop](charges-09.tsv) is a second arithmetic reconstruction by **instruction position**. Join `source_id` to the original interval. Take the complete nominal sequence from each guide, including the discarded first path, the right owner list and the final choice. Sum its ordered charge columns up to, but excluding, the named stop. This yields `prior_C, prior_R0, prior_S, prior_J`. The first Main is already included. For completion take the entire nominal sequence. Lookup by instruction position uses no subtraction from the recorded final bill.

- `prefix_max_n` is the largest operand that could pay all earlier increments. Cap it at 6100. Check that hi is at most this large. No earlier increment may be skipped to make the event affordable.
- `need_C, need_R, need_S, need_J` give the event's requested increment. The next two maxima are 6100 minus the prospective R0 and B minus prospective gross excluding n, respectively. They ignore the other constraints. A negative maximum means that bound already fails at zero.
- `unpaid_at_lo` and `unpaid_at_hi` list all gas inequalities that would fail, in check order. They describe counterfactual arithmetic. Runtime can stop at the first failure. In seven host intervals including DRAING-0049, R alone fails through 5665, then both R and TX fail. R remains decisive through 6002, so the source interval stays intact.
- `unwind` lists further requests after the event. A plus records an affordable debit and a tilde an unpaid one. `post_C, post_R, post_S, post_J` sum only paid later increments. An unpaid Main or hook base cannot be retried. An inner hook error can leave a separate host step and a separate Main base to settle.
- In UNPAID, omit the event itself. In PAID_ERROR, include its charge. This is CLASH's 64C storage operation on an occupied key, followed by a separate base attempt. In STATUS the base already settled before a late refusal, in FEE the fee needs cash after the refund, and in COMPLETE all charges have been included. These three have a zero gas request at the observation point.

For each range recompute the first decisive constraint at both ends. Evaluate unwind in order, starting with the earlier paid vector plus the event only when chargeable. The two endpoints must agree on each later debit. With a fixed prefix every subsequent inequality is affine in n. Induct on these later payments to obtain the same outcome over the interior. Compare the reconstructed paid vector to the original at both ends. This gives 3586 unpaid intervals, 4 paid storage errors, 15 status failures, 6 cash shortfall intervals and 156 completions. It also accounts for 218283 of the 282455 gas-short points still paying some additional gas while unwinding.

For example, DRAING-0050 and 0051 both reach B.defer after (151,n+90,0)+40. The requested (16,8,0) exceeds R starting at n=6003. B's 80C still fits. The suspended host now requests (48,4,0) without the 423 surcharge, which fits through n=6006. Main's 48C base fits on either side. Thus the extra paid amount falls from 180 to 128 at 6007 even though the earliest failure stays at B.defer. Compare the body and step diagnostics separately. These calculations check consistency of the model's own tariffs and ordering. They cannot independently establish their authority.
