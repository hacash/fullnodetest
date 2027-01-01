# Ledger refusal boundaries

After the [overall refusal table](REFUSALS.md) and the primary index exist, run this command from the package root.

```sh
python3 -B tests/semantic/evidence/ledger_stops.py "$JOURNALS" "$CHECKS" "$CHECKS/ledger-stops.tsv"
```

The [rule groups](ledger_stops.py) cover 193 frozen ledger refusals and one local interruption. They link each ID to a phase, one of 101 conditions and a phrase from its frozen path. For example, the repeated test `Z=2` in TEX-040 fails after the first round. The asset has changed from 2 to 1 zhu. The third predicate in TEX-010 instead compares 7.5 to 7. Both have the same condition code. Compare the balances at tenths of a zhu to distinguish them. Empty chain sets in AST-019 and empty balance floors in PAY-015 are separate conditions. PAY-002 uses a missing required ordinary signature. The exact-count rule for type 3 does not apply to its type 2 packet.

## Observations

- Four failures occur while decoding, two in intrinsic validation and 16 in layout. The reader binds the diagnostic to the original packet with an unchanged publication boundary. No signed transaction attempt is counted for these 22 cases.
- Of 170 executed failures, 55 fail before reading the transaction ID, 13 read the ID and stop, and 102 both read and tentatively write it. Ten of the 13 read-only cases encounter a previous height. The remaining three fail on the budget or reserved byte after the read. Require every prior provisional save and commit, the expected final undo and absence of candidate publication. Four signed suffix transactions remain unreached.
- The 19 HAC shortfalls have separate payer, available and required amounts. The last balance read must contain the predicted amount, including the correct address when two roles differ. For the 12 final fee failures bind the declared amount in the packet as well. GAS-018 stops before prepayment, GAS-020 after prepayment and GAS-022 after the refund. A diagnostic that omits a self-transfer balance still needs the exact state read.
- Signature errors are checked against the required and supplied sets, including cardinality, duplicated public keys, extra and absent signers, stale authorization and successful outer preparation before the additional close or repeat authority fails. For ERA-017, ERA-018, ERA-019 and ERA-028 the disabled instruction is identified by opcode, position, measured work and unhandled exit. The same numeric status alone cannot distinguish these four calls.
- AST-040 keeps the damaged opening and interrupted read distinct. AST-041 requires a restoration failure in the local draft. GAS-031 checks the isolated 47 remaining units against the request for 48 after the rebate. The last two observations never replace a signed transaction at a focal position. PAY-049 here covers the pinned witness, with the wider domain handled independently by the [payment reader](payments.py).

The reader rejected 728 alterations. These include 194 substituted diagnostics, 22 changed admission stages, 170 changed stops, 170 changed or extra ID reads, 170 commits substituted for undo and two false focal indices. [Ledger cases](ledger_cases.py) and [the ledger cross-check](LEDGER_CROSSCHECK.md) carry the complete history, amount and selection checks. The message adapter is specific to the measured edition. A text-only change can require a review even when the business decision is unchanged.

