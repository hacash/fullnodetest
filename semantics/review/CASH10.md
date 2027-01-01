# Reconstructing transaction funding and confirmed prefixes

[Round 10](ROUND10.md) studies a shared payer across three separately signed requests. The amount locked for one request is released or charged before the next. Business money can also change hands during the action list. At the first rejection, the fate of an earlier successful request depends on the block boundary.

## Domain

- Strict chain 0 at H=900000 with the topic's independent earlier deployment, funding and prior records. Use sufficient block capacity, a separate ordinary miner M starting at zero, valid time and reward and no unrelated transactions. Named P is an ordinary main signer, distinct from the miner and each named counterparty. Other required signers stay fixed. Give P exactly x whole zhu, 0≤x≤10000000000, holding the business opening fixed. Source histories use x=10000000000. Smaller openings are independent parent states with the appropriate prior funding.
- The order is a permutation of A,B,C. The letters have local meanings in each topic. A two-letter cuts field describes the two gaps. J joins the following transaction to the same candidate. C confirms the current candidate on success and advances by one height. Confirm the last block on completion. Each transaction has a fresh ID. Stop on the first rejection. Ignore all not-yet-reached gaps, actions and transactions. Their requested settings remain part of the input.
- Every transaction uses type 3, ordinary fee 10000 zhu and a fresh budget byte. The `gas_ABC` tuple always binds by **letter**. In CAB with 57-58-99 the first execution uses 99. The only bytes in this domain are 57, 58, 99, giving budgets 6527, 6984, 111911 and reserves 3263500, 3492000, 55955500 zhu respectively. Rebind signatures and identities on changed inputs. The fee floor binds for every stated billing size. Mainnet execution under the given assumptions is the subject. Pool admission and the likelihood of a specific order are outside the model.
- Begin every transaction with fresh volatile data, proof bindings, warm records, meter, rebate and callback registry. Preserve physical state changes of earlier successful transactions within the same candidate. A contract status value, rent charge height or edition can carry over. A proof supplied earlier in the block cannot authorize a new transaction. Check all surrounding constraints in [acceptance](../ACCEPTANCE.md).

## Transaction steps at sufficient funding

The four sources share their first 22 columns. Read [HFL](../topics/HFL.md), [EDT](../topics/EDT.md), [RXP](../topics/RXP.md) and [SGX](../topics/SGX.md) for the exact raw operations, initial state and letter meanings. Look up the steps by **topic, profile, order, cuts**, then in step order. Within a schedule the previous after equals the next before across either gap. Height affects the operation at the next touch. Never rewrite an untouched physical rent record at a cut.

| Fields | Read as |
|---|---|
| id, profile, order, cuts, step, height, op | Unique attempt, independent setup, order, cuts, one-based position, candidate height and letter |
| before, after | Canonical business position including topic-specific agreement facts, excluding the sponsor, miner and BASE. On a rejected step after equals before. This alone cannot recover the published state. |
| decision, stop | Local fully funded verdict and earliest decisive site, dash on success |
| C, R, S, J, rebate | Actual paid gross components including unwind, and retained rebate only on a successful step |
| delta, peak | Signed P business change excluding ordinary fee and gas, and largest P cash deficit from the start of the action loop through the modeled decision |
| effect, trace, goal, note | Operation outcome, ordered evidence, agreement after the successful local prefix, and its interpretation. Each goal starts at MISS. |

The allowance calculation for the 26-byte edit uses the full price in EDT. Delta includes that protocol burn only on success. Peak still includes it on a funded approval refusal. No other discount-dependent charge varies with x or the chosen byte. HFL is the only other topic with a P cash movement. Signed amounts and registers fit their representations. Local fees and hypothetical attempt costs on a rejected block do not constitute published charges.

The projection relies on the following restrictions. Each fully funded step fits even budget 6527 and the three independent HVM caps. The specified programs never inspect P's balance, the budget, other variable transaction metadata or remaining gas. Business cash shortages by P occur on mandatory direct debits, with no catch that can select another operation. The first shortfall is therefore decisive. Without these premises a single sufficiently funded path cannot establish the result at smaller openings.

## Compute every first failure

For an attempted step i let U=C+R+S+J, b=rebate, N=max(0,U−b), E=500 times its decoded gas budget, d=delta, p=peak. Use zhu throughout. Let D be the sum of d−500N−10000 over **all earlier locally successful steps**, starting at zero. Include the tentative successes in the current block. The spendable opening is x+D. Use the checks below in order.

| Event | First condition | Consequence |
|---|---|---|
| RESERVE | x < E−D | Escrow cannot start. No actions or paid gas. Any tentative accounting disappears. |
| FUND | x < E+p−D | Escrow fits, but a mandatory business debit fails. Use the partial trace below. |
| BODY | The source step rejects | Fully funded body and exit, exactly as in the source, including any lost approval, proof, storage or callback work |
| FEE | x < 10000+500N−d−D | Fully funded action list and finalization, refund returned provisionally, insufficient ordinary fee |
| PASS | All three steps have passed every check | Publish the last successful block |

On a local success update D by d−500N−10000. The next step uses the updated D even with J. A reserve is never a permanent charge. The fee condition comes from the post-refund cash x+D−E+d+500(B−N), where E=500B. A new loan or transfer arriving later cannot finance an earlier reserve.

A FUND stop in HFL at B pays only the Pad, (53,n,0)+0. The receiver never gets control. C in SEND pays no gas if the first forwarding debit fails. DRAW reaches the one-zhu gap only after a successful Permit, retaining that full local bill while losing the provisional draw and clearance. In EDT a FUND stop on B follows admission and pricing but precedes the burn, totals and old vote. It pays no VM charge. RXP and SGX have no mandatory P action debit. Other payers, keys and authorization conditions are already fixed in each topic.

## Read one cash row

The [cash table](cash-10.tsv) lists each of the 648 schedules under 27 assignments. `steps` names the fully funded prefix including any terminal refusal. `gate1…gate3` give the three lower bounds on x, ordered reserve, business debit and final fee. Negative bounds are intentional. A dash in the last position means the body refuses before the fee. A lone dash denotes an unreached transaction. The earlier bound may dominate a later one.

Start with lower endpoint L=0. For each gate in order with bound h>L, emit L through h−1 as a failure of that gate, then set L=h. On an intrinsic refusal emit L through 10000000000 as BODY and stop. Otherwise after the final fee emit the remaining interval as PASS. Segments use `low..high=positionLetter.event/k` where k counts the **retained** letters. Thus `5547000..5547000=3C.FUND/0` describes one opening at which C cannot forward after its draw. A and B finished locally but both disappear.

`full_from` is the least opening that reaches the fully funded outcome. For a rejecting reference this means reaching its original refusal. `result` through `blocks` describe only that final range. For an earlier interval, use k from the segment and the first k source steps. The [307 case bindings](examples-10.tsv) also give the numeric snapshot at the exact opening of each primary example. In these bindings `local_U` is the focal attempted gross only, `peak` describes the source path, and `restored` lists earlier local successes discarded by this failure. The failed transaction itself and skipped suffix are separate.

## Restore the block and settle the confirmed prefix

If step i rejects, k is the last confirmed gap strictly before i, or zero if none. On full success k=3. Keep the first k letters and their original transaction heights. Use the kth after and goal, or the first before and MISS for k=0. Count confirmed blocks j from the last retained height minus 899999, or zero. This covers a cut immediately before the failed transaction. No reward or refill for the failed candidate.

    P_close  = x + sum_retained(delta) − 500 sum_retained(N) − 10000 k
    M_close  = 800000000 j + 10000 k
    tip      = 899999 + j
    next     = 900000 + j

For those k transactions only, apply BASE including identity, fee paid and credited each 1000000k u238, zero legacy fee burn, gas burn 50000ΣN u238 and corresponding protocol loss. A confirmed EDT edit also books its protocol burn, one update and 26 billed bytes. Never debit it twice from P. Keep actual account, edition, status and rental changes, distinguish absence from zero, and retain events only where collected. The agreement flags are independent history observations. They do not introduce storage keys. A fresh probe uses the next height and separate funding.

## Independent affordability calculation

Start over with a fixed x and a path whose fully funded steps all succeed. Define Dᵢ as the cumulative P gain **before** i. Since no step under consideration observes the budget byte, Dᵢ is independent of the chosen tuple. Every fee constraint holds exactly when x≥maxᵢ(10000+500Nᵢ−dᵢ−Dᵢ). For each step independently, the allowable reservations satisfy

    500 B(m for this letter) ≤ x + Dᵢ − pᵢ

If the fee predicate fails or any letter has no allowable reserve, no tuple succeeds. Otherwise the successful assignments are the Cartesian product of the three allowable sets. [Budget boxes](boxes-10.tsv) reports their coordinate-wise maxima for every nonempty band in x. A bound of 58 admits 57 and 58. Only the three declared budget bytes participate. A fully funded rejection has an empty box everywhere.

For example BOXX-0001 first admits 58-58-57 as its maximum at x=5547001. Four assignments fit there. At x=5775501, 58-58-58 becomes possible and eight assignments fit. With x=58239001, all 27 fit. A higher reservation cannot lower the necessary opening in these programs. No monotonicity claim is made for programs which choose a new branch based on balance or for budgets below their required gas use.

For the independent check, split at every distinct individual reserve or fee threshold, including zero. Compare membership for each tuple at both ends with the PASS suffix from the cash table. Additionally reprice each cash segment endpoint by debiting escrow, paying business amounts, refunding unused units, charging the fee and retaining balances only at actual cuts. The first stop, retained count and sponsor balance must agree. All predicates are affine in x between fixed thresholds. The endpoint argument is valid because every earlier operation has a fixed trace in that band. Repeated histories whose suffix is unreachable remain labelled separately.

## Comparing the same requests

- [Plans](plans-10.tsv) groups the 24 schedules for one topic, profile and fixed assignment. `complete` counts all three-letter acceptances. `compliant` counts those with MET and `incomplete_goal` those with MISS. `cheapest` is the minimum **opening cash**, including temporary escrow. It does not minimize total costs. Compare it with `met_floor`, `miss_floor` and `worst_met`, the highest opening threshold among compliant schedules. Ties use the earliest cash ID. Each token of `met_orders` contains three operation letters and two gap letters. A dash for a minimum means no such schedule.
- [Cuts](cuts-10.tsv) adds one cut in JJ→JC, JJ→CJ, JC→CC and CJ→CC for each order. Compare the fully funded operation states, outcome, stop, four charges, rebate, cash movement, peak, effect and goal. TIME means one of these fields changes, even if the final decision stays fixed. Otherwise UNREACHED means the added boundary cannot be confirmed, KEEP changes which prefix remains and LAYOUT covers the rest. LAYOUT may still alter a reward, ID height or the failed prefix at a lower cash level. For each of the 27 assignments compare the entire acceptance sets. `left_only` and `right_only` count assignments for which some x works only on the indicated side. The sets are nested suffixes or empty. The sample uses the lowest distinguishing x, breaking ties by cash ID. Both base links use 57-57-57.
- [Matching endpoints](twins-10.tsv) compares all unordered pairs of completed schedules **within a profile** at 100 HAC. Keep opposite goals with equal physical business projection, P cash change, gas bill and number of blocks. Three retained identities give equal ordinary fees. HFL drops X, EDT drops O and S, RXP drops the facts after ~ and SGX drops the agreement fields after r. Preserve key types, presence and physical rent records. The left schedule has MET. `same_floor` compares minimum opening at 57-57-57. `same_all` counts matching minima over the 27 assignments. This projection excludes IDs, block contents, exact transaction order, event streams, other header fields and any facts outside the model. It cannot establish equality of full state databases.

## Evidence boundary

The new tables are English predictions under [the source profile](BASELINE.md). No deployment, replay, execution result or live history establishes these values. Use `protocol/protocol/src/exec/{standard,gas}.rs` for the surrounding operation order and [GAS](../topics/GAS.md) for units and billing. The topic guides name their local declarations. The cross-checks establish internal consistency of the equations and projections under those premises. They cannot ratify the business agreements or substitute for future independent execution evidence.
