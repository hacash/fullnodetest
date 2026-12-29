#!/usr/bin/env bash
# conformance/compile-fail runner -- fitsh compile-failure negative tests
#
# Usage:
#   run.sh [options] [fitshc path]
# Options:
#   --all    also run pending=true cases (false-positive failures while the feature is unlanded)
#   --list   only list the manifest, do not execute
#
# Per-case assertions:
#   1) `fitshc build <snippet>` exit code != 0 (hard assertion)
#   2) when the manifest gives expect, stderr must contain that substring (soft assertion)
#
# Exit code: nonzero on any FAIL.

set -u

cd "$(dirname "$0")" || exit 2
HERE="$(pwd)"
MANIFEST="$HERE/manifest.toml"

RUN_ALL=0
LIST_ONLY=0
FITSHC=""
for arg in "$@"; do
    case "$arg" in
        --all)  RUN_ALL=1 ;;
        --list) LIST_ONLY=1 ;;
        -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
        *) FITSHC="$arg" ;;
    esac
done
FITSHC="${FITSHC:-$HERE/../../target/debug/fitshc}"
if [ "$LIST_ONLY" != "1" ] && [ ! -x "$FITSHC" ]; then
    echo "fitshc binary not found/executable: $FITSHC" >&2
    echo "build it first: cargo build -p fitshc-tests --bin fitshc" >&2
    exit 2
fi

# Parse the [[case]] blocks of manifest.toml (no dependencies: hand-rolled awk TOML subset).
# Convention: field values must not contain `#` (inline comments are stripped from # on).
# Fields are separated by \037 (ASCII unit separator, not whitespace): if bash read's IFS
# used tab, consecutive separators (an empty expect field) would collapse into one,
# shifting fields left.
# Output: id \037 file \037 category \037 expect \037 pending
parse_manifest() {
    awk '
        { sub(/#.*/, "") }
        /^ *\[\[case\]\]/ {
            if (id != "") rec()
            id = file = cat = expect = pending = ""
            next
        }
        /^ *id[ \t]*=/       { v = $0; sub(/^ *id[ \t]*=[ \t]*/, "", v); gsub(/"/, "", v); id = v; next }
        /^ *file[ \t]*=/     { v = $0; sub(/^ *file[ \t]*=[ \t]*/, "", v); gsub(/"/, "", v); file = v; next }
        /^ *category[ \t]*=/ { v = $0; sub(/^ *category[ \t]*=[ \t]*/, "", v); gsub(/"/, "", v); cat = v; next }
        /^ *expect[ \t]*=/   { v = $0; sub(/^ *expect[ \t]*=[ \t]*/, "", v); gsub(/^[ \t]*"/, "", v); gsub(/"[ \t]*$/, "", v); expect = v; next }
        /^ *pending[ \t]*=/  { v = $0; sub(/^ *pending[ \t]*=[ \t]*/, "", v); gsub(/[ \t]/, "", v); gsub(/"/, "", v); pending = v; next }
        function rec() { printf "%s\037%s\037%s\037%s\037%s\n", id, file, cat, expect, pending }
        END { if (id != "") rec() }
    ' "$MANIFEST"
}

PASS=0; FAIL=0; SKIP=0
while IFS=$'\037' read -r id file category expect pending; do
    [ -z "$id" ] && continue
    if [ "$LIST_ONLY" = "1" ]; then
        printf '%-32s %-16s %-38s pending=%s\n' "$id" "$category" "$file" "$pending"
        continue
    fi
    if [ "$pending" = "true" ] && [ "$RUN_ALL" != "1" ]; then
        printf 'SKIP  %-32s (pending; unlock at its milestone)\n' "$id"
        SKIP=$((SKIP + 1))
        continue
    fi
    path="$HERE/$file"
    if [ ! -f "$path" ]; then
        printf 'FAIL  %-32s missing case file: %s\n' "$id" "$file"
        FAIL=$((FAIL + 1))
        continue
    fi
    err="$("$FITSHC" --address-policy 35:0:1:5 build "$path" 2>&1 >/dev/null)"
    status=$?
    if [ "$status" -eq 0 ]; then
        printf 'FAIL  %-32s expected compile error, got success\n' "$id"
        FAIL=$((FAIL + 1))
        continue
    fi
    if [ -n "$expect" ] && printf '%s' "$err" | grep -qF -- "$expect"; then
        : # expect hit
    elif [ -n "$expect" ]; then
        printf 'FAIL  %-32s stderr missing expect=%s\n' "$id" "$expect"
        printf '      actual stderr: %s\n' "$err" | head -3
        FAIL=$((FAIL + 1))
        continue
    fi
    printf 'PASS  %-32s [%s]\n' "$id" "$category"
    PASS=$((PASS + 1))
done < <(parse_manifest)

if [ "$LIST_ONLY" = "1" ]; then exit 0; fi
echo "----------------------------------------"
echo "compile-fail: $PASS passed, $FAIL failed, $SKIP skipped"
[ "$FAIL" -eq 0 ]
