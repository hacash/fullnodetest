# Ledger review by action and publication boundary

The [action map](ledger-map.tsv) indexes every one of the 61 decimal kinds in the [declaration catalog](../catalog/actions.tsv). All 61 have at least one accepting primary prediction here. **40 DIRECT rows** have a linked rejection at the action, its input or its permission check. Publication can fail for a different reason even when the action works. For example, in PAY-027 the collection of four satoshis succeeds. A later payment fails after that collection has reduced the available balance.

These are paper predictions. No node, test or historical replay supplied an outcome. The map does not certify a fixture, a normative interpretation or completeness of all input combinations. Follow each case ID to the matching file in [the topic index](../README.md), using the ID's prefix even when it differs from the catalog's topic. Read the case's guide for exact inputs, role bindings, cost assumptions and reach. [ACCEPTANCE](../ACCEPTANCE.md) governs publication. Additional siblings and calculations in this review are ASSUMED MODEL constructions pending independent binding.

## How to read the map

Each PAIRL ID identifies one action kind. The positive and contrast cases are independent unless explicitly linked. Do not carry an opening balance, symbol or height from one topic into another. A contrast can change several inputs. The bound column gives a discriminating threshold, further control or conditional result. Use limitation to identify missing evidence and unresolved rules. A dash means no separate contrasting primary was chosen.

| Relation | Action kinds | What the contrast establishes |
|---|---:|---|
| DIRECT | 40 | Rejection concerns this action, its own inputs, required authority or permission. This includes a failing entry returned through a container. |
| EARLIER | 6 | Preparation, placement, size, another signer's absence or reserve failure prevents entry. |
| LATER | 10 | A subsequent condition, settlement, consumer or omitted declaration prevents the combined history from publishing. |
| QUERY | 5 | [OBS](../topics/OBS.md) compares a passing title transfer with two failed lookups and three refusals based on successful reads. |

Every row links to both an accepting and a rejecting history. These are combined outcomes. A rejected history can still contain a successful invocation, or stop before reaching the named action.

The map preserves min_tx, scope and the top, ast and host flags. A 1 means that origin is admitted by the declaration, subject to other checks. Actual AST containment requires type 3 even for older leaf actions. A host mutation needs the allowed ACTION site. CALL_ONLY queries require an allowed execution frame, with ACTVIEW for family 06 and ACTENV for 07. A bare transaction-tree query cannot demonstrate the corresponding runtime behavior. An allowed origin alone gives no authority to move a balance. For example, the second source in DIA-026 must already sign before receiving the names it will spend. Type 3 requires all intrinsic signers, including skipped debits, and only disjoint additions through RequiredSigners.

Take all positive state changes with [BASE](../ACCEPTANCE.md) once, including actual fees, IDs, gas and statistics. An explicit closing balance already includes the components identified by its source case. In a rejected block retain the parent, with zero new economic effects, IDs, writes, events or charges from that block. Keep an earlier confirmed block. For an individual reverted child keep spent work when the enclosing transaction publishes. When varying the body of a sibling, rebind addresses, signatures, authorizations, times, IDs, proofs and block commitments. Supply ample unrelated liquidity and capacity. A read used as data is consumed before a successful Nil return unless an entry-status test is specified.

## Four additional query discriminators

| Kind | Independent discriminator |
|---|---|
| 1553 HacdInscNum | In ENV-026 count on q gives U8(0). On a fresh sibling append a count on valid unminted u. Expect a missing-primary host error and restoration of p to A. The earlier transfer is essential evidence. |
| 1554 HacdInscGet | In that fixture index 1 gives 6263. At index 2 a length-two list has no entry. Reject, restoring p, its owner list position and both account counts. |
| 1795 BlockAuthorAddr | Rebind ENV-032 with another ordinary author D and keep M as main. All author reads give D, all main reads M. Pay D the reward and aggregate miner fee. Missing author is a local environment limitation outside the ordinary block model. |
| 1797 TxBlobNum | In ENV-005 observe counts only. Hide the second blob under a second successful one-child selection. The blob count becomes one, message count stays two and both selections cost 80 in total. A later request at blob index 1 would now fault. |

These limits follow the reader contracts in `hvm/src/envfunc/{diamonds,environment,siblings}.rs` and the top-level projection in `kit/engine/src/context/ledger.rs`. The cases do not assume that optional event collection proves a lookup or its failure.

## Independent combined ledgers

For the following bounded siblings use strict chain 0, h=900000, valid context and fresh IDs unless a different height is given. Use ordinary distinct accounts and miner M initially zero. Every transaction here is type 2 with zero gas and marks. Supply the required signatures over the proper fee version or ID. Amounts are HAC unless labeled. One zhu equals 100 u238. Record each fee payment, miner entitlement and fee burn individually, then post the aggregate miner credit at block end. For exact reconciliation use

    change in liquid plus locked HAC
        = reward + exact interest
          − exact protocol burn − exact black-hole HAC − miner precision loss

Count a categorized burn already present in protocol burn only once. For example, in a bid transaction the 90 percent burn may appear both in a transaction total and in the diamond bid aggregate. A movement between liquid balances and a channel changes the location of a right. It contributes zero to aggregate issuance.

### Close, relock and issue to another principal

Start from the bills and empty liquid A and B of [CHN-019](../topics/CHN.tsv), rebinding the original opening to 890000. K is version 1, ordered A,B with 2 and 3 locked and attribution zero. P has 100, serial 1101 is free and A and D have free asset slots. P sponsors three transactions.

1. Close with current P,A,B signatures, fee 0.01. One full period releases 2.002 and 3.003.
2. Open the same K with ordered A,B and bills 2.002 and 3.003, same signer roles, fee 0.01. Both liquid proceeds are exhausted.
3. Issue 100 atoms of serial 1101 to A at decimals 2 with ticket TK, name Token and price 8. P and A sign. In that transaction send 40 from A to D by kind 19, require floors 60 and 40 and pay fee 1. The fee gives 0.1 to M and burns 0.9. See [ASSET-023](../topics/ASSET.tsv).

K ends open at version 2 with a new opening height, original round closed by agreement and the new bills locked. A and B have zero liquid HAC. A holds 60 atoms and D 40. P=90.98 and M=8.12. Liquid HAC changes by −0.9 and locked by +0.005. Their sum −0.895 equals 8 + 0.005 − 8.9. The open stock count is unchanged, deposit stock rises by 50000000 u238, opens and closes each increase by one, closed volume rises by 50000000000 and interest by 50000000. Asset creation rises by one, issue burn by 80000000000. The fee pay, got and burn counters rise by 10200000000, 1200000000 and 9000000000 u238.

Increase only D's floor to 41. Failure after the transfer restores K version 1 and the 5 locked, P=100, M=0, absent serial and all old totals. With a cut after transaction two and a rejected third at 900001, P=99.98, M=8.02 and version 2 remain. No second reward publishes. At age 9999 the same opening amounts cannot be relocked with zero prior liquidity. The close returns only 2 and 3. For separate evidence about encoding precision, CHN-024 preserves equal principal values with unequal interest grids. CHN-027 gives a positive exact issue even with a zero interest counter increment.

### Mint, hand over and stamp

Use [DIA-010](../topics/DIA.tsv) with supplied valid proof and previous birth records. Set P,A,B to 100 HAC each, A(ab), B(c). The first non-coinbase transaction mints z as number 107001 to A with bid 8. A next transfers z alone to B for fee 1. Then B signs a kind 32 push of type 1 ASCII ok to z for protocol fee zero and ordinary fee 1. The new diamond has initial inscription height 0 and length zero. At 900000 the clock and free tier both admit this append.

- P=92, A=99, B=99 and M=9.9. Fees paid total 10, miner share 1.9, fee burn 8.1. Aggregate liquid changes by −0.1. The 7.2 bid burn and 0.9 inscription transaction fee burn account for all 8.1. The inscription protocol burn is zero.
- The bid accumulator is 693007.2 and the stored average is floor(693007.2/77001)+1=9. The name index, latest and smelt refer to z with original recipient A. B owns z with one item stamped 900000. A(ab) and B(cz) have counts 2 and 2. Minted count, engraved count, push count and live inscribed names each rise by one.
- Change only the third payer to A and supply both valid signatures. The actual owner is B. A cannot push. The entire block loses the mint, transfer, inscription and related statistics. With a cut after transfer a rejected A push at 900001 preserves B(cz), z's empty list, birth A and a miner closing balance of 9.8 from the first block.

At age 200 on the successful history an edit of index 0 costs at least 9 hundredths and dropping it costs 18. The last drop sets a new clock. Cleaning at cost 900 hundredths instead resets that clock and permits an immediate free push. Compare [INS-007, INS-010 and INS-011](../topics/INS.tsv). The large-fee width question in INS-032 stays OPEN. At mantissa 65537 and unit 246, a four-byte total cap rejects the five-byte encoding. A four-byte mantissa cap admits its three-byte magnitude and charges 655.37 assuming all other checks pass.

### Two currencies and a disappearing burn

Use a conditional positive SAT parent based on [PAY-026](../topics/PAY.tsv). Sponsor P has 2 HAC and no SAT, A has 6 HAC and 9 SAT, B has 0 HAC and 1 SAT. Z is the all-zero address. P,A,B sign one transaction with fee 1. Collect 4 SAT from A to P by 11, send 3 to B by 10, direct 5 from A to B by 12, direct 7 from B to Z by 12, require B's SAT floor of 2, then direct 6 HAC from A to B by 14.

| Point | P SAT | A SAT | B SAT | SAT burned |
|---|---:|---:|---:|---:|
| Opening | 0 | 9 | 1 | 0 |
| Collection | 4 | 5 | 1 | 0 |
| Send | 1 | 5 | 4 | 0 |
| Directed receipt | 1 | 0 | 9 | 0 |
| After Z | 1 | 0 | 2 | 7 |

Expect P=1, A=0, B=6 and M=9 HAC. Z has no spendable SAT, blackhole_sat_burn increases by 7 and the four-account SAT sum plus burn remains 10. With receipts enabled distinguish the movement to Z and the burn. Increasing only that movement to 8 leaves B at 1. The valid floor misses, restoring all SAT positions and the old burn total. No HAC payment or fee survives. This does not establish a positive SAT origin. [TEX-008](../topics/TEX.tsv) uses a temporary signed escrow liability and finishes at zero. [CHN-031](../topics/CHN.tsv) requires supplied SAT bills and counters.

For HAC, two separate burns of 6×10⁻¹¹ and a single burn of 12×10⁻¹¹ have the same exact loss. The reported black-hole HAC counter rises by zero in the former and one u238 in the latter. Each credit is truncated separately. See PAY-042/043. For issued assets the black-hole counter records receiving actions. ASSET-028 destroys 100 atoms in two movements, keeps the registry and increases the counter by two.

## Height and fee cross-checks

| Boundary | Independent observations |
|---|---|
| 199999, 200000, 200001 | [BLK-021–024](../topics/BLK.tsv) use A1 and fee 0.4294967297. At 199999 self-payment 2 passes, at 200000 it fails. Self-payment 1 passes there but the same seven-byte fee fails preparation at 200001. |
| 600000 and 600005 | [DIA-007/008](../topics/DIA.tsv) hold the prior payment and number 107000. At 600000 the mint can follow that payment. At the next fifth height the first-position rule loses both transactions. |
| 765431 and 765432 | First serial 1025 opens only at the second height. Hold the price field at 8 to isolate availability. |
| 800000 through 802499 | [BLK-025–027](../topics/BLK.tsv) and [TEX-037/038](../topics/TEX.tsv) separate the kind 23 pause from executable kind 22. At 802500 repeating the six-byte condition list twice charges 6 gas, or 0.00003 HAC at the floor. |
| 1599999 and 1600000 | [ERA-035–043](../topics/ERA.tsv) combine a 1+1 channel opened at 1590000, miner-payer A with zero liquid, current A,B approval, issue and a 40-atom payment. On serial 1101 use issue price 8 then 5 respectively. A fee of 1.001 fails at the earlier height after release of 1. It succeeds at the later height with 1.001 released. A receives 0.1001 last and B retains 1.001. |

Keep unrelated thresholds isolated. At 1599999 the maximum eligible serial is 835592. Holding price 8 and fee 1, moving only to 835593 prevents issuance. Holding 1101 and fee 1, moving only to price 5 fails price admission. At 1600000 a separately sponsored close in a later transaction cannot rescue the fee on an earlier issue after A spends the reward. [ERA-044–054](../topics/ERA.tsv) also distinguish a matured inscription clock from the price implied by the original smelt and the later fee balance.

Miner precision has its own timing. In [BLK-034/035](../topics/BLK.tsv) take q=10⁻²⁴ HAC. A reward added to 7q of dust loses 7q at the reward stage and a later 3q fee loses 3q separately. From zero, aggregating 3q and 7q before one fee credit preserves all 10q. Keep this precision loss separate from protocol burn, true black-hole burns and truncated statistics. An unrelated signer cannot spend pending miner fees, and even the author cannot spend those entitlements until posting.

## Evidence boundary

Require the pre-action owners, approvals, exact Amount representations, stock and flow totals, intermediate positions, chosen branches, charges and confirmed successor reads. For diamond transfers compare counts, ordered lists and primary owners by name. For minting obtain proof validity and gene inputs independently. A local read failure such as DIA-032 is an ABORT observation, outside a consensus rejection comparison. Historical constructions and supplied positive SAT positions retain their respective reach restrictions.

See [prior ledger challenge](LEDGER-CHALLENGE.md), [accounting](ACCOUNTING.md), [TX](../topics/TX.md), [AST](../topics/AST.md), [CODE](../topics/CODE.md), [CALL](../topics/CALL.md), [HOOK](../topics/HOOK.md), [ENV](../topics/ENV.md) and [RID](../topics/RID.md) for companion cases. The catalog supplies each declaration path. Check the stage and counter assumptions against `mainnet/{params,exec-params}/src/lib.rs`, `protocol/base/src/corestate/{balances,diamonds,totals,reconciliation}.rs`, `protocol/protocol/src/{exec/standard,exec/accounting,mainnet/state/mod}.rs`, the corresponding channel, inscription and asset execution declarations, and `kit/engine/src/engine/block.rs`. No table row resolves a policy choice left open by the source topic.
