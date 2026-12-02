#!/usr/bin/env bash
# Run the simulation suite against a locally built fullnodetest.
# Stops leftovers (the node thread never exits and would keep serving an old
# chain on these ports) and clears the configured data dir first.
set -euo pipefail

cd "$(dirname "$0")/.."

config="${1:-fullnodetest.sim.ini}"
if [[ ! -f "$config" ]]; then
    echo "config not found: $config" >&2
    exit 1
fi

pkill -f '^\./target/debug/fullnodetest$' 2>/dev/null || true
sleep 1

if ss -ltn 2>/dev/null | grep -qE ':(18088|3031|8090)\b'; then
    echo "ports 18088/3031/8090 are still in use:" >&2
    ss -ltnp 2>/dev/null | grep -E ':(18088|3031|8090)\b' || true
    exit 1
fi

# data_dir resolves from the project root, like the fullnode does.
data_dir="$({
    awk '
        /^\[engine\][[:space:]]*$/ { in_engine=1; next }
        /^\[/ { in_engine=0 }
        in_engine && /^[[:space:]]*data_dir[[:space:]]*=/ {
            sub(/^[^=]*=[[:space:]]*/, "")
            sub(/[[:space:]]*;.*/, "")
            print
            exit
        }
    ' "$config"
} | sed 's/[[:space:]]*$//')"
data_dir="${data_dir:-testnet_data}"
if [[ "$data_dir" != /* ]]; then
    data_dir="$PWD/$data_dir"
fi
case "$data_dir" in
    "$PWD"/*) ;;
    *) echo "refusing to clear data outside project root: $data_dir" >&2; exit 1 ;;
esac
echo "clearing simulation data: $data_dir"
rm -rf -- "$data_dir"

export FULLNODETEST_CONFIG="$PWD/$config"
echo "running with $FULLNODETEST_CONFIG"
exec ./target/debug/fullnodetest
