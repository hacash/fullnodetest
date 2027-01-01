# PRV · Does an inherited receiver see the same quote as the script?

[100 primary cases](PRV.tsv) select from [384 ordered histories](../hvm/provider-switch.tsv). This model makes the library slot, script, U8 input and output conventions, and selectors stable. A library revision changes how it chooses the rate. A separate revision adds a rate to the receiver. Observe **who approves the edit**, who handles each payment and which state owner supplies a nested quote.

## Setup

Use H=900000, chain 0 and [CODE](CODE.md) under full validation. Type 3, gas_max=99 and ordinary fee 10000 zhu per transaction. Main P has 100 HAC and owns the two update nonces. The miner, ordinary fallback F, contracts L,R,Q,A and script S are separate accounts. Initially F and A have zero HAC, S has 9. Each deployment has confirmed with revision 0. Deploy L, R and Q before A. Use separately bound addresses, funding and signatures for each profile. All ordinary functions are external raw bytecode with zero declared inputs, a packed Nil on invocation and a U8 result. Use distinct selectors for distinct names. All contract images and edit packets are short, at most 2048 bytes apiece. Assume valid caps and schedules. All cases remain MODEL until concrete bindings have been established.

| Owner | Initial local declarations |
|---|---|
| L | No parents or libraries. rate returns 1. sample returns Self.View.rate(). Change accepts with Nil. |
| R | No parents, libraries or approval hooks. PayableHAC with tag 2. bridge returns 8. Optionally rate returns 2. |
| Q | No parents, libraries or approval hooks. PayableHAC with tag 3. bridge returns 9. Optionally rate returns 3. Only Q provides Deferred. |
| A | Parents R,Q or Q,R. Library slot 0=L. No local rate, Payable or Deferred. Local bridge returns Use.View 0.sample(). Both Append and Change use the approval program below. |

Every function used at a stored call site must be valid during its owner's admission. In particular each parent supplies a local bridge for its own This.View.bridge call. The local bridge of A wins during inherited execution. Values 8 and 9 must therefore never become A.v. Duplicate parental Payable selectors rely on **both parents having no libraries**. A's own slot does not count as a parent library. A later update cannot alter the parent list. See [CODE-R03](CODE.md) and [CALL-R01](CALL.md). Start A's status empty. Give R,Q,L separate prior U8 values 72,73,71 on key v via independent setup setters. No focal operation calls these setters. Check these sentinels after each confirmed block.

## Ordered transactions

Use each permutation of D,U,T, once per transaction. Cut bit 1 confirms the block after the corresponding position. Bit 0 keeps that boundary in the same block. Continue at the next height after each cut. All edits use kind 41 at full price 500000000 u238 per encoded edit byte with fee purity below the floor. No other actions share an edit transaction.

- **D** replaces only L.sample, changing its inner call from Self.View.rate to This.View.rate. The new body is admissible because L itself supplies rate. Old L.Change approves. L.rate still returns 1.
- **U** adds A.rate returning 4. The required old approval calls Self.View.bridge. If it receives x, it writes A.u=10+x on Append or 20+x on Change and returns Nil. It reads through A's pre-edit code, even after the merged candidate has passed static checks. The edit installs only after approval.
- **T** registers one short [CBK](CBK.md) script proof with table [L]. S11 tries a Main making a single inline kind 14 ACTION S→A 3 HAC, with direct P→F 1 zhu as fallback. The lock checks P, kind, payee, amount and witness, then calls Ext.View 0.sample(). It accepts only 1. The check passes both before and after D. Here Ext binds L, so Self and This both select L. A successful Main ends normally.

The inherited Payable checks the payer and amount, calls This.View.bridge at A, writes its tag t and returned quote v to A.t and A.v, then registers A.Deferred with Nil. The agreement accepts the introductory quote 1 or a quote equal to the tag. Both parents implement this policy with their respective tags. Choose one timing for the whole setup.

- **NOW** refuses a mismatch with Bool(true) at Payable after registration. Otherwise it returns Nil. **FINAL** always returns Nil at Payable.
- Q.Deferred reads A.t and A.v once each, writes A.d=10t+v and returns Nil except under FINAL with a mismatch, when it returns Bool(true). Each key and U8 value occupies one byte. No deferred action calls Ext. The provider of Deferred is Q in both parent orders. Its writes belong to A.

## Which value is visible?

Let r be the first rate in declared parent order, absent when neither supplies one. The alternatives are none, R only, Q only and both. Let t be 2 for R first, 3 for Q first. Distinguish r from t. Apply this table at each reached U and T independently.

| Earlier completed transactions | Approval quote at U | Receiver quote at T |
|---|---|---|
| D not yet executed | 1 | 1 even when U already installed A.rate |
| D executed, U not yet installed | r or a missing selector | r or a missing selector |
| Both D and U installed | U already over | 4 |

- **PRV-R01** With neither inherited rate, U adds to the old selector domain and needs Append. If D ran first, the old bridge already consults the absent A.rate. The new rate cannot authorize its own installation. A call miss is a fault, including at T before either receipt write. PRV-001/002 stop at U. PRV-003/004 stop at T. Only the latter coordinate of each pair keeps D.
- **PRV-R02** With both rates, U replaces the effective owner of the selector and needs Change. In DTU the first parent supplies both Payable and rate. With R first, the receipt is 22 and approval writes 22. Reversing the order gives 33 and 23. Two successful revisions do not identify which values were approved.
- **PRV-R03** One inherited rate also requires Change, even if Payable resolves to the other parent. Under DTU with R first and only R supplying the rate, T sees 2 and U still approves on 2. Under UTD, U and T both see 1. After either complete history a fresh bridge at A returns 4. A future observation cannot replace the stored evidence.
- **PRV-R04** In PRV-041 R supplies Payable but Q supplies 3. NOW discards both receipt writes, payment and registration. F receives one zhu. U still runs, approves on 3 and leaves u=23. Both contracts finish at revision 1.
- **PRV-R05** PRV-048/049/050 use FINAL for the same disagreement. The attempted receipt 23 belongs to the failing candidate. There is no fallback or subsequent approval. With no cut nothing survives. A cut after D keeps only D. A later planned cut cannot confirm T.

## Acceptance and independent totals

Reconstruct surviving state from complete blocks strictly before a stop, or the full history on acceptance. Keep each upgrade, fee, burn, edition record and statistic only for a retained transaction. The payment path column is local. Even a delivery may later disappear with a failed U. A retained delivery changes S,A from 9,0 to 6,3 HAC, with F zero. A retained fallback moves one zhu from P to F. The script has no status writes. A missing key is distinct from U8(0).

- Apply [BASE](../ACCEPTANCE.md). Add 8 HAC per retained block and 10000 zhu per retained transaction to the miner. P funds every retained fee, edit, fallback and gas burn at 500 zhu per net unit. Include cold loads and instruction charges for the actual calls. Compare code and context separately at L.sample.
- Each attempted D and U contributes an 80 compute approval base. Reached T contributes Main 48, lock 64 and Payable 80 even on a quote miss. Add 80 on entering Deferred. Charge 40 per AST edge. U writes for 64 storage after a successful quote. T writes for 128 after a quote, even when restored. Deferred adds two reads and a write for 80. Retained charges include abandoned attempts in retained transactions. The matrix subtotals exclude other work.
- Per set of rate providers there are 2 orders of parents × 2 timings × 6 permutations × 4 cuts. With no rate, D before U causes 48 misses. DTU gives 16 at T and DUT or TDU give 32 at U. The other 48 include 8 late refusals in UDT. With any inherited rate both DUT and UDT yield 4 at T, hence 16 late refusals per set. With exactly one rate, DTU and the other Payable provider add 4 late refusals per set. This gives 48 misses plus 64 late refusals. Of 384 histories, 272 accept, including 64 fallbacks. The 224 local deliveries include 16 followed by a U miss. Exclude those from completed histories regardless of whether T survived.

## Design review

The script's quote and the approval hook's quote answer different questions even when both call the same selector on the same library in the same block. Stable ABI and matching library revisions alone do not establish that a payment was valued under the intended instance. Specify whether the agreement binds a rate to the code owner, the instance or the previously paid receipt. Treat the ability of an old approval to evaluate a future change as a separate deployment requirement.

Review `hvm/src/contract/{admission,resolve,policy}.rs`, `hvm/src/action/update.rs`, [LNK](LNK.md) and [the script library comparisons](../hvm/LIBRARY.md).
