# struct design standard (golden sources + tests)

The normative source of the struct feature: the contracts in this directory
ARE the design standard — an implementation is complete when these contracts
compile and every assertion in the paired `.test.fitsh` entries holds under
`fitshc test`.

**Current state**: the struct syntax is not implemented. These files are NOT
registered in `fitsh.toml` (entries are explicit), so `build --all` and
`test` never touch them. When the feature lands: register the five
`*.test.fitsh` entries under `[test].files`, run with `--bless`, commit the
locks.

Language note: `struct`, `tuple`, and `ref` (replacing `new`) are reserved
keywords (no historical compatibility); the whole keyword system is audited in
the same pass — see `docs.loc/FITSH-HALF-TYPE-PLAN.md` §7.3 / §8.

## Files and locked semantics

| Contract | Scope | Locked semantics |
|----------|-------|------------------|
| `value_point.fitsh` | fixed-width struct | S1–S9: declaration-is-schema, construction golden law, offset reads, BUFSET patch assignment, deep-copy semantics, `as bytes` / `as Point` conversions (source + length + address assertions), zero-new-primitive storage, nested flattening, base closure + framed boundary interop |
| `value_token.fitsh` | variable-length struct | V1–V7: len8 framed layout (u8 prefix, fields capped at 255 in the value form; the reference form is uncapped), single-key storage (no split keys), value-tier variable write = whole-buffer rebuild, prefix-chain reads, empty string ≠ nil, strict total consumption on decode, layout versioning owned by deployer |
| `ref_semantics.fitsh` | reference form | R1–R5, R7 (R6 removed in v1): `ref Point` creation, shared aliasing (Rc), O(1) in-place field writes, `ref as bytes` / `ref as Point` freeze, `ref as list` zero-cost live alias, base closure, pass-by-reference through inline params |
| `params_boundary.fitsh` | signatures and boundaries | P1–P6: inline struct params (`Point` / `ref Point`), external framed boundaries (value wire=`bytes`, ref wire=`list`, entry guard always, exit guard on demand), struct return identity, nominal typing (same-layout different-name incompatible), framed `ref Point` shared Rc mutation |
| `value_point.test.fitsh` | S-series pins | construction/read/order law/patch/copy/encode-decode/nested/storage/nil/interop + byte-exact wire literals |
| `value_token.test.fitsh` | V-series pins | framing size, prefix-chain reads, rebuild, storage round trip, mint/absent, byte-exact framed literals (empty and populated meta) |
| `ref_semantics.test.fitsh` | R-series pins | aliasing (with S5 mirror), dual form, fast rename, compound assignment, freeze, pass-by-reference + value contrast |
| `params_boundary.test.fitsh` | P-series pins | inline params math, byte-exact scale wire round trips, struct return identity, varlen boundary round trip, trust-boundary decode, nil non-decodability, framed `ref Point` boundary mutation |
| `negative_decode.fitsh` | decode-failure negative entries | one external entry per runtime negative DN1–DN13 (negatives-plan.md) plus the G1 gap closure: `Holder` / `Cert` give the suite its first address-typed fields, `bump_ref` / `decode_framed_raw` / `return_bad_point` expose the entry / framed-param / on-demand-exit guard surfaces |
| `negative_decode.test.fitsh` | DN-series pins | every decode-failure family asserted as a failed receipt (`assert !r[0]`): wrong total length (both sides), bad address version (fixed-width and varlen frame), non-`Bytes` dynamic source, truncated frame, trailing residue, `nil as Struct`, bad blob through framed params, map / wrong-length list / wrong-element list into `ref Point`, scalar `as ref Point`, freeze over the 255B len8 cap, bad exit-guard source — each family paired with a contrast root (`*_ok`, `assert r[0]`) proving the guards are selective |

## Syntax at a glance

```
struct Point { x: u64, y: u64 }          // declaration (unit/file namespace)

var p = Point { x: 1, y: 2 }             // value form (`Point`: fixed = raw concat;
                                         //             variable = framed bytes)
var q = ref Point { x: 1, y: 2 }         // reference form (`ref Point`: list-backed Rc)

p.x                                      // read (value: offset slice; ref: ITEMGET)
p.x = 9u64                               // write (exact match; value: patch/rebuild; ref: in-place)
p.x += 5                                 // compound assignment (item left-value family)

var b = p as bytes                       // value erasure (0 instructions)
var l = q as list                        // ref escape (0 instructions, live Rc alias)
var p2 = b as Point                      // decode (source/length/frame/address assertions + identity)
var q2 = l as ref Point                  // ref decode (TLIST + LENGTH + per-field TIS + identity)
var snap = q as Point                    // freeze ref -> independent value Point

storage_new(key, p, rent)                // storage needs no new primitives:
                                         // a value struct passes as scalar Bytes
```

Composite family (head + braces; `[a, b]` stays as list shorthand):

```
tuple { a, b }                           // anonymous · positional · immutable
list  { a, b }                           // anonymous · positional · mutable
map   { "k": v }                         // anonymous · runtime-keyed · mutable
Point { x: 1 }                           // named · value form (Bytes)
ref Point { x: 1 }                       // named · reference form (list Rc)
```

Literal forms: `"abc"` is the sole string (bytes) literal; `'k'`
single-character is a U8 literal; `0x6b` is a one-byte Bytes literal.
Map keys are full expressions — bare identifiers are variable references,
string keys are quoted.

## Decisions mirrored from `FITSH-HALF-TYPE-PLAN.md` v4.0

1. **One declaration, two explicit types/forms**: `Point` (value, `Bytes`) vs
   `ref Point` (reference, `list` Rc). `ref` is the only reference prefix in
   both types and constructors (`new` is not introduced).
2. **Uniform single-key storage**: value-form structs lower to scalar `Bytes`
   and ride existing `storage_*` builtins; `ref Point` must freeze (`as bytes`
   or `as Point`) before storing.
3. **Why the reference form exists**: O(1) variable field writes (value tier
   rebuilds) and zero-copy shared-Rc passing across inline and framed calls.
   R6 (list of `ref Point`) is removed in v1 because VM lists/maps only hold
   scalars (`check_scalar`).
4. **Nominal & form-orthogonal typing**: same-layout structs are incompatible
   (P4), and `Point` ≠ `ref Point`.
5. **Base closure + zero-cost `as` escapes**: `Point` and `ref Point` only
   expose `.field` and `as` directly (`size(p)` / `q[0]` / `length(q)` are
   compile errors). Reach the underlying surface explicitly with `p as bytes`
   (0 instructions) or `q as list` (0 instructions, live Rc alias). Framed
   runtime boundaries and `storage_*` still accept same-family boundary casts
   (`bytes <-> Point`, `list <-> ref Point`).
6. **Framed boundary decode guards**: declared framed parameters (`p: Point`,
   `q: ref Point`) ALWAYS insert decode guards on entry; declared return types
   insert exit decode guards on demand (0 instructions when already proven).
   Non-frame flattening boundaries (`rv64im`, `ACTION`, Concat-`NTFUNC`) keep
   bare `list` call-data assembly while requiring `ref Point` callers to pick
   explicit `q as bytes` or `q as list`.
7. **Layout versioning is not a language concern** (V7): change fields =
   new struct + new keys + a migration function.
8. **Zero new VM semantics**: every construction/read/patch/frame/freeze/guard
   lowers to existing instructions (`CBYTES`/`CUT`/`BYTE`/`BUFSET`/`PACKLIST`/
   `ITEMCAT`/`ITEMGET`/`ITEMSET`/`TLIST`/`TIS`/`LENGTH`/`SIZE`/`AST`).
9. **Keywords & literals**: `struct`, `tuple`, and `ref` are reserved keywords;
   `tuple(a, b)` is retired in favor of `tuple { a, b }`; multi-character
   single quotes `'abc'` are retired in favor of `"abc"`; `'k'` is U8; map
   keys are full expressions.
10. **Scope**: struct and const declarations are accepted at BOTH file scope
    and block scope (`contract`/`lockscript`/`debug`). Block-level struct
    tables reset across distinct contract blocks (allowing sibling contracts
    in one file to each declare `struct Point`), while shadowing a file-scope
    struct inside a block is a redeclaration error.

## The fifth pair: decode-failure negatives (DN1–DN13)

The four pairs above pin that well-formed wire decodes; `negative_decode`
pins that EVERY malformed shape fails. The split follows §8.7/SG7: decode
failures are RUNTIME negatives (receipt failure), compile failures are
conformance cases — never the reverse.

**Why receipt failure is the whole contract of a decode guard.** All struct
decode guards lower to unrecoverable `Error::fault` (D-S19): structural
guards compile to compact `AST` assertions with no error code, and
address-typed fields ride the existing `CUT 21; CTO Address; POP` version
check reporting `CastFail(71)` (D-S14, §9.6=A). Neither is catchable, neither
misparses silently, and the caller observes exactly one thing: the receipt
failed. The negative roots therefore assert `!r[0]` and nothing else — the
lock pins the FAULT LINE (which blob shape crosses which guard at which
entry), not the error text.

**Guard selectivity is pinned by contrast roots.** A guard suite that simply
failed everything would pass every negative root. Each family that admits a
well-formed twin carries a contrast root asserting `r[0]` on the same entry:
version 0x00 decodes where 0x02 dies (dn02c/dn02d; the protocol supports {0x00, 0x01, 0x05}), a total-255 `Token`
freezes where a total-256 one dies (dn12b/dn12c; C1/D3-a assembly cap), a proven `Point` exits with zero guard
instructions where a 1B dynamic source dies (dn13b). M2 is complete only
when both halves hold.

**Coverage (DN table from `docs.loc/half-type/negatives-plan.md`)**:

| Root(s) | DN | Blob shape | Mechanism |
|---------|----|------------|-----------|
| `dn01_*`, `dn01b_*` | DN1 | 15B / 17B into 16B `Point` | AST (SIZE) |
| `dn02_*`, `dn02c_*` | DN2 | `Holder` owner version 0x02 / 0x00 | CastFail(71) / ok |
| `dn02b_*`, `dn02d_*` | G1 | `Cert` issuer version inside varlen frame | CastFail(71) / ok |
| `dn03_*` | DN3 | stored u128 (16B, non-Bytes) as `Point` | AST (TIS Bytes) |
| `dn04_*` | DN4 | len8 claims 5, 3 bytes remain | AST (frame walk) |
| `dn05_*` | DN5 | valid frame + 1B residue | AST (total consumption) |
| `dn06_*` | DN6 | absent key -> `nil as Point` | AST (TIS Bytes) |
| `dn07_*` | DN7 | 15B garbage into `p: Point` param | AST (entry guard) |
| `dn08_*` | DN8 | map into `q: ref Point` | AST (TLIST) |
| `dn09_*` | DN9 | 3-item list into `q: ref Point` | AST (LENGTH) |
| `dn10_*` | DN10 | bytes-element list into `q: ref Point` | AST (per-field TIS) |
| `dn11_*` | DN11 | scalar `as ref Point` | AST (TLIST) |
| `dn12_*`, `dn12b_*`, `dn12c_*` | DN12/G4/D3-a | 256B field / total 255 / total 256 freeze | AST (CU8 cap) / ok / AST (assembly SIZE≤255) |
| `dn13_*`, `dn13b_*` | DN13/G3 | 1B dynamic source / proven `Point` at `-> Point` exit | AST (exit on demand) / ok |

G-gap ledger: G1 closed by the `Holder`/`Cert` address fields, G2 closed by
this pair as a whole, G3 by `dn13`, G4 by `dn12`. G5 (nested Rect decode
round trip) stays a POSITIVE pin for `value_point`; G6 (tuple/map literal
syntax) lives in conformance CN21/CN28; G7 (error-text wording) is an M2
acceptance matter, deliberately not locked here.

## Not pinned here (deliberate)

- **Compile-fail cases** belong in the conformance suite, not runtime
  goldens: P4 cross-struct passing, cross-form passing (`Point` vs `ref Point`),
  base closure (`size(p)`, `q[0]`, `length(q)`), `p is Point`, cross-site
  file-vs-block shadowing, unknown-name brace literal (C3), duplicate struct /
  field redeclaration, empty struct, recursive struct, varlen-in-varlen, `ref`
  nested field, unescaped keyword field name, and multi-character single-quoted
  strings (D-S11). (Decode-failure runtime negatives used to be listed here as
  a deliberate gap; they are now pinned by the fifth pair above.)
- Field default values / optional fields (V6), struct methods, generics,
  recursive structs — all out of scope.
