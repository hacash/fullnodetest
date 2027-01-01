# Contract traces and state assertions

From the fullnodetest directory run the following with assertions enabled.

```sh
python3 -B tests/semantic/evidence/contract_traces.py JOURNALS OUT.tsv
```

The checker reads `semantic_contracts` and `semantic_witnesses` as JSONL or compressed JSONL. It emits one row for each of the 1,555 frozen predictions from the 23 contract topics. The two source line numbers start at one. Each SHA-256 covers the corresponding decompressed line including its newline. Block positions and diagnostic note positions start at zero. A blank focal position denotes a draft.

## What was checked

The original focal selector uses scenario identity and block position. Each observer packet is tied to its corresponding candidate hash. Across 3,949 ordinary candidate records the checker validates raw receipts where present, state preimages, publication, signed request structure and the observer replay of reads, writes and nested rollback. These records include construction and later requests. The Rust engine authenticates the signatures. Python checks the supplied keys against the required keys and validates the transaction boundaries against the wire bytes.

At the focal candidate each diagnostic binds to height, transaction slot and transaction ID. Repeated bindings use candidate order. Transaction attempts come from the depth-zero checkpoints in the overlay, excluding the coinbase. The gas vectors preserve C, R, S and J separately. Their sums must agree with each accepted transaction's receipt, with the 1,044 rebate checked on the five CAP deletions. A rejecting candidate has no gas receipt. The checker requires a successful attempted prefix and compares the last diagnostic error with the signed block failure. The vectors on a refusal come from the independent meter run.

Every contract image in the focal opening and closing state is tied to its edition by revision, size and SHA3-256. Status maps are parsed in strict key order with explicit value tags and widths. A changed cell in the observed transaction overlay must consume a successful SPUT with the corresponding key and typed value from the same transaction. The check uses multiplicities. Every completed SGET result must be Nil or a value visible at transaction start or written earlier in the transaction. The possible values are reset at each transaction boundary, retaining the preceding transactions' non-reverted writes even when the block later fails.

The archived sample gives 2,311 attempted user transactions, 2,317 supplied signer occurrences, 8,858 frames, 15,967 diagnostic sites and 729 interrupted sites. Of the 3,165 successful SPUT sites, some write the same value, run inside private discarded layers or are combined into one state update. The overlay shows 2,278 changed cells. Of these, 1,657 participated in the frozen change stream. These are write observations and may include several writes to the same cell. The focal transitions add 31 new images and advance existing editions by a cumulative 320 revisions.

## Additional frozen-field checks

The table counts original focal admissions and refusals. The remainder are drafts. The `fields` column in the output identifies the precise comparison for each row. For unchanged-parent predictions the full closing state must equal the opening. A BASE-only prediction permits the transaction markers, payer, miner, supply and reconciliation counters and the two transient budget keys. The comparisons below supplement these checks on successful transitions.

| Topic | Rows | Accept | Reject | Frozen fields and independently checked evidence |
|---|---:|---:|---:|---|
| CODE | 52 | 20 | 31 | Exact set of new or edited images, target revisions and named A.k cells |
| CALL | 52 | 27 | 25 | Typed A, B or Q cells, SAT positions and log instruction counts |
| ENV | 42 | 18 | 24 | Directed HAC receipt, asset 1025 positions, diamond counts, ownership and ordered holdings |
| IR | 36 | 17 | 17 | C.k and C or D receipts in state, BASE-only or unchanged state |
| NUM | 32 | 19 | 13 | Directed HAC receipt, marker and full ordered typed vector including U128 and Boolean values |
| LNK | 64 | 35 | 29 | Named image revisions, G and J approval stamps, equalities between typed cells and delivery balances |
| XIT | 66 | 38 | 28 | A, script, D and fallback balances, payer business transfer receipts and completion markers |
| ALS | 51 | 43 | 8 | Byte-valued or absent A.k, L.k, fallback and explicit recipient balances |
| CAP | 55 | 23 | 32 | Ordered P and Q payments, explicit asset counts, storage insertion or deletion, old adjacent key and rebate |
| MAP | 72 | 33 | 39 | Image revision, typed r/q/d cells, occupied map bytes including filler, script, A and fallback balances |
| CLM | 84 | 58 | 26 | Atoms of asset 1025, typed k/g/s/d, claim and fallback balances |
| ENT | 66 | 27 | 39 | Surviving deployment count, delivery balances, payer business debit and directed payment receipts |
| RNT | 88 | 55 | 33 | Typed quota, result and delivery cells on A, quota on B and A's HAC balance |
| PRV | 100 | 64 | 36 | Both named revisions, u/t/v/d, three owner sentinels and business balances |
| FUS | 80 | 48 | 32 | L revision, k/t/a/b, both owner sentinels and business balances |
| RQA | 74 | 56 | 18 | k/g/h and A balance at close, then all four values and the predicted outcome on the adjacent request |
| EVO | 72 | 46 | 26 | A and L revisions, k/a/m and three owner sentinels |
| UPR | 73 | 56 | 17 | k/h/m at close, then all three values and the predicted outcome on the adjacent request |
| RCL | 84 | 33 | 51 | Every present counter, absent U/L/K statuses and the next read's named counter |
| EDT | 72 | 46 | 26 | Closing head, payer, miner, edition, Q/D/G, empty library and fresh audit probe |
| RDR | 78 | 33 | 45 | Closing head, payer, miner, Q/D, empty library and fresh audit probe |
| DBL | 82 | 32 | 50 | Closing head, payer, miner, K/A/B, empty library and predicted next read |
| HND | 80 | 51 | 29 | Closing head, payer, miner, edition, Q/D/G, empty library and fresh audit probe |

## Continuations and limits

- The ordinary focal sample contains 878 accepts and 674 refusals. There are 1,548 METER joins. Four candidates, CODE-006/007 and ENV-001/002, stop at static action topology before the VM. They have a signed attempt, a matching block refusal and no transaction balance, contract-image or status write.
- Three original records are DRAFT. CODE-052 uses its original cache experiment. IR-034/035 use the original meter setup. The supplemental signed siblings in `../contracts/EDITIONS.md` and the constructed kernel histories in `../contracts/KERNEL.md` have their own IDs.
- The original 1,495 MATCH, 58 BLOCKED, one MISMATCH and one INCOMPLETE classifications remain unchanged. The 58 RCL rows rely on seeded D/E images after a deployment refusal. Auditing a counter in that opening still leaves the deployment prerequisite blocked. IR-015 expects 205 and observes 206. IR-036 has no closed D09 policy choice.
- For 305 CHILD and 171 RETRY rows the next opening matches the entire published state or the unchanged rejected parent, including its identity and height relationship. For 230 AUDIT_ACCOUNT rows the only change is the fresh 100 HAC sponsor. The checker requires the audit signer, target, selector, action bytes, fee, tier, gas receipt, charged amount, expected height and preservation of all images, editions, statuses and storage. The typed probe return is checked in `../contracts/harness.rs`. The signed caller pops that value. It cannot be recovered independently from the receipt. The checker reconstructs the RDR and HND quotes from Q and D, and checks the EDT quote and load against edition and gas.
- CAP-015 adds a balance. ENV-017 changes a balance. CODE-015, CALL-034/035 and ENV-041 use an alternate image setup. The checker keeps these six controls separate. In 840 rows no ordinary later candidate follows the focal one. Next-read fields in those rows are checked against persisted values where specified in the table. They carry no claim of a separate signed probe.
- A diagnostic status read supplies its result without a full owner/key pair. A write supplies the key and value without a definitive owner. Read membership and write multiplicity are necessary conditions only. The separately decoded status records identify owners of the committed values. The outer overlay can miss private changes discarded before merge.
- A completed log opcode establishes execution of a log instruction. For example, CALL-042 executes two and CAP-046 executes eight including the discarded branches. This archive does not contain independent complete VM log payloads. Survivor count, owner and bytes still depend on Rust-side collection. The diagnostic trace is a separate execution using the same signed input. The passive overlay and receipts provide independent comparisons where their fields overlap.
- This supplement targets machine-readable consequences of the frozen commitments. The engine tests and topic-specific checks remain necessary for branch-local causality, exact private memory, application invariants and counterfactual prose outside the listed fields.
