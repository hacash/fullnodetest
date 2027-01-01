# Scope of the contract histories

From the fullnodetest directory, keep assertions enabled and run

```sh
python3 -B tests/semantic/evidence/contracts_scope.py JOURNALS OUT.tsv
```

The checker reads `semantic_contracts`, `semantic_witnesses` and `origin/semantic_contracts` as JSONL or JSONL compressed with Zstandard. It joins the 1,555 frozen predictions by ID. Each output row starts with `id`, `scope` and `reason`. The scope flags describe what the evidence supports. They do not reclassify the original verdict or extend the original reach. A direct row has no additional exception identified by this review. The [trace checks](CONTRACT_TRACES.md) still apply, including their limits. This review does not establish policy approval, historical occurrence or a full trace of private VM memory.

## Reproducing the shared deployments

The base campaign excludes the six tests named `signed_origin_*`. Run those separately with a fresh output directory.

```sh
SEMANTIC_OUT=JOURNALS/origin cargo test --release --locked -p fullnodetest --test semantic_contracts -- signed_origin_
```

The tests use the same fixture constructors as the original histories. They record the deployments, initial calls and separate opening digests for CLM, RCL, PRV, MAP, DBL, RDR, EDT and HND. Across 135 setup groups, 171 signed candidates accepted and eight D/E deployment attempts failed. These are setup observations. The primary predictions and their original journals remain separate.

The checker selects the setup by the frozen profile or policy, checks each setup packet and joins 652 primary histories to these records. It also checks the origins of all 3,120 CLAIM, 2,430 RECALL, 528 MAPCELL and 384 PROVIDER records. The 6,462 auxiliary histories share their opening checks with the primaries. For a two-endpoint RECALL record the candidates are siblings. Other auxiliary histories require a complete sequence of committed parents before their final attempts. These checks concern linkage and decisions. They do not rerun the large interval sweeps or replace their own evidence.

## Reading the crosswalk

The `source_line`, `witness_line` and `origin_line` fields are one-based. SHA-256 covers the full corresponding decompressed line including its newline. The zero-based `focal` position follows the primary selector. An `ORIGIN.` prefix selects the separate journal. Other origin IDs refer to the main contract journal. The `deployment` hash is the last accepted setup candidate, which can include initialization or a prior payment. The `keys` column lists exact raw keys changed between this setup and the next opening. `signed_prefix` counts later accepted candidates before the focal one. All 809 intermediate steps are linked by block hash, height, child identity, publication digest and full state.

| Adjustment | Primary rows | Evidence boundary |
|---|---:|---|
| exact | 109 | Full state and identity agree at the setup boundary. |
| funded | 1,220 | Signed setup followed by controlled HAC balances. Listed accounts and amounts are checked. |
| SAT | 6 | CALL-047 through CALL-052 insert four 100 SAT positions. Mainnet funding remains conditional. |
| asset opening | 7 | ENV-036 through ENV-042 assign serial 1025, holdings and counters after deployment. |
| seeded D/E | 58 | Signed RCL setup reaches six contracts. The focal opening additionally injects two records, editions and counters. |
| none | 152 | No earlier contract image is present. A deployment can still occur in the candidate itself. |
| draft | 3 | The primary has no ordinary focal packet. |

All parents are detached fixtures. A matching predecessor hash alone would miss fixture changes. In particular, every shared setup has a funded or seeded boundary. For MAP with a prior payment there is also an explicit script funding step between deployment and payment. ENV initial asset metadata, balances and supply are checked even when there is no earlier contract. For ENV-016 and ENV-023 through ENV-031, the checker compares mint records byte for byte with the [smelt fixture](../contracts/env_mint.tsv) and verifies the assigned ownership index, reverse list, counts and inscriptions. The fixture supplies mint history. It does not prove the assigned owners acquired those diamonds on chain.

For RQA, UPR and EVO, `graph` identifies the corresponding node history. Eighteen RQA cases reach the same service projection in another order. The checker replays the primary's own edge sequence and compares status, holdings and contract records at the node. These histories need not have identical fees, transaction markers or miner balances.

## Authorization and execution

- Each entry in `approvals` begins with transaction slot, contract nonce and old and requested revisions. The checker prices all 478 attempted edits from their encoded body lengths. It reconstructs the old local and inherited method domain for admitted edits and selects Change (G) or Append (J). A newly local signature can mask a parent. The checker found 167 such edits. It independently merges installed records, including untouched ABI bytes, declaration order and libraries, then compares the complete staged bytes and edition. The 412 installed edits include 92 in blocks that ultimately failed. Only 320 revision advances published. Another 37 edits stopped after entering the approval, four lacked the selected approval and 25 stopped earlier.
- For 35 edits the two old approval bodies are identical. Another 97 have different bodies consistent with the same recorded lengths and host-site opcodes. Labels `same-body` and `same-sites` qualify the evidence even when the approval rule yields a unique prediction. The archived frame does not carry a definitive selected-hook ID. Exact private cache invalidation and the instant of a cold-load decision also remain inferred.
- The checker binds 4,869 call or replacement sites in 1,227 focal candidates. `dispatch` records transaction slot, site ordinal, target, effect and predicted code-provider/context pair followed by selector. Numbers are the fixture's contract nonces. Long hex strings identify other addresses. M and S stand for Main and script contexts. E, V and P denote Edit, View and Pure. A suffix beginning with `!` identifies a stop before an ordinary child frame. Other sites can still fail within a child, during result conversion or at a later entry boundary.
- The ordinary dispatcher reads signed operands and the records visible at this transaction. It follows the selected provider's libraries and uses the retained context for borrowed or inherited code. It checks first-match lookup, visibility, entry restrictions, effect restrictions and child frames by code length, PCs and recorded opcodes. A CODE_CALL replacement has no caller resumption. The permission and owner labels are predictions checked against observed behavior. Private search visits, live workspace identity and skipped code do not appear in a receipt. IR, ENT and XIT calls have dedicated raw-program and typed-return checks. There is no independent general IR compiler here.
- `extensions` lists 4,154 recorded ordinary host sites. Each item gives the slot and ordinal, predicted Main, Script or Abst role, depth, effect, context, opcode and immediate. A plus means a resumed site. A minus indicates no resumption and can include a business failure after dispatch. In particular, host return values in ENV depend on the Rust query assertions. ENV-042's identical Deferred bodies cannot establish their own invocation order by length or opcodes alone. An observed registration return cannot reveal every saved queue state.

## Storage and remaining exceptions

Every visible changed status cell must consume a successful SPUT of that transaction with the predicted owner, exact key and typed value. Of 3,165 completed SPUT sites, 2,278 have such overlay changes. The checker found 437 changes undone by an observed rollback, 184 changes left unpublished on rejection and 1,657 frozen changes. The latter include repeated changes. The 1,433 durable cells in `changes` are distinct differences per focal candidate between its opening and published end. Another 887 completed sites have no separate changed-cell record. They can include same-value stores, coalesced writes and discarded private layers. The archive cannot partition those categories reliably. The 3,351 ordinary SGET results are checked against the inferred owner's possible values, including earlier writes. Their operands do not expose a definitive key. Completed log sites do not prove the surviving log payloads.

The original split remains 1,495 MATCH, 58 BLOCKED, one MISMATCH and one INCOMPLETE.

- RCL D/E inherit U while U references L outside the parent list. The signed deployment refuses this. Adding L also fails when L is upgradable. The accepted control uses a locked L and an enlarged parent list. It matches the business transaction payload, outcome, gas or error, and named closing cells. It changes the frozen prerequisite and cannot clear the block.
- IR-015 still predicts 205 and observes 206. The [sibling controls](../contracts/EDITIONS.md) isolate the jump check. CODE-052's same-edition replacement inside one transaction remains a draft. Fresh signed siblings establish a different condition.
- IR-034 and IR-035 have separate [signed headroom controls](../contracts/KERNEL.md). The primary entries remain drafts. IR-036 shows actual settlement of 19 and leaves the choice between charging 19 and retaining 20 open.
- Follow-up records with an added audit account, balance change or alternative deployment are identified separately. See the [signed probes](HVM_PROBES.md) and [revision controls](REVISION.md) for independent later experiments. No later experiment can reconstruct discarded private state from a published tip.
