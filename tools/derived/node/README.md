# Two independent node examples

[Mirror](../mirror/src/lib.rs) uses chain ID 7718 and regenerates the Hacash
action list locally. [Node](src/lib.rs) uses chain ID 7717 and adds action
2561 from the [wallet](../wallet/src/lib.rs). Each has an independent Cargo
workspace and lockfile. Both use the same [genesis and launch preset](../preset.rs).
Mining templates are dev dependencies.

Run from the parent of the repositories.

```sh
cargo test --locked --manifest-path fullnodetest/tools/derived/mirror/Cargo.toml --test network
cargo test --locked --manifest-path fullnodetest/tools/derived/node/Cargo.toml --test network
```

The [shared tests](../network.rs) submit signed transactions via HTTP, forward
them over P2P to a block producer, sync a peer and check state, height and replay
after restart. They also cover diamond proofs, bidding, reward, difficulty,
storage identity and historical exceptions.

## Local pair

Set GENESIS_ADDRESS to the same public account address in both terminals.
Genesis credits it with 10 HAC. Supply a data directory, genesis address,
P2P port, HTTP port (zero disables HTTP) and optional bootstrap peers.
The examples listen on loopback with discovery and stable peer caching disabled.

```sh
cargo run --locked --manifest-path fullnodetest/tools/derived/node/Cargo.toml -- ./local-a "$GENESIS_ADDRESS" 38471 38481
cargo run --locked --manifest-path fullnodetest/tools/derived/node/Cargo.toml -- ./local-b "$GENESIS_ADDRESS" 38472 38482 127.0.0.1:38471
```

Use `curl http://127.0.0.1:38482/v2/status` for chain ID, height and peer
count. Stop with Ctrl+C. For block production use the integration tests.
Use separate directories and ports when switching to mirror.

The preset inherits the Hacash reward, ASERT transition at 738654 and initial
difficulty 0xe9cfffff. Each chain uses its own anchor, checks parent difficulty
and reward addresses from block one, and applies current proof encoding and
diamond transaction positioning. Mainnet duplicate transactions, early
self-transfer exemptions and the temporary FitSH suspension do not apply.
