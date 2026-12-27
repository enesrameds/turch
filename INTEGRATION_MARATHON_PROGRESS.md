# Integration Marathon Progress

Persistent handoff document for the 20-phase integration mission.
Read this first after a context compaction.

## Rules

- Repository: `C:\Users\User\Desktop\Projects\turch`, not a git repository.
- Version stays `0.1.0-beta`; no release, no tags.
- Every phase leaves the repo buildable and the suite green.
- Never delete or weaken tests.
- Do not mark a phase DONE just because a report exists.

## Baseline (Phase 01, 2026-12-13)

- 387 tests passed, 0 failed, 0 ignored; `cargo check` warning-free; release
  build OK; website build and demo OK.
- Details: `TURCH_INTEGRATION_BASELINE.md`.

## Phase status

| Phase | Status | Deliverable / evidence |
| --- | --- | --- |
| 01 Post-mission audit | DONE | `TURCH_INTEGRATION_BASELINE.md` |
| 02 Interpreter/VM parity | DONE | `tests/parity.rs` harness; VM division-by-zero now `E0301` |
| 03 Generics/traits/modules integration | DONE | `tests/generics_integration.rs` (11); limits documented |
| 04 Language feature combinations | DONE | `tests/integration/language_combinations/` (8 programs) + runner; `Result` match and module trait methods fixed |
| 05 Type soundness | DONE | `TURCH_TYPE_SOUNDNESS_REPORT.md`; module struct field soundness fixed |
| 06 Memory/resource lifecycle | DONE | `TURCH_RESOURCE_LIFECYCLE_AUDIT.md`; VM frame capacity; stability regression |
| 07 Shared reference stress | DONE | 5 new stress tests (identity dedupe, callbacks, frozen mutation, cross-program ids, Python nesting) |
| 08 Callback reliability | DONE | 6 new callback tests; collision scan now brace-depth aware |
| 09 Standard library completeness | DONE | +8 stdlib functions; boundary tests |
| 10 JSON interoperability | DONE (typed subset) | `json` stdlib module; `tests/json.rs` (7) |
| 11 Bytecode verification | DONE | `vm::validate`; `TURCH_BYTECODE_VALIDATION.md`; `tests/vm_validation.rs` (9) |
| 12 IR consistency | DONE | `TURCH_IR_COMPATIBILITY.md`; supported/rejected subset pinned by a test |
| 13 C backend validation | DONE | `TURCH_C_BACKEND_VALIDATION.md`; 7 gcc tests |
| 14 WASM validation | DONE | `TURCH_WASM_RESEARCH.md` §8-9; Node-validated module, memory, ABI version |
| 15 Package manager | PARTIAL | `TURCH_PACKAGE_MANAGER_DESIGN.md`; core library done (paths, workspace, versions in lock); registry/CLI ecosystem-owned (CORE-014) |
| 16 LSP | DONE | `src/lsp.rs`: diagnostics, hover, definition, document symbols, completion (`tests/lsp.rs`) |
| 17 REPL and debugging | DONE | `src/repl.rs` (multiline, `:env`), `src/debug.rs` (`turch debug`: breakpoints, step, vars, bt) |
| 18 Performance | DONE | `TURCH_BENCHMARK_REPORT.md`, `benchmarks/run_bench.py` |
| 19 Showcase examples | DONE | `polyglot/examples/showcase/` (JS/PY/TS), `polyglot/apps/log_analyzer.js`, `examples/apps/` |
| 20 Final integration | DONE | `TURCH_INTEGRATION_MARATHON_FINAL_REPORT.md`; 710 tests, fmt/check/build/site green |

## Phase 02 record

- Built a differential harness (`tests/parity.rs`): 29 corpus programs across
  primitives, arithmetic, booleans, variables, scope, functions, recursion,
  generics, casts, control flow, composites, enums, matching, errors, stdlib,
  and traits.
- Result: 16 identical, 11 explicit `E0400` rejections, 1 both-failed.
- Fixed: VM reported `E0401` for division by zero; it now reports `E0301`
  like the interpreter. Regression: the parity harness case
  `division_by_zero`.
- Documented: integer overflow still differs (`E0302` vs `E0401`); the harness
  normalizes that known difference.
- Full suite: 388 passed.

## Phase 03 record

- Probed and tested generic functions combined with modules, traits/impl,
  closures, recursion, nested generic calls, and collections.
- No implementation defect found: all supported combinations work.
- Intentional limits verified and documented: no generic structs
  (`struct Box[T]` is a parse error), `T` is opaque in the body (no cast or
  arithmetic), ambiguous inference is `E0243`, inconsistent arguments `E0202`,
  and a `T` value cannot be stored in a concrete struct field (no generic
  structs).
- Tests: `tests/generics_integration.rs` (11). Full suite: 399 passed.

## Phase 04 record

- Created 8 combination programs under
  `tests/integration/language_combinations/` (structs with arrays of enums,
  generics on collections, traits inside a module, nested closures, payload
  matching with guards, error propagation with imports, map iteration over
  structs, recursion with the standard library), each with `// expect:` lines,
  plus a runner in `tests/integration_combinations.rs`.
- Defects found and fixed while combining features:
  1. `Result` values could not be inspected: `match` rejected them (`E0236`).
     `match` now accepts `Result` with `Ok(v)`/`Err(e)` patterns, payload
     typing, exhaustiveness and duplicate-arm checks.
  2. Trait methods did not work inside modules (the module checker never
     collected traits/impls). Fixed; method lookup also resolves a unique
     `alias.Struct.method` across modules, with an ambiguity error.
  3. The `?` error message for a non-`Result` enclosing function was
     confusing; it now names the required `Result` return type.
- Full suite: 403 passed.

## Phase 05 record

- Probed 19 adversarial programs: all were rejected by the checker before the
  runtime (no unsoundness in the local type system).
- Found and fixed one real soundness hole at module boundaries: field access on
  a module structure returned an unknown type silently, so
  `let s: String = c.radius` passed checking and failed at runtime. Module
  structures are now registered as `alias.Name`, field access resolves unique
  suffixes, and unknown/ambiguous structures are `E0226`.
- Regression: `tests/types.rs::module_struct_fields_are_type_checked`.
- Report: `TURCH_TYPE_SOUNDNESS_REPORT.md`. Full suite: 404 passed.

## Phase 06 record

- Audited values, closures, Rc sharing, session cleanup, registries, buffers,
  VM stack/frames, and error paths (`TURCH_RESOURCE_LIFECYCLE_AUDIT.md`).
- Evidence: 20 repeated runs identical with no leftover processes; 30 bridge
  requests keep exactly one binding (`counter = 30`).
- Improvement: VM call frames use `HashMap::with_capacity`.
- Known retention documented: registries and buffers for the program lifetime,
  cycle leaks (no collector).
- Full suite: 405 passed.

## Phase 07 record

- Stressed the reference registries in JavaScript and Python: 200-object loop
  with identity deduplication, callback interaction, mutation of a frozen
  object (E0337), cross-program handle isolation, nested identity and
  IndexError propagation in Python.
- Verified: identity is stable per object, mutations propagate, exceptions
  become E0337, ids never cross programs.
- Documented: TURCH errors are thrown `Error` in JS and `SystemExit` in Python.
- Tests: 11 reference tests in `tests/polyglot.rs` (5 new). Full suite:
  410 passed.

## Phase 08 record

- Audited callbacks with bounded tests: multiple callbacks and repeated calls,
  10k-element array argument, structured object argument, unsupported returns
  (function / no value), unknown callback id, Python multiple callbacks, and
  Unicode/collection arguments.
- Improved: a JS callback returning a function or nothing is now an explicit
  `E0336` (`returned a function` / `returned no value`) instead of a confusing
  null error.
- Fixed: the host-declaration collision scan counted `let` inside JS function
  bodies as module-level declarations, producing false `E0509` errors. It now
  tracks brace depth and only considers depth-0 declarations.
- Full suite: 416 passed.

## Phase 09 record

- Audited every stdlib module against checker and interpreter.
- Added: `math.clamp`, `math.sign`, `math.floor`, `math.ceil`, `math.round`,
  `string.index_of`, `string.repeat`; boundary behavior tested for all modules
  (empty collections, unicode indices, parse failures, path edge cases,
  overflow and error paths).
- `string.repeat` rejects negative and >64 MiB counts; `math.floor/ceil/round`
  reject non-finite or out-of-range values with `E0302`.
- JSON module still not added (no dynamic value type; documented).
- Tests: 5 new in `tests/stdlib.rs` (11 total). Full suite: 421 passed.

## Phase 10 record

- Design: TURCH has no dynamic JSON value type and recursive enums are not
  supported, so JSON is exposed in a typed way instead of a `Json` enum:
  `json.stringify(value)` for any value, `json.is_valid`, `json.get`/`json.at`
  returning canonical JSON text, and `json.parse_int/float/bool/string`
  returning typed `Result`s.
- Round-trip tests: `parse_int(stringify(42)) == Ok(42)`, unicode strings,
  i64 maximum, structures and maps serialized as objects.
- Tests: `tests/json.rs` (7). Full suite: 428 passed.
- Known limits: no general dynamic JSON value, no reconstructing arbitrary
  structures from text; `get`/`at` return raw JSON text.

## Phase 11 record

- Audited bytecode generation and execution for underflow, jump targets, call
  targets, stack-height consistency, and fall-through.
- Implemented `vm::validate`, called by `vm::run` before execution; malformed
  bytecode is now an `E0400` diagnostic.
- The validator initially rejected valid short-circuit bytecode because a
  `Jump` was simulated as falling through; fixed and covered by the whole suite.
- Tests: `tests/vm_validation.rs` (9) plus the existing VM fuzz tests.
- Full suite: 437 passed. Document: `TURCH_BYTECODE_VALIDATION.md`.

## Decisions

1. The interpreter stays the semantic reference; a VM discrepancy is either
   fixed or documented as an explicit `E0400` rejection.
2. Research-only phases are labeled RESEARCH, partial ones PARTIAL.
3. No new third-party Rust dependencies without written justification.
