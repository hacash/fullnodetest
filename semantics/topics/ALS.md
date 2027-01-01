# ALS · Identity of arguments across Pure calls

[Main comparisons](ALS.tsv) and [all 240 combinations](../hvm/aliases.tsv) connect the lifetime of a shared list to call permissions, code substitution and transaction settlement. These predictions adopt the reference semantics of [CALL-R05–06](CALL.md) as an assumption. An alternative value-semantics policy would change the outputs.

## ALS-R01 · The complete partition of three handles

At height 900000 use a fresh type 3 transaction under current mainnet rules with fully funded ordinary P as main, gas_max 99, fee 10000 zhu and a separate miner. P starts with 100 HAC. Unrelated ordinary F and contracts A and L each start with zero HAC. They have no relevant obligations. A has library slot zero L. A.k is absent, L.k holds U8(77). No parents. A supplies appropriate hooks for the chosen program. Bind distinct predeployed instances for different code profiles. Assume ample resources, ordinary function arguments validated and no other mutable state.

In an Edit context at A, create a single-element mutable list o containing U8(2). Also retain x and y as local handles. DUP permits reuse. CLONE creates an independent list. Before any mutation each list equals [2]. The following five rows exhaust the equivalence relations on the three roles. A separator marks a different object.

| Partition | Preparation | Number of CLONE operations |
|---|---|---:|
| oxy | Both arguments reuse o | 0 |
| ox/y | x reuses o, clone o for y | 1 |
| oy/x | y reuses o, clone o for x | 1 |
| o/xy | Clone once for x and reuse it for y | 1 |
| o/x/y | Clone o independently for x and y | 2 |

Pass a tuple of two Compo arguments (x,y). Preserve all three original handles in caller locals. Both declared input types are Compo. The invoked function returns U8(0), consumed as data. Mutating a member leaves tuple shape unchanged. Do not apply CLONE to the tuple itself.

## ALS-R02 · Two writes and a downstream vote

In order XY the invoked Pure body appends U8(3) to x, then U8(4) to y. In YX it appends 4 to y then 3 to x. Either operation appends to the identity class of its target, visible through all handles of that class. Lists remain within capacity. Use no host reads or writes from the Pure body.

After the call, let pair(a) be two bytes containing length and last item. In Edit, write Bytes(pair(o) ‖ pair(x) ‖ pair(y)) to A's one-byte status key k. Denote the six bytes by h. Independently require last(o)=g where g is 3 or 4. Return Bool(false) on a match and Bool(true) on a miss. The intended result is a typed Boolean. Fallback and whole-block outcomes below depend on where it is consumed.

| Partition | h in XY | h in YX | g that matches |
|---|---|---|---|
| oxy | 030403040304 | 030303030303 | 4 in XY, 3 in YX |
| ox/y | 020302030204 | 020302030204 | 3 |
| oy/x | 020402030204 | 020402030204 | 4 |
| o/xy | 010203040304 | 010203030303 | Neither |
| o/x/y | 010202030204 | 010202030204 | Neither |

Ordering therefore changes h for exactly two partitions, and changes the vote for only one. A check of last(o) alone cannot distinguish sharing solely between x and y. The six-byte write distinguishes it when kept. For a lost write require independent intermediate evidence.

## ALS-R03 · Call and entry boundaries

Use S11[Main, P→F 1 zhu]. All child calls start in the indicated Edit context at A. Execute one route, selected in advance.

- SELF invokes A.f by Self Pure. USE invokes L.f by Use Pure. EXT invokes L.f by Ext Pure. The local f in A and L has the same ABI and append behavior.
- TAIL invokes A.r by Self Pure with the two arguments. It forwards this same pair to L.f via CODE_CALL slot 0. A.r and L.f both declare the same inputs and U8 output. The relay is replaced, keeping Pure, and never resumes. The caller outside r still resumes. No edit runs in the replaced frame. Require one extra logical call depth and L as code provider.

| Site | Entry | Match | Miss |
|---|---|---|---|
| DIRECT | Main calls external Edit A.w. Main forwards w's Boolean unchanged | Keep A.k=h and no payment | Discard A.k and pay F |
| NOW | Main ACTION pays P→A 3 HAC. Payable runs the program and returns its Boolean. Main otherwise returns Nil | Keep h and payment | Restore transfer and h, pay F |
| FINAL | Same payment. Payable only registers A.Deferred and returns Nil. Main returns Nil. Deferred runs the program | Keep h and payment | Reject whole block including payment and h |

An earlier rule dominates. EXT in NOW or FINAL is forbidden from Abst even under Pure. There is no mutation, return or status write. It faults before target use, preventing a fallback. FINAL has already entered cleanup. Direct EXT is eligible. The slots are real and the static target is a valid ordinary function. Preserve L.k=77, including while L code is running.

## ALS-R04 · Accounting, reach and evidence

The matrix fixes 5 partitions × 2 orders × 2 requested last values × 4 routes × 3 sites. Of 20 data inputs per route and site, exactly six match. DIRECT has 24 matches and 56 fallbacks. NOW has 18 matches, 42 fallbacks and 20 denials. FINAL has 18 matches, 42 late rejections and 20 denials. The same h cannot imply the same commit across sites. No row assumes a Pure frame directly modifies consensus storage.

Check local attempted charges independently of published fees. Count 48 per Main, 80 per reached Payable or Deferred and 40 per selection attempt. Each preparation includes one PACKLIST and one PACKTUPLE at 8 compute each, plus 8 per CLONE. Both APPEND instructions together cost 8 compute when reached. One SPUT costs 128 compute and 32×(1+6)=224 dynamic storage. These subtotals exclude calls, loads, access to list members, copies, tuple assembly outside the stated preparation, entry plumbing and other IR costs. Use actual operands and the price schedule for those items. Accepted candidates publish the identity, BASE, receipt selection if enabled and exactly the stated writes. Debit P for the payment that survives, ordinary fee and net gas. The miner receives the scheduled 8 HAC and ordinary fee. Rejecting the block restores all balances, keys, markers and charges.

## Design review

Effect restrictions describe interactions with the host. Under these premises a Pure function can influence a later write through a mutable argument even when its own return is ignored. A frontend that inserts copies or reorders independent-looking arguments could change the selected payment. Specify copy boundaries for argument evaluation, tuple packing, ordinary calls and replacement together. An optimization that assumes independent argument identities needs evidence for that assumption. The oxy and o/xy rows separate an observable vote change from a change in intermediate data alone.

Local anchors include `hvm/wire/src/rt/value/container.rs`, `hvm/exec/src/builtin/container/{create,edit}.rs`, `hvm/wire/src/rt/{func_argv,gas}.rs`, `hvm/src/frame/{exec,prepare}.rs` and `hvm/src/machine/entry/returns.rs`. See [site permissions](../hvm/PERMISSIONS.md) and [cleanup](../hvm/CHAINS.md). Program bytes, auxiliary gas and historical reach still require binding.

