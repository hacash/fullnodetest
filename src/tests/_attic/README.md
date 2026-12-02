# _attic — archived test assets (registration-integrity pass S2, 2026-11-28)

Files here are kept verbatim for archaeology but are **excluded from the build**:
nothing under `src/tests/` declares `_attic` as a module, so Cargo never compiles
these files (unreachable modules are not picked up by cargo/rustfmt).

## Why these were archived instead of fixed

All of `opcodes/phase*.rs` / `fin_error.rs` were written against the
pre-refactor VM test API that no longer exists:

- bare opcode constants (`ADD`, `RET`, `P0`, `SSTAT`, ...) glob-imported from
  `vm::rt`, which is `pub(crate)` since the VM runtime was made internal
  (vm/src/lib.rs intentionally re-exports only `ACTION_DEFS`, `OpTy`,
  `ItrErrCode`, ... at the root);
- `crate::testing::vm_exec::execute_bytecode` — the raw bytecode executor was
  removed; the VM executes FitSH source (`execute_lang_with_params`) now;
- `sys::Error` tuple-field access (`e.0`, `e.1`) — `Error` is a struct
  `{ kind, msg, code }` now.

Fixing them would mean rewriting the test bodies (not a mechanical import
fix), and their coverage has been superseded by the registered opcodes/
opcodes-edge suites (`src/tests/opcodes/*.rs` in the mod tree) and the
language-regression material. 195 `#[test]` functions are retired with them.

## Inventory

- `opcodes/phase5.rs, phase6.rs, phase11.rs, phase14.rs, phase15.rs,
  phase16.rs, phase17.rs, phase22.rs, phase25.rs, phase27.rs, phase28.rs,
  phase29.rs, phase30.rs` — phase-series orphans (647 compile errors across
  17 wired files; these 13 are the bulk). Compile-fail triage 2026-11-28.
- `opcodes/fin_error.rs` — same era, bare FIN2/P0 opcode consts.
- `opcodes/phase13.rs` — defer-from-plain-entry flows; v5 defer_auth
  (DeferredError(152): defer only from Permit*/Payable* abst entries) makes
  the whole premise obsolete; superseded by `src/tests/v5_abst_intent_defer/`
  (registered, sample-green).

## Revival conditions

- The bytecode-level executor and `vm::rt` exports return, or someone ports
  these bodies to `execute_lang_with_params` + current `vm::` root exports.
- For `phase13.rs`: a defer-auth regression campaign written against the v5
  Permit*/Payable* defer rules.

See `notes/IMPC-S2.md` for the full decision log.
