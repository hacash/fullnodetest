# v5 Transaction Admission Guards — Support Report (Rebuilt)

> This file is a **rebuilt placeholder**: the original report was never committed, and
> `include_str!` together with the `runner_limitations_are_tracked_in_report` test
> require this file to exist and to register all case IDs.
> Statuses reflect the current source tree (`cargo test --lib v5_tx_admission_guards` all green).

## Case registry

| Case ID | Content | Status |
|---|---|---|
| V5.TX.ADMISSION.ONLYINSERT.1 | `only_insert_txpool=true` submission mode: txs enter the pool only / expected block-packing behavior | Pass |
| V5.TX.ADMISSION.BAD_SIG.1 | Bad-signature transactions rejected | Pass |
| V5.TX.ADMISSION.AUTO_SIGN.1 | Runner auto extra-signer guard (no more "Signing failed for auto extra signer") | Pass |
| V5.TX.ADMISSION.RAW_REPLAY.1 | Raw-transaction (SubmitLastRawTransaction / MutateLastRawTransaction) replay protection | Pass |
| V5.TX.ADMISSION.MALLEABLE_SIG.1 | Signature malleability: a same-transaction-variant signature must not enter the pool twice | Pass |
| V5.TX.ADMISSION.MULTI_ACTION_SIGNER.1 | Multi-action signer (StdTransaction::new_by(3, …)) construction path | Pass |
| V5.TX.ADMISSION.FEE_ORDER.1 | Fee ordering of low-fee transactions | Pass |
| V5.TX.ADMISSION.GAS_BOUNDARY.1 | gas_max boundaries (0 = preserve_zero_gas / DEFAULT_GAS_MAX / BuildTransactionRawGas) | Pass |
| V5.TX.ADMISSION.TIME_BOUNDARY.1 | Time-boundary admission | Pass |
| V5.TX.ADMISSION.NONCE_RACE.1 | Nonce race (runner gap registered as RUNNER_API_REQUIRED, negative assertion registered) | Registered gap |
| V5.HARNESS.BLOCK_ORDER.1 | Receipt and block-order assertions | Pass |
| V5.HARNESS.STORAGE_ASSERT.1 | Storage assertions | Pass |
| V5.HARNESS.CUSTOM_ASSERT.1 | verify_custom_assertion custom assertions | Pass |
| V5.HARNESS.NO_AUTO_SIGN.1 | Test harness does not auto-sign (GENESIS_ADDR never appears in the runner) | Pass |

## Known runner limitations (registered)

- `NONCE_RACE.1`: the runner has no dedicated driving API for nonce races; the related
  error code `RUNNER_API_REQUIRED` is registered in the runner, and this report
  persists the gap.
