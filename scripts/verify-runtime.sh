#!/usr/bin/env bash
# Build the reusable libraries without a host, then mount only the alternate test driver.
set -euo pipefail
cd "$(dirname "$0")/../.."
scratch=$(mktemp -d)
trap 'rm -r -- "$scratch"' EXIT
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$scratch/target}"
unset HARDENING_FULLNODE_ROOT
copy_sources() {
    tar --exclude=.git --exclude=target --exclude=node_modules -cf - "$@" | tar -xf - -C "$scratch"
}
copy_sources base protocol kit
for name in base kit; do
    (
        cd "$scratch/$name"
        cargo check --locked --workspace --all-targets --all-features "$@"
        deps=$(cargo tree --locked --workspace --all-features --target all -e normal,build --prefix none "$@")
        if grep -E '^(p2p|tokio|axum|runtime-tokio|http-axum|async-std|smol|runtime-async|async-executor|futures-executor) v' <<<"$deps"; then
            echo "Concrete backend found in $name" >&2
            exit 1
        fi
        echo "$name builds without a host runtime"
    )
done
copy_sources fullnodetest/scripts/test-workspace.py fullnodetest/kit-tests
cd "$scratch"
runner=fullnodetest/scripts/test-workspace.py
deps=$(python3 "$runner" kit tree --locked --workspace --all-features -e normal,build,dev --prefix none "$@")
if grep -E '^(tokio|axum|runtime-tokio|http-axum|p2p) v' <<<"$deps"; then
    echo "Unexpected host dependency in alternate runtime tests" >&2
    exit 1
fi
python3 "$runner" kit test --locked --workspace --all-features "$@"
