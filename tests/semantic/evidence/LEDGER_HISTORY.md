# Additional ledger histories

These controls address the prose examples in [LEDGER-MAP](../../../semantics/review/LEDGER-MAP.md). They supplement the frozen catalog. All IDs start with `CONTROL.LH.` and each names one independent history of signed strict Mainnet candidates on detached parents. The output includes failed attempts and alternative children. A rejected candidate publishes no block. Heights skipped for an age comparison use a new detached bind with the same application state.

## Running the checks

Use a fresh directory for the Rust journals. Run the usual envelope checks and all-frame observation on the resulting packet journal.

```sh
SEMANTIC_OUT=target/ledger-history/run \
  cargo test --release --locked -j1 -p fullnodetest --test ledger_history
SEMANTIC_JOURNALS=target/ledger-history/run/ledger_history.jsonl \
  SEMANTIC_OUT=target/ledger-history/run \
  cargo test --release --locked -j1 -p fullnodetest --test semantic_envelopes
SEMANTIC_JOURNALS=target/ledger-history/run/ledger_history.jsonl \
  SEMANTIC_FRAME_ALL=1 SEMANTIC_OUT=target/ledger-history/run \
  cargo test --release --locked -j1 -p fullnodetest --test semantic_frames
python3 -B tests/semantic/evidence/ledger_history.py \
  ORIGINAL_JOURNALS target/ledger-history/run target/ledger-history/summary.tsv
```

The checker accepts compressed campaign journals with ledger_history at the root, semantic_frames under frames/ledger_history and semantic_envelopes under recheck/ledger_history. It uses the archived semantic_contracts, semantic_assets and semantic_ledger journals from ORIGINAL_JOURNALS to identify the comparison fixtures. The signature checks are performed by strict execution. Python checks the specified packet bodies, signer counts, action order, decoded events, persisted state and typed responses. Focus is the zero-based index of the discriminating candidate within each history. In a cut case this is the later failed transaction. The reference digest covers the primary record digests in listed order.

## What the comparisons distinguish

* **inscription.present, missing and overflow** extend ENV-026 at 812542. The actor signing the transfer and the sponsor are distinct. Starting rights and two entries are supplied. In the same Main invocation that sees the transfer to B, the successful count of zero on q is distinguished from a fault on an absent name. Reading index 1 returns 6263 before index 2 fails on the two-item list. Signed follow-ups check ownership, both ordered pages and both contents, with a false owner control. OBS-002 and OBS-003 already cover similar faults in the LINE family. Here the preceding successful reads, authorizations and fixture follow ENV-026.
* **payload.project, miss and visible** compare a second blob under a successful one-child selection with a top-level blob at the same position. The second message outside the AST still counts. The successful hidden sibling has the two retained selection bitmaps and 80 gas in addition to Main work. The failed read in miss precedes the second selection. Its failed block has no posted gas. The host call is the blob size query at index 1. Signed empty-payload successors distinguish zero from one.
* **author.rebind** deploys both images by signature. Actor P plays the map's main M. Account D is the replacement author and the previous setup author supplies the negative control. The context sequence for Main, external View, nested library View and direct library View is P,C,C,P. All four main and author reads are checked as addresses. The same signed direct external call to the library later fails with the old author and passes with D. A missing author is outside this test.
* **relock.full, reject, cut and young** begin with a signed channel opening. A separate author receives the earlier issuance. P pays 0.01 and retains 100. The checker verifies the opening bills, heights, versions, the 60 and 40 asset positions, fees, issuance burn, interest and channel stock and flow changes. The 41 threshold fails after crediting 40. A successful cut leaves version 2 in place. At age 9999 the attempted relock fails on the left bill and the issue is unattempted. Separate signed children close the remaining round, test the proceeds, and reissue the free serial where possible.
* **currencies.collect, send, receipt, burn and excess** are signed prefix candidates from the same stipulated positive SAT parent. Each pays its own fee. These prefixes isolate the intermediate SAT positions. **full and reject** use the entire ordered transaction, including the final HAC leg. Movement to zero and the burn have distinct receipt entries sharing an action path. Seven SAT burn successfully. At eight the floor fails, leaving all original assets and counters intact. Signed floors on alternative children test the exact SAT balances, with one extra unit refused for every account. A trailing one-zhu payment permits the otherwise guard-only probe. No origin of spendable SAT is established.

## Mint limitation and clock tests

The archived DIA-010 proof fixes VVSBUV and a historical recipient U. That recipient's archived payment is a signed twelve-name batch with a different fee. The available isolated singleton handover did not supply U's signature. The following two families keep that limitation explicit.

* **stamp.parallel** uses the archived 107001 proof and predecessor. P mints VVSBUV to U with bid 8. The signed singleton transfer and inscription use a separate supplied title SSIKZM owned by A with an assumed average of 9. The three-transaction success checks P=92, A=99, B=99, M=9.9, fees 10, miner share 1.9, fee burn 8.1, bid total 693007.2 and average 9. The transferred title and the minted title remain distinct. The wrong-owner failure loses the mint too. A cut after the transfer preserves M=9.8 and B's empty title.
* **stamp.title** begins with a stipulated VVSBUV record, height 899995, A as original and current owner, bid 8 and average 9. This supplied record is synthetic and has no valid proof claim. It exercises the exact singleton VVSBUV transfer, recipient list and push. Without a mint transaction the successful closing P and M are 100 and 9.1. Both families test A attempting to stamp B's title with both signatures supplied. On whole-block failure A can still stamp the original title. After a cut B can stamp it.

On each successful family the age-199 edit is refused. At 200 the signed edit, drop and clean compare the minimum cost with one hundredth less. The last drop restarts the clock. Cleaning clears it, and permits free push in the same transaction, a separate transaction of that block or the next block. INS-032 remains open.

## Replay and coverage boundary

The supplemental set has 24 histories, 135 candidates, 68 accepted and 67 rejected. The 270 quiet and fresh-header replays and the 41 full-block VM frames are joined independently of journal order. For the two accepted fresh-header mints only, the new birth hash and life gene must alter the final digest. The checker requires the envelope journal's specific birth-recomputation record. The envelope target compares both updated smelts, all other application rows and the re-encoded receipt. Seven altered-data controls cover count, nested identity, failed index, burn amount, preserved version, clock and owner.

The primary height controls already cover BLK-021 through BLK-027, DIA-007 and DIA-008, ASSET-001 and ASSET-002, TEX-037 and TEX-038 and the ERA-035 through ERA-054 scenarios. Miner precision appears in BLK-034 and BLK-035. This supplement does not duplicate these threshold trials. All scope restrictions of the primary evidence remain, including the incomplete DIA-010 singleton signature.
