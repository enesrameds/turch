# TURCH Polyglot Implementation Plan

Status: Phases 0-2 complete, Phase 3+ pending. This plan is ordered and each
phase is reviewable on its own.

## Phase status

| Phase | Scope | Status |
| --- | --- | --- |
| 0 | Repository inspection | DONE |
| 1 | Architecture specification | DONE (`POLYGLOT_ARCHITECTURE.md`, this file, `POLYGLOT_COMPATIBILITY.md`) |
| 2 | Scanner and block extraction | DONE (`src/polyglot/`, CLI `scan`/`extract`) |
| 2b | TURCH checking and source mapping | DONE (CLI `check`, `tests/polyglot.rs`) |
| 3 | Mixed-syntax analyzer | DONE (`src/polyglot/mixed.rs`, `--mixed`) |
| 4 | Host bridge runtime (`turch bridge`, JSON protocol, value conversion) | DONE |
| 5 | JavaScript end-to-end adapter | DONE (`polyglot build/run`, Node-verified) |
| 6 | TypeScript adapter | DONE (`tsc --noEmit` + Node type stripping, host-line mapped errors) |
| 7 | Python adapter | DONE (`polyglot build/run`, line-preserving output) |
| 8 | Rust and C/C++ research | DONE as design research (`research/polyglot-rust-and-c.md`) |
| 9 | CLI integration for execution | DONE (`scan`, `check`, `extract`, `build`, `run`, `languages`; internal `bridge`) |
| 10 | Documentation and release | DONE (document set, README, CHANGELOG, site pages) |
| 11 | Persistent bridge process | DONE (default for JS/TS and Python; `--bridge oneshot` fallback) |

## Phase 0 - Repository inspection (done)

The TURCH repository is a dependency-free Rust implementation with a
tree-walking interpreter as the reference engine and an experimental bytecode
VM. Its frontend (`lexer`, `parser`, `checker`) is a pure function pipeline;
the CLI dispatches subcommands in `src/cli.rs`. An unintegrated polyglot module
(`src/polyglot/`) already existed in the working tree; this work adopts it
rather than replacing it. It was not wired into `src/lib.rs`, had no CLI, no
integration tests, and no documentation.

## Phase 1 - Architecture specification (done)

Deliverables: `POLYGLOT_ARCHITECTURE.md`, `POLYGLOT_COMPATIBILITY.md`, and this
plan. Key decisions recorded there:

- Extraction to ordinary TURCH source, then reuse of the normal frontend.
- No host parser in the TURCH binary.
- Host execution only through adapters and a bridge, never by executing host
  code inside TURCH.
- Honest per-language status: scanning is not integration.

## Phase 2 - Scanner and extraction (done)

Implemented in `src/polyglot/`:

- `markers.rs`: comment syntax, configurable directives, 16 presets.
- `scanner.rs`: multi-line strings and block comments per host dialect.
- `extractor.rs`: block detection, directive parsing (`@import`, `@export`),
  diagnostics `E0501`-`E0507`, assembly of TURCH source.
- `source_map.rs`: generated-to-host offset mapping.
- `bridge.rs`: host interface IR.

Fixed during integration:

- The module was not compiled at all (missing from `src/lib.rs`).
- The synthetic prelude structure was named `__PolyglotHost`, which TURCH's
  parser does not accept as an implicit structure literal (the name must start
  uppercase). Renamed to `PolyglotHost`.
- Directive name spans were computed from the marker text but added to the raw
  line start, so `@import base` in `# @import base: Int` pointed two columns too
  far right. The comment-wrapper offset is now accounted for.
- The closing marker default was `@end`; the official syntax is `@endturch`.
  The opening marker no longer requires a trailing `{`.

Tests: unit tests in each module plus 23 integration tests in
`tests/polyglot.rs`.

## Phase 3 - Mixed-syntax analyzer (done)

Deliverable: statement segmentation inside a block and deterministic
classification into TURCH nodes and host nodes, preserving host byte ranges.

Steps:

1. Add `mixed.rs` with `MixedProgram { nodes: Vec<MixedNode> }` and
   `MixedNode { language: LanguageId, host_range: Range<usize>, text: String }`.
2. Segment by brackets/strings/comments, reusing `ScanState` in the host
   dialect.
3. Classify by attempting TURCH parse of each segment (strip one trailing `;`),
   with explicit `@host`/`@turch` overrides.
4. Feed TURCH nodes to `check_unit`; validate host nodes only for balanced
   delimiters.
5. Extend `turch polyglot check` to report the per-segment classification and
   add tests for the documented examples.
6. Update `POLYGLOT_COMPATIBILITY.md` with the exact supported subset.

Exit criteria: the interleaved example in the architecture doc classifies
deterministically, and host syntax inside a block no longer produces a raw
TURCH syntax error.

## Phase 4 - Host bridge execution (runtime done)

Deliverables: a value conversion layer and a persistent bridge session.

Steps:

1. Define a versioned JSON-lines protocol between the generated host code and
   `turch bridge` (a new hidden subcommand).
2. Convert host values to TURCH `Value`s and back with the matrix in
   `POLYGLOT_COMPATIBILITY.md` §6; reject lossy conversions explicitly.
3. Keep one interpreter environment alive per session so TURCH declarations
   persist across blocks and calls.
4. Return TURCH bindings to the host; never assign a host name implicitly.
5. Propagate host exceptions as `Result` errors with original location.
6. Tests: integers, floats, booleans, strings, arrays, objects, functions,
   null, unsupported values, duplicate names, shadowing.

Exit criteria: a JavaScript file can pass a value into TURCH, use it, and read
the result back, with documented conversions.

## Phase 5 - JavaScript adapter (done)

Steps:

1. Generate an ESM file from a scanned host file: host code stays, TURCH
   segments become awaited bridge calls.
2. Pre-declare statically discovered TURCH names so host code can reference
   them.
3. Pass the host identifiers named by TURCH segments into each call.
4. Expose TURCH functions as host wrappers.
5. Run real Node tests: TURCH declaration used by JS, JS variable used by
   TURCH, JS function called from TURCH, TURCH function called from JS, arrays
   and objects in both directions, multiple blocks, mapped errors.

Exit criteria: `node generated.mjs` executes a mixed program correctly; no
test may pass merely because the scanner accepted the file.

## Phase 6 - TypeScript adapter

Run the TypeScript compiler on the generated host file, preserve type
annotations in host segments, and document which type information is lost at
the bridge. Requires a TypeScript toolchain on the test machine; tests are
skipped with a clear message if it is absent.

## Phase 7 - Python adapter

Generate Python code where TURCH segments call the bridge through a helper
module. Python indentation is preserved because host segments keep their
original lines. Tests execute real Python programs.

## Phase 8 - Rust and C/C++ research

Produce design documents only until the JS/Python bridges are stable:

- Rust: build script or proc-macro generation, ownership mapping, no
  unrestricted access to Rust variables without a declared bridge.
- C/C++: preprocessing, header inclusion, explicit pointer restrictions; no
  unsafe pointer interoperability without a design review and tests.

## Phase 9 - CLI and toolchain

Add `polyglot build` and `polyglot run` only when an adapter can execute them.
Keep the current exit-code convention: 0 success, 1 source error, 2 usage
error. Never print success for an unimplemented command.

## Phase 10 - Documentation and release

Every example shown as working must be executed by a test. Status labels
(IMPLEMENTED / EXPERIMENTAL / PLANNED / RESEARCH / UNSUPPORTED) must match
`POLYGLOT_COMPATIBILITY.md`.

## Risks

| Risk | Mitigation |
| --- | --- |
| Mixed classification misinterprets host code | Deterministic rule, explicit overrides, documented subset |
| Bridge conversions lose data | Explicit conversion matrix; reject out-of-range values |
| Process overhead | One persistent bridge per program, measured |
| Scope divergence between host and TURCH | Single authoritative rule table, integration tests |
| Overclaiming language support | Compatibility matrix distinguishes scan from execution |
| Security expectations | No sandbox claim; host code is executable code |
