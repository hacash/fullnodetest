# Maintaining the semantic integration tests

Read [the frozen acceptance criteria](../../semantics/ACCEPTANCE.md) and [the evidence guide](../../verification/evidence.md) before extending a fixture. The data under `semantics/` and the digest in `baseline.sha256` belong to one edition. Keep any proposed rule change outside that edition.

## Run one target

From the root of `fullnodetest`, choose an unused output directory. A filtered run writes just the selected observations.

```sh
python3 -B scripts/semantic-campaign.py --plan
python3 -B scripts/semantic-campaign.py --only semantic_ledger --out target/one-ledger
python3 -B scripts/semantic-campaign.py --only recheck/ledger \
  --source target/one-ledger/journals --out target/one-ledger-check
```

The complete procedure is in [verification](../../verification/README.md). Use the wrapper for large suites. It captures JSON Lines through a FIFO, writes a Zstandard stream, and preserves the Rust binary digest, arguments, exit code and data digest. Opening a running FIFO in a second process will consume part of the evidence. Wait for the final status in the adjacent JSON file before inspecting a stream.

## Bind a row before observing it

- Use a primary ID exactly once. Names with prefixes such as `ORIGIN.`, `RNEXT.` and `PORTFOLIO.` identify separate observations. A new variant must keep the original input, outcome and qualification addressable.
- Start with the opening, height, signed actions, fee, gas profile, references, programs and authority assumptions. Bind the expected commitment, earliest refusal, metering and next operation separately. Expected economic values must come from the prediction or an independent calculation.
- `Chain::parent(h)` returns the detached parent for a candidate at height `h`. `advance` changes the header binding of a detached snapshot. It does not perform the intervening work, mint rewards or prove reachability. Use `out.snapshot` directly for a true child.
- `signed` takes the transaction type, signers with the principal first, optional full address list, fee, gas byte, timestamp and ordered actions. A non-empty address list includes the principal. The node checks actual wire transactions. Sign an intentional invalidity only after satisfying earlier gates unless ordering is the subject.
- `Chain::execute` returns the execution product, `Chain::block` returns its snapshot and `Chain::run` accepts an existing encoded block. Use the validation helpers when the claim concerns header or transaction admission. Preserve undecodable or statically refused bytes with `admission_failure`.
- Select the focal position structurally. The ledger uses `focal_block()` immediately after the target attempt. Domain readers use explicit history shapes. An earlier or later block with the expected decision is never a substitute.
- Put positive and false assertions on separate siblings of the same opening. Under `verify`, compare the block verdict, returned values, surviving receipt paths, economic positions and the next distinguishing operation. A rejected sibling must leave the opening unchanged.
- Use `note` for typed observations or facts outside the block receipt. Label a missing premise with `blocked`, and an open question or incomplete domain with `incomplete`. Assertions remain active. A panic becomes a recorded mismatch. Every thread that calls `verify` must call `finish()` so the test process reports failures after recording all rows.

```rust
for row in cases("RID") {
    verify(row[0], "BLOCK", || {
        // Build the signed history, assert the specified result, and
        // execute the independent postcondition for this concrete row.
        check_history(&row);
    });
}
finish();
```

The example shows the loop structure. Each domain supplies its own history builder. `support.rs` contains shared funding, construction, publication and evidence helpers. `meter.rs` observes disposable drafts. `semantic_frames.rs` separately observes whole candidate execution. `observer.rs` records storage operations without access to private VM state.

## Extend the campaign

Register every new target, smoke case, ignored grid and input dependency in [semantic-campaign.py](../../scripts/semantic-campaign.py). Use `--build-only` to compare the complete compiled Rust test list with the execution plan. A producer must finish and close its journal before a dependent reader starts. Add a reader to [audit.py](evidence/audit.py) and an index link in [assurance.py](evidence/assurance.py) where applicable. Include deliberately wrong controls and verify that each reader detects the wrong field. Preserve the first observations and explain any correction to fixtures or instrumentation.

