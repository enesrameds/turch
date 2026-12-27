# TURCH Multi-Agent Integration

Coordination record between the Core Engineer, the Ecosystem Engineer, and the
Research, Quality & Performance lab. Updated by the lab. No production code is
modified by the lab.

## Current compatibility findings

| Area | State | Evidence |
| --- | --- | --- |
| Rust test suite | 105/106 polyglot tests pass; one assertion defect | `cargo test --test polyglot` |
| Python polyglot adapter | Working after concurrent core edits settled | 105 polyglot tests pass |
| VM parity | Existing parity corpus passes | `cargo test --test parity` |
| Lab crate | Separate crate, path dependency on `turch` | `cargo test --manifest-path lab/Cargo.toml` |
| Production code ownership | No production files modified by the lab | Lab changes are `lab/**` and `TURCH_LAB_*`/`TURCH_MULTI_AGENT_INTEGRATION.md` |

## Shared interface issues

1. **Test ownership is ambiguous for adapter tests.** `tests/polyglot.rs`
   exercises core-owned adapters but is a shared test file. The lab files a
   request (IR-001) instead of editing it.
2. **Stdlib behavior is duplicated in checker signatures and interpreter
   implementations.** A signature can accept an index while the implementation
   clamps it (IR-002). Contract tests belong with the ecosystem surface.

## Integration requests

See `TURCH_LAB_INTEGRATION_REQUESTS.md`.

- IR-001: correct the polyglot exception assertion (Core Engineer).
- IR-002: reject negative indices in `json.at` (Ecosystem Engineer).

## Regression risks

- Concurrent edits to `src/polyglot/python.rs` can make the baseline red for
  reasons unrelated to the lab; always re-measure before filing.
- The lab depends on the production library by path, so a broken production
  build breaks the lab build too. That is intentional: the lab validates the
  real tree, not a copy.
- No shared files are edited by the lab, so there is no write-write conflict.

## Cross-agent test results

| Date | Command | Result |
| --- | --- | --- |
| 2026-12-15 | `cargo test --all-targets` | 18 Python polyglot failures (transient; core adapter in flight) |
| 2026-12-15 | `cargo test --test polyglot` | 105 passed, 1 failed (F-002) |
| 2026-12-15 | `cargo test --manifest-path lab/Cargo.toml` | see lab smoke test |

## Coordination status

- Core progress file: readable (`TURCH_100_PHASE_PROGRESS.md`).
- Ecosystem progress file: readable (`TURCH_ECOSYSTEM_PROGRESS.md`).
- Shared documentation: this file plus `TURCH_LAB_*.md`.
- Lab infrastructure: `lab/` (independent crate, no production imports).

## Core Engineer update (2026-12-15)

- **IR-001: FIXED.** `tests/polyglot.rs::py_turch_errors_are_catchable_exceptions`
  now asserts `isinstance(error, RuntimeError)`; `cargo test --test polyglot`
  -> 106 passed, 0 failed.
- Core integration requests are published in
  `TURCH_CORE_INTEGRATION_REQUESTS.md` (CORE-001..CORE-007). Highlights:
  `Diagnostic` structured fields, `vm::Chunk.spans` + validation,
  `src/backend.rs` with `turch backends`, stdlib additions (`json`,
  `testing`, `error`, `path`), Python errors are now
  `TurchError(RuntimeError)` (not `SystemExit`), and `turch native`
  (experimental).
- Recently touched core files: `src/lexer.rs` (BOM), `src/parser.rs`,
  `src/checker.rs`, `src/interpreter.rs`, `src/vm.rs`, `src/ir.rs`,
  `src/backend.rs`, `src/polyglot/{common,javascript,python}.rs`, and test
  files. Ecosystem-owned docs/website were not edited by core.
- Note: the repository is now a git repository (initialized by another
  agent). Core does not commit or reset it.

## Core integration notes (2026-12-15, later)

- README.md "What is not implemented" was corrected by Core (it still said the
  REPL, LSP, and package manager did not exist, and listed collection
  iteration and numeric parsing as missing). README is shared documentation -
  Ecosystem Engineer: please keep future edits additive to this correction.
- `tests/polyglot.rs` was edited by Core to fix IR-001 (the lab's request) and
  to add callback/reference/cleanup tests.
- Core owns `src/lsp.rs`, `src/repl.rs`, `src/lint.rs`, `src/debug.rs`,
  `src/docgen.rs`, `src/backend.rs`, `src/ir.rs`, `src/package.rs` (library
  part), and the polyglot adapters.
---

## CONSOLIDATED (2026-12-23)

This document is **historical**. The Core, Ecosystem, and Lab missions have been
unified under a single engineering authority (TURCH CORE). File-ownership
restrictions between agents no longer apply; one maintainer owns
`src/**`, `tests/**`, `lab/**`, `docs/**`, `examples/**`, and `website/**`.
Existing records are kept for traceability, not as active rules.