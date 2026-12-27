# TURCH Core Integration Requests

Interface changes published by the Core Engineer for the Ecosystem Engineer
and the Research Lab. Status values: OPEN, ACKNOWLEDGED, FIXED, WONTFIX.

The core owns compiler internals (`lexer`, `parser`, AST, `checker`,
`interpreter` execution semantics, `vm`, `ir`, `backend`, memory model,
polyglot adapters). Shared files (`src/lib.rs`, `src/cli.rs`,
`src/interpreter.rs` stdlib dispatch, `src/checker.rs` stdlib signature table)
are edited additively.

## Outgoing (Core -> others)

### CORE-001 - Diagnostic gained structured fields (FIXED in core)
- `Diagnostic` now has `related: Vec<Related>` and
  `suggestion: Option<(Span, String)>`, plus `severity()`, `with_related`,
  `with_suggestion`.
- Compatibility: `Diagnostic::new` keeps its signature; existing construction
  sites are unchanged. Code that builds a `Diagnostic` literal (rare) must add
  the new fields.
- Consumer note: renderers should print `warning[...]` for `W` codes.

### CORE-002 - VM bytecode carries spans and is validated (FIXED in core)
- `vm::Chunk` gained `spans: Vec<Span>` (parallel to `code`). Any code that
  constructs a `Chunk` literal must fill it.
- `vm::run` now calls `vm::validate` first (malformed bytecode is `E0400`).
- New `vm::validate_with_stats` returns the max operand-stack depth per chunk
  (used by `turch build`).

### CORE-003 - Backend capability table (FIXED in core)
- New `src/backend.rs`: `Engine`, `run_engine`, `Support`, `BackendStatus`,
  `BackendCapabilities`, `backends()`, `render_matrix()`.
- New CLI command `turch backends` prints the matrix. The CLI is shared;
  ecosystem owns presentation, core owns the data.

### CORE-004 - Standard library additions (FIXED in core)
- Added `path`, `testing`, `json`, `error` modules and new `math`, `string`,
  `collections` functions in `src/interpreter.rs` plus matching signatures in
  `src/checker.rs::register_stdlib`.
- Additive only. Docs/website updates are ecosystem-owned.

### CORE-005 - Python adapter exception class (FIXED in core)
- A TURCH error in a Python host is now `TurchError(RuntimeError)` (was
  `SystemExit`). Tests should catch `Exception`/`RuntimeError`.
- JavaScript still throws a plain `Error`.

### CORE-006 - Language surface changes (FIXED in core)
- `Result` values can be matched with `Ok(v)`/`Err(e)`.
- Trait methods work inside modules; generic structures (`struct Box[T]`) are
  supported; multiple trait bounds (`T: Show + Scale`) are supported.
- Documentation pages describing these are ecosystem-owned and may need
  updates.

### CORE-007 - `turch native` command (FIXED in core, experimental)
- Builds a native executable through IR -> C -> gcc for the scalar subset.
- The CLI surface is shared; it is experimental and should stay labeled so.

## Incoming (others -> Core)

### IR-001 - Polyglot exception assertion (from the Research Lab)
- **Status: FIXED (2026-12-15).**
- `tests/polyglot.rs::py_turch_errors_are_catchable_exceptions` now asserts
  `isinstance(error, RuntimeError)` instead of a type-name substring.
- Evidence: `cargo test --test polyglot` -> 106 passed, 0 failed.

### IR-002 - Reject negative indices in `json.at` (from the Research Lab)
- **Owner: Ecosystem Engineer.** Not core work; `src/interpreter.rs` stdlib
  dispatch is shared but the standard library surface is ecosystem-owned.

### CORE-008 - Standard-library audit findings (2026-12-15)

- **FIXED (core):** `collections.contains` on a `Map` was accepted by the checker (needle typed as the key) but rejected at runtime with `E0336`. The interpreter now checks map keys; regression test `tests/stdlib.rs::collections_contains_works_on_maps`.
- **OPEN (Ecosystem Engineer):**
  1. `json.at` clamps negative indices (IR-002).
  2. `io.write_file` returns `Result[Int, String]` whose success value is always 0, while `read_file` returns `Result[String, String]`. Consider a consistent shape.
  3. `math.sqrt(Int) -> Int` truncates; there is no Float overload.
  4. `system.args` always returns `[]`; no stdin or environment access.
  5. `time` only exposes `now()`; no formatting or durations.
  6. `ErrorContext` is a predeclared structure name in the checker (reserved); it should be documented in the language reference.
  7. `string.length` counts Unicode scalar values, not graphemes (documented limitation).
- **Architecture:** the stdlib has two sources of truth - `checker::register_stdlib` signatures and `interpreter::call_stdlib` dispatch - plus special cases for polymorphic `collections` helpers. The `contains` defect came from that duplication. Contract tests (Research Lab) or a single table would prevent the next one.
### CORE-009 - File and path API audit (2026-12-15)

Verified platform-aware behavior (Windows host; pinned by `tests/stdlib.rs`):

| Call | Result | Note |
| --- | --- | --- |
| `path.join("a", "b")` | `a\b` | Host separator |
| `path.join("a/", "b")` | `a/b` | Existing separator preserved |
| `path.join("a", "C:/b")` | `C:/b` | An absolute second part overrides the base (Windows) |
| `path.file_name("a/b/")` | `b` | Trailing separator ignored |
| `path.extension("archive.tar.gz")` | `gz` | Last extension only |
| `path.exists(".")` / missing | `true` / `false` | Works for directories too |
| `path.file_name("")` | `E0336` diagnostic | Not a panic |

Open requests for the Ecosystem Engineer:

1. `path.parent("file.txt")` returns `""` (Rust `Path::parent` semantics). Consider `.` or an `Option[String]` model.
2. Missing APIs: `path.is_file`, `path.is_dir`, `path.absolute`/`canonical`, `path.separator`, `io.metadata` (size, modified time), `io.create_dir`, `io.list_dir`, `io.remove_file`.
3. `path.exists` conflates files and directories; document it in the language reference until 2 lands.
### CORE-010 - String and Unicode API additions (2026-12-15)

Added additively to `string` (interpreter dispatch + checker signatures):

| Function | Signature | Behavior |
| --- | --- | --- |
| `chars` | `String -> [String]` | One string per Unicode scalar value |
| `char_at` | `(String, Int) -> String` | Character at a char index; out of bounds is `E0336` |
| `reverse` | `String -> String` | Reverses Unicode scalar values |

Unicode model: operations work on **Unicode scalar values** (`char`), not
grapheme clusters. `length`, `index_of`, `char_at`, `chars`, and `reverse` are
therefore consistent with each other, but combining marks and emoji sequences
(ZWJ families, flags) count as several values. Full grapheme segmentation needs
UAX #29 tables and is not implemented; the language reference should state this.

Regression tests: `tests/stdlib.rs::string_unicode_helpers`,
`string_char_at_out_of_bounds_is_a_diagnostic`.
### CORE-011 - Collection ergonomics (2026-12-15)

Added additively to `collections`:

| Function | Signature | Behavior |
| --- | --- | --- |
| `sort_int` | `[Int] -> [Int]` | Ascending sort, returns a new array (the input is unchanged) |
| `index_of_int` | `([Int], Int) -> Int` | First index or -1 |
| `join` | `([String], String) -> String` | Joins with a separator |

Existing operations remain: `len`, `contains` (arrays, tuples, map keys),
`reverse` (same collection type), `sum`, `map_int`, `filter_int`, `fold_int`.
Still missing (requested earlier): collection growth (`push`/`pop`), iterators,
slicing, keys/values of a map as collections. Regression tests:
`tests/stdlib.rs::collection_ergonomics`,
`collection_ergonomics_types_are_checked`.
### CORE-012 - CLI exit-code audit (2026-12-15)

Measured on the built binary (no code changed by core):

| Invocation | Exit | Expected |
| --- | ---: | --- |
| `run missing.turch` | 2 | 2 (I/O) |
| `run bad.turch` (type error) | 1 | 1 (source) |
| `check syntax.turch` | 1 | 1 |
| `fmt bad.turch` (invalid source) | 1 | 1 |
| `build syntax.turch` | 1 | 1 |
| `test missing.turch` | 2 | 2 |
| `lint missing.turch` | 2 | 2 |
| `backends x` (extra argument) | 2 | 2 (usage) |
| `polyglot check missing.js` | 2 | 2 |
| unknown command | 2 | 2 |
| `run` (no argument) | 2 | 2 |
| `deps` (no `turch.pkg`) | 1 | **2** - a missing manifest is an I/O/usage error, not a source error |

Findings for the Ecosystem Engineer:

1. `deps` should return 2 when `turch.pkg` is missing or unreadable (it returns 1 today). Lock-content drift (`--check`) legitimately returns 1.
2. `print_help` still lists a subset of the commands (already recorded in `TURCH_ECOSYSTEM_PROGRESS.md`).
3. Everything else follows the documented convention (0 success, 1 source/runtime, 2 usage/I/O).
### CORE-013 - Formatter audit (2026-12-15)

Measured: `turch fmt` is **idempotent** (a second run produces identical bytes) but it only
reindents - spacing inside lines is not normalized (`fn  add( a:Int ,b : Int)->Int{`
survives). Pinned by `tests/cli_tools.rs::fmt_is_idempotent`.

Request for the Ecosystem Engineer (formatter owner):

1. **DONE (2026-12-16):** the core AST printer now exists:
   `turch::pretty::print(&Program) -> String` (canonical four-space output,
   precedence-aware parentheses, AST round-trip and idempotence tests in
   `src/pretty.rs`). The formatter should call it instead of reindenting text;
   CLI wiring remains ecosystem-owned.
2. `fmt --check` (exit 1 when changes are needed) would make CI usable.
3. Until then, the current behavior is documented: idempotent reindentation
   only.
### CORE-014 - Package manager audit (2026-12-15)

`src/package.rs` and `turch deps` are the local prototype from the core mission;
the package manager surface is ecosystem-owned (`TURCH_ECOSYSTEM_PROGRESS.md`,
phases 22 and 25 pending). Core did not modify the prototype to avoid
conflicting with that work.

Verified behavior (pinned by 3 new tests in `tests/package.rs`, 9 total):

| Case | Behavior |
| --- | --- |
| Same dependency declared twice with the same path | Deduplicated to one entry |
| Same name with two different paths | `E0207`-style error ("two different directories") |
| Dependency directory deleted after locking | `deps --check` reports it as drifted |
| `--check` without a lock file | Error (exit 2) |

Requested improvements (ecosystem):

1. Version constraints and a solver (the manifest format has room: `dependency name = <range>`).
2. Lock metadata (package name/version, dependency graph edges) instead of one flat line per package.
3. A local cache layout with content-addressed extraction.
4. `turch init` / `turch add` / `turch remove` workflows.
5. SHA-256 instead of FNV-1a for integrity before any registry exists.
### CORE-015 - Workspace support in the package library (2026-12-15)

`src/package.rs` now understands workspace roots additively (the manifest gains
`member <name> = <path>`; no existing key changed and the CLI needed no change
because `turch deps` already calls `resolve`):

- Members are resolved into the **same dependency namespace** as the root, and
  one `turch.lock` is written at the workspace root.
- A name resolved to two different directories across members is an error.
- A missing member directory is an error naming the member.

Tests: `tests/package.rs` (12 total, 3 new). Ecosystem note: CLI-level
workspace commands (`turch workspace ...`), per-member lock sections, and
version constraints remain theirs (CORE-014).