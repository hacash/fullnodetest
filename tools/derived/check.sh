#!/usr/bin/env bash
# Run each consumer as an independent Cargo root before enabling shared features.
set -euo pipefail
cd "$(dirname "$0")"
normal_tree() {
    cargo tree --locked --offline --manifest-path "$1/Cargo.toml" --features "$2" \
      -e normal --prefix none --format '{p} {f}'
}
reject() {
    local tree=$1 pattern=$2
    if grep -E "$pattern" <<<"$tree"; then
        echo "Unexpected ordinary dependency or feature" >&2
        exit 1
    fi
}
reject "$(normal_tree parameters '')" '^(vmwire|hvm-exec|hvm-codegen|rv64) '
cargo run --locked --offline --manifest-path parameters/Cargo.toml
reject "$(normal_tree hvm execute)" '^protocol .*mainnet'
reject "$(normal_tree hvm '')" '^(hvm|hvm-exec|rv64|node|db|engine|hacash-sdk) '
reject "$(normal_tree hvm review)" '^(hvm|hvm-exec|rv64|node|db|engine) '
reject "$(normal_tree wallet '')" '^(hvm|hvm-exec|rv64|node|db|engine|hvm-codegen) |^protocol .*execute'
for feature in '' review execute execute,review; do
    cargo test --locked --offline --manifest-path hvm/Cargo.toml --features "$feature"
done
cargo test --locked --offline --manifest-path wallet/Cargo.toml
wallet/verify.sh
