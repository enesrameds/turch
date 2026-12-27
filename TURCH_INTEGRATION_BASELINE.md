# TURCH Integration Baseline

Phase 01 of the second engineering mission. Date: 2026-12-13.

## Environment

| Item | Value |
| --- | --- |
| OS | Windows 11 |
| Rust | rustc/cargo 1.100.0 |
| Node | v22.23.5 |
| TypeScript | tsc 5.8.3 |
| Python | 3.12.10 |
| Published version | `0.1.0-beta` (unchanged) |

## Baseline commands (executed)

| Command | Result |
| --- | --- |
| `cargo fmt --check` | 0, clean |
| `cargo check` | 0, zero warnings |
| `cargo test` | 0, **387 passed, 0 failed, 0 ignored** |
| `cargo build --release` | 0 |
| `node website/build.mjs` | 0 |
| `node website/test-demo.mjs` | all checks passed |

## Suite composition (387 tests)

87 library unit tests plus 24 integration suites: `audit` 18, `cli` 9,
`cli_tools` 9, `closures` 11, `docs` 3, `errors` 10, `frontend` 17,
`generics` 11, `iteration` 10, `language` 30, `lsp` 3, `match` 11,
`modules` 8, `package` 6, `polyglot` 86, `polyglot_fuzz` 4, `release` 3,
`stdlib` 6, `traits` 14, `types` 23, `vm` 4, `vm_compat` 2, `vm_fuzz` 2.

## Feature status verified against the codebase

| Area | Status |
| --- | --- |
| Interpreter | Complete reference engine |
| Bytecode VM | EXPERIMENTAL, scalar subset (`TURCH_VM_COMPATIBILITY.md`) |
| Generic functions | IMPLEMENTED (function subset) |
| Traits / impl / static dispatch | IMPLEMENTED (subset) |
| Payload enums, match guards | IMPLEMENTED |
| Transitive modules | IMPLEMENTED (global aliases) |
| Collection iteration | IMPLEMENTED (arrays, uniform tuples, map keys) |
| Standard library | `math`, `string`, `collections`, `io`, `time`, `system`, `path`, `testing` |
| Polyglot JS/TS/Python | IMPLEMENTED (JSON copies, callbacks, opt-in references) |
| IR prototype | EXPERIMENTAL (`src/ir.rs`, not in the production path) |
| C / WASM backends | RESEARCH prototypes, not supported backends |
| REPL / linter / LSP | EXPERIMENTAL |
| Package manager | Local prototype only |

## Uncommitted changes

The directory is not a git repository; all work is local files (no tags, no
commits). Nothing is reset or cleaned by this mission.

## Existing failures

None at baseline.

## Technical debt carried over

1. Two execution engines without a shared production IR.
2. Monolithic `checker.rs`, `interpreter.rs`, `cli.rs`.
3. No cycle collector (reference cycles leak).
4. Duplicated adapter logic between the JavaScript and Python generators.
5. Heuristic host-declaration scanning in the adapters.
6. Documentation counts are maintained manually.
7. Formatter is indentation-only; no doc generator; no debugger.
8. VM lacks composite values, closures, enums, `Result`, iteration, traits.
