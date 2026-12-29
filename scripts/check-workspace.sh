#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."

bash fullnodetest/scripts/check-deps.sh
bash fullnodetest/scripts/verify-no-vm.sh
bash fullnode/check-workspaces.sh

test_workspace() (
    local project=$1
    shift
    printf '\nTesting %s\n' "$project"
    cd "$project"
    cargo test --locked --workspace --no-fail-fast "$@"
)

test_workspace kit/adapters/runtime-async
test_workspace kit/adapters/http1
test_workspace sdk
bash sdk/check-wasm-graph.sh
(cd fitshc && cargo check --locked --workspace)
python3 fullnodetest/scripts/test-workspace.py fitshc test --locked --workspace --no-fail-fast
RUST_TEST_THREADS=1 test_workspace fullnodetest
(
    cd fullnodetest
    cargo test --locked -p testkit-tests --features calc-aot
    cargo run --locked -p fitshc-tests --bin diag_manifest -- --strict
)
test_workspace desktop --all-features
(cd fullnodetest && python3 desktop-gui/run.py test)
test_workspace hascan --all-features
test_workspace hascan/adapters/fullnode --all-features
test_workspace explorer --all-features
test_workspace fullnodetest/tools/oldblocks
test_workspace fullnodetest/tools/replay-host
