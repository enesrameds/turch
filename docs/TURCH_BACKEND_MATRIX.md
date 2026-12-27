# TURCH Backend and Execution Compatibility Matrix

Phase 03 of the 100-phase mission. Date: 2026-12-13.
Sources: `TURCH_VM_COMPATIBILITY.md`, `TURCH_IR_DESIGN.md`,
`TURCH_NATIVE_BACKEND_RESEARCH.md`, `TURCH_WASM_RESEARCH.md`,
`POLYGLOT_COMPATIBILITY_MATRIX.md`, and the test suites.

Legend: YES = supported and tested; NO = rejected explicitly; PARTIAL =
supported with documented limits; n/a = not applicable.

| Language feature | Interpreter | VM | IR prototype | C prototype | WASM prototype | Polyglot runtime |
| --- | --- | --- | --- | --- | --- | --- |
| Int/Float/String/Bool literals | YES | YES | YES | YES | YES | YES |
| Arithmetic, comparisons | YES | YES | YES | YES | PARTIAL (no comparisons) | YES |
| Short-circuit `&&`/`\|\|` | YES | YES | NO | NO | NO | YES |
| Variables, reassignment | YES | YES | YES | YES | YES | YES |
| `if` / `else` | YES | YES | YES | YES | NO (single block) | YES |
| `while` | YES | YES | YES | YES | NO | YES |
| `for` range | YES | YES | NO | NO | NO | YES |
| `for` collection | YES | NO (`E0400`) | NO | NO | NO | YES |
| Functions, recursion | YES | YES | NO | NO | NO | YES |
| Generic functions | YES | YES | NO | NO | NO | YES |
| Closures / function values | YES | NO (`E0400`) | NO | NO | NO | YES |
| Structures, field access | YES | NO (`E0400`) | NO | NO | NO | YES |
| Arrays / tuples / maps | YES | NO (`E0400`) | NO | NO | NO | YES |
| Enums, `match`, payloads, guards | YES | NO (`E0400`) | NO | NO | NO | YES |
| `Result`, `Ok`/`Err`, `?` | YES | NO (`E0400`) | NO | NO | NO | YES |
| Traits, method dispatch | YES | NO (`E0400`) | NO | NO | NO | YES |
| Modules, imports, stdlib | YES | NO (`E0400`) | NO | NO | NO | YES |
| Host values (JSON) | n/a | n/a | n/a | n/a | n/a | YES |
| Host callbacks | n/a | n/a | n/a | n/a | n/a | YES |
| Shared references | n/a | n/a | n/a | n/a | n/a | YES (opt-in) |

## Reading the table

- The **interpreter** is the reference for the whole language.
- The **VM** runs the scalar core and rejects everything else with `E0400` at
  compile time (never a silent divergence). Its output matches the interpreter
  on every accepted program (`tests/parity.rs`).
- The **IR prototype** (`src/ir.rs`) covers statements and scalar expressions
  for a small subset; it is not wired into the production pipeline.
- The **C prototype** and **WASM prototype** are emitted from the IR, so they
  inherit its subset and are research only. The C module uses checked
  arithmetic helpers; the WASM module is a straight-line function.
- The **polyglot runtime** executes TURCH segments through the bridge
  `Session` (the same interpreter semantics) and adds host values, callbacks,
  and references.

## Backend capability summary

| Backend | Status | Executable by the CLI | Real runtime validation |
| --- | --- | --- | --- |
| Interpreter | IMPLEMENTED | YES (`turch run`) | full suite |
| VM | EXPERIMENTAL | YES (`turch run --vm`) | parity harness |
| IR | EXPERIMENTAL prototype | NO | unit + differential tests |
| C | RESEARCH prototype | NO | gcc-gated test |
| WASM | RESEARCH prototype | NO | Node `WebAssembly.Module` test |
| Polyglot (JS/TS/PY) | IMPLEMENTED (limited) | YES (`turch polyglot run`) | real Node/tsc/Python tests |

No backend other than the interpreter claims full language support, and none
of the prototypes is presented as a production backend.
