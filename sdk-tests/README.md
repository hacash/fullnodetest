# SDK integration tests

This package runs the protocol-backed Rust SDK surface tests together with the
higher-level `hacash-sdk` flow and action-description suites. The flow suite
covers offline inspect, policy, signature preparation and attachment; the
description suite checks SDK-profile fixture bytes and rejects CALL_ONLY
actions. Both Rust suites and the JS package tests consume the same
[frozen action vectors](../../sdk/tests/fixtures/action-descriptions.json).
`sdk` remains an alias for `next/sdk/core`, while `hacash-sdk` points
to the higher-level facade in `next/sdk`.

Run the full suite from `fullnodetest/`:

```sh
cargo test --locked -p sdk-tests
```

The WASM smoke script uses the sibling SDK's packaged artifact. From
`fullnodetest/`, build it with `../sdk/pack.sh`, then run
`node sdk-tests/scripts/raw_build_test.mjs`.
