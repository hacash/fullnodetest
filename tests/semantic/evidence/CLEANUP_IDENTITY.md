# Signed cleanup identity controls

This supplement tests the identity and order left ambiguous by identical programs in [the hook timeline](HOOK_TIMELINE.md). It retains the primary evidence and its limits. A sibling can expose its own execution context or force an attributable error at a chosen position. It does not add a field to an earlier trace.

## Reproduce

Run from the root of `fullnodetest`. Set `ORIGINAL` to a completed campaign journals directory with `semantic_receivers` and `semantic_frames`. Use a fresh output directory for each run. Complete each producer before starting a reader.

```sh
D=target/cleanup-identity/example
mkdir -p "$D/frames/cleanup_identity" "$D/recheck/cleanup_identity"
SEMANTIC_OUT="$D" cargo test --release --locked -p fullnodetest --test cleanup_identity -j1

SEMANTIC_JOURNALS="$D/cleanup_identity.jsonl" SEMANTIC_FRAME_ALL=1 \
  SEMANTIC_OUT="$D/frames/cleanup_identity" \
  cargo test --release --locked -p fullnodetest --test semantic_frames -j1

SEMANTIC_JOURNALS="$D/cleanup_identity.jsonl" \
  SEMANTIC_OUT="$D/recheck/cleanup_identity" \
  cargo test --release --locked -p fullnodetest --test semantic_envelopes -j1

python3 -B tests/semantic/evidence/cleanup_identity.py "$ORIGINAL" "$D" "$D/identity.tsv"
```

The reader accepts completed JSON Lines or their `.zst` archives. It also supports a single directory with all three output streams. Only the supplemental frame and Q/E streams use the nested paths above. Journals are joined by ID and block index. The checker independently expands the primary schedules, signed program operands, counter values, expected actor sequence, transfer arguments, false controls, post-state maps and signed reads. It requires both the original receipt-free replay Q and synthetic-header replay E for every block. The Rust engine verifies the signatures. The Python reader checks the encoded transaction fields and the one-signature layout.

## What the four control families establish

### BASE

`CONTROL.CI.BASE.057` through `.064` redeploy and fund the original CBK pairs before replaying their original payment. Both full candidate records and both full-block frame records must equal their archived counterparts. These eight histories reuse the original principal, funding key, miners, programs, fee, gas tier and detached parent conventions. The funded setup at 899999 is a real signed block. As in the primary tests, the detached principal balance is then reset to 100 HAC for the 900000 payment.

### STOP

`CONTROL.CI.STOP.nnn.iii` contains up to sixteen signed alternatives starting at zero-based cleanup position `iii` in CBK-`nnn`. Each alternative starts at the original payment opening. The programs, balances, pair count, registration order and all END-only cleanup bodies are preserved. The timestamp and remaining execution budget differ.

For p pairs and n additional intent registrations, the pre-drain cost is `198p + 34n`, plus `49(p+1)` for Batch. Each settled cleanup consumes 81 compute, an END and its base. To inspect zero-based position i the program spends `18008 − pre-drain − 81i` additional compute before the first payment. Batch prepends stack-neutral arithmetic to its existing Main. Direct uses an extra Main, accounting for its 49 compute. When Direct has less than the needed overhead, the original failing position is already exposed and the extra Main is omitted. The loop groups eight arithmetic operations per branch to keep its extra resource consumption below the resource ceiling.

The checker requires i earlier completed positions, the next END with Nil, then compute error 401 at the predicted cost and the predicted contract in the full-block error chain. Exactly 1,133 positions are tested, including the observed bodies whose base did not settle. Each failure must leave the opening unchanged. The actor at position i is predicted by reversing the registration sequence. The address comparison uses the reported failure owner. The Rust test additionally compares the disposable diagnostic replay to that prediction.

This establishes a terminal owner at each matching position of a **separate** signed execution. The extra arithmetic changes available compute and can change resource usage. Repeated invocations of the same owner are not distinguished by address alone. A successful original END-only body still carries no independently observable owner or captured ID.

### ORDER

`CONTROL.CI.ORDER.nnn.kkk` preserves the original pair count, addresses and direct or Batch transfer order. It restricts additional one-byte intent kinds to an ascending interval of up to sixteen starting at `kkk`. Each position's expected 21-byte owner and one-byte kind is loaded into transaction-global memory from the signed Main. Kind zero marks an unbound cleanup. Direct gets an additional Main before the direct actions. Every contract uses the same checking cleanup program and exposes a read method. The signed setup is the payment block's exact parent, without the BASE balance reset.

A cleanup reads its actual context via NTENV 1 and its binding and kind via NTCTL 26 and 28. It compares those bytes to the next signed expectation and returns true on mismatch. On success it stores that ordinal under the same key in the current contract's status. Each seven-block record contains the following candidates.

1. Deploy and fund all pairs.
2. Change the expected owner of the first cleanup.
3. Change the highest bound kind.
4. Replace the final unbound slot with a bound kind.
5. Submit the correct sequence.
6. Read all written positions from the accepted child, deliberately reversing the last verdict.
7. Read the same positions from that same child with the correct verdict.

All three bad orderings must stop at their respective mismatch. The reader checks every actual typed context, binding, kind, global read, status write and return, the final status maps and both child reads. The 64 records cover 2,032 successful cleanup positions, including the repeated unbound positions. Fourteen records reuse complete signed block sequences across schedules with overlapping intervals. The 50 distinct sequences cover 1,556 positions. The segmented programs test all selected kind values, including 128. The segmentation changes queue length, numeric handle allocation, compute, code size and writes. It cannot identify a hidden numeric handle in the original full-width run.

### GATE

`CONTROL.CI.GATE.plain`, `.lock`, `.payable`, `.main` and `.group` exercise the common mechanisms behind HOOK-033 through HOOK-035, HOOK-047, HOOK-050 and HOOK-051, and CBK-003, CBK-010 and CBK-015. These are new configurations with a separate principal. The two scripts W1 and W2 have identical witnesses and programs but distinct committed library lists. C1 supplies the same program for both Permit and Payable to children C2 and C3. The script path checks witness, kind 14 and Nil. Both paths compare the actual context, counterparty and HAC bytes to signed expectations. The synchronous hooks register one cleanup per receiving context using memory initialization. The children inherit the checking cleanup and read method from C1.

Plain runs W1→C2, W2→C3, C2→C3, C3→C2 and then drains C3 before C2. The restoration histories first lose the plain attempt at the second script, second Payable, Main return or enclosing two-child group. The retry reverses each pair of payments. It requires the global counter to be absent, reuses both proof registrations, initializes both receiver memories afresh and drains C2 before C3. Both context-local writes and the absence of those writes at the provider and opposite child are checked by signed reads.

Each history contains one setup, three recursive attempts, ten independent wrong-owner expectations, the correct payment, and two read siblings. The recursive attempts request C2→C3 from the first script, first Payable and first Permit. All three must stop with ActDisabled at the actual callback owner, with no nested host transfer response. An ordinary resumed Main can issue the same transfer. These controls do not establish the hypothetical third entry in HOOK-037.

## Reading the table

`id` identifies the supplemental record. `reference` names its primary schedule or related mechanisms. `axis` identifies the position interval, kind interval or recovery mode. `positions` counts the checked terminal owners for STOP and the successful sequence for ORDER and GATE. BASE records carry no new positions. `owners` lists deployment nonces as C numbers and scripts as W numbers. ORDER appends the bound kind in decimal after a slash. The block and frame counts include signed setup and all negative siblings.

`same_blocks_as` gives the first lexicographic record with the same ordered block hashes. The reader checks 151 records representing 137 distinct ordered block sequences, with 1,682 recorded candidate attempts. It fingerprints each primary and frame journal line, and combines the Q then E line digests in candidate order. Six negative data controls must reject changes to terminal owner, position, kind, postcondition polarity, script context and recursive site. No test imports a block into a live chain or asserts historical mainnet reachability.

