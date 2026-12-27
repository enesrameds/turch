# TURCH Ecosystem Progress

Persistent handoff file for the 50-phase ecosystem mission (standard library,
developer tooling, package/workspace ecosystem, documentation, applications).
Read this first after a context compaction.

## Collaboration boundary

- Core Engineer owns compiler internals: `lexer`, `parser`, AST, `checker`
  type-system internals, `interpreter` execution semantics, `vm`, `ir`,
  `backend`, memory model, polyglot adapters.
- This mission owns: standard library surface, CLI UX, formatter, linter, REPL,
  LSP, package manager, workspace management, documentation generator, docs,
  examples, website, developer workflows, ecosystem integration tests.
- Shared files (`src/lib.rs`, `src/cli.rs`, `src/interpreter.rs` stdlib
  dispatch, `src/checker.rs` stdlib signature table) are edited **additively
  only**, after backing them up under `target/ecosystem_backups/`.
- Core-owned files are listed in `TURCH_CORE_INTEGRATION_REQUESTS.md` when an
  interface is needed.

## Baseline (2026-12-15)

- Repository: `C:\Users\User\Desktop\Projects\turch` (not a git repository).
- Version: `0.1.0-beta`.
- `cargo test` baseline at mission start: **18 Python-polyglot tests failed**
  (`tests/polyglot.rs`, `py_*`), matching the Core Engineer's in-progress
  Python adapter work (`src/polyglot/python.rs` modified minutes earlier).
  This is core-owned and explicitly not assumed stable; ecosystem validation
  runs targeted suites that exclude polyglot while that work is in flight.
- Rust toolchain: current stable (1.100.0 per `TURCH_100_PHASE_PROGRESS.md`),
  Node.js 22, Python 3.12, gcc available.

## Audit summary (phases 1, 11, 21, 31)

- Standard library: 10 modules (`math`, `string`, `collections`, `io`, `time`,
  `system`, `path`, `testing`, `json`, `error`) implemented in
  `interpreter::call_stdlib`, with signatures duplicated in
  `checker::register_stdlib` and a special-case path for polymorphic
  `collections` helpers. Missing: Unicode helpers, more string search/transform,
  more collection predicates, time formatting, JSON path helpers, file-system
  operations beyond read/write, environment access.
- CLI: 15 commands. `print_help` lists only 8 of them and omits `deps`, `clean`,
  `repl`, `lint`, `lsp`, `native`, `backends`, `bridge`. `fmt` only reindents.
  No project scaffolding, no documentation generator, no workspace commands.
- Package manager: line-based `turch.pkg`, path dependencies, transitive
  resolution, FNV lock hashes. No version constraints, no dev dependencies, no
  workspace, no cache, no metadata in the lock.
- LSP: initialize, didOpen/didChange, publishDiagnostics, hover, definition,
  shutdown/exit. No completion, symbols, formatting, references, rename.
- REPL: one statement per line, `:help`, `:quit`, `:reset`. No multiline, no
  load, no type command.
- Linter: one rule (`W0001` unreachable statement).
- Documentation: website has 10 pages; several statements are stale (claims
  "no REPL", "no LSP", "no package manager"). README CLI table is partly stale.
- Examples: 9 small programs; no real applications.
- Website: offline single-file site with playground; generator validates links,
  anchors, directives and page count.

## Phase status

| # | Phase | Status | Evidence |
| --- | --- | --- | --- |
| 01 | Standard library audit | DONE | Audit summary above |
| 02 | Missing APIs and inconsistencies | DONE | Recorded in `TURCH_ECOSYSTEM_DECISIONS.md` and final report |
| 03 | String utilities | PENDING | |
| 04 | Unicode utilities | PENDING | |
| 05 | Collection APIs | PENDING | |
| 06 | Math APIs | PENDING | |
| 07 | File and path APIs | PENDING | |
| 08 | Time and date APIs | PENDING | |
| 09 | JSON parsing and serialization | PENDING | |
| 10 | Standard library conformance tests | PENDING | |
| 11 | CLI architecture audit | DONE | Audit summary above |
| 12 | CLI commands and help output | PENDING | |
| 13 | Compiler diagnostic presentation | PENDING | |
| 14 | REPL usability | PENDING | |
| 15 | Multiline REPL input | PENDING | |
| 16 | Formatter | PENDING | |
| 17 | Linter | PENDING | |
| 18 | LSP completion | PENDING | |
| 19 | Hover and go-to-definition | PENDING | |
| 20 | LSP diagnostics and document sync | PENDING | |
| 21 | Package manager audit | DONE | Audit summary above |
| 22 | Package manifest | PENDING | |
| 23 | Dependency version constraints | PENDING | |
| 24 | Lockfile reliability | PENDING | |
| 25 | Local package dependencies | PENDING | |
| 26 | Package caching | PENDING | |
| 27 | Workspace configuration | PENDING | |
| 28 | Workspace-level commands | PENDING | |
| 29 | Build artifact management | PENDING | |
| 30 | Reproducible builds | PENDING | |
| 31 | Documentation audit | DONE | Audit summary above |
| 32 | Getting-started tutorial | PENDING | |
| 33 | Language examples | PENDING | |
| 34 | Standard library reference | PENDING | |
| 35 | CLI reference | PENDING | |
| 36 | Package manager documentation | PENDING | |
| 37 | Error troubleshooting guide | PENDING | |
| 38 | Real-world project tutorials | PENDING | |
| 39 | Website consistency | PENDING | |
| 40 | Validate documentation examples | PENDING | |
| 41 | Command-line utility application | PENDING | |
| 42 | JSON data-processing application | PENDING | |
| 43 | File-processing application | PENDING | |
| 44 | Modular multi-package application | PENDING | |
| 45 | Polyglot demonstration | PENDING | |
| 46 | Application templates | PENDING | |
| 47 | Project initialization | PENDING | |
| 48 | Ecosystem integration test suite | PENDING | |
| 49 | Ecosystem quality audit | PENDING | |
| 50 | Final ecosystem engineering report | PENDING | |

## Checkpoints

- 2026-12-15: repository inspected, baseline recorded, backups made in
  `target/ecosystem_backups/20261215_003549`.
- 2026-12-15: **IR-002 FIXED** (reported by the Research lab). `json.at` clamped
  negative indices with `index.max(0)`; it now rejects them via
  `usize::try_from` and returns the documented
  `Err("Index <n> is out of bounds")`. Regression test
  `json_at_rejects_negative_and_out_of_bounds_indices` in `tests/stdlib.rs`
  covers `0`, `2`, `-1`, `3`, `-100`, and a non-array document.
  Validation: `cargo test --test stdlib --test json --test cli --test cli_tools
  --test package --test lsp --test conformance` all green; the lab crate suite
  is green (one ignored test).
