# TURCH IR Compatibility

Phase 12 of the integration marathon (and Phase 50 of the 100-phase mission).
Date: 2026-12-16.
Sources: `src/ir.rs` (lowering, evaluator, C and WASM emitters) and the test
`ir::tests::lowering_is_explicit_about_the_supported_subset`.

## 1. Principle

The IR is a **prototype**, not the production path. It accepts a documented
scalar subset and rejects everything else explicitly (`Err(String)`), never by
silently dropping code. `turch run` and `turch run --vm` do not use it.

## 2. Construct matrix

| Construct | IR | Evidence |
| --- | --- | --- |
| Int/Bool literals | YES | lowering test |
| Arithmetic `+ - * / %`, comparisons, `&&`, `\|\|` | YES | lowering test |
| Unary `-`, `!` | YES | lowering test |
| `let`, assignment | YES | lowering test |
| `print(...)` (statement) | YES | lowering test |
| `if`/`else`, `while`, `return` | YES | lowering test |
| Function declarations, calls, recursion | YES | `function_calls_and_recursion_match_the_interpreter` |
| String literals | NO | rejected explicitly |
| Structures and field access | NO | rejected explicitly |
| Arrays, tuples, maps | NO | rejected explicitly |
| Closures and function values | NO | rejected explicitly |
| Enums, `match`, payload patterns | NO | rejected explicitly |
| `Result` / `Option` constructors, `?` | NO | rejected explicitly |
| `for` range and collection loops | NO | rejected explicitly |
| Method calls, trait dispatch | NO | rejected explicitly |
| Imports and standard-library calls | NO | rejected explicitly |
| `dyn Trait`, generics beyond erasure | NO | rejected explicitly |

## 3. Consumers of the IR

| Consumer | Status | Notes |
| --- | --- | --- |
| Evaluator (`IrProgram::run`) | EXPERIMENTAL | Differentially tested against the interpreter |
| C emitter (`emit_c`, `emit_c_linked`) | RESEARCH | gcc-validated; ABI v0 (`TURCH_ABI_DESIGN.md`) |
| WASM emitter (`emit_wasm`) | RESEARCH | Node-validated; straight-line blocks only |
| `turch native` | EXPERIMENTAL | IR -> C -> gcc -> executable |
| Production `turch run` / VM | NOT USED | The VM compiles from the AST |

## 4. Known limitations

- No type information is preserved in the IR (values are a small Int/Bool union).
- The evaluator and emitters each interpret the IR independently; the C and
  WASM emitters share the subset but not the semantics checks.
- Branches are not structured, so the WASM emitter only accepts straight-line
  blocks.
- Constant folding is the only optimization; CFG reachability elimination exists
  but is not applied automatically.

## 5. Verification

```text
cargo test --lib ir::   -> 13 passed
cargo test             -> see TURCH_100_PHASE_TEST_LOG.md
```
