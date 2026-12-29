#!/usr/bin/env bash
# One definition of the cross-repository FitSH regression suite. No --bless.
set -euo pipefail

suite=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
compiler="$suite/../fitshc"
jobs=${FITSHC_TEST_JOBS:-2}

# Resolve before changing directories. The CLI under test should have the
# dependency graph of the distributed binary, even in a combined checkout.
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
    export CARGO_TARGET_DIR="$(realpath -m -- "$CARGO_TARGET_DIR")"
fi
if [[ -n "${FITSHC_REFERENCE:-}" ]]; then
    reference=$(realpath -- "$FITSHC_REFERENCE")
fi

cd "$compiler"
bash scripts/check-ir-graph.sh
python3 "$suite/scripts/test-workspace.py" fitshc test --workspace --locked --no-fail-fast
python3 "$suite/scripts/test-workspace.py" fitshc test --workspace --locked --no-fail-fast --features close-rv64-aot
python3 "$suite/scripts/test-workspace.py" fitshc test --locked -p fitsh-compiler --no-default-features
python3 "$suite/scripts/test-workspace.py" fitshc test --locked -p fitsh-compiler --no-default-features --features syntax
cargo build --locked --release -p fitshc --bin fitshc
binary="${CARGO_TARGET_DIR:-$compiler/target}/release/fitshc"

cd "$suite"
cargo run --locked -p fitshc-tests --bin diag_manifest -- --strict
python3 scripts/fitshc-integration.py --jobs "$jobs"
python3 scripts/fitshc-integration.py --jobs "$jobs" --close-rv64-aot
python3 scripts/fitshc-locked.py --fitshc "$binary" --jobs "$jobs" --check-readonly
bash defi-tests/run-all.sh "$binary"
if [[ -n "${reference:-}" ]]; then
    python3 "$suite/scripts/compare_cli.py" "$reference" "$binary"
fi
