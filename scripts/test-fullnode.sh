#!/usr/bin/env bash
set -euo pipefail

repo_root="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd -- "$repo_root/fullnodetest"
contracts="$PWD/fullnode-tests/python"

cargo test --locked -p fullnode-tests "$@"
cargo test --locked -p fullnode-tests --features testsleep --test suite "$@" -- suite::worker

# Run each host feature combination in a separate Cargo invocation.
for features in '' mining http-api http-api,mining; do
    cargo test --locked -p fullnode-tests --test host --no-default-features --features "$features" "$@"
done

if [[ "${FULLNODE_OPENCL:-0}" == 1 ]]; then
    cargo test --locked -p gpu-tests --features opencl "$@" -- --ignored
fi

# Test the assembled router in an isolated memory node without P2P.
(
    cd -- "$repo_root/fullnode"
    target_dir="$(cargo metadata --format-version 1 --no-deps --locked |
        python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
    cargo build --locked -p fullnode --bin fullnode --no-default-features --features tokio-host,http-api "$@"
    python3 "$contracts/api_contract.py" "$target_dir/debug/fullnode" --without-mining
    # A second consumer may enable mining in the shared API crate. The host
    # still owns the route set, including its OpenAPI and capability listings.
    cargo build --locked --no-default-features -p fullnode -p fullnode-api \
        --features fullnode/tokio-host,fullnode/http-api,fullnode-api/mining "$@"
    python3 "$contracts/api_contract.py" "$target_dir/debug/fullnode" --without-mining
    cargo build --bin fullnode --locked "$@"
    python3 "$contracts/api_contract.py" "$target_dir/debug/fullnode"
    python3 "$contracts/p2p_contract.py" "$target_dir/debug/fullnode"
    python3 "$contracts/memory_profile.py" "$target_dir/debug/fullnode"
    python3 "$contracts/receipt_restart.py" "$target_dir/debug/fullnode"
)
