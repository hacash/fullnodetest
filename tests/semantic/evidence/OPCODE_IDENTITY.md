# Signed opcode identity

The [frozen catalog](../../../semantics/catalog/opcodes.tsv) names 190 byte values and gives their declaration sites. Its omissions leave 66 unassigned bytes. The earlier `OPCODE.xx` packets check registration. The supplementary [Rust target](../../opcode_identity.rs) supplies signed examples for each byte, including static refusals. The concrete examples and their expected results are additional conformance oracles. The catalog alone makes no prediction for every operand, context, price, or possible program.

## Reproduce

Run from fullnodetest. Use a fresh supplement directory. Let each process finish before opening its output. A campaign can supply the same files as completed Zstandard archives.

```sh
D=target/opcode-identity/example
J=../outputs/consensus-semantics-verification/journals
SEMANTIC_OUT=$D cargo test --release --locked -p fullnodetest --test opcode_identity -j1
SEMANTIC_JOURNALS=$D/opcode_identity.jsonl SEMANTIC_FRAME_ALL=1 \
  SEMANTIC_OUT=$D/frames/opcode_identity cargo test --release --locked -p fullnodetest --test semantic_frames -j1 instrumented_blocks
SEMANTIC_JOURNALS=$D/opcode_identity.jsonl \
  SEMANTIC_OUT=$D/recheck/opcode_identity cargo test --release --locked -p fullnodetest --test semantic_envelopes -j1 validate_envelopes
python3 -B tests/semantic/evidence/opcode_identity.py "$J" "$D" "$D/opcodes.tsv"
```

The reader uses `semantic_access` from the frozen run. It joins full packets, passive frame observations and both replay controls by ID and candidate ordinal. The lines in the report are one-based decompressed lines and may change with test scheduling. The packet digests include the trailing newline.

## Oracles and observations

The candidate at height 900000 contains a Type 3 transaction with an ordinary transfer of byte value plus one zhu, followed by a Main call. Both the accepted and rejected siblings have the same parent and payment. The ledger checks exact receipt legs, miner income, payer fees, gross gas, net gas and posted balances, or an unchanged parent on rejection. For SDEL the same-height deletion returns 1,048 units. Synthetic starting funds and height select a detached fixture. The node performs signing checks, block execution, publication and reopen. The reader binds the wire bytes and public-key address. It does not independently reimplement signature verification.

* [Value examples](../opcode_identity/values.tsv) and [contract methods](../opcode_identity/contracts.tsv) use decimal immediates and the frozen mnemonic map. The `@` token marks the instruction. The checker walks instruction boundaries including buffer payloads. After the expression, a read-only TxMainAddr yield exposes the entire operand stack. The code checks each type and value and stops at the final assertion in the sibling with one inverted test. The VM also checks explicit Nil and empty Bytes separately. Containers are observed through scalar projections or subsequent reads. The six FIN examples use the indicated frozen [finance rows](../../../semantics/catalog/finance.tsv).
* The 21 method cases deploy a parent, library and receiving contract in a preceding signed block. Distinct returned markers expose the selected provider. CODE_CALL leaves the old continuation unresumed. The storage cases check physical status or rental bytes including live and revival credit. The four log cases repeat the identical accepted candidate with only VM logs and Main returns selected and check the exact retained topics, data and path.
* [Control examples](../opcode_identity/control.tsv) exercise branch offsets, status, traps and entry returns. The signed failure must stop at the specified instruction. In the RET pair true first produces a Main Revert. The unhandled refusal reaches the enclosing block as a Fault. ERR, ABT and NT have intentional terminal failures and a separate admissible comparison program. No successful execution of those three instructions is claimed.
* Each of the eleven IR examples executes a valid IR envelope and a false sibling. The reader calculates the expected lowered bytes, including label-relative offsets, for these specific fragments and compares the full executed programs. A third signed sibling sends the marked IR node as a raw instruction and must fail validation before a frame enters. The 66 unassigned bytes likewise require the byte-specific InstInvalid fault, zero VM work and a successful NOP comparison. This covers the current edition only.

## Reading a row

`target_position`, `accepted`, `rejected` and `extra` are zero-based local block positions. `target_pc` counts bytes in the marked raw body or in the source IR. `stack` lists values from bottom to top, using t, f, n, b followed by hex, and width-prefixed integers. `control` gives the failure and the executed trap location when available. `qe_lines` lists quiet then re-enclosed journal lines for each block. Quiet execution uses the original bytes with receipts off. Re-enclosure preserves transaction bytes under a new header. The checker compares the primary outcomes, parent and post-state digests, errors and available gas.

The 256 rows cover 551 candidate attempts, including signed setups, log repetitions and differential controls. There are 1,102 quiet and re-enclosed checks. These totals include repeated inputs and do not add primary predictions.

| Observation | Bytes | Evidence |
|---|---:|---|
| yield | 34 | Target host or service yield and downstream result |
| yield+log | 4 | Target log yield and retained VM receipt |
| result | 124 | Straight-line signed expression and typed stack projection |
| result+meter | 3 | Same projection with an additional omission control for NOP, ROLL0 or BURN |
| flow | 11 | Executed branch, return or successful guard paired with a refusal |
| terminal-rejection | 3 | Expected terminal failure with an admissible comparison |
| lowered | 11 | Matched IR expansion, control outcome and raw refusal |
| static-rejection | 66 | Unassigned byte rejected before VM entry |

A passive frame exposes entries, yields, resumptions and stops. It has no per-instruction stepping between these events. The straight-line and flow checks infer internal steps from the authenticated program, boundaries, reachable outcomes, typed observations and traps. A passing row establishes that example and its controls. It provides no general proof of equivalence across instruction implementations or of all subcodes, alternate contexts or historical eras.
