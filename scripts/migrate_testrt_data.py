#!/usr/bin/env python3
"""TESTRT explicit-harness-lib data migration (agent C-PREP).

Two mechanical, idempotent corpus migrations for the plan
docs/TESTRT-EXPLICIT-HARNESS-LIB-PLAN.md:

Change 1 — explicit injected-lib declarations.
  Every `debug <name> { ... }` segment whose body references the injected
  bindings `main` / `test` (a `main`/`test` token followed by `.`) gets, at
  the very top of its declaration area (after leading comments/blank lines,
  before the first declaration):
      lib main = 255
      lib test = 254
  Segments without such references stay untouched. Old step-DSL segments
  (`test <step> { call ... }`) have no dotted references and are not touched.
  `contract` blocks are never touched.

  Coverage: all *.fitsh files, plus Rust files that embed FitSH snippets.
  Rust raw strings r#"..."# are handled by the generic engine; segments
  embedded in escape-encoded Rust plain strings ("...\\n...") are covered by
  an explicit patch table (exact-text substitutions), because insertion must
  emit Rust escape sequences rather than real newlines.

Change 2 — state JSON names+addr unification.
  The old top-level `names` object merges into ONE top-level `addr` object.
  Ordering rule: old `addr` entries keep their position (addr value wins on
  key collision); `names`-only entries are appended after them in their
  original relative order. When (as in the entire current corpus) there is no
  old `addr`, the merge is a pure rename and the script performs a surgical
  byte-preserving key rename so no other formatting changes.

  Coverage: every *state*.json file, plus JSON state strings embedded in
  Rust raw strings (multi-line documents whose `names` entries are all
  readable-address strings or {"pass": ...} objects — this excludes the
  pinned single-line negative rejection shapes, which stay as-is by design).

Modes:
  (no flag): inventory + per-file action report, no writes (dry-run).
  --apply:   perform the edits (idempotent; re-running changes nothing).
  --validate: post-migration checks (pair placement, JSON validity, ...).

Run with python3 -I. No third-party deps.
"""

import argparse
import json
import os
import re
import sys

# --------------------------------------------------------------------------
# Repository layout
# --------------------------------------------------------------------------

DEFAULT_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Directory names never to descend into (build artifacts, VCS, notes output).
EXCLUDE_DIRS = {".git", "target", "notes"}

# Rust files that embed FitSH snippets with debug segments (Change 1).
RUST_SEGMENT_FILES = [
    "fitshc-tests/tests/fitsh_toml.rs",
    "fitshc-tests/tests/fmt_rules.rs",
    "fitshc-tests/tests/golden_cli.rs",
    "fitshc-tests/tests/golden_pack_corpus.rs",
    "fitshc-tests/tests/header_check.rs",
    "fitshc-tests/tests/locked_not_blessed.rs",
    "fitshc-tests/tests/test_front_overlay.rs",
    "fitshc-tests/tests/testrt_front_driver.rs",
    "fitshc-tests/tests/wp8b_tools.rs",
]

# Rust files that embed state-JSON documents (Change 2).
RUST_STATE_FILES = [
    "fitshc-tests/tests/testrt_front_driver.rs",
    "testkit-tests/tests/state_json_roundtrip.rs",
]

# Escape-encoded Rust plain strings cannot take real newlines; those segments
# are migrated through exact-text patch entries below.
# Each entry: (file, old, new, note). `old` must occur exactly once unless the
# note contains "count=2".
PATCH_TABLE = [
    # ---- testrt_front_driver.rs: compact scratch segments (escape-encoded) ----
    (
        "fitshc-tests/tests/testrt_front_driver.rs",
        '"debug s { function f() { }\\n function t() { var r = main.g() } }\\n"',
        '"debug s {\\n lib main = 255\\n lib test = 254\\n'
        ' function f() { }\\n function t() { var r = main.g() } }\\n"',
        "maincall unknown-function pin (main.g)",
    ),
    (
        "fitshc-tests/tests/testrt_front_driver.rs",
        '"debug s { function inline h() { }\\n function t() { var r = main.h() } }\\n"',
        '"debug s {\\n lib main = 255\\n lib test = 254\\n'
        ' function inline h() { }\\n function t() { var r = main.h() } }\\n"',
        "maincall unknown-function pin (inline h, main.h)",
    ),
    (
        "fitshc-tests/tests/testrt_front_driver.rs",
        '"debug s { function f(a: u64, b: u64) { }\\n'
        ' function t() { var r = main.f(1) } }\\n"',
        '"debug s {\\n lib main = 255\\n lib test = 254\\n'
        ' function f(a: u64, b: u64) { }\\n'
        ' function t() { var r = main.f(1) } }\\n"',
        "maincall arity pin (main.f)",
    ),
    (
        "fitshc-tests/tests/testrt_front_driver.rs",
        '"debug s { function f() { main.f() }\\n function t() { var r = main.f() } }\\n"',
        '"debug s {\\n lib main = 255\\n lib test = 254\\n'
        ' function f() { main.f() }\\n function t() { var r = main.f() } }\\n"',
        "main-call isolation-wall pin",
    ),
    (
        "fitshc-tests/tests/testrt_front_driver.rs",
        '"pragma fitsh 1.0.0\\ndebug s {\\n function main() { assert 1 == 1 }\\n \\\n'
        "         function t() { var r = main.main()\\n assert r[0] }\\n }\\n\"",
        '"pragma fitsh 1.0.0\\ndebug s {\\n lib main = 255\\n lib test = 254\\n'
        " function main() { assert 1 == 1 }\\n \\\n"
        "         function t() { var r = main.main()\\n assert r[0] }\\n }\\n\"",
        "fn_main_ok two-piece continuation string",
    ),
    (
        "fitshc-tests/tests/testrt_front_driver.rs",
        '"pragma fitsh 1.0.0\\ndebug s {\\n function t() { test.deploy(\\"C\\", 0x, 5) }\\n }\\n"',
        '"pragma fitsh 1.0.0\\ndebug s {\\n lib main = 255\\n lib test = 254\\n'
        ' function t() { test.deploy(\\"C\\", 0x, 5) }\\n }\\n"',
        "test.deploy arity pin",
    ),
    (
        "fitshc-tests/tests/testrt_front_driver.rs",
        '"debug s { function f() { test.height() }\\n function t() { var r = main.f() } }\\n"',
        '"debug s {\\n lib main = 255\\n lib test = 254\\n'
        ' function f() { test.height() }\\n function t() { var r = main.f() } }\\n"',
        "test.* source-scope retirement pin",
    ),
    # ---- fitsh_toml.rs: MAIN_TEST_FITSH battery (escape-encoded, spliced) ----
    (
        "fitshc-tests/tests/fitsh_toml.rs",
        '     debug smoke {\\n\\\n     \\x20   account alice = \\"alice-pass\\"\\n\\\n'
        '     \\x20   deploy Simple = { src: \\"c\\", by: alice, gas: 60 }\\n\\\n',
        '     debug smoke {\\n\\\n     \\x20   lib main = 255\\n\\\n'
        '     \\x20   lib test = 254\\n\\\n'
        '     \\x20   account alice = \\"alice-pass\\"\\n\\\n'
        '     \\x20   deploy Simple = { src: \\"c\\", by: alice, gas: 60 }\\n\\\n',
        "MAIN_TEST_FITSH battery root uses main.tx_quote_ok()",
    ),
    # ---- fmt_rules.rs: formatter fixtures (escape-encoded, spliced) ----
    # src and expect of the canonical-form test share the first two lines; one
    # entry with count=2 keeps both sides in lockstep.
    (
        "fitshc-tests/tests/fmt_rules.rs",
        'debug P2sh {\n    account alice = \\"p2sh-alice\\"',
        'debug P2sh {\n    lib main = 255\n    lib test = 254\n'
        '    account alice = \\"p2sh-alice\\"',
        "fmt canonical-form src+expect (count=2)",
    ),
    (
        "fitshc-tests/tests/fmt_rules.rs",
        'debug P2sh {\n    account bob   = \\"p2sh-bob\\"',
        'debug P2sh {\n    lib main = 255\n    lib test = 254\n'
        '    account bob   = \\"p2sh-bob\\"',
        "fmt token-stream fixture (semantics test)",
    ),
]

LIB_PAIR = ("lib main = 255", "lib test = 254")

USE_RE = re.compile(r"\b(?:main|test)\s*\.")  # dotted injected-binding use
HAVE_LIB_RE = re.compile(r"\blib\s+main\s*=\s*255\b")
HEADER_RE = re.compile(r"\bdebug\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{")
BLOCK_OPEN_RE = re.compile(r"\b(?:contract|lockscript)\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{")
PLAIN_DEBUG_HINT_RE = re.compile(r"\bdebug\s+[A-Za-z_][A-Za-z0-9_]*\s*\{")
FUNCTION_RE = re.compile(r"\bfunction\b")

# mask kinds
K_CODE, K_LINEC, K_BLOCKC, K_STR = 0, 1, 2, 3


# --------------------------------------------------------------------------
# FitSH-aware lexing / segment scanning (plain fitsh text or raw-string bodies)
# --------------------------------------------------------------------------

def build_fitsh_mask(text):
    """Classify each char of fitsh text: code / line comment / block comment /
    string literal (double or single quoted, backslash escapes)."""
    n = len(text)
    mask = bytearray(n)
    i = 0
    while i < n:
        c = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if c == "/" and nxt == "/":
            j = text.find("\n", i)
            j = n if j == -1 else j
            for k in range(i, j):
                mask[k] = K_LINEC
            i = j
        elif c == "/" and nxt == "*":
            j = text.find("*/", i + 2)
            j = n if j == -1 else j + 2
            for k in range(i, j):
                mask[k] = K_BLOCKC
            i = j
        elif c in ('"', "'"):
            q = c
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == q:
                    j += 1
                    break
                j += 1
            j = min(j, n)
            for k in range(i, j):
                mask[k] = K_STR
            i = j
        else:
            i += 1
    return mask


def blanked(text, mask):
    """Copy of text where comments and string contents are replaced with
    spaces (newlines kept) — used for reference detection."""
    return "".join(
        c if mask[i] == K_CODE or c in "\r\n" else " " for i, c in enumerate(text)
    )


def match_brace(text, mask, open_idx):
    """Index of the brace matching the '{' at open_idx (mask-aware)."""
    depth = 0
    i = open_idx
    n = len(text)
    while i < n:
        if mask[i] != K_CODE:
            i += 1
            continue
        c = text[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


class Segment(object):
    __slots__ = ("name", "header_start", "body_start", "body_end", "line")

    def __init__(self, name, header_start, body_start, body_end, line):
        self.name = name
        self.header_start = header_start
        self.body_start = body_start
        self.body_end = body_end  # index of the closing '}'
        self.line = line


def find_block_spans(text, mask, regex):
    """Spans of `contract X {` / `lockscript X {` blocks (for containment)."""
    spans = []
    for m in regex.finditer(text):
        if mask[m.start()] != K_CODE:
            continue
        end = match_brace(text, mask, m.end() - 1)
        if end != -1:
            spans.append((m.start(), end + 1))
    return spans


def find_debug_segments(text, mask=None):
    """All `debug <name> { ... }` segments found in the given fitsh text."""
    if mask is None:
        mask = build_fitsh_mask(text)
    segs = []
    for m in HEADER_RE.finditer(text):
        if mask[m.start()] != K_CODE:
            continue
        open_idx = m.end() - 1
        end = match_brace(text, mask, open_idx)
        if end == -1:
            continue
        # format! templates double braces: `debug pick {{` — the segment body
        # starts after the doubled opener, and insertion must stay outside it.
        body_start = open_idx + 2 if text[open_idx:open_idx + 2] == "{{" else open_idx + 1
        line = text.count("\n", 0, m.start()) + 1
        segs.append(Segment(m.group(1), m.start(), body_start, end, line))
    return segs, mask


def seg_uses_bindings(text, seg, mask):
    """True when the segment body references main./test. outside comments and
    string literals."""
    detect = blanked(text[seg.body_start:seg.body_end],
                     mask[seg.body_start:seg.body_end])
    return USE_RE.search(detect) is not None


def seg_has_lib_pair(text, seg, mask):
    detect = blanked(text[seg.body_start:seg.body_end],
                     mask[seg.body_start:seg.body_end])
    return bool(HAVE_LIB_RE.search(detect)) and "lib test = 254" in detect


def build_injection(text, seg, mask):
    """Return (position, injected_text) for the lib pair, or None.

    Insertion point: after the leading run of blanks/comments inside the
    segment, immediately before the first declaration (comments may stay
    above the lib lines)."""
    if not seg_uses_bindings(text, seg, mask):
        return None
    if seg_has_lib_pair(text, seg, mask):
        return None  # already migrated (idempotency)

    i = seg.body_start
    n = seg.body_end
    while i < n and (mask[i] != K_CODE or text[i] in " \t\r\n"):
        i += 1
    if i >= n:
        return None  # nothing but comments — nothing to anchor to
    line_start = text.rfind("\n", seg.body_start, i) + 1
    prefix = text[line_start:i]
    if prefix.strip() == "":
        # first declaration starts its own line
        indent = prefix
        pos = line_start
        ins = "%slib main = 255\n%slib test = 254\n" % (indent, indent)
    else:
        # declaration on the same line as the header (compact segment)
        nl = text.find("\n", i, seg.body_end)
        indent = "    "
        if nl != -1:
            nxt = text[nl + 1:nl + 9]
            stripped = nxt.lstrip(" \t")
            if stripped and nxt[: len(nxt) - len(stripped)]:
                indent = nxt[: len(nxt) - len(stripped)]
        pos = i
        ins = "\n%slib main = 255\n%slib test = 254\n" % (indent, indent)
    return pos, ins


# --------------------------------------------------------------------------
# Rust-aware lexing (raw strings vs plain strings vs comments)
# --------------------------------------------------------------------------

def rust_string_spans(text):
    """(kind, start, end) spans for Rust string literals.
    kind: 'raw' (r#..."# / r"...", no escapes) or 'plain' ("...", escapes)."""
    spans = []
    n = len(text)
    i = 0
    while i < n:
        c = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if c == "/" and nxt == "/":
            j = text.find("\n", i)
            i = n if j == -1 else j
        elif c == "/" and nxt == "*":
            depth = 1
            j = i + 2
            while j < n - 1 and depth:
                if text[j] == "/" and text[j + 1] == "*":
                    depth += 1
                    j += 2
                elif text[j] == "*" and text[j + 1] == "/":
                    depth -= 1
                    j += 2
                else:
                    j += 1
            i = j
        elif c == "r" and (nxt == '"' or nxt == "#"):
            hashes = 0
            j = i + 1
            while j < n and text[j] == "#":
                hashes += 1
                j += 1
            if j < n and text[j] == '"':
                close = '"%s' % ("#" * hashes)
                k = text.find(close, j + 1)
                if k == -1:
                    i = n
                else:
                    end = k + len(close)
                    spans.append(("raw", i, end))
                    i = end
            else:
                i += 1
        elif c == '"':
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            j = min(j, n)
            spans.append(("plain", i, j))
            i = j
        elif c == "'":
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] in ("'", "\n"):
                    j += 1
                    break
                j += 1
            i = min(j, n)
        else:
            i += 1
    return spans


# --------------------------------------------------------------------------
# Change 1 drivers
# --------------------------------------------------------------------------

def migrate_fitsh_text(text, report):
    """Generic engine for plain fitsh text. Returns (new_text, changed)."""
    segs, mask = find_debug_segments(text)
    contracts = find_block_spans(text, mask, BLOCK_OPEN_RE)
    edits = []
    for seg in segs:
        in_contract = any(s <= seg.header_start < e for s, e in contracts)
        if in_contract:
            report.append("    SKIP debug %s (line %d): inside contract block"
                          % (seg.name, seg.line))
            continue
        if seg_has_lib_pair(text, seg, mask):
            report.append("    OK   debug %s (line %d): lib pair already present"
                          % (seg.name, seg.line))
            continue
        inj = build_injection(text, seg, mask)
        if inj is None:
            report.append("    SKIP debug %s (line %d): no main./test. reference"
                          % (seg.name, seg.line))
            continue
        pos, ins = inj
        edits.append((pos, ins))
        at_line = text.count("\n", 0, pos) + 1
        report.append("    INJ  debug %s (line %d): insert lib pair at line %d"
                      % (seg.name, seg.line, at_line))
    if not edits:
        return text, False
    out = text
    for pos, ins in sorted(edits, reverse=True):
        out = out[:pos] + ins + out[pos:]
    return out, True


def migrate_rust_fitsh(text, report):
    """Engine for Rust files: scan raw string spans as fitsh text; count
    debug-looking headers inside plain strings (patch-table territory)."""
    spans = rust_string_spans(text)
    edits = []
    plain_candidates = 0
    for kind, s, e in spans:
        body = text[s:e]
        if kind != "raw":
            plain_candidates += len(PLAIN_DEBUG_HINT_RE.findall(body))
            continue
        q1 = body.find('"')
        q2 = body.rfind('"')
        inner = body[q1 + 1:q2]
        offset = s + q1 + 1
        segs, mask = find_debug_segments(inner)
        for seg in segs:
            if seg_has_lib_pair(inner, seg, mask):
                report.append("    OK   debug %s (raw string): lib pair already present"
                              % seg.name)
                continue
            inj = build_injection(inner, seg, mask)
            if inj is None:
                report.append("    SKIP debug %s (raw string): no main./test. reference"
                              % seg.name)
                continue
            pos, ins = inj
            edits.append((offset + pos, ins))
            at_line = text.count("\n", 0, offset + pos) + 1
            report.append("    INJ  debug %s (raw string): insert lib pair at line %d"
                          % (seg.name, at_line))
    if plain_candidates:
        report.append("    NOTE %d debug-like header(s) in escape-encoded plain strings"
                      " (patch-table territory)" % plain_candidates)
    if not edits:
        return text, False
    out = text
    for pos, ins in sorted(edits, reverse=True):
        out = out[:pos] + ins + out[pos:]
    return out, True


def apply_patch_table(text, report, relpath, apply_mode):
    """Exact-text patch entries for escape-encoded segments. Returns text."""
    for fname, old, new, note in PATCH_TABLE:
        if os.path.normpath(fname) != os.path.normpath(relpath):
            continue
        if new in text:
            report.append("    OK   patch: %s (already applied)" % note)
            continue
        count = text.count(old)
        expect = 2 if "count=2" in note else 1
        if count != expect:
            report.append("    ERR  patch: %s — anchor found %d times (expected %d)"
                          % (note, count, expect))
            continue
        report.append("    INJ  patch: %s" % note)
        if apply_mode:
            text = text.replace(old, new)
    return text


# --------------------------------------------------------------------------
# Change 2 drivers
# --------------------------------------------------------------------------

def json_depth_rename(text):
    """Rename the top-level "names" key to "addr", byte-preserving.
    Returns (new_text, renamed_count)."""
    n = len(text)
    out = list(text)
    i = 0
    depth = 0
    in_str = False
    esc = False
    renamed = 0
    while i < n:
        c = text[i]
        if in_str:
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == '"':
                in_str = False
            i += 1
            continue
        if c == '"' and depth == 1 and text.startswith('"names"', i):
            out[i:i + 7] = list('"addr"')
            renamed += 1
            i += 7
            continue
        if c == '"':
            in_str = True
            i += 1
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
        i += 1
    return "".join(out), renamed


def names_entries_migratable(names_obj):
    """All names entries are strings or {"pass": ...} objects (data-shaped)."""
    for v in names_obj.values():
        if isinstance(v, str):
            continue
        if isinstance(v, dict) and "pass" in v:
            continue
        return False
    return True


def migrate_state_json_text(text, report):
    """Pure-rename path for standalone JSON files. Returns (new_text, changed)."""
    try:
        obj = json.loads(text)
    except Exception as exc:  # noqa: BLE001
        report.append("    ERR  not valid JSON: %s" % exc)
        return text, False
    if not isinstance(obj, dict):
        report.append("    SKIP root is not an object")
        return text, False
    if "names" not in obj:
        if "addr" in obj:
            report.append("    OK   already unified (top-level addr present, %d entries)"
                          % len(obj["addr"]))
        else:
            report.append("    SKIP no names/addr section")
        return text, False
    if "addr" in obj:
        report.append("    ERR  old addr also present — merge would reorder; manual review needed")
        return text, False
    if not names_entries_migratable(obj["names"]):
        report.append("    ERR  names has non-data entry shapes; manual review needed")
        return text, False
    new_text, renamed = json_depth_rename(text)
    if renamed != 1:
        report.append("    ERR  expected exactly 1 top-level names key, found %d" % renamed)
        return text, False
    check = json.loads(new_text)
    if check.get("addr") != obj["names"] or "names" in check:
        report.append("    ERR  post-rename verification failed")
        return text, False
    report.append("    MIG  names -> addr (pure rename, %d entries preserved in place)"
                  % len(obj["names"]))
    return new_text, True


def migrate_rust_state_strings(text, report):
    """Rename top-level names->addr inside embedded JSON raw strings."""
    edits = []
    for kind, s, e in rust_string_spans(text):
        if kind != "raw":
            continue
        body = text[s:e]
        q1 = body.find('"')
        q2 = body.rfind('"')
        json_text = body[q1 + 1:q2]
        if not re.match(r"\{\s*\n", json_text):
            continue  # single-line pinned shapes stay untouched by design
        try:
            obj = json.loads(json_text)
        except Exception:  # noqa: BLE001
            continue
        if not isinstance(obj, dict) or "names" not in obj:
            continue
        if "addr" in obj or not names_entries_migratable(obj["names"]):
            line = text.count("\n", 0, s) + 1
            report.append("    ERR  embedded state (line %d): merge/shapes need manual review" % line)
            continue
        new_text, renamed = json_depth_rename(json_text)
        line = text.count("\n", 0, s) + 1
        if renamed == 1 and json.loads(new_text).get("addr") == obj["names"]:
            edits.append((s + q1 + 1, json_text, new_text))
            report.append("    MIG  embedded state string (line %d): names -> addr (%d entries)"
                          % (line, len(obj["names"])))
        else:
            report.append("    ERR  embedded state (line %d): rename verification failed" % line)
    if not edits:
        return text, False
    out = text
    for pos, old, new in sorted(edits, key=lambda t: -t[0]):
        out = out[:pos] + new + out[pos + len(old):]
    return out, True


# --------------------------------------------------------------------------
# Validation
# --------------------------------------------------------------------------

def validate(root):
    failures = []
    warnings = []

    # --- Change 1 checks ---------------------------------------------------
    fitsh_count = 0
    for path in iter_files(root, {".fitsh"}):
        relpath = os.path.relpath(path, root)
        with open(path, "r", encoding="utf-8") as f:
            text = f.read()
        fitsh_count += 1
        segs, mask = find_debug_segments(text)
        contracts = find_block_spans(text, mask, BLOCK_OPEN_RE)
        for seg in segs:
            if any(s <= seg.header_start < e for s, e in contracts):
                continue
            uses = seg_uses_bindings(text, seg, mask)
            has = seg_has_lib_pair(text, seg, mask)
            if uses and not has:
                failures.append("%s: debug %s (line %d) uses main./test. but has no lib pair"
                                % (relpath, seg.name, seg.line))
        # every injected lib line must sit in a debug segment declaration area
        for m in re.finditer(r"^\s*lib (?:main = 255|test = 254)\s*$", text, re.M):
            at = m.start()
            owner = None
            for seg in segs:
                if seg.body_start <= at < seg.body_end:
                    owner = seg
                    break
            if owner is None:
                failures.append("%s: lib line at offset %d outside any debug segment"
                                % (relpath, at))
                continue
            if any(s <= at < e for s, e in contracts):
                failures.append("%s: lib line at offset %d inside a contract block"
                                % (relpath, at))
                continue
            fm = FUNCTION_RE.search(blanked(text[owner.body_start:at],
                                            mask[owner.body_start:at]))
            if fm:
                failures.append("%s: debug %s lib line after first function body"
                                " (not in declaration area)" % (relpath, owner.name))
    print("validated .fitsh files: %d" % fitsh_count)

    for relpath in RUST_SEGMENT_FILES:
        with open(os.path.join(root, relpath), "r", encoding="utf-8") as f:
            text = f.read()
        for kind, s, e in rust_string_spans(text):
            if kind != "raw":
                continue
            body = text[s:e]
            inner = body[body.find('"') + 1:body.rfind('"')]
            segs, mask = find_debug_segments(inner)
            for seg in segs:
                if seg_uses_bindings(inner, seg, mask) and not seg_has_lib_pair(inner, seg, mask):
                    failures.append("%s: raw-string debug %s uses main./test. but has no lib pair"
                                    % (relpath, seg.name))
        # patch-table entries applied?
        for fname, old, new, note in PATCH_TABLE:
            if os.path.normpath(fname) != os.path.normpath(relpath):
                continue
            if new not in text:
                failures.append("%s: patch entry not applied: %s" % (relpath, note))

    # --- Change 2 checks ---------------------------------------------------
    jcount = 0
    for path in iter_files(root, {".json"}):
        relpath = os.path.relpath(path, root)
        if "state" not in os.path.basename(path):
            continue
        with open(path, "r", encoding="utf-8") as f:
            text = f.read()
        jcount += 1
        try:
            obj = json.loads(text)
        except Exception as exc:  # noqa: BLE001
            failures.append("%s: invalid JSON: %s" % (relpath, exc))
            continue
        if "names" in obj:
            failures.append("%s: residual top-level 'names' key" % relpath)
    print("validated state JSON files: %d" % jcount)

    for relpath in RUST_STATE_FILES:
        with open(os.path.join(root, relpath), "r", encoding="utf-8") as f:
            text = f.read()
        for kind, s, e in rust_string_spans(text):
            if kind != "raw":
                continue
            body = text[s:e]
            inner = body[body.find('"') + 1:body.rfind('"')]
            if not re.match(r"\{\s*\n", inner):
                continue
            try:
                obj = json.loads(inner)
            except Exception as exc:  # noqa: BLE001
                failures.append("%s: embedded state doc invalid JSON: %s" % (relpath, exc))
                continue
            if "names" in obj:
                failures.append("%s: embedded state doc still has top-level 'names'" % relpath)

    print()
    if failures:
        print("VALIDATION FAILURES: %d" % len(failures))
        for f_ in failures:
            print("  FAIL %s" % f_)
    else:
        print("VALIDATION PASSED (0 failures)")
    if warnings:
        for w in warnings:
            print("  warn %s" % w)
    return 1 if failures else 0


# --------------------------------------------------------------------------
# File sweeps / main
# --------------------------------------------------------------------------

def iter_files(root, exts):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in EXCLUDE_DIRS)
        for fn in sorted(filenames):
            if os.path.splitext(fn)[1] in exts:
                yield os.path.join(dirpath, fn)


def count_report(report, *prefixes):
    return sum(
        1 for r in report if any(r.strip().startswith(p) for p in prefixes)
    )


def main():
    ap = argparse.ArgumentParser(description="TESTRT corpus data migration")
    ap.add_argument("--root", default=DEFAULT_ROOT)
    ap.add_argument("--apply", action="store_true", help="write changes")
    ap.add_argument("--validate", action="store_true", help="post-migration checks")
    ap.add_argument("--filter", default=None, help="substring filter on relative paths")
    args = ap.parse_args()
    apply_mode = args.apply
    root = os.path.abspath(args.root)

    if args.validate:
        return validate(root)

    rel = lambda p: os.path.relpath(p, root)  # noqa: E731
    stats = {
        "fitsh_files": 0, "fitsh_inj": 0,
        "rust_fitsh_files": 0, "rust_raw_inj": 0, "rust_patch_inj": 0,
        "json_files": 0, "rust_state_files": 0, "embedded_docs": 0,
        "problems": [],
    }
    seg_before = seg_after = 0

    print("=" * 72)
    print("Change 1 — .fitsh corpus")
    print("=" * 72)
    paths = [p for p in iter_files(root, {".fitsh"})
             if args.filter is None or args.filter in rel(p)]
    touched_fitsh = []
    for path in paths:
        with open(path, "r", encoding="utf-8") as f:
            text = f.read()
        before = len(find_debug_segments(text)[0])
        seg_before += before
        report = []
        new_text, changed = migrate_fitsh_text(text, report)
        if changed:
            stats["fitsh_files"] += 1
            stats["fitsh_inj"] += count_report(report, "INJ")
            after = len(find_debug_segments(new_text)[0])
            seg_after += after
            touched_fitsh.append(rel(path))
            print("  %s [%s]" % (rel(path), "APPLY" if apply_mode else "DRY"))
            for r in report:
                print(r)
            if apply_mode:
                with open(path, "w", encoding="utf-8", newline="") as f:
                    f.write(new_text)
        elif before:
            seg_after += before
    print("-- .fitsh: %d segment(s) to inject across %d file(s)"
          % (stats["fitsh_inj"], stats["fitsh_files"]))

    print()
    print("=" * 72)
    print("Change 1 — Rust files embedding FitSH snippets")
    print("=" * 72)
    for relpath in RUST_SEGMENT_FILES:
        path = os.path.join(root, relpath)
        with open(path, "r", encoding="utf-8") as f:
            text = f.read()
        report = []
        new_text, changed = migrate_rust_fitsh(text, report)
        new_text = apply_patch_table(new_text, report, relpath, apply_mode)
        patched_inj = count_report(report, "INJ  patch")
        raw_inj = count_report(report, "INJ") - patched_inj
        changed = changed or patched_inj > 0 or any(
            r.strip().startswith("OK   patch") for r in report
        )
        stats["rust_raw_inj"] += raw_inj
        stats["rust_patch_inj"] += patched_inj
        if raw_inj or patched_inj:
            stats["rust_fitsh_files"] += 1
            print("  %s [%s]" % (relpath, "APPLY" if apply_mode else "DRY"))
            for r in report:
                print(r)
            if apply_mode:
                with open(path, "w", encoding="utf-8", newline="") as f:
                    f.write(new_text)
        else:
            for r in report:
                if r.strip().startswith(("ERR", "NOTE")):
                    print("  %s" % relpath)
                    print(r)
        for r in report:
            if r.strip().startswith("ERR"):
                stats["problems"].append("%s: %s" % (relpath, r.strip()))
    print("-- rust fitsh: %d raw-string injection(s), %d patch injection(s)"
          % (stats["rust_raw_inj"], stats["rust_patch_inj"]))

    print()
    print("=" * 72)
    print("Change 2 — state JSON files")
    print("=" * 72)
    for path in iter_files(root, {".json"}):
        if "state" not in os.path.basename(path):
            continue
        if args.filter is not None and args.filter not in rel(path):
            continue
        with open(path, "r", encoding="utf-8") as f:
            text = f.read()
        report = []
        new_text, changed = migrate_state_json_text(text, report)
        for r in report:
            if r.strip().startswith("ERR"):
                stats["problems"].append("%s: %s" % (rel(path), r.strip()))
        if changed:
            stats["json_files"] += 1
            print("  %s [%s]" % (rel(path), "APPLY" if apply_mode else "DRY"))
            for r in report:
                print(r)
            if apply_mode:
                with open(path, "w", encoding="utf-8", newline="") as f:
                    f.write(new_text)
    print("-- json: %d file(s) migrated" % stats["json_files"])

    print()
    print("=" * 72)
    print("Change 2 — Rust files embedding state JSON")
    print("=" * 72)
    for relpath in RUST_STATE_FILES:
        path = os.path.join(root, relpath)
        with open(path, "r", encoding="utf-8") as f:
            text = f.read()
        report = []
        new_text, changed = migrate_rust_state_strings(text, report)
        stats["embedded_docs"] += count_report(report, "MIG")
        if changed:
            stats["rust_state_files"] += 1
            print("  %s [%s]" % (relpath, "APPLY" if apply_mode else "DRY"))
            for r in report:
                print(r)
            if apply_mode:
                with open(path, "w", encoding="utf-8", newline="") as f:
                    f.write(new_text)
        for r in report:
            if r.strip().startswith("ERR"):
                stats["problems"].append("%s: %s" % (relpath, r.strip()))
    print("-- rust state: %d embedded document(s) migrated" % stats["embedded_docs"])

    print()
    print("=" * 72)
    print(".fitsh segment census: before=%d after=%d" % (seg_before, seg_after))
    print("Total problems: %d" % len(stats["problems"]))
    for p in stats["problems"]:
        print("  ! %s" % p)
    print("Mode: %s" % ("APPLY" if apply_mode else "DRY-RUN"))
    return 1 if stats["problems"] else 0


if __name__ == "__main__":
    sys.exit(main())
