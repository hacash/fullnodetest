#!/usr/bin/env bash
# Desktop acceptance CI entry point. No GUI dependencies in the headless job.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:---wallet}
case "$mode" in
    --headless|--wallet|--native) ;;
    *) echo "usage: $0 [--headless|--wallet|--native]" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR="$(realpath -m "${CARGO_TARGET_DIR:-target}")"
cargo test --locked -p desktop-tests --all-targets
if [[ "$mode" == --headless ]]; then exit 0; fi

# Includes the wallet's own tests and the injected chain probes.
python3 desktop-gui/run.py test
if [[ "$mode" == --wallet ]]; then exit 0; fi

# Requires installed UI dependencies, Xvfb and a Linux network namespace.
npm --prefix ../desktop/ui run build
cargo build --locked -p desktop-tests --bin p2-test-node --example next-sandbox
python3 desktop-gui/run.py build
args=()
if [[ -n "${P2_SUPPORT:-}" ]]; then
    support=$(realpath -ms "$P2_SUPPORT")
    # env.sh exports the sysroot itself. The Python harness expects its parent.
    if [[ "${support##*/}" == sysroot ]]; then support=$(dirname "$support"); fi
    args+=(--support "$support")
fi
output="$(mktemp -d /tmp/desktop-acceptance.XXXXXXXX)"
echo "Native wallet report directory: $output"
unshare --user --map-root-user --net sh -ec '
    ip link set lo up
    exec python3 -B desktop-gui/ui/wallet-p2-real-ui.py "$@"
' sh --binary "$CARGO_TARGET_DIR/debug/hacash-desktop-gui" \
    --test-node "$CARGO_TARGET_DIR/debug/p2-test-node" \
    --output "$output/gui" --peer --extended "${args[@]}"
