# FRC · Channel accrual, exact units and callback timing

The [72 selected histories](FRC.tsv) cover all immediate same-block decisions, all deferred SOFT decisions after confirmation and the other deferred readers after confirmation at age 30000. The [full table](../hvm/fractions.tsv) crosses two signed bills, three ages, two gifts, four readers, two times and two layouts. Every row is independent. A tick is 1@239, one tenth of a zhu. All predictions are conditional on the accrual and propagation rules below.

## FRC-R01 · Same value, different grid

At h=1000000 A and R open K as in [CHN](CHN.md), attribution 0, v1, R contributing zero. A puts in one HAC. Bind its actual bill at opening. COARSE uses bytes `f8 01 01` (1@248) and FINE uses `f7 01 0a` (10@247). The latter has one nonzero mantissa byte. It has no leading zero byte. Retain the encoded bill through the round. The opening is already confirmed. A and R now have no liquid HAC. P has 100 HAC. F and deployed contract B each have zero. B starts with an empty status map. Its key k with a U64 value needs nine bytes. A variant with preexisting payload must leave that much room to publish the quote. See the [ledger review](../review/LEDGER-REACH.md). These accounts and miner M are distinct.

C at h+age is a fresh sponsored type 2 transaction signed by P,A,R. Close K by consent, then optionally pay 9 ticks by kind 1 from P to A. No payment action for gift zero. Take n=⌊age/10000⌋ periods. Starting at g=m×10⁸, add ⌊g/1000⌋ each time. Convert the gain to ticks by multiplying by 10 for COARSE and 1 for FINE. The value credited to A includes 10⁹ principal ticks. The gift is a transfer outside the channel.

| Age | n | COARSE gain | FINE gain | Tails with gift 0, COARSE / FINE | Tails with gift 9, COARSE / FINE |
|---:|---:|---:|---:|---|---|
| 29999 | 2 | 2001000 | 2001000 | 0 / 0 | 9 / 9 |
| 30000 | 3 | 3003000 | 3003001 | 0 / 1 | 9 / 0 |
| 40000 | 4 | 4006000 | 4006004 | 0 / 4 | 9 / 3 |

T runs after C in the same candidate (SAME) or the next candidate after C confirms (NEXT). T uses type 3, gas_max=99 and a top-level RequiredSigners[A]. P and A sign. Both transactions pay P's ordinary fee of 10000 zhu apiece and use valid, distinct identities. T chooses S11[Main, P→F 1 zhu]. Raw Main requests one 1 HAC payment A→B through kind 14 ACTION at Edit root, then returns Nil on success. B checks A and the amount. The selected reader sees A **after** its debit. Let x be gain plus gift in ticks. Set (q,r)=divmod(x,10). q is the mathematical floor even when a reader fails to return a number.

## FRC-R02 · HOST

Read BalanceFungible(A,1). Exact U64 zhu exists for r=0. Otherwise expect a host fault. The 1 HAC payment is provisional. No fallback follows this fault.

## FRC-R03 · CHECK

Read BalanceCoin(A). Verify four zero count bytes and eight zero satoshi bytes, then use just the HAC suffix in `hac_to_zhu_checked`. At r=0 the result is U128(q), representable in U64. Otherwise preserve the successful host read and the subsequent native fault as different observations.

## FRC-R04 · SOFT

Read the same suffix. Apply `hac_is_exact_zhu` first. On false, return Bool(true) immediately. On true, take the checked route. With NOW a refusal restores the debit and credit and selects F. A retains the principal too. No quotation is stored on this path.

## FRC-R05 · FLOOR

Use `hac_to_zhu` on the same suffix and narrow U128(q) to U64. Remainder r stays on the ledger. At age 30000 with gift 0 both bills produce q=300300, concealing the difference. Gift 9 reverses which bill is exact and increases the FINE quote to 300301.

## FRC-R06 · What survives cleanup

With NOW, run the reader inside B.Payable. With FINAL, B.Payable registers B.Deferred once with Nil and returns Nil. Read the fixed address A during cleanup. No intervening action changes A. A nonzero return here rejects the candidate after selection. Count one SPUT of B.k (one-byte key) as U64(q) followed by Nil on any successful quote. No write on fault or refusal. Rejection erases C only in SAME. There is no surviving T on either rejection path.

- A retained C records agreement at h+age, unchanged bills, original principal distribution, v1, one fewer open channel, 10¹⁰ fewer deposit units, one additional close, 10¹⁰ additional closed volume units and 10×gain additional interest units, all amounts in u238. R receives zero. A+B together retain 10⁹+gain+gift ticks. When C disappears the backed open K survives and A+B remain zero.
- Debit P 10000 zhu per surviving ID plus any committed gift, fallback and net gas. Credit M 8 HAC per retained block plus ordinary fees. Apply [BASE](../ACCEPTANCE.md) for settlement. Count local Main 48, Payable 80, Deferred 80 if reached, 40 per S11 attempt and 288 storage per SPUT. Add actual dispatch, read, conversion, activation and instruction work. Charge no gas on chain from a discarded block.
- In the table `read` records the conversion path or Boolean predicate result. `C` and `T` are surviving ID counts. `deferred`, `attempts` and `sput_s` count local work. `probe_tick` includes the gift even if lost. Observe exact counts, raw opening bill, raw amount suffix when read, reader outcome, B.k and the final channel record. Do not infer the reader from absence of k.

## Design review

Of 12 bill, age and gift triples, five are integral and seven are fractional. Across four placements each, 5×4×4+7×1×4=108 quotes publish. There are 28 failures at each hard reader, 14 immediate fallbacks and 14 late refusals. The 70 rejections split evenly by layout. Exactly 35 retain the close. A bill precision choice can therefore alter the admissibility of an entire block. Specify whether signed precision participates in entitlement and whether exactness is a hard condition. A wallet displaying only rounded amounts cannot predict these choices.

See [CHN-R04](CHN.md), [ENV-R04](ENV.md), [SIG](SIG.md), [HOOK](HOOK.md), `protocol/field/src/types/amount/wire.rs`, `protocol/protocol/src/mainnet/channel/{execute,interest}.rs`, `hvm/src/envfunc/balances.rs` and `hvm/src/native/functions/concat.rs`.
