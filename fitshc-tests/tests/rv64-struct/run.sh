#!/usr/bin/env bash
set -euo pipefail
dir="$(cd "$(dirname "$0")" && pwd)"
args=()
for arg in "$@"; do
    case "$arg" in
        --bless|--locked) args+=("$arg") ;;
        -h|--help) echo "Usage: $0 [--bless|--locked] [fitshc path]"; exit 0 ;;
        *) args+=(--fitshc "$arg") ;;
    esac
done
exec python3 "$dir/../../../scripts/fitshc-locked.py" "${dir##*/}/" "${args[@]}"
