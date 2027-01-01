# Ledger reach review of edition 03

The [case table](ledger-reach.tsv) audits all 64 [HLD](../topics/HLD.tsv) and 72 [FRC](../topics/FRC.tsv) predictions against the [reviewed source profile](BASELINE.md). The first HOLD or FRAC reference in each evidence field identifies the matching product row. Additional references supply contrasts. This is a paper derivation under strict mainnet rules. No fixture, deployment, transaction, node run or test result establishes a pass here.

**A missing key does not guarantee space for its value.** An unrelated status entry can change the first failure in 99 primary histories. Nine of those histories also give a cooldown height that is already behind the first available follow-up. With sufficient status space and the corrected probe, all 136 original block decisions stand.

| Original cases | SUPPORTED | CONDITIONAL | REVISE | OPEN | ACCEPT | REJECT |
|---|---:|---:|---:|---:|---:|---:|
| HLD | 5 | 50 | 9 | 0 | 27 | 37 |
| FRC | 32 | 40 | 0 | 0 | 47 | 25 |
| Total | 37 | 90 | 9 | 0 | 74 | 62 |

SUPPORTED means the prediction follows under the stated assumptions. CONDITIONAL needs the additional status space below. REVISE takes priority for an incorrect follow-up. These verdicts refer to edition 03, even where the current guides supply the additional premise. They leave the original ASSUMED basis and outstanding [policy decisions](DECISIONS.md) intact. MAIN requires an attainable prefix up to the intended refusal, including provisional work.

## Shared constraints on the witnesses

1. Use chain 0 with ordinary nonreserved signers, separate miner, valid times, fresh IDs and no conflicting actions. All heights here are above the opcode pause and the fee-width transition. Use single main P, inline endpoints, zero marks, valid small raw bodies, admitted local hook implementations and no ordinary subcalls. Fit each transaction within 16384 bytes. Supply fresh signatures after changing the body. P signs the fee-bearing hash, other signers the ID. A fee-only change requires P again and does not create a fresh ID.
2. In type 3 put a single top-level RequiredSigners (0414) alongside the business action. PA means declare A, PAB means declare A and B. Each declaration is disjoint from intrinsic P, with exactly the indicated total signature set in each transaction. J uses the same convention as T. The dynamic senders in Main and the current owner loaded by E are invisible to static traversal. A declared but absent B would fail admission. To reach a missing B check omit both B and its declaration. FRC T always uses PA. The type 2 close has different rules below.
3. T's second top-level action selects one success from Main then kind 1 P→F, 1 zhu (`f00101`). Both leaves are admissible. Run ACTION only in Main Edit at ordinary depth 0. Its byte body omits the kind, and successful ACTION consumes its argument without pushing a value. A transfer books both accounts before entering any hook. Each synchronous hook returns before the next one, so only one entry nests under Main. A contract can use ACTVIEW in these Edit entries. In HLD and FRC FINAL use `defer(Nil)` once from Payable, yielding explicit empty scope for that instance. Deferred selector 50 receives Nil with no declared arguments. It must reconstruct any query from known data. FRC NOW has no registration.
4. A synchronous Bool(true) after successful settlement is a Revert. S11 restores the child, including writes, registrations and any enabled events, and pays F on attempt two. A nonzero integer, a failed host read, an invalid status write or a failed checked conversion faults. None permits a second attempt. Main Nil closes selection after one success. Cleanup runs after actions, before refund and final fee. Its failure rejects even for Bool(true). Surviving selection bytes are 01 for Main or 02 for F when captured. Keep provisional traces distinct from published observations.

### Status capacity before every exit

Let U be the initial sum of other key lengths and scalar payload lengths **in the target contract's status map**. Bind the named keys absent and choose U=0 for a common witness. The 128-byte limit excludes serialization headers. Each SPUT costs a fixed 128 compute plus 32 storage per byte of key and new value. A zero U8 occupies one payload byte. Nil deletes. Check the largest tentative map even on rollback.

| Local writes | Largest U | Dynamic storage | Primary rows | Full product rows |
|---|---:|---:|---:|---:|
| HLD none | 128 | 0 | 5 | 10 |
| HLD i | 126 | 64 | 18 | 34 |
| HLD i,o | 124 | 128 | 22 | 34 |
| HLD i,o,z | 122 | 192 | 19 | 22 |
| FRC none | 128 | 0 | 32 | 84 |
| FRC k | 119 | 288 | 40 | 108 |

For a separating parent place an unrelated one-byte key with a Bytes payload of U−1 by a prior authorized write. Use U=127 to stop the first HLD write before registration, 125 to stop Permit after Payable and 123 to stop Deferred after both hooks. In HLD-032 this last choice still rejects but never reaches the planned true exit. In FRC-055 U=120 blocks the **exact** quote at SPUT after a good host read. In FRC-051 the same occupancy permits fallback because no write occurs. Preserve those other bytes on every branch. See [STORE](../topics/STORE.md), `hvm/src/state/status/{mod,operations}.rs` (ensure_save_bounds and status_commit), `hvm/wire/src/rt/cap.rs` and `hvm/src/backend/services/status.rs`.

### Affordability and settlement

Use ordinary fee 10000 zhu = 1@244, encoded `f40101`, within the active six-byte maximum. To isolate D10 even under the competing minimum, a six-byte encoding of the same value is `ec0405f5e100` (100000000@236). Preserve these bytes and sign accordingly. D02 concerns a different amount.

For each type 3 the two or more signatures alone give a canonical billing size above 20. Thus the floor 50000000000 u232 per byte dominates 10¹² u232 divided by size. Gas byte 99 reserves 111911 × 500 = 55955500 zhu. Two such reserves, two fees, the full 10000000-zhu inscription payment and one fallback total 121931001 zhu, well below P's 10¹⁰. FRC needs only one reserve and at most another 0.9 zhu of gift outside fees and fallback. Choose an ordinary miner balance such as zero with exact credits and ample room in totals.

Charge 40 per tried child, 48 for Main and 80 per entered reserved selector, including failed entries. Count body and base once even when nested. Add ACTION 48 and ACTVIEW 32 compute per reached instruction, body and successful read-result resource units at one per started 12 bytes separately, the cold activation, native, argument and other instruction work. Use flat Bytes. Require cumulative compute ≤18009, resource ≤6100 and storage ≤111911, and gross transaction usage ≤111911 including charges outside VM buckets. The partial costs below cannot prove arbitrary bodies fit. Bind short bodies with these bounds before using the business exit. A settlement fault can mask a Revert.

With no rebates here let G be net gas units of retained type 3 IDs, n the retained ordinary ID count, b the retained block count and f the retained F payment in zhu. Let e count retained E edits, d the retained gift in ticks and g the retained channel gain in ticks. Set inapplicable terms to zero. In **u238** the changes are

| Position | Change |
|---|---:|
| P | −1000000n − 50000G − 100f − 1000000000e − 10d |
| Miner | 80000000000b + 1000000n |
| F | 100f |
| Channel plus A, B and R liquid HAC in FRC | 10(g+d) |
| Sum over all HAC positions | 80000000000b + 10g − 50000G − 1000000000e |

Refund unused gas before the fee. Fee paid and received totals each gain 1000000n. There is no legacy fee split. Add gas and inscription burns once to their categories and reconciliation. A discarded block leaves zero additional chain charges even if its first transaction settled locally.

## HLD · Which actor and which height?

Use [HLD-R01–04](../topics/HLD.md) at H=1000000. Supply independently established normal records, numbers, matching indices and smelts for five distinct valid six-byte names. An early x within the first 40000 numbers can have average 10. Transfer names to A in order a,x,b and y to B. C can accept d earlier through a separate branch for d that returns Nil without writing or registering. A can append type 1 `ol` to previously empty x at 999801 or 999800 by a funded top-level push. That first inscription has zero minimum protocol cost. Keep its height unchanged until E. No new mint is required.

| Site | Body or arguments | Earliest useful observation |
|---|---|---|
| X, ACTION 06 | A ∥ C ∥ 01 ∥ x, 49 bytes | A's signature, status and ownership pass. After booking, lists ab/y/dx and counts 2/1/2. PayableHACD 67 takes Address(A), U32(1), Bytes(x), records i then registers 50. |
| Y, ACTION 06 | C ∥ B ∥ 01 ∥ x, 49 bytes | C is a contract. No private signature is checked on C. Lists ab/yx/d and counts 2/2/1 already hold when PermitHACD 57 takes Address(B), U32(1), Bytes(x) and writes o. |
| E, ACTION 22 hex or top level 34 decimal | x ∥ `00 f6010a 01 02 6f6b`, 14 bytes before kind | Check protocol amount, P, readable content, record and ordinary owner class, index 0 of 1, last+200≤height, current owner signature, price and payment in order. |
| Deferred 50 | No transfer arguments | Query x again. Ownership loss does not remove the registration. Write z using the content after Main and before J. |

For each observation use ACTVIEW 0614 with `01` plus x for the 21 owner bytes, 0611 with x for U8(1) and 0612 with x plus `00` for bare `6f6c` or `6f6b`. The TSV uses 0 and 1 for those two values, in i,o,z order. Retain typed U8 zeros separately from absent keys. All five names stay accounted for. Restoration recovers axb/y/d and counts 3/1/1. Mint records, status of x and inscription count stay unchanged.

The declared 10@246 has a one-byte magnitude and total size three, so both width readings allow it. Numeric comparison equates it with 1@247. Charge 9×16=144 for a successful edit, as VM resource in Main or transaction gas for top-level J. In J this is the sole gas surcharge, costing 72000 zhu. No ordinary transfer here incurs extra9. Record the edit counter, changed content, height and 10⁹ u238 burn only if published. HLD-021–023 and 031 retain spent gas from an edit they undo.

For example, take HLD-012 with flat requests. Query A and C lists at X, B and C at Y and C alone at 50, plus owner, count and content at all three sites. The 14 reads contribute 448 compute and 41 resource. Each owner read costs 1+2 resource, each count or content read 1+1 and each list read 3+1. Three ACTION instructions add 144 compute and 5+5+2+144 resource. With three writes, four entry bases and one attempt, this gives 1264 compute, 197 resource, 192 storage and 40 transaction-only gas before other work. Keep contract loading, registration and the remaining instructions separate.

### Partition of the [100 custody histories](../hvm/custody.tsv)

Each site has two ages × two B declarations × five exits. Separate the first stop from the selected branch. F counts only surviving fallback payments.

| Site | Cooldown | C owner | Missing B | Late | ACCEPT | F | Published edits |
|---|---:|---:|---:|---:|---:|---:|---:|
| BEFORE | 10 | 0 | 0 | 2 | 8 | 6 | 2 |
| HELD | 0 | 16 | 0 | 0 | 4 | 4 | 0 |
| AFTER | 6 | 0 | 3 | 1 | 10 | 9 | 1 |
| SAME | 8 | 0 | 1 | 4 | 7 | 6 | 7 |
| NEXT | 0 | 0 | 2 | 4 | 14 | 12 | 14 |
| Total | 24 | 16 | 6 | 11 | 43 | 37 | 24 |

BEFORE admits E locally ten times. HELD avoids C only on four receive refusals. AFTER skips E on eight early refusals and reaches E in twelve histories. Only three pass E, including one Main refusal and one late failure. SAME and NEXT each reach J sixteen times after excluding four late refusals. Twelve of those sixteen see A again. SAME loses eight to age and one more to missing B. NEXT loses only the two unsigned B edits. Hence 34 local successful edits (10+3+7+14), 24 surviving. Of 57 rejections, only HOLD-081 and 091 keep T.

**Follow-up correction.** A physical threshold `last_height+200` can precede the next candidate. For a probe extending the surviving tip use max(threshold, tip+1) with valid fresh consent by the surviving owner. In HLD-019, 021–023, 025, 029–031 and 056 the threshold is H and the tip is H. Probe at H+1 with B in 019 and A in the other eight. The same distinction applies to HOLD-012–014, 017–019, 032, 037, 052–053, 057–059 and 091. The matrix threshold remains useful. A new candidate at H is possible when the block at H failed and the surviving tip is H−1.

## FRC · What exactly was converted?

Use [FRC-R01–06](../topics/FRC.md) with the ordinary parties from [CHN](../topics/CHN.md), mapping its second signer to R. Choose K as sixteen 01 bytes, unused before the opening. Bind no SAT or diamonds for A. At h=1000000 let A have 1 HAC and R zero, with a separate funded payer for fees. Both sign the opening, even R. Store the exact left bill `f80101` or `f7010a` and canonical right zero `0000`, each within six bytes. The positive fine magnitude 0a has no leading zero. Decoding preserves it despite its decimal factor ten. Reconstructing from a normalized numeric constructor before signing would collapse the distinction. Funding and fee histories must leave P with 100 HAC before C.

C is type 2, gas byte zero, with fresh signatures by P,A,R. Check P in preparation and both stored parties at kind 3, using the opening record v1 in open status. No challenge or reuse intervenes. Consent needs no arbitration wait. At h+age book the close before the optional kind 1 gift of 9@239 (`ef0109`) from P to A. For zero gift omit that action. A zero-valued payment is a different candidate. Neither payment endpoint in C requires a VM entry.

### Bill arithmetic and raw suffix

For attribution 0, R earns zero. With left bill m@u start at m×10⁸ on grid u−8 and multiply by 10010/10000, flooring **each** period. The opening block adds no period. The two gross sequences through four periods are

| Grid | Start | 1 | 2 | 3 | 4 |
|---|---:|---:|---:|---:|---:|
| COARSE, unit 240 | 100000000 | 100100000 | 100200100 | 100300300 | 100400600 |
| FINE, unit 239 | 1000000000 | 1001000000 | 1002001000 | 1003003001 | 1004006004 |

Subtract the initial grid value. Gains fit in eight bytes and require no width reduction. Multiply the coarse difference by 10 to express both in ticks (one tick = 10 u238). T attempts kind 14, ACTION 0e, body A ∥ B ∥ `f80101` of 45 bytes. Its runtime source A signed. The tentative debit consumes the principal exactly and B receives 10⁹ ticks before PayableHAC 65 sees Address(A), Bytes(`f80101`). After the debit A has x = gain + gift. The TSV writes `age+gift` for these independent inputs. Close height stays h+age even for a NEXT reader at h+age+1.

| Bill | Age | Gain in ticks | Gift 0, (q,r) | Amount suffix | Gift 9, (q,r) | Amount suffix |
|---|---:|---:|---|---|---|---|
| COARSE | 29999 | 2001000 | 200100,0 | f20207d1 | 200100,9 | ef031e8871 |
| COARSE | 30000 | 3003000 | 300300,0 | f2020bbb | 300300,9 | ef032dd281 |
| COARSE | 40000 | 4006000 | 400600,0 | f2020fa6 | 400600,9 | ef033d2079 |
| FINE | 29999 | 2001000 | 200100,0 | f20207d1 | 200100,9 | ef031e8871 |
| FINE | 30000 | 3003001 | 300300,1 | ef032dd279 | 300301,0 | f00304950d |
| FINE | 40000 | 4006004 | 400600,4 | ef033d2074 | 400601,3 | ef033d207d |

Here (q,r) = divmod(x,10). Balance arithmetic removes decimal trailing zeros after subtraction. For instance 3003010 ticks becomes 300301@240. Compare the original bill separately from A's normalized balance. A floor in this table is a mathematical comparison even where conversion faults.

| Reader | First decisive operation | Alternative to exclude |
|---|---|---|
| HOST | ACTVIEW 0603 takes A plus Fold64 01. At r=0 produce U64(q), otherwise fault before any U64. | The maximum quotient 400601 excludes width overflow. |
| CHECK | ACTVIEW 0601 takes A. Verify 4+8 zero bytes, pass only the remaining 4 or 5 bytes to `hac_to_zhu_checked`. At r>0 the native faults after a successful host return. | Passing the prefix too could also fault on exact input. |
| SOFT | Use `hac_is_exact_zhu` on that same suffix. True continues to CHECK's conversion. False skips conversion and returns Bool(true) from the entry. | A direct Bool(false) status would accept the debit. Record both Booleans. |
| FLOOR | `hac_to_zhu` returns U128(q) for either remainder class. Narrow to U64 without modifying A. | Flooring each credit before adding would miss the carry in FINE at ages 30000 and 40000 with gift 9. |

NOW runs the reader in 65. FINAL makes 65 register and return Nil, then 50 reads the fixed A. No intervening operation changes A. A good conversion writes U64(q) once at B.k, then returns Nil. Only NOW SOFT with a remainder can pay F. A late true is a finalization fault. Entry bases sum to 128 NOW and 208 FINAL, with one attempt except the two-attempt fallback. Failure to store is distinct from failure to quote.

### Partition of the [192 fractional histories](../hvm/fractions.tsv)

Five exact triples each yield four quotes per placement. Each of the seven fractional triples adds one floor quote and two hard failures. SOFT supplies the remaining outcome per triple.

| Placement | Quotes | F | Host faults | Native faults | Late refusals | Retain C | Retain T |
|---|---:|---:|---:|---:|---:|---:|---:|
| NOW SAME | 27 | 7 | 7 | 7 | 0 | 34 | 34 |
| NOW NEXT | 27 | 7 | 7 | 7 | 0 | 48 | 34 |
| FINAL SAME | 27 | 0 | 7 | 7 | 7 | 27 | 27 |
| FINAL NEXT | 27 | 0 | 7 | 7 | 7 | 48 | 27 |
| Total | 108 | 14 | 28 | 28 | 14 | 157 | 122 |

The 72 primaries take all 48 NOW SAME histories and 24 FINAL NEXT histories (12 SOFT plus the other three readers at 30000 for four bill/gift pairs). They give 40 quotes, seven fallbacks, 14 rejections erasing C and 11 rejections preserving C. The table's CT means both IDs, A and B are in ticks, k in zhu and F+1 means one zhu. Expand the surviving positions as follows.

| Outcome | A | B | F in zhu | k | Blocks |
|---|---:|---:|---:|---|---|
| Quote | x | 10⁹ | 0 | U64(q) | SAME 1, NEXT 2 |
| Fallback | 10⁹+x | 0 | 1 | absent | SAME 1, NEXT 2 |
| Reject both | 0 | 0 | 0 | absent | 0 |
| Reject T after confirmation | 10⁹+x | 0 | 0 | absent | 1 |

A surviving C records agreement at h+age, v1, unchanged opening bills, distribution of principal alone and R paid zero. Count −1 open, −10¹⁰ deposited, +1 close, +10¹⁰ closed volume and +10×gain interest in u238, with no new opening. Reconciliation books the exact gain. When C disappears, K remains open and backed. Do not count the original opening block or elapsed history as part of the candidate.

## Design review

- **An eligible operation still needs room to finish.** A wallet quoting a fallback should account for status writes before a refusal. HLD-021 and HLD-024 have identical edited content at Payable, but the latter needs four more bytes before its planned exit. Filling only that space changes where the fault occurs. Report the failed write separately from any intended business answer.
- **Visibility has limits.** Removing x from axb gives ab under both stable deletion and tail replacement. A sibling with A holding axbc would give acb by tail replacement and abc by stable deletion. Use a sixth valid name c and adapt the list assertion accordingly. A final C list containing only d cannot prove the intermediate custody. Likewise 000 distinguishes a recorded old value from missing observations, yet cannot date a later edit.
- **Separate the quote from the entitlement.** FRC-017 and 053 agree on k=300300, but only the latter retains one extra tick. FRC-040 and 045 cross the period boundary between close and read. Recomputing interest at callback time would reverse both SOFT decisions. Keep the actual signed scale, close height and suffix alongside any displayed integer. Whether effective entitlement should depend on signed precision remains D07.
- **Vary one boundary at a time.** Primary FRC contrasts often move both the reader and confirmation. Hold the FINE 30000+0 SOFT inputs fixed in FRAC-137–140. NOW pays F in either layout. FINAL rejects in both, with only NEXT preserving C. This separates callback timing from the publication boundary.

## Local references

Paths are relative to the shared workspace. The [acceptance criteria](../ACCEPTANCE.md) and [gas derivation](../topics/GAS.md) govern unlisted BASE details.

| Question | Declarations and reasoning anchors |
|---|---|
| Admission and price | `mainnet/{params,exec-params}/src/lib.rs`, `protocol/base/src/types/transaction/{signing,billing}.rs`, `protocol/protocol/src/actions/guard/signers.rs`, `protocol/protocol/src/exec/{standard,gas,actions}.rs`, `kit/engine/src/context/ledger.rs` |
| Dispatch, rollback and status | `protocol/base/src/{execution/runtime/mod,action_runtime}.rs`, `hvm/src/backend/host_actions.rs`, `hvm/src/machine/{transaction,host,hooks/mod,instance,entry/returns,entry/scope,runtime/deferred}.rs`, `hvm/src/native/control/defer.rs`, `hvm/src/gas/schedule.rs`, `hvm/wire/src/rt/{gas,contract/record}.rs` |
| Transfer and read ABI | `protocol/protocol/src/actions/transfer/{diamond,hac}.rs`, `protocol/base/src/corestate/{diamonds,balances}.rs`, `protocol/field/src/types/diamond_sto.rs`, `hvm/wire/src/{catalog/standard,envfunc/requests}.rs`, `hvm/src/envfunc/{diamonds,balances}.rs` |
| Owner, cooldown and burn | `protocol/protocol/src/mainnet/{params,inscription/mod,inscription/records,inscription/validation,inscription/execute/edit}.rs`, [DIA-R07](../topics/DIA.md), [INS-R05](../topics/INS.md) |
| Precision and entitlement | `protocol/protocol/src/mainnet/channel/{mod,execute,channelview,interest}.rs`, `protocol/field/src/types/amount/{mod,wire,arithmetic,unit}.rs`, `hvm/src/native/functions/{concat,assets}.rs`, [ENV-R04](../topics/ENV.md) |
