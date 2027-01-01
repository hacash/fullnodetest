# ERA · A signed transaction at a different height

The [54 cases](ERA.tsv) compare what a signature authorizes with what the candidate block can deliver. Moving the same bytes forward can change the payee, expose an instruction, exhaust a budget, close a price window or release a locked balance. Each prediction starts from the specified parent. No executions or historical occurrences are asserted.

## Holding the transaction fixed

Use strict mainnet validation on chain 0. Each candidate starts with a valid reward to miner M. Unless varied, A is the single main address, all recipients and sources are inline, A has 20 HAC, B has 2 and C, D and M have zero. All are distinct ordinary signing accounts. Only R05 and R06 identify M with A. All have enough balance capacity. Other supplies, fees, locks and indices agree with a valid history. Prior ordinary transfers can establish the liquid balances. Use compatible times, headers, ancestors and proofs. Assume all unrelated checks pass.

- Start independent comparisons at a common earlier parent. To reach h−1 fill intervening heights with valid blocks paying unrelated miners. Leave the focal identities and business keys untouched unless a prefix is specified. Siblings at the same height fork from the same parent unless another history is named. A prefix already committed on one branch stays committed there. A retry after rejection starts from the original parent. A later probe uses an independent candidate with sufficient ancillary funds and fresh signatures when needed.
- Fix one admissible transaction timestamp per comparison, earlier than all candidate clocks. Reuse ordinary transaction bytes across heights for the same expression. Coinbases and block commitments reflect each candidate. A prime on a transaction advances its timestamp by one second, still admissible. Commas order actions and // separates transactions in one block. T1 and T2 have zero tails, T3 uses the stated gas byte m and zero mark. Keep outer signatures complete, except for deliberate omissions or retained old signatures. Never use the historical duplicate exception.
- I denotes the transaction ID, V the fee-inclusive version, X[I] the stored height. Changing only the ordinary fee changes V and preserves I. Changing the type, timestamp, encoded action, embedded TEX signature or raw T3 budget changes both. Outer signature changes alone preserve both. T1 signs I throughout. In T2 and T3 A signs V and other outer signers sign I. Assume distinct digests for distinct preimages and that signatures validate only against their specified messages.
- Apply the activation and topology checks before preparation. In preparation check fee width and type retirement before signatures and check signatures before X. Stage X and fee totals, then reserve gas if applicable. Dispatch in order, finalize, refund unused gas, deduct the ordinary fee and credit the miner's fees after the block's transactions. Some checks read state only at the action in question.

## Ledger and evidence

All money is HAC except Z = 0.00000001 HAC and u = 0.0000000001 HAC. BASE means publish the candidate, X[I]=h for each ordinary transaction, all stated changes, one reward and the following settlement. A displayed closing balance already includes its portion of BASE. A delta described as a payment is additional to BASE. Use the schedule below over the specified intervals.

| Heights here | Reward r |
|---|---:|
| 33033, 33034, 199999 | 1 |
| 200000, 200001 | 2 |
| 799999 through 802500 and 1599999 | 8 |
| 1600000 through 1600200 | 5 |

For each ordinary fee f the transaction main pays f and M receives g. In R01–04 g=f. In R05–06 g=f/10 for each transaction containing an asset transfer or inscription. A separate plain close has g=f. Put L=f−g. With T3 usage U the gas cost is c(U)=0.000005U. Without a meter c=0. Each accepted transaction changes two sets of totals.

- Add (⌊f/u⌋, ⌊g/u⌋, ⌊L/u⌋, 50000U) to BaseTotal pay, got, burn90 and gas respectively, using U=0 outside T3.
- Add L+c(U)+p to exact protocol_burn, where p is the explicit issue or inscription burn, otherwise zero. Add interest separately. No precision or black-hole loss. Over liquid plus locked HAC the net change is r + issued interest − sum of exact burns.

For T3 the ordinary fee defaults to F=0.0001. Both this and the wide fee below buy less per billing byte than the floor, since even 21 bytes would suffice to reach 0.000105 at the floor. Budget b for m=1,4,15 is 147,180,380 respectively. Reserve c(b) and refund c(b−U) on success. No rebates. On rejection record U locally for any attempted work. A failed indivisible charge leaves U at the prior paid step.

**Parent** in a rejection row means keep the prior tip, all earlier markers, balances, rights, records and counters. No candidate reward, identity, payment, fee, burn, interest, receipt or budget change survives, including a successful earlier transaction in the same block. The discard field identifies especially relevant evidence. Inspect paths and meters separately from committed records. Compare optional receipts only when enabled. Unlisted business keys stay unchanged.

## ERA-R01 · Conversion at type retirement

Define L1 and L2 as T1 and T2 respectively with the same timestamp, addresses, fee 0.01 and actions [kind 13 B→A 0.01, kind 14 B→C 1]. Here A=0, B=2.02. Both must sign. Each admitted transaction funds its own fee from B's first payment. For n accepted transactions A=0, B=2.02−1.01n, C=n, M gains r+0.01n. The two type bytes give independent IDs, so a fully authorized conversion can duplicate the economic delivery. A fee replacement within one type cannot. T1 is eligible through 33033. The transfer kinds permit either type.

## ERA-R02 · A self payment controls a third party's transfer

P means kind 1 A→C 1, Q means kind 14 B→C 2 and D3 means kind 1 A→D 3. Sij is ordered AstSelect with minimum i and maximum j. Every entered child costs 40. A Revert removes that attempt's effects. Continue until the success maximum or end of the list. Missing the minimum reverses the whole group. A Fault stops all selectors. Use

    W = 4294967297 at unit 234 = 0.00004294967297
    S(f,m) = T3 [ S11[ S22[ kind 14 B→B 3, Q ], D3 ] ]

W takes seven bytes, with five magnitude bytes. Its pay and got counters each rise by 429496 while the exact fee is 429496.7297u. Both A and B sign S. Before 200000 the self payment needs no balance, changes no balance and emits no transfer. Q then pays C. Starting at 200000 the self payment requires 3 and B has 2. This is a recoverable shortage. Q still runs, reaches B=0 and C=2, then disappears when S22 counts only one success. The next 40 units determine whether D3 can run. The width cap first applies at 200001. A fee edit leaves B's signing message unchanged. A budget edit requires both signatures again.

## ERA-R03 · Which code actually runs?

H(e) is HeightScope(1,e). Let a=799999 and z=802499. Use T3 fee F and m=15. Both A and B sign even when Q will be skipped.

    Route(v,e) = T3 [ S11[ S22[ H(e), P ], S22[ Q, Main(v) ], D3 ] ]

Main is kind 44 with zero marks and codeconf=0. It is legal inside a selector. Only an entered Main starts the VM here. In [800000,802500) the mainnet flags retain diamond ownership maintenance and omit bit 2. For the built-in executor the controlled instruction set is BUFSET, ITEMSET and ITEMCAT. These checks apply at dispatch. A valid skipped Main and an entered Main jumping over such an instruction have different costs. No synthetic action activation flag is assumed.

| v | Raw bytes in hex | Evaluation and return | Enabled compute, resource | During pause if entered |
|---|---|---|---|---|
| b | 25 24 24 52 ee | Overwrite byte 0 of U8(1) by U8(0), return Bytes(00) | 53, 1 | 52, 0 at BUFSET |
| s | 58 25 67 24 24 6c 65 ee | Append U8(1), replace slot 0 by U8(0), take first, return U8(0) | 69, 5 | 64, 1 at ITEMSET |
| c | 58 24 67 6d ee | Append U8(0), concatenate, return Bytes(00) | 60, 3 | 59, 1 at ITEMCAT |
| j | e1 05 25 24 24 52 ee 24 ee | Jump from the end of the immediate to offset 7, return U8(0) | 51, 0 | Same |
| t | 2a ee | Return Bool(true), causing Revert | 50, 0 | Same |

Charge 48 compute per entered Main including a failed body. Each local opcode here adds one compute except NEWLIST at five and APPEND, ITEMSET and TAKEFIRST at four. Each one-byte append to the empty list costs one resource. Replacing or taking from the one-element list costs one for editing and one for the byte. Concatenation costs one for reading and one for byte work. Overwriting the one-byte buffer costs one. A disabled instruction pays its base and stops before that instruction's dynamic work. No storage or IR charges occur.

For h≤e the first group selects P with U=120. For h>e the failed interval still allows a tentative P before reversal. The next group attempts Q and Main, reaching 240 units of selector charges. A successful zero result keeps Q. InstDisabled is a Fault and drops Q without trying D3. Bool(true) drops Q and tries D3 for another 40 units. Selection bitmaps use child zero in the low bit. Compare entered instructions, typed results, payment rights and gas independently.

## ERA-R04 · A repeat can be unavailable while its maker approval is current

Use T3 with m=1 and only A as outer signer. B independently signs the cell list [CondHeightAtMost(e), DirectedZhuPay(to=pointer 0, amount=1Z)]. T(v,n,e) runs Main(v) followed by this bundle, kind 22 when n=1 and kind 23 with two rounds when n=2. Pointer 0 resolves to A. Directed payments leave escrow empty. The list occupies 1+(1+5)+(1+1+1)=10 bytes. Kind 22 charges no surcharge. Kind 23 charges 10 before checking B's approval or running cells. The authorization covers B and the list. Changing e requires B's new approval as well as a new outer signature.

For n=2 intersect the complement of [800000,802500) with h≤e and the executed opcode permissions. The first interval check is transaction precheck, the second a cell predicate after Main. Thus e=z leaves no valid second opportunity after the pause. Kind 22 avoids the repeat check but still enters Main. Hidden(n,e) is T3 with just S11[P,TEX] using the same TEX action. Both TEX kinds are top-level only. A nested repeat lacks a legal execution site even outside the pause. It cannot demonstrate a runtime activation refusal in a skipped AST branch.

## ERA-R05 · A miner issues an asset and spends matured principal

Set H=1600000. A=M and both A and B start with zero liquid. At H−10000 a funded sponsor paid to open K (sixteen 01 bytes) for ordered parties A and B, each locking 1. K has status 0, version 1, arbitration lock 5000, attribution 0, no SAT, no challenge or distribution. The parent already includes the two locked HAC and the opening counters. Let d=1101 and k=835593. Both serials are absent and A and D have free asset slots.

    Issue(i,p,f) = T2 [ kind 16 issue i to A for p, kind 17 A→D 40 atoms, kind 3 close K ]

Issue 100 atoms with two decimals, ticket TK and name Token. Both A and B sign. Only A is inherently required here. Verify B at close against the stored bill. Use whole-HAC price encoding at unit 248. Eligibility requires 1025≤i≤1025+h−765432 and p=r. The upper bound is 835592 at H−1 and k at H. On price change p belongs to the action and changes B's message. Editing f alone preserves it.

- Credit r before issuance. After the burn A has zero liquid until close. A full 10000 blocks gives each side 0.001 interest on 1, otherwise zero in this interval. Let w=1+0.001×[h≥H]. A must have w≥f before receiving its own miner fee g=f/10. Final balances are A=w−f+g and B=w. No part of g is available for the initial fee debit.
- J(i,p,w) means store the metadata, A/D=60/40 atoms, created_asset +1 and asset_issue_burn_238 +p/u. K becomes agreement closed (2) at h. Keep version, opening height and original bills, store distribution 1/1. Increase exact interest by 2(w−1). The deltas for opening_channel, channel_deposit_238, channel_open_total, channel_close_total, channel_closed_hac_volume_238 and channel_interest_238 are (−1,−20000000000,0,+1,+20000000000,2(w−1)/u). Apply BASE with p once. Split(i,p,f) ends the first transaction after the transfer, followed by a separate sponsored T2 close with payer C holding 1 HAC, fee 0.01 and both parties' signatures.

## ERA-R06 · Two mint histories price one batch differently

Use H from R05 and a separate parent with A=M at zero liquid. A owns just diamonds x and y in that order, normal status, numbers 40000 and 40001. Supply valid earlier mint proofs, with y the latest, minted well before H−8100 on an eligible fifth height. The 10000 preceding burn-era mints each paid a fee of 11.11, burning 9.999. Their cumulative burn is 99990. Branch at y by changing only its bid fee and corresponding signature and block commitments. Hold the proof, name, predecessor and recipient fixed. Preserve each branch's birth and gene records.

| Parent | y bid | New cumulative bid burn | x average | y average |
|---|---:|---:|---:|---:|
| Lo | 22 | 100009.8 | 10 | 10 |
| Hi | 23 | 100010.7 | 10 | 11 |

The average through 40000 is fixed. For y use floor(cumulative burn/10001)+1, including the current 90% burn. The threshold is 100010 HAC. Neither a bid fee change nor the next reward tier recomputes x. Separate miners and bidders in the history can fund both versions and all earlier inscriptions. Treat the proof material as supplied, with no inference from a node.

Build x with 39 entries ending at H−201, y with 40 ending at H−200, unless the entire y history shifts one block earlier. Use one T2 kind 32 push per entry every 200 blocks per name, inscription type 1 and ASCII decimal indices starting at 0. Pay the applicable minimum. These lists contribute 79 to both diamond_engraved and dia_insc_push and 2 to dia_insc_live_diamond. Prior protocol charges total 29×0.20+30×0.20=11.80 on Lo and 29×0.20+30×0.22=12.40 on Hi. Use ordinary funding transfers to leave A at zero before the candidate. Any other holdings and business activity are disjoint.

    Push(q,f) = T2 [ kind 32 append (1,ASCII n) to [x,y] declaring q HAC ]

Only A signs. Both clocks must mature and each pre-write length fixes its price. For 10–39 charge 2 times its average in hundredths of HAC, for 40–99 charge 5 times. First eligibility is max(last x,last y)+200. The first quote is 0.70 on Lo and 0.75 on Hi. After one success the next quote is 1.00 or 1.05. Changing q changes I. A fee edit preserves I. Burn the full positive q. Use canonical amounts within both width interpretations in [INS-R09](INS.md).

N(q) appends one item to each ordered list, stamps both with h, preserves owners, holding order, birth records and prior entries, adds 1 to diamond_engraved, 2 to dia_insc_push, 0 to dia_insc_live_diamond and q/u to diamond_insc_burn_238. No bid burn changes. Apply BASE once with p=q. With opening a, require a+r≥q+f. A closes at a+r−q−0.9f. A previously settled miner fee remains spendable in later blocks.

## Design review

- A version conversion may leave two independently executable payment instructions. ERA-001–006 distinguish a pending replacement, a confirmed old payment and a second independent authorization. Review both IDs and the source's aggregate exposure before committing a conversion.
- A static readiness check that recursively rejects all three gated bytes would miss ERA-023 and ERA-025. Conversely a quote based only on the first selected payment misses B's signature in ERA-016. Display whole-tree signers, top-level eligibility and executed instruction restrictions separately. The current mainnet declarations supply no general historical switch for every use of T3 or Main.
- ERA-037–043 and ERA-044–054 require both the height and the signed values. A projected reward including eventual fee income overstates current liquidity. A global price computed from the latest diamond misprices x on Hi. Preserve the birth averages, previous write heights and pre-debit funds separately. Bind competing outcomes to their branch before comparing receipts.
- These are conditional derivations under the current declarations. In particular the direction of the fee width rule, ordering of refusals, in-frame cost of a disabled operation and exact posting stages need independent confirmation before normative use. HIST describes a constructed schedule interval. MAIN includes future reward tiers under the same profile.

## Local anchors

- R01–02 use [TX](TX.md), [AST](AST.md), [GAS](GAS.md), `docs/TRANSACTION-IDENTITY.md`, `docs/CORE-TYPES-SPEC.md` §§4.4, 7 and 8, `mainnet/{params,exec-params}/src/lib.rs`, `protocol/protocol/src/exec/{admission,standard,accounting,gas}.rs`, `protocol/protocol/src/actions/transfer/{hac,execute}.rs` and `protocol/base/src/{action_runtime,corestate/balances,types/transaction/signing}.rs`.
- R03 uses `hvm/README.md`, `hvm/wire/src/{contract/mod,rt/bytecode/mod,rt/gas,rt/error}.rs`, `hvm/src/{backend/driver,gas/schedule,machine/entry/scope,machine/entry/returns}.rs` and `hvm/exec/src/{prices,run,builtin/bytes,builtin/container/edit,builtin/control}.rs`. See also `protocol/base/src/upgrade.rs` for bit indices.
- R04 uses [TEX](TEX.md), `protocol/protocol/src/{actions/tex/mod,actions/tex/cell,actions/tex/exec/mod,validation/facts/repeat,validation/level/mod}.rs` and `protocol/field/src/types/mod.rs`.
- R05 uses [ASSET](ASSET.md), [CHN](CHN.md), [BLK](BLK.md), `protocol/protocol/src/mainnet/{asset/execute,channel/mod,channel/interest,channel/execute,state/mod}.rs` and `kit/engine/src/{context/ledger,engine/block}.rs`.
- R06 uses [DIA](DIA.md), [INS](INS.md), `fullnode/mainnet/src/execution/diamond_mint.rs` (calculate_diamond_average_bid_burn), `protocol/protocol/src/mainnet/{params,inscription/records,inscription/execute/push}.rs` and `protocol/base/src/corestate/reconciliation.rs`.
