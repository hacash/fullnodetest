# Cross-topic HVM links

Run from the fullnodetest directory with Python assertions enabled.

```sh
python3 -B tests/semantic/evidence/links.py JOURNALS OUT.tsv
```

The index preserves all 14 rows of `semantics/hvm/links.tsv` in order. Its 50 distinct endpoints comprise 41 primary predictions, five CHAIN histories and four HOST sites. One additional signed experiment, EDITION.HOOK-037, supplies the conditional depth comparison. Three of the 50 endpoints occur in two rows. A repeated endpoint always uses the original candidate.

Each row retains the frozen condition, relation and requested evidence. The extra fields separate measured results for each side from limitations. The JSON `refs` field lists left then right endpoints, followed by the model control on line 4. Each source and observer reference identifies its journal, one-based line and SHA-256 over that decompressed line including its newline. The block index is zero based. The opening digest, rejected publication, accepted deltas, receipt records and transaction accounting are checked from the actual bytes. The paired witness is bound by its block hash, byte ranges, action bodies, required signers and supplied signers. Ordered reads, checkpoint restoration and frozen changes are reconstructed from the passive StateOverlay trace. The strict Rust engine authenticates signatures.

The checker expects the original `semantic_{assets,contracts,ledger,receivers,access,editions}` journals. It reads primary `semantic_witnesses`, auxiliary `links/semantic_witnesses` and the separate `controls/semantic_witnesses` for EDITION.HOOK-037. Both JSONL and JSONL.ZST are supported. The observed archive contains 145 ordinary candidates including construction, siblings and continuations, plus three explicit host-policy model packets. The 118 ordinary admissions and 27 ordinary refusals represent observations across those 51 histories. They are not extra primary predictions.

## Meaning of the modes

- CHECKED means that the relevant difference is recoverable from the signed requests, observed ledger behavior, frame traces or published records. Four rows meet this standard.
- QUALIFIED means that a related distinction is directly visible but a requested internal quantity, transient state or aspect of isolation has to be inferred or is unavailable. Nine rows carry this label.
- MODEL means the third-entry premise requires the separate HostPolicyModel. The host policy and the ordinary Mainnet result remain separately identified.

The frozen relations have no contradictory measured outcomes in this run. A QUALIFIED row must be read with its limits. These comparisons do not establish every pair as a single-variable experiment.

| Source line | Comparison | What is directly supported and what remains conditional |
|---:|---|---|
| 2 | Sibling reentry | Three typed HAC callback arguments, a status write followed by its read, both transfer receipts and all closing balances are visible. Only ENV-038 reads both balances again in Main. Its two hooks and resumed Main read 5/5 in sequence. Active-entry counts follow from the sequence. |
| 3 | Entry and depth | HOST-001, 241, 361 and 601 have identical ACTION 1 operands. Only M0 writes the 3 zhu credit. The other sites halt at the ACTION and have no target access. The HOOK cases change enclosing transfers and give corroborating results. No handler-start counter is exposed. |
| 4 | Third entry | HOOK-037 is rejected under TopOnly with inner code 223. The same opening and wire reach inner code 407 only after one policy changes. The actual depth limit remains one. A shallow Permit and a callback without a third Permit both succeed in the model. See `../contracts/EDITIONS.md`. |
| 5 | Dynamic payer | The two identical transfer payloads differ in whether the guard and signatures include U. The missing signature stops the transfer before either balance access. Receiving code also changes, but the refusal precedes its lookup. |
| 6 | Script and library | Proof bytes identify the reused library address within each fixture. Ext.View reads 7, Ext.Edit stops before lookup and Use reaches the version-5 storage error. ENV shows script balance 5 twice. The Rust memory checks compare true and false. Deployments and script identities vary. |
| 7 | Recoverable rejection | The receiving programs differ by the return opcode. Only the Bool branch permits fallback. A separate uncaught Bool refusal rolls back both writes. Branch-private writes under Select can be discarded before reaching the outer observer. |
| 8 | Volatile rollback | Two lock calls, repeated absent-key reads, the surviving deferred write, slot Y and successful memory retry are observed. ENV-039 returns memory initialization directly. It does not issue ACTVIEW inside the rejecting Payable. The intermediate balance of 5 follows from 1+4. |
| 9 | Finalization order | B writes before A after the separate payment. K then C each read 5/3/2. A late refusal discards the staged update and both callback writes without trying fallback. Queue contents are derived from registration and drain. |
| 10 | Code and state | Identical signed reads exercise Use and Ext on distinct deployments. The checker compares library addresses, status owners and ordered VM sites. The ordinary receipts do not publish the LOG1 payloads. |
| 11 | Upgrade retains state | The old callback writes before both code and edition publication. An opposing proposal cannot reverse its veto. The recovered slot still contains ABCD. The next signed transaction reads that slot and the surviving status. |
| 12 | Dependency recheck | The checks distinguish dynamic invocation from update-time validation. CODE-047 and 048 use Append and Change authorization respectively. The latter also changes the library constant. Both updated targets are internal. |
| 13 | Resource lifetime | Ten 960-byte log entries precede the rejected 2-byte entry. The GAS pair uses identical signed requests with one and two units of the asset. Only the first can reach fallback. The second has 107 units before the unaffordable charge. These histories do not exercise a positive rebate. |
| 14 | History and balances | Both pairs start from identical states and reverse the exact signed transaction bytes. The entire fallback closing state matches. On primary success only the B status row differs, with 22/22 versus 11/11. |
| 15 | Data at finalization | STORE-031 records X, the edit to Y and the later read and status copy of Y. INT-032 encodes bind, update, pop and consume on the same keys. Its Rust test asserts NTCTL results U8(7) and true. The ledger has no private intent map or identity counter. |

The transaction overlay records merged writes. Order within a merge of multiple keys can vary. The checker uses order across distinct phases and compares the contents of each role within a merge. A provisional write observed only by a VM diagnostic is distinguished from a committed write. Source line numbers include the header.
