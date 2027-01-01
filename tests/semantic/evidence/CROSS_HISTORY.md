# Signed histories for the CROSS economic examples

The [CROSS worksheet](../../../semantics/review/CROSS.md) contains sixteen derived MODEL histories. The [Rust target](../../cross_history.rs) executes each as a distinct `CONTROL.CROSS.X1` through `CONTROL.CROSS.Y8` record. All economic transactions are authorized Type 2 transactions paying one HAC. Each record ends with a separate signed Type 3 read from the focal result, funded by M. Another miner takes the reader block, which cannot change the original candidate or its parent.

## Reproduce

Run in fullnodetest with fresh output paths. Complete each producer before opening the files. The Python reader also accepts completed `.jsonl.zst` archives with the same directory layout.

```sh
J=../outputs/consensus-semantics-verification/journals
D=target/cross-history-example
SEMANTIC_OUT=$D cargo test --release --locked -j1 -p fullnodetest --test cross_history
SEMANTIC_JOURNALS=$D/cross_history.jsonl SEMANTIC_FRAME_ALL=1 \
  SEMANTIC_OUT=$D/frames/cross_history cargo test --release --locked -j1 -p fullnodetest --test semantic_frames instrumented_blocks
SEMANTIC_JOURNALS=$D/cross_history.jsonl \
  SEMANTIC_OUT=$D/recheck/cross_history cargo test --release --locked -j1 -p fullnodetest --test semantic_envelopes validate_envelopes
python3 -B tests/semantic/evidence/cross_history.py "$J" "$D" "$D/cross.tsv"
```

## Boundaries and choices

* The X accounts are seeded with the specified opening balances. C has no HAC. In the X2 continuation B sponsors a kind 18 receipt from C. C signs both attempted transfers, 41 atoms and 40 atoms, from the same published parent. M sponsors the X1 reissue attempt because A cannot pay the new price. X7 captures the earlier successful I, the failing J and the unmodified J from X2 as an independent sibling. X8 also submits the augmented I alone.
* The Y fixture seeds four earlier normal diamond rights, birth metadata and reverse indices. No mint or historical proof is claimed. The symbols x, y, z and w map to TWWWWW, YWWWWW, UWWWWW and IWWWWW. Entry p and entry n are single ASCII bytes of type 1. At H−200 a signed push by A creates p. A starts that prior block with 13 HAC and pays its fee, leaving exactly 12. A separate earlier miner leaves M at 10. The fixture advances untouched state across gaps without generating the intervening blocks. Y3 tries the identical signed append at H+199 and H+200. Y4 submits it at H+1. Y6 attempts another inscription at H+1 to check cooldown.
* The 50 signed candidates include setups, repairs and reads. The 16 focal decisions comprise seven acceptances and nine refusals. The 100 quiet and re-enclosed rechecks and 81 VM read results are supplementary measurements. These examples do not add primary cases or demonstrate mainnet reach of their seeded openings.

## Audit and output

The Python reader pins the complete worksheet, rechecks seven component examples from the original asset archive, reconstructs every economic action and signer set and replays the passive overlay against the original opening. The node checks the signatures. The reader also compares the transaction bytes, public-key identities, attempted prefix, first failure, ordered postings, registry, channel fields, diamond and reverse-list writes, mint counters, reward, fees, burns and published receipts. The probe program must agree with the full-block observer and return the required metadata, holdings or ordered title and inscription results. All joins use the record ID and local block ordinal.

The opening and closing columns list A, B, C, M in zhu for the focal block. Position B is the atom count in X or diamond count in Y. Position C is the asset balance in X. The temporary count tracks open channels in X and diamonds with inscriptions in Y. It includes failed work. The published count and all monetary columns describe only the focal publication. In Y7 the overlay shows the tentative clear and counter changes before the debit fails. Rejection preserves the entry and ownership and posts no burn. In X4 I leaves only 99,999,999 zhu after locking, so J never runs.

The checker was also exercised on independently shuffled compressed streams. Changing a starting balance, floor, predecessor, elapsed height, temporary counter write or host result caused the check to fail.
