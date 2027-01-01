# Independent asset checks

Run from the fullnodetest root with assertions enabled.

```
python3 -B tests/semantic/assets/expectations.py JOURNAL_DIR OUT.tsv
```

The checker selects the 1,260 primary asset rows from the frozen 17-field catalog. It locates each history from fixture coordinates before joining the expected decision. It uses the journal reader, the accounting byte decoder, the asset observation and quantity checks in `blind.py`, and its own typed assertions. There is no node process or signing library in this pass. Public role addresses are pinned from the fixture labels, including contract identities. A label belongs to its topic. The two configured histories use the serialized block records in the STORE_MODEL notes. Other free text never supplies expected balances or decisions.

The archived evidence gave 734 ordinary signed acceptances, 514 ordinary signed refusals, two configured signed acceptances, one local abort, one open rule with an observed refusal and eight incomplete proof histories. Reach and basis are separate catalog columns. Signed execution can use an artificial opening or a historical height. It does not prove that the root was reached from genesis.

## Reading the index

Each row includes SHA-256 of the literal catalog fields joined by tabs without a newline, and the hash and 1-based line of the decompressed journal record including its newline. The output is TSV with CSV quoting for nested JSON. Block indices are zero-based. A model index refers to the configured stream. The path covers the candidate history through the focal attempt, including retained earlier blocks. Extra controls identify their own index, height, opening relation and outcome. A tip or opening relation means exact keyspace equality. Carried compares adjacent control digests. Variant can include added funding or a different signer fixture. None of these labels proves chain ancestry.

For a bound history, retained gas gives used and charged units per ordinary committed transaction. Retained money reports separate receipt components in units of 10^-10 HAC. The quantity column identifies independent numerical equalities in the common asset checker. State checks include further topic assertions, with HAC@240 in zhu, HAC@248 in whole coins and HAC@239 in tenths of a zhu. A quotient and remainder pair exposes fractional precision. The titles count covers reverse-index validation. A refusal is checked against the first reported error family and preservation of the last committed state. Error text alone cannot establish provisional writes or internal call order. The signed Rust checks, supplemental provisional probes and shared trace audit supply separate evidence for those claims.

## Topic coverage

| Topics | Independent restrictions |
|---|---|
| ASSET, GAT | Issuance, holdings by serial and capacity, floor, sponsor funding, exact paid prefix, authority and transfer controls |
| CHN, FRC | Channel state, balances, closure and fractional deltas, settlement and retry or read controls |
| DIA, INS | Ownership indices, mint and inscription state, clock, content and fee or width controls where available |
| HLD, TTL | Ordered titles, owner and status at each retained destination, first eligible edit or claim where supplied |
| MIX, CLR, NET | Cross-asset settlement, sponsor adjustment, status and recombination, funded and failed variants |
| ATM, BUD | Destination of atomic transitions, accepted prefixes, revision and remaining budget, continuation edges |
| STORE, DUE, LSE | Slot payload, live and recovery bytes, published height, lease and allowance projections and signed probes |
| RBT, RDM, RXP, VST | Refund, redemption, interval, settlement and persistent slot ledgers, with future mathematical projections distinguished from signed probes |

A physical read or projection uses retained state. It does not certify execution of a new transaction. The signed controls column includes variants, and a projected statement can coexist with signed siblings. There is no independent reconstruction here of every internal VM branch, event or possible write outside the checked predicates. The broader publication and transaction audits remain necessary.

See [MINT.md](MINT.md) for the eight unbound proofs and qualifications on other mint controls. Partial rows check only the recorded control pattern. DIA-032 is a local fault. INS-032 remains open even though this implementation refused it. STORE-041 and STORE-042 use explicit configured parameters. STORE-042 also checks the identical wire and initial keyspace under ordinary parameters. These checks leave the frozen rule authority unchanged.
