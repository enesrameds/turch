# TURCH Research, Quality & Performance Lab - Progress

Persistent handoff file for the 50-phase research and quality mission.
Read this first after a context compaction.

## Collaboration boundary

- **Core Engineer** owns `lexer`, `parser`, AST, `checker`, `interpreter`,
  `vm`, `ir`, `backend`, memory model, polyglot adapters.
- **Ecosystem Engineer** owns the standard library surface, CLI, formatter,
  linter, REPL, LSP, package manager, workspace, documentation, website.
- **This lab** owns independent validation, test infrastructure, fuzzing,
  differential testing, benchmarks, and reproducible reports. Production code
  is not edited silently. Confirmed defects become integration requests in
  `TURCH_LAB_INTEGRATION_REQUESTS.md` and cross-agent notes in
  `TURCH_MULTI_AGENT_INTEGRATION.md`.

All lab code lives in `lab/` (a separate crate) and `lab/repro/`; reports live
at the repository root as `TURCH_LAB_*.md`. Nothing in `lab/` is part of the
production build.

## Baseline (2026-12-15)

- Repository: `C:\Users\User\Desktop\Projects\turch` (not a git repository).
- Toolchain: rustc/cargo 1.100.0, Node v22.23.5, Python 3.12.10, gcc 16.2.0.
- `cargo test --all-targets`: **18 Python polyglot failures at first
  measurement** (`NameError: name '__atexit' is not defined`), matching the
  Core Engineer's in-flight Python adapter work recorded in
  `TURCH_ECOSYSTEM_PROGRESS.md`. Re-run after that work settled: **105 passed,
  1 failed** (`py_turch_errors_are_catchable_exceptions`).
- The remaining failure is a **test assertion defect**, not a product defect:
  the generated `TurchError` *is* a `RuntimeError` subclass, but
  `type(error).__name__` is `"TurchError"`, so the test's substring check for
  `"RuntimeError"` is wrong. The exception message assertion passes.
- Existing suites are broad (437+ Rust tests at the previous mission baseline,
  conformance, parity, VM fuzz, polyglot fuzz, stress, backends). The lab's job
  is to find what they do not cover, not to duplicate them.

## Lab layout

```text
lab/
  Cargo.toml            independent crate, path-dependency on the TURCH library
  src/lib.rs            deterministic PRNG, panic-safe runners, generators
  src/bin/lab_bench.rs  dependency-free benchmark driver
  tests/                property, differential, limit, backend and stdlib tests
  repro/                minimized bug reproductions and expected results
```

Run the lab with:

```sh
cargo test --manifest-path lab/Cargo.toml
cargo run --release --manifest-path lab/Cargo.toml --bin lab-bench
```

## Phase status

| # | Phase | Status | Evidence |
| --- | --- | --- | --- |
| 01 | Audit test architecture | IN_PROGRESS | Baseline above; existing suite inventory |
| 02 | Identify untested features | PENDING | |
| 03 | Language-wide regression suite | PENDING | |
| 04 | Interpreter behavior tests | PENDING | |
| 05 | VM behavior tests | PENDING | |
| 06 | Interpreter vs VM differential | PENDING | |
| 07 | Compiler error tests | PENDING | |
| 08 | Parser edge cases | PENDING | |
| 09 | Standard library behavior | PENDING | |
| 10 | End-to-end application tests | PENDING | |
| 11 | Lexer fuzzing research | PENDING | |
| 12 | Lexer fuzz tests | PENDING | |
| 13 | Parser fuzzing research | PENDING | |
| 14 | Parser fuzz tests | PENDING | |
| 15 | Malformed source handling | PENDING | |
| 16 | Deeply nested expressions | PENDING | |
| 17 | Recursion and stack limits | PENDING | |
| 18 | Collection edge cases | PENDING | |
| 19 | Generic type combinations | PENDING | |
| 20 | Long-running programs | PENDING | |
| 21 | Bytecode consistency | PENDING | |
| 22 | Invalid bytecode rejection | PENDING | |
| 23 | Source maps | PENDING | |
| 24 | Error propagation consistency | PENDING | |
| 25 | Module resolution | PENDING | |
| 26 | Cross-module generics | PENDING | |
| 27 | Trait dispatch | PENDING | |
| 28 | Backend capability claims | PENDING | |
| 29 | Generated C output | PENDING | |
| 30 | Generated WASM output | PENDING | |
| 31 | Benchmark methodology | PENDING | |
| 32 | Arithmetic benchmark | PENDING | |
| 33 | Function-call benchmark | PENDING | |
| 34 | Recursion benchmark | PENDING | |
| 35 | String benchmark | PENDING | |
| 36 | Collection benchmark | PENDING | |
| 37 | Allocation benchmark | PENDING | |
| 38 | Compilation-time benchmark | PENDING | |
| 39 | Interpreter vs VM benchmark | PENDING | |
| 40 | Top five bottlenecks | PENDING | |
| 41 | Compiler optimization research | PENDING | |
| 42 | Bytecode optimization research | PENDING | |
| 43 | Memory management research | PENDING | |
| 44 | Incremental compilation research | PENDING | |
| 45 | Concurrency research | PENDING | |
| 46 | SIMD research | PENDING | |
| 47 | Native backend research | PENDING | |
| 48 | Technical debt and architecture risk | PENDING | |
| 49 | Complete reliability audit | PENDING | |
| 50 | Final evidence-based report | PENDING | |

## Findings so far

1. **Transient baseline:** 18 Python polyglot tests failed while the Core
   Engineer was editing `src/polyglot/python.rs`. Recorded, not filed as a bug;
   re-measurement is required after concurrent work settles.
2. **Test defect (confirmed):** `tests/polyglot.rs`
   `py_turch_errors_are_catchable_exceptions` asserts
   `"RuntimeError" in type(error).__name__`. The generated class is
   `TurchError(RuntimeError)`, so the correct assertion is
   `isinstance(error, RuntimeError)`. Product behavior is correct.
3. **Stdlib defect (confirmed):** `json.at(text, index)` clamps a negative
   index with `index.max(0)`, so `json.at("[10,20]", -1)` returns `10` instead
   of an out-of-bounds error. See `TURCH_LAB_FINDINGS.md`.

## Checkpoints

- 2026-12-15: repository and progress reports read; baseline measured; lab
  crate scaffolded.
