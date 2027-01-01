# BUD · Two upgrades compete for the next block's price

The [contrasts](BUD.tsv) and [complete histories](../hvm/budget.tsv) connect the chain's contract-storage allowance to old-code authorization, a consumer of newly published code, and settlement after a late refusal. No network output sets a price or a result. Treat packet lengths as model inputs until the exact wire images are bound.

## BUD-R01 · Three transactions

Start at h=900000 with the mainnet rate 1000 bytes per block and the previous budget full at C=1000000. P, F and miner M are distinct ordinary accounts with 100, 0 and 0 HAC. A and B are different deployed contracts. B starts with zero HAC, has library slot 0=A and no parents. A has an updatable local ordinary f returning U8(0), no parents and no libraries. Both status maps start empty. A.g, B.q and B.d are one-byte status keys. Each named assignment is a U8 SPUT. Use independent versions for each program, full validation, fresh type 3 transactions, gas_max=99, ordinary fee 10000 zhu, valid commitments and authorized signers. Each cut starts a new block with a fresh 8 HAC reward to M. Heights are consecutive. No other activity.

- D is the first kind 41 update of A. Replace f by a local function returning U8(1), using n=1999, 2000 or 2001 encoded edit bytes. Include neutral valid padding in its ordinary body before return. Pay the exact minimum at period 10. Old Change reads its own old f and writes A.g=0. Approval publishes revision 1.
- U is the next kind 41 update of A. Replace f by a local function returning U8(2), using 128 encoded edit bytes. Old Change again reads its own f and writes A.g=1 before deciding. Approval publishes revision 2. The new f has the same selector and ABI. Neither update is put inside AST. Assume the edit sizes exclude surrounding transaction bytes.
- T is S11[P→B 3 HAC, P→F 11 zhu], with both payments kind 1. B.Payable reads A.f by Use View, requires its tentative balance to be 3, writes B.q to the returned byte and registers its own Deferred once. Deferred copies B.q to B.d. A.f only returns data. It never writes B or A. No charge is carried from a previous transaction's VM cache.

Each update's Change decision is made under its pre-update revision. For a program which refuses U alone, distinguish the two approvals by old f=0 versus 1. The prompt for a matching future fixture must specify how the old result is obtained, with a valid self call and a fixed control path. Pre-validate both edits and check size, balance, type, action placement and activation independently. Missing exact packet bytes keep this family at MODEL.

## BUD-R02 · Independent pricing calculation

Let b be the opening allowance in bytes. Lock all prices in the block before executing any of its transactions. Under the stated purity floor the following formulas hold.

    opening deficit = 1000000 − b
    periods = 10 × max(1, ceil(deficit / 1000))
    discounted byte cap = min(16384, b)
    cost in u238 = 50000 × encoded edit bytes × periods
    next b = min(1000000, b − discounted bytes in this block + 1000)

Only a paid and accepted block publishes next b. After a rejection keep the parent's literal budget record, including its original version and capacity. No refill is earned by a discarded block. Every confirmed block, including a block with only T, refills once. A full-price edit still contributes its complete size to update statistics. It uses no discounted bytes.

| U offer | u238 | Pass at period 10 | Pass at period 20 | Discounted bytes on success |
|---|---:|---|---|---:|
| LOW | 64000000 | yes | no | 128 |
| HIGH | 128000000 | yes | yes | 128 |
| NEAR | 63999999900 | yes | yes | 128 |
| FULL | 64000000000 | yes | yes | 0 |

NEAR is one zhu below FULL. Overpayment burns the entire offer. In this family all discounted sizes fit the cap. With D and U in the same block, U receives the original quote. With a cut immediately after D the opening deficits are 999, 1000 or 1001. Only the last triggers period 20. A confirmed intervening T-only block reduces 1001 to 1, making LOW affordable again. The 128 bytes of U are priced together.

## BUD-R03 · First failure and block boundary

D precedes both other roles. DUT observes quote 2 at T if reached. DTU observes quote 1 at T even if U later publishes revision 2. For positions (1,2,3) a 1 in the first or second cut bit means a confirmation after that position. A 0 keeps the next transaction in the same block. The focal verdict concerns the last attempted block. Preserve at most the prefix through the last cut strictly before the failed operation.

| Mode | Sole program variation | Distinguishing observation |
|---|---|---|
| ok | All hooks return Nil | B.q=B.d=quote when T survives |
| change | Old Change returns Bool(true) only when authorizing U | A fee failure can prevent Change from running. Otherwise the local A.g=1 is lost |
| sync | Payable returns Bool(true) after registration | F receives 11 zhu if T survives. B.q and the callback are rolled back. Deferred never runs |
| late | Deferred returns Bool(true) after writing B.d | No alternative remains. Reject T's block and undo its registration, payment and both writes |

An insufficient offer stops U before its Change. A rejection in an earlier transaction can mask this failure. Keep `U_periods` blank as a dash if U was never attempted. `seen_at_T` is the local result even when lost. `budget_walk` gives the opening and closing balances for each confirmed block. The surviving b also determines the next legal quote. Use the last confirmed height for probing. In particular, when T fails in a later block, that block's rent refill is lost even if it included no upgrade.

## BUD-R04 · Accounting and independent checks

For k surviving blocks and a surviving prefix of j transactions credit M with 8k HAC and 10000j zhu. P pays those fees, 500 zhu per charged gas, all surviving edit offers, and the one surviving payment to B or F. No gas burn is also an edit payment. For D use n×500000 u238. Count exactly the surviving updates and cumulative edit bytes. Track raw discounted usage separately from paid bytes and from capacity restored by refill. IDs occur at h plus preceding cuts. Failed blocks leave no ID, reward, fee, new version, budget snapshot or callback write.

Local entry subtotals count 80 per attempted Change, Payable or Deferred. Attempt gas is 40 per tried selection child. Each attempted status write adds 64 dynamic storage. The case cost field called storage and the original matrix column `local_s` count SPUT only. Deferred copies q by SGET. Each entered Deferred therefore adds another 8 storage units, including on a later refusal. The added `local_sget_s` and `local_status_s` columns show this component and the sum. In a FULL row, `U_periods` gives the opening reference rate, even if full payment bypasses a runtime discount lookup. See the [cost review](../review/COST-REACH.md). Keep wrapper, bytecode, frame, cold load, invocation and resource terms separately under BASE. Probe A.f, A.g, B.q, B.d and the permitted minimum for another 128-byte update. Bind the new probe to the surviving revision. Inspect the physical budget and both temporary keys at this boundary.

## Design review

An earlier unrelated-looking edit can change another transaction's affordability by crossing a single byte boundary. A per-block price lock lets an author calculate the minimum given the parent, while available discounted capacity remains order-dependent. A bidder one zhu below full price may still consume all its discounted bytes. Publish the full-payment threshold together with the minimum and remaining allowance. Keep A.g separate from the active result of A.f. The former is evidence from the prior authority. The latter governs new consumers.

This refines [STORE-R06](STORE.md), [LNK-R04–05](LNK.md) and [SET](SET.md). Anchors include `hvm/src/{action/fees,action/update,contract_vm/discount,budget/lifecycle/settlement}.rs`, `mainnet/exec-params/src/lib.rs` and `protocol/protocol/src/params/mod.rs`. The history table has 3 lengths × 2 orders × 4 cuts × 4 offers × 4 modes. It excludes a height change to another price profile, unknown wire images and failed local storage services.

