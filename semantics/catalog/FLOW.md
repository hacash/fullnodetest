# Sender authorization, acceptance and postconditions

[flow.tsv](flow.tsv) is a bounded conditional model. Its 336 rows vary four assets, seven sender modes, four receivers and three final checks. Include even the suffixes that cannot run. Changing a skipped suffix may affect encoding size or transaction identity without changing the reached business decision.

## F0

At mainnet height 810001 include a valid coinbase and one type 3 transaction. Main P, sender S, receiver R, fallback F and miner are distinct, ordinary or valid VM addresses as specified, outside reserved ranges. P can cover all precharges, fees and an 11-zhu fallback. F is an ordinary account with zero balance. S owns eight units of HAC, SAT or issued asset 1025 as applicable. Transfer three. For HACD transfer both of S's two distinct minted, transferable names D1 and D2. R starts at zero. All counters and indices are consistent.

S either signs directly or authorizes via Permit or a script, each of the latter returning Bool(false), Bool(true) or U8(1). R is ordinary or has a Payable returning one of these values. Callbacks only return status. No unrelated writes, reentry, logs or deferred work. Register any witness at top level before selection. All static checks, signatures, identities and resource requirements hold.

Select(1,1) tries FromTo, then P→F 11 zhu, each as one child. After selection either do nothing, require R's new balance, or require F's new balance. The balance floor is outside selection. Each attempted child costs 40. Bind the remaining BASE components using actual input lengths and predicted calls. Do not equate 40 or 80 with total gas.

## Four derivations

**FLOW-R01.** If both sides consent, the first child reaches the cap. Only S and R exchange the primary asset. Verify each diamond's owner as well as the count.

**FLOW-R02.** The first reached Bool(true) is recoverable. A sender refusal skips the receiver. A receiver refusal revokes even a previously authorized delivery. Restore the attempt's entry holdings and pay the fallback. Preserve consumed resources.

**FLOW-R03.** The first reached U8(1) faults. Do not attempt the fallback. No payment, witness, reward, fee or identity marker persists from the candidate. A skipped integer return cannot veto the block.

**FLOW-R04.** Exactly one recipient meets its positive floor after selection. Checking the other recipient rejects the entire candidate. Compare with the sibling without that floor from the identical parent.

Per asset the sender has three success modes and two each of recoverable and fatal failure. The receiver has two success modes and one failure of each class. Primary success covers 3×2=6 pairs. Recovery and fault each cover 2×4+3×1=11 pairs. Two of three final conditions accept each successful or recovered pair. Thus 34 accept and 50 reject per asset, 136 and 200 overall. Each asset has 33 fault rejections and 17 postcondition rejections.

See [HOOK](../topics/HOOK.md), [AST](../topics/AST.md), `hvm/src/machine/transaction.rs`, `protocol/protocol/src/actions/guard/balance.rs` and `mainnet/params/src/lib.rs`. SAT funding and exact resource bindings remain model premises.
