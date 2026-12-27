# TURCH Ecosystem 50-Phase Progress

Persistent handoff file for the documentation/examples/website mission.
Read this first after a context compaction.

## Collaboration boundary

- **This mission owns:** `docs/**`, `examples/**`, `website/**`,
  `TURCH_ECOSYSTEM_50_PHASE_PROGRESS.md`, `TURCH_ECOSYSTEM_50_PHASE_REPORT.md`.
- **Core owns:** `src/**`, production tests, compiler/runtime.
- **Lab owns:** `lab/**`, independent quality research.
- No production code, test file, manifest, or another agent's document was
  modified by this mission.

## Working rules

- Every documented claim is verified against the current binary/source before
  it is published; unverified material is labeled UNVERIFIED.
- Existing website pages are improved in place (the documentation test pins
  exactly ten content pages, so no page is added).
- New examples are run with `turch run` and their real output is recorded.

## Phase status

| # | Phase | Status | Evidence |
| --- | --- | --- | --- |
| 01 | Inspect documentation structure | DONE | 10 pages, 17 snippets, generated site, guides |
| 02 | Missing documentation sections | DONE | Guides created for the gaps; see report |
| 03 | Outdated feature descriptions | DONE | CLI reference, Getting Started, home, roadmap corrected |
| 04 | Inconsistent terminology | DONE | "experimental"/"planned" status vocabulary applied |
| 05 | Installation instructions | DONE | Getting Started reviewed and corrected |
| 06 | First-program tutorial | DONE | Hello example verified and page reviewed |
| 07 | Syntax documentation review | DONE | Grammar sections audited; assignment, `for`, collections, functions corrected |
| 08 | Type-system documentation review | DONE | Type table checked against `src/types.rs`; `Option[T]` added; generics/traits corrections applied |
| 09 | Error-handling documentation review | DONE | `examples/errors.turch` run; error module documented |
| 10 | Prioritized documentation audit | DONE | In `TURCH_ECOSYSTEM_50_PHASE_REPORT.md` |
| 11 | Primitive types | DONE | Type table checked against `types.rs`; `Option[T]` row added |
| 12-17 | Variables, functions, control flow, collections, structs/enums, matching | DONE | Reference audited against parser/checker/tests; wrong claims corrected |
| 18 | Modules | DONE | Modules paragraph corrected (transitive imports, no E0242, known runtime limit) |
| 19 | Generics and traits | DONE | Generic structures/functions, bounds, dispatch verified and documented; limitations corrected |
| 20 | Error handling | DONE | `Result`/`?`/`match` and `error` module verified; reference corrected |
| 21 | Getting-started guide | DONE | `getting-started.html` updated with a verified workflow section |
| 22 | Project structure guide | DONE | `docs/guides/project-structure.md` |
| 23 | CLI usage guide | DONE | `docs/guides/cli-usage.md` |
| 24 | REPL guide | DONE | `docs/guides/repl.md` |
| 25 | Testing guide | DONE | `docs/guides/testing.md` |
| 26 | Formatting and linting guide | DONE | `docs/guides/formatting-and-linting.md` |
| 27 | Module organization guide | DONE | `docs/guides/modules.md` |
| 28 | Standard-library navigation | DONE | `docs/guides/standard-library.md` |
| 29 | Troubleshooting guide | DONE | `docs/guides/troubleshooting.md` |
| 30 | Migration and compatibility notes | DONE | `docs/guides/migration-and-compatibility.md` |
| 31 | Audit existing examples | DONE | All 9 original examples run; outputs match the test expectations |
| 32 | Hello-world example | DONE | Existing `examples/hello.turch` verified |
| 33 | Functions example | DONE | Existing `examples/functions.turch` verified |
| 34 | Control-flow example | DONE | Existing `conditions.turch`, `loops.turch` verified |
| 35 | Collections example | DONE | Existing `examples/collections.turch` verified |
| 36 | Struct and enum example | DONE | `examples/enums.turch` added and run |
| 37 | Error-handling example | DONE | `examples/errors.turch` added and run |
| 38 | Module example | DONE | `examples/modules/` added and run |
| 39 | Standard-library example | DONE | `examples/stdlib.turch` added and run |
| 40 | Integrated demonstration project | DONE | `examples/project/` runs and its 5 tests pass |
| 41 | Documentation navigation review | DONE | `docs/guides/index.md` plus existing site navigation |
| 42 | Cross-links between guides | DONE | Every guide links to related guides (link check: all resolve) |
| 43 | Example consistency | DONE | Style, naming, and output format consistent across new examples |
| 44 | Expected-output sections | DONE | Output added to every new example section on the Examples page |
| 45 | Troubleshooting references | DONE | Every known limitation has an entry or a reference |
| 46 | Beginner onboarding friction | DONE | Getting Started workflow section; gaps recorded in the report |
| 47 | Advanced-user documentation gaps | DONE | `docs/guides/tooling-and-editors.md` (LSP, debugger, doc generator, backends, native, polyglot) |
| 48 | Website content audit | DONE | Stale claims corrected on six pages |
| 49 | Prioritized ecosystem roadmap | DONE | In the final report |
| 50 | Final ecosystem report | DONE | `TURCH_ECOSYSTEM_50_PHASE_REPORT.md` |

## New examples verified this session

| Example | Command | Result |
| --- | --- | --- |
| `examples/enums.turch` | `turch run` | small circle/12, rectangle/12, square/25, empty/0 |
| `examples/errors.turch` | `turch run` | ok: 12, two error lines, three error-context lines |
| `examples/closures.turch` | `turch run` | 15, 10, `[1, 4, 9, 16, 25]`, `[2, 4]`, 15, 15 |
| `examples/generics.turch` | `turch run` | 42, `label(hi)`, `label(a)`, `count(3)` |
| `examples/stdlib.turch` | `turch run` | 22 lines across 7 modules |
| `examples/modules/main.turch` | `turch run` | 25, 7, `squared=25 manhattan=7` |
| `examples/project/src/main.turch` | `turch run` | expense report + `Ok(0)` |
| `examples/project/src/expense_test.turch` | `turch test` | 5 passed, 0 failed |

## Validation commands

```text
node website/build.mjs      -> Pages: 10, snippets 17/17, examples 14
node website/test-demo.mjs  -> all checks passed
cargo test --test docs      -> 3 passed
all examples + modules + project run/test -> PASS
```

## Second wave - cross-agent cycle (2026-12-16)

Inputs read:

- `TURCH_CORE_50_PHASE_PROGRESS.md`: Core 50-phase mission complete; baseline
  681 tests, later 686 with the new `src/pretty.rs`; no public API change in
  that mission (CORE-001..CORE-015 are listed in the integration requests).
- `TURCH_100_PHASE_PROGRESS.md`: all 100 phases no longer pending.
- `TURCH_LAB_50_PHASE_FINDINGS.md`: LAB50-002..014 reviewed; ecosystem-relevant
  items recorded in `docs/guides/troubleshooting.md`.

Corrections made because Core's implementation moved:

- `system.args()` now returns the arguments after the source file
  (`turch run app.turch alpha beta` -> `[alpha, beta]`), verified by running it.
  Corrected in `language-reference.html`, `getting-started.html`, `cli.html`,
  `docs/guides/standard-library.md`, `docs/guides/cli-usage.md`,
  `examples/README.md`, and `examples/project/README.md`.
- LSP now has `documentSymbol` and `completion` handlers (not advertised in
  capabilities); documented in `tooling-and-editors.md` and `cli.html`.
- REPL now collects multi-line constructs and supports `:env`; `repl.md`,
  `cli.html`, `getting-started.html`, and `cli-usage.md` were corrected.
- Linter now has `W0001` (unreachable), `W0002` (constant `if` condition), and
  `W0003` (empty block); the formatting guide lists all three.
- `turch.pkg` now supports workspace members (`member <name> = <path>`, one
  shared lock file); the project-structure guide was corrected.

New ecosystem work in this wave:

- `docs/guides/tooling-and-editors.md` (advanced tooling, phase 47).
- Related-link sections in every guide (phase 42; all links resolve).
- `examples/README.md` - index of all verified examples.
- Lab open defects table in `troubleshooting.md`.

Resumable checkpoint:

- [x] Documentation comments: Core now retains `///` comments and `turch doc`
      renders them. The apparent "single-line" limitation was investigated and
      is really a UTF-8 BOM issue: a `///` comment on the first line of a
      BOM-prefixed file is dropped because `docgen::doc_for` uses
      `trim_start()`. Verified with BOM/no-BOM probes; documented accurately and
      filed as `ECO-CORE-001` in the 50-phase report (Core-owned, not modified).
- [ ] Watch for further Core changes (`src/cli.rs` changed at 02:22 on
      2026-12-16); re-verify help, REPL, lint, and doc behavior before each
      documentation update.
- [ ] Root documents (`COMPILER_LIMITATIONS.md`, `TURCH_LANGUAGE_SPECIFICATION.md`,
      `TURCH_VM_COMPATIBILITY.md`) contain stale claims per LAB50-006 but are
      outside this mission's ownership; recommend their owners update them.

Latest validation: `node website/build.mjs` -> 10 pages, 17/17 snippets, 14
examples; `cargo test --test docs` -> 3 passed.

## Checkpoints

- 2026-12-16: documentation structure inspected; all existing examples
  executed; six new examples plus an integrated project created and verified;
  website pages corrected and regenerated; nine developer guides added;
  progress and final report written.
