# Independent Rust consumers

Each directory has its own Cargo root and lock. Run `bash fullnodetest/tools/derived/check.sh`
from the repository parent for the parameter, wallet and host examples.
The offline checks use cached Cargo dependencies, the wasm32-unknown-unknown
target, Node.js and wasm-bindgen CLI 0.2.100. To run the network fixtures,
follow [node/README.md](node/README.md).

- [parameters](parameters/src/main.rs) selects HVM without default features.
  It checks fee and budget bytes, activation boundaries and the upgrade ID.
  The ordinary tree excludes vmwire, code generation and both executors.
- [actions](actions/src/lib.rs) defines action 2561 once. Only the node
  selects its execution feature. [wallet](wallet/src/lib.rs) defines the
  allowed combinations, field descriptions and authorization. Its JS check
  reuses the Rust signature fixture after comparing the complete draft,
  review and digest. The network fixtures submit a signed transaction from
  this wallet and verify the resulting state.
- [hvm](hvm/src/lib.rs) compiles and packages a contract without the SDK
  or a VM. The review feature adds the offline SDK. The execute feature
  selects a third-party devchain with the protocol mainnet feature disabled.
  The combined build exercises both features together. Host 0x07fe returns
  height 17 on chain 7717 and round 29 on chain 8828. Host 0x06fe consumes
  a big-endian u16 and u8. The active interface revision is selected outside
  contract bytes, and missing calls or version mismatches block deployment.

For the same tests from a delivered component bundle, see the
[workspace guide](../../WORKSPACE.md).
