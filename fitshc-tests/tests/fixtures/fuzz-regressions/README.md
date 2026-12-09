# fuzz-regressions · hard-h10 permanent regression pins

Every file here is a permanent regression pin driven by the table test in
`fitshc-tests/tests/fuzz_entries.rs` (`regression_pins_terminate_with_directed_results`):
each pin is run through the `fuzz_probe` subprocess with a hard 2s kill
budget (CONVENTIONS §2.9 — a timeout is a defect, never a skip).

Text pins (`.fitsh`) come from two sources:

1. **Historical hang family** (docs.loc/fsr/hang.md): `as`/`is` scalar cast
   tails followed by comparison operators used to send the `debug_flavor`
   stripper into a zero-advance loop (fixed on main; these pins keep it
   fixed). The essential shape is `as <scalar> <op>` with a `)`-bearing
   successor statement.
2. **Directed-error laws** the fuzzer leans on: retired amount form
   `100:248` (write `100hac`), out-of-range unit scale `1h256`, garbage
   `bytecode { }` operands, tokenizer number monsters.

Binary pins are 48-byte deterministic derivatives of tracked artifacts
(`009` = release/Calc.code first 48 bytes with byte 1 flipped — the magic
flip case; `010` = release/double.hcf1 first 48 bytes — the truncation
case). Derivation is one-time and committed; do not regenerate casually.

`011-contract-body-eof-collect-panic.fitsh` is an **expected-red** pin
found by the full-tier (20k) mutation round on 2026-12-07: an unterminated
contract body with no inner statement panics the struct pre-scan
(`vm/src/fitshc/collect.rs:1566`, `slice index starts at 10 but ends at
9` in `scan_unit_structs`). It is asserted by the `#[ignore]`d test
`expected_red_pins_still_panic_until_fixed` in `fuzz_entries.rs`; when the
fix lands (B5), that test goes red — lift the ignore and move the pin into
the green PINS table. Minimal repro (74 bytes):

```
pragma fitsh 1.0.0
contract App {
```

Dynamic fuzz findings (a crash discovered by `fuzz_syntax.rs` /
`fuzz_entries.rs`) are shrunk with the lane shrinker and MUST be added
here as the next `<NNN>-<slug>.fitsh` with a line in the lane log
(DEFECTS) and in the pin table. Raw unshrunk copies stay under
`/tmp/fitshc-fuzz-h10-findings/` for the defect ticket only — they do not
belong in this directory.
