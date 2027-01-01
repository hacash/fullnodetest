# MIX · Exchange clearing and the next holder's rights

[60 cases](MIX.tsv) follow a trade from the first balance read through settlement, the next action and later transactions. Each row is an independent prediction. The stated results assume strict mainnet execution under the local rule set. See [ACCEPTANCE](../ACCEPTANCE.md) for evidence requirements. DERIVED results inherit the assumptions in their premises.

## Reading a sequence

- Default candidate height H=1000000, chain 0, validation clock 1900000000, block time 1899999998. Supply a valid parent and ordinary block context. Use timestamp 1899999000 for transaction 1, increasing by one for each new transaction. Copies preserve the stated fields. Hold unrelated activity fixed. For later blocks use valid times and fresh identities unless expressly copying.
- A, B, C, M and the block beneficiary are distinct ordinary version 0 signers outside reserved ranges. The beneficiary stays separate. Each starts with 100 HAC, zero satoshis and no other rights except those stated. Aliases replace accounts throughout, including in authorizations. An explicit balance overrides the default. O is the all-zero address.
- Z means zhu, S satoshis, D actual diamond count, P projected count, X and Y atoms of serials 1025 and 1026. One HAC is 100000000Z. Use canonical amounts, single-address main, ano_mark=0 and gas_max=0 for Type 2. Listed positive asset holdings exhaust registered supply by serial in the parent, issued earlier to the first listed holder with two decimals, ticket X or Y and name TokenX or TokenY. No earlier burns unless specified. J is one atom each of serials 1027–1045 in ascending order with separate prior registrations. Lists in parentheses give diamond order, for example B(da). Bind a,b,c,d,e,w in that order to the first six distinct normal names by number. Average price is 10 HAC. Inscriptions start empty at height 0 except in R08.
- Space-separated terms are ordered top-level actions in a single Type 3 transaction with main M. A[…] denotes one kind 22 bundle authorized by A. A×t[…] repeats that ordered list t times via kind 23. Read cells left to right as in [TEX](TEX.md). Minus pays escrow, plus draws from it, >@ pays main directly, <@ draws from main and >B pays inline B. A replacement in the table modifies only the named cell or field. Replace affected authorizations as necessary.
- F(B,Z5,D2,X4) is an ordinary BalanceFloor on B requiring all three minima, in HAC, diamond, asset order. T(A,B,X1) is an ordinary payment, using kind 17 from main, 18 to main or 19 otherwise. T(A,B,a) pays diamond a by kind 5 from main or kind 6 with both endpoints explicit. All ordinary addresses are inline. E(BC) is a top-level RequiredSigners declaration for B and C. Each maker authorization is valid. The exact Type 3 outer set includes main, ordinary required sources, both parties to an open and disjoint E declarations. A maker alone adds no outer signer. Do not infer further E declarations.
- A slash separates same-block transactions. Braces group a transaction with stated type and payer, for example 2B{…}. An arrow ↑k publishes everything to its left at H and judges the right side at H+k. Within each block, accepted ordinary transaction i writes identity Iᵢ at its own height. Use the pair of height and index to distinguish transactions in different blocks. Successful commits include every listed action and charge. Unmentioned keys stay unchanged. Rejection leaves the parent, including any published prefix, exactly intact. “None” excludes every candidate identity, receipt, charge and state change, even for earlier successful transactions in that block. Follow-ups use a funded fee sponsor where necessary.

## Costs and observations

The cost column expands BASE once. B(g) denotes a Type 3 transaction with g gross and net gas. Default gas_max=56 gives 6100 gas. Byte 44 gives 2708 and 43 gives 2531. The fee is 10000Z unless changed. Gas costs 500Z per unit throughout. Even the highest fee here, 166001Z, is below 500 times the billing size of its two-bundle transaction. Reserve 500 times the budget before actions, refund 500 times unused gas, then debit the fee. B(g) charges main 500g Z plus the fee. Credit the beneficiary the entire fee. A Type 2 transaction has zero gas. L pays 10000Z, credits 1000Z and burns 9000Z when it includes an ordinary asset payment or inscription. U pays and credits 10000Z otherwise. Additional protocol burns are explicit. Commit values exclude these costs unless described as final. The single scheduled block credit is 8 HAC. A rejection cost of 0 followed by work records attempted gas with no on-chain charge. Include previous confirmed charges only in the parent.

Sum fee paid, fee received, legacy burn, gas burn and separate protocol burns. Multiply Z by 100 for u238. Add gas, legacy and protocol burns once to exact protocol burn. With transfers and locks counted on both sides, the net HAC change equals 8 HAC plus new interest less these burns. Observe transaction markers, prepayment, attempted charges, refund and fee debit even where the table emphasizes other evidence. With capture enabled compare TEX cell and round indices, ordered deliveries, ordinary transfers, issuance, inscription, channel, fee and burn events. Conditions contribute no movement events. Rejected work needs independent path evidence.

For bundle payload p count one list byte plus each cell. A one-byte quantity costs 2 bytes with its Z, S, D or P predicate or Z/S movement tag, 4 with an asset tag and two-byte serial, 4 for a D count request and 2+6n for a list of n names. A direct endpoint adds 1 byte for @ or 21 inline. Kind 22 with asset movement charges 9(120+p) after success. A bundle without such movement costs zero here unless repeated. An asset repeat charges 9(120+tp) before the first round. A failed charge takes no partial gas. Guards, diamond transfers, opening, closing and issuance have no surcharge. See [GAS-R03–07](GAS.md).

## MIX-R01 · Three-party clearing

**Ring** starts with A at 7Z, X4 and (ab), B at 0Z, Y3 and (d), C at 0Z. Define

- α = A[+Y3,−X4,−Z7,−D{ab},P=0,+S3,>@ S3], p=32.
- β = B[+X4,−Y3,+Z5,+D1,D=1,P=2,<@ S3,−S3], p=24.
- γ = C[+Z2,+D1,D=0,P=1]. F₀ = F(B,Z5,D2,X4).

For each fungible unit j keep Lⱼ = deposits minus withdrawals. Directed payments move only actual balances. Each debit needs current funds. Negative L is permitted until settlement. Booking a diamond defers transfer. Require zero Z, S and diamond count residuals as one class, then zero asset residuals by ascending serial, then deliver FIFO. Recheck all named rights before the first delivery. These details follow [TEX-R01–06](TEX.md). All six bundle permutations followed by F₀ have the following predictions.

| Order | First decisive fact | Final A, B, C before costs |
|---|---|---|
| α β γ | B gets the first name | 0Z Y3 (), 5Z X4 (da), 2Z (b) |
| α γ β or γ α β | C requests first | 0Z Y3 (), 5Z X4 (db), 2Z (a) |
| β α γ, β γ α or γ β α | β cannot take 3S from empty M | No change |

Call the first result R and the second R′. All final SAT balances are zero. The temporary 3S comes entirely from negative escrow. A floor after the segment observes actual delivery. Moving it between bundles splits the segment and invalidates the transaction before any execution.

## MIX-R02 · Main as an intermediate account

**Bridge** starts with A at 5Z and X3, B at 0Z and Y2, M at W=3050000Z, exactly the default gas reserve. Use u=A[+Y2,−X3,>@ Z5] and v=B[−Y2,+X3,<@ Z5], each p=12. The successful trade exchanges X3 for Y2 and transfers 5Z from A to B. If M is distinct, u v needs at least W from M and v u needs W+5Z. Resolve @ each time. A direct leg to oneself is forbidden. For an alias with main, u₀ and v₀ replace the corresponding direct cell with Z=5. Each then has p=11. For A=B, both authorizations address one account and the direct legs still involve distinct M.

## MIX-R03 · Supply during clearing and capacity after each cell

For issued serial s, qₛ equals the sum of balances **plus** irreversible atom burns **plus** Lₛ at each completed cell. Outside an open segment Lₛ=0, recovering [ASSET-R04–06](ASSET.md). Within a segment the account sum may exceed qₛ. Require registration even after the entire supply burns. Each write needs 0≤balance≤Q=2305843009213693951 and at most 20 live serials. A zero deletes a slot stably, a new serial appends and updating a nonzero quantity preserves its position.

**Swap** starts with A holding X1 and B holding Y1. Use r=A[+X1,X=2,−X2,+Y1] and s=B[+X1,−Y1]. Thus p=17 and 9. Both Q and Q−1 take eight Fold64 bytes. With J in addition, start A's list in the order X,J. No comparison with total supply replaces an account representation or capacity check.

## MIX-R04 · Issuance, sale and destruction

**Launch** starts with X unissued and B holding Y1 and (c). I is kind 16, issuer A, serial X, supply 6 atoms, two decimals, ticket X, name TokenX and protocol cost 8:248. Record metadata, increment created_asset and asset_issue_burn_238 by 1 and 80000000000 respectively, debit M 8 HAC and credit A X6. Use i=A[−X6,+Y1,+D1] and j=B[+X6,−Y1,−D{c}], with p=13 and 17. Sale is I i j F(A,D1,Y1). Its result S₀ includes I, A holding Y1 and (c), B holding X6 and no diamonds. Spending follows registration immediately. T(B,O,X6) destroys six atoms and increases blackhole_asset_burn_count by one. O holds none. Keep registered supply 6 even when outstanding quantity is zero. See [ASSET-R01–07](ASSET.md).

## MIX-R05 · Repeated purchases and meter order

**Lots** gives A Y3 and B X4 and (ab). Use l=A[+X2,−Y1,+D1,P≤2] with p=15, l×t for the same signed cells in kind 23, and k=B[−X4,+Y2,−D{ab}] with p=23. Each completed round consumes one Y, requests one name and adds two X. Actual ownership waits until k and both requests clear. Two rounds give A X4, Y1 and (ab), B Y2 and (). Call this result T₀. The first two rounds have projected counts 1 and 2. A third reaches 3 before the guard, so the later residual check is unreachable. Two separate kind 22 actions cost 2×1215 in place of 1350. Keep each receipt boundary in either representation.

## MIX-R06 · Identity, consent and the final debit

**Twice** uses u and v from R02 with A at 10Z and X6, B at 0Z and Y4, M at 100 HAC. Let D₀ be 3M{u v}. The second transaction D(f,t) copies it with stated fee f in Z and timestamp offset t seconds. Keep bundle bytes fixed and update outer signatures. A fee change alone preserves I₁, changes the fee-inclusive hash and cannot create a second existence marker. A time change creates a fresh identity. Check existing markers after outer signatures and before gas escrow. No separate transaction identity is consumed for the maker cells. See [TX-R01, R04 and R08](TX.md).

For a distinct M and the u v order let V be opening Z, b the gas budget and f the fee at the stated floor price. The main's liquidity test is V≥max(500b,1188000+f). At b=2708 and V=1354000 the exact refund is 166000Z. Both directed payments have already canceled before refund. No earlier balance check reserves the final fee.

## MIX-R07 · Receipt partition and ownership indices

**Batch** gives A (abcde), B (w) and X1. Use p=A[−D{b},−D{a},+X1] and q=B[−X1,+D2]. Gather adjacent payments by the same payer within each requested slice. For q the deliverable list is [b,a]. On the sender scan membership left to right, filling each hole from the last remaining slot and inspecting that slot again. For one batch the first match is a. For separate requests of one, the first match is b. Append in delivery order. A self-slice changes no slot. At each stage compare primary owner, count, exact list and deletion of any emptied list. Birth, number, status and inscription data are preserved. See [DIA-R07](DIA.md) and [TEX-R06](TEX.md).

## MIX-R08 · New owners and old inscription clocks

**Move** gives A (a), B X1, C (c). Diamond a carries one item z=(1,ASCII z), c ten items (1,ASCII 0) through (1,ASCII 9), last written at H−200 on each. Build c by pushing every 200 heights up to that point. Use e=A[−D{a},+X1] and f=B[−X1,+D1], p=13 and 9. N moves a[0] to c by kind 35. The minimum protocol fee is 0.2 HAC for target length 10. Its 18 bytes add 162 gas. Main M pays it. Check both current owners' outer authority. N before the segment needs A and C. N after it needs B and C.

**Trade** means 3M{E(BC) e f N}. Its result V₀ is A X1 and (), B (a) without X, C (c), with a empty and c holding eleven entries ending in z at index 10. Both last heights become H. Increment dia_insc_move by one, reduce dia_insc_live_diamond by one and preserve total entries. Add 2000000000 to diamond_insc_burn_238. P(a) is kind 32 appending (1,ASCII n) at zero cost to empty a. It requires main ownership and height at least H+200. Increase diamond_engraved, dia_insc_push and dia_insc_live_diamond by one and set the new height. See [INS-R01–06](INS.md).

## MIX-R09 · Closing one round and funding the next

**Renew** starts with channel K of sixteen 01 bytes open in version 1 at H−10000, ordered parties A and B, principal 2 and 1 HAC respectively, attribution 0. Both have 0Z liquid. B has X1. Cₖ closes K. Oₖ opens it with A contributing zero and B 3.003 HAC. Let a(n)=A[−Zn,+X1], b(n)=B[+Zn,−X1]. The argument n is a decimal number of Z. For d=200200000 use Roll = 3M{Cₖ a(d) b(d) F(B,Z300300000) Oₖ}. Both bill signers are required by Oₖ. Each bundle has p=10 because the Z quantities take four bytes.

At age 10000 release 200200000Z and 100100000Z, including 300000Z new interest. After the sale B can lock 300300000Z. A close keeps the two principal bills in the distribution, separately crediting any earned interest to liquid balances. Call the result K₂. A owns X1, B has no X and both have zero liquid. K₂ is open in version 2 at H with lock period 5000, no challenge or distribution. Relative to the parent, open stock is unchanged, locked principal rises 300000Z, open and close totals each rise one, closed volume rises 300000000Z and exact interest rises 300000Z. Convert all monetary counters at 100 u238 per Z.

**Return** = 3M{E(AB) Cₖ B[−Z300300000,+X1] A[+Z300300000,−X1]}. For K₂ aged 0 through 9999 it releases principal only. At age 10000 add 300300Z of interest to B. Each successful second close decrements open stock, subtracts 300300000Z from locked funds, increments close count and adds 300300000Z to volume. Record K in status 2 with version 2, original version-2 bills and principal distribution, opening H and actual closing height. No transaction inherits another's signatures. See [CHN-R01–06](CHN.md).

## Design review

- **Which supply can a guard see?** In MIX-015 A reads X2 when only one atom is registered. The signed escrow balance is −1. The completed trade still leaves exactly one atom. MIX-020–021 distinguish a temporary claim after total destruction from an attempt to retain it. Specify the supply equation at cell and settlement boundaries separately. An invariant applied only to positive account positions during clearing would change admission.
- **What changes when a buyer combines receipts?** MIX-042–043 agree on owners, quantities and buyer order but differ on the seller's first two list entries and gas. Preserve receipt boundaries as inputs to ordered removal. An index reconstructed by grouping all transfers between the same endpoints can disagree with the ledger.
- **Which consent survives a sale?** MIX-046–048 distinguish the old owner, the maker and the new owner signing a sponsored move. Show the owner at the operation's actual position. MIX-056–057 apply the same principle to later use of a channel. The fee sponsor, maker and bill signer can all be different people.
- Admission of temporary claims above supply, storage order, failure precedence and meter timing rely on current declarations where no independent rule is available. ASSUMED rows identify these choices directly. No new OPEN choice is required for these encodings. No disputed inscription fee width is used. Individual observations cannot promote assumptions to independent specifications.

## Local source anchors

- Account roles and timing use `docs/TRANSACTION-IDENTITY.md`, `docs/CORE-TYPES-SPEC.md` §§4.4, 8.4 and 8.6, `protocol/base/src/types/transaction/{signing,billing}.rs`, `protocol/protocol/src/exec/{standard,actions,gas}.rs` and `protocol/protocol/src/params/mod.rs` for the gas table.
- Under `protocol/protocol/src/actions/tex/` see the cell declarations, `codec.rs`, `exec/mod.rs`, `exec/apply/` and `exec/settlement.rs` for quantities, eligibility, repeat charges and FIFO grouping. Also see `protocol/base/src/execution/tex_ledger/mod.rs`, `protocol/base/src/corestate/{balances,diamonds}.rs`, `protocol/field/src/types/{asset,balance,diamond_sto}.rs` and `base/field/src/types/fold64.rs`.
- Under `protocol/protocol/src/` see `actions/guard/{balance,execute}.rs`, `actions/transfer/{asset,diamond}.rs`, `mainnet/asset/execute.rs`, `mainnet/inscription/{records,execute/transfer,execute/push}.rs`, `mainnet/channel/{execute,interest,channelview}.rs` and `mainnet/state/mod.rs`. Mainnet constants come from `mainnet/params/src/lib.rs`. These are rule references without execution observations.
