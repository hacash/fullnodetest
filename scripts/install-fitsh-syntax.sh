#!/usr/bin/env bash
# Install Fitsh syntax highlighting extension into Cursor IDE
# Run from project root: ./scripts/install-fitsh-syntax.sh

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
EXT_SRC="$PROJECT_ROOT/extensions/fitsh-syntax"
EXT_NAME="fullnodetest.fitsh-syntax-0.0.1"
CURSOR_EXT_DIR="${CURSOR_EXTENSIONS_DIR:-$HOME/.cursor/extensions}"

if [[ ! -d "$EXT_SRC" ]]; then
    echo "Error: Extension source not found at $EXT_SRC"
    exit 1
fi

mkdir -p "$CURSOR_EXT_DIR"
TARGET="$CURSOR_EXT_DIR/$EXT_NAME"

if [[ -L "$TARGET" ]] || [[ -d "$TARGET" ]]; then
    rm -rf "$TARGET"
fi

ln -sfn "$EXT_SRC" "$TARGET"
echo "Fitsh syntax extension installed to $TARGET"
echo ""
echo "Please reload Cursor (Ctrl+Shift+P -> 'Developer: Reload Window') for changes to take effect."
