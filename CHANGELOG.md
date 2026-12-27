# Changelog

All notable changes to TURCH are recorded here. The project uses pre-1.0
versioning: language and CLI behavior may change between minor releases.

`0.1.0-beta` is the last **published** release. The source tree is now
`0.2.0-beta` (prepared, not published): its changelog entry is below. Future
work goes under "Unreleased".

## Unreleased

Future work after 0.2.0-beta.

## 0.2.0-beta — 2026-12-23

Second beta: the consolidated Core/Ecosystem/Lab state. Includes generics and
generic structures, traits with default methods, associated types, trait
objects, associated functions, `Option`, collection iteration, `Result`
matching, transitive modules, the expanded standard library, the experimental
VM with validated bytecode, the polyglot system, native/WASM prototypes, the
REPL, LSP, linter, doc generator, debugger, package tooling, and the audits.
It is not production-ready.

### 30-phase mission

- Added `TURCH_30_PHASE_FINAL_REPORT.md`: the summary of the 30-phase engineering mission (language, runtime, tooling, polyglot, research), with exact test counts and remaining limitations.
- No release was created by that mission; the version was later prepared as `0.2.0-beta` (see "Versioning" below).

### Benchmark suite

- Added `benchmarks/fib_25.turch`, `structs_100k.turch`, and `foreach_100k.turch`.
- Added `TURCH_BENCHMARK_REPORT.md` covering interpreter vs VM, language features, the polyglot bridge, the persistent bridge, callbacks/references, large values, and the frontend.

### Linter

- New `turch lint <file>`: reports unreachable statements after `return`, `break`, or `continue` (`W0001`). Warnings do not change the exit code.
- The diagnostic renderer prints `warning[...]` for `W` codes.

### REPL

- New `turch repl`: persistent session over stdin/stdout, expression echo, error recovery, and `:help`, `:reset`, `:quit` commands. Prompts only on a terminal.
- Known limits: no cross-line static checking, no imports, one statement per line.

### Memory diagnostics

- `turch build` now reports the maximum operand-stack depth per chunk (a memory high-water mark computed by the bytecode validator).

### Deterministic cleanup of generated artifacts

- `turch polyglot run` removes its generated files after a successful run; failures keep them for debugging and `--keep` preserves them.

### Resource lifetime: explicit reference release

- New `turchRelease(value)` (JS/TS) and `turch_release(value)` (Python): drop a shared reference so the host can collect the object; existing TURCH handles become explicit stale-handle errors.
- Fixed Python write-back overwriting host variables passed into TURCH; only TURCH-declared bindings are exported now.

### Performance: function table

- The interpreter stores functions as `Rc<FunctionDecl>` instead of owned declarations, removing a full body clone per call.
- Measured on the audit machine: `calls_100k` 187.4 -> 95.1 ms, `fib_25` 508.3 -> 142.1 ms.

### Type aliases, bounds, and diagnostics

- `type Name = Type` aliases resolved program-wide (chained aliases, cycle `E0261`, duplicate `E0262`).
- Multiple trait bounds per type parameter (`T: Show + Scale`), with ambiguity `E0258`.
- Associated types: `type Item` in traits, `type Item = Int` in impls (`E0259`/`E0260`).
- Generic mismatch messages now show the resolved type parameter.

### Integration marathon

- Bytecode validation: `vm::run` now statically validates stack balance, jump targets, call targets, and fall-through before executing (`TURCH_BYTECODE_VALIDATION.md`).

- Callback reliability: explicit `E0336` for callbacks returning a function or no value; the host-declaration collision scan is brace-depth aware (no false `E0509` from locals inside JS function bodies).
- Shared-reference stress tests for identity deduplication, callbacks, frozen-object mutation, cross-program handle isolation, and Python nesting/exceptions.

- Added a differential interpreter/VM parity harness (`tests/parity.rs`) with a 29-program corpus.
- The VM now reports `E0301` for division by zero, matching the interpreter.
- Added generic/trait/module integration tests (`tests/generics_integration.rs`).
- `Result` values can now be matched with `Ok(v)` / `Err(e)` patterns (payload typing, exhaustiveness, duplicate-arm checks).
- Trait methods inside modules now work; method lookup resolves a unique `alias.Struct.method` and reports ambiguity.
- Fixed a type-soundness hole: field access on a module structure was untyped, so mismatched annotations passed checking; module structures are now type-checked (`E0202`/`E0226`).
- Added `INTEGRATION_MARATHON_PROGRESS.md`, `TURCH_INTEGRATION_BASELINE.md`, `TURCH_INTERPRETER_VM_PARITY.md`, and `TURCH_TYPE_SOUNDNESS_REPORT.md`.

- Added a differential interpreter/VM parity harness (`tests/parity.rs`) with a 29-program corpus.
- The VM now reports `E0301` for division by zero, matching the interpreter.
- Added generic/trait/module integration tests (`tests/generics_integration.rs`).
- Added `INTEGRATION_MARATHON_PROGRESS.md`, `TURCH_INTEGRATION_BASELINE.md`, and `TURCH_INTERPRETER_VM_PARITY.md`.

### Minimal LSP server

- New `turch lsp`: JSON-RPC over stdin/stdout with `initialize`, `didOpen`/`didChange`, `publishDiagnostics` (from the existing checker), `hover`, `definition`, `shutdown`, and `exit`.
- Positions are converted to and from LSP UTF-16 coordinates.
- Not implemented: completion, formatting, incremental sync, rename, references; not tested against a real editor.

### Security boundaries and VM fuzzing

- Added `TURCH_SECURITY_BOUNDARIES.md` consolidating the trust model, attack surfaces, and accepted risks.
- Added bounded VM bytecode fuzzing (`tests/vm_fuzz.rs`): random chunks and truncated jumps never panic.

### Testing module

- New `testing` standard-library module: `assert(Bool)`, `assert_eq(Int, Int)`, `assert_eq_str(String, String)`; failures are `E0338` diagnostics at the assertion span.
- Documented the existing deterministic fuzz suites (lexer, interpreter-vs-VM differential, polyglot scanner/JSON).

### Local dependency prototype

- New `turch deps [--check] [dir]`: resolves local path dependencies from `turch.pkg`, detects cycles and conflicting names, writes `turch.lock` with FNV-1a content hashes, and verifies them offline with `--check`.
- Added `TURCH_PACKAGE_MANAGER_DESIGN.md`; no registry, downloads, or install scripts.

### CLI: turch clean

- `turch clean [dir]` removes generated artifacts (`.tbc` and `.polyglot.*`) recursively; source files are never touched.
- Added a regression test that artifacts are removed and sources preserved.

### Polyglot language expansion research

- Added `POLYGLOT_LANGUAGE_EXPANSION.md` evaluating Go, Java, C#, Rust, and C/C++ as future hosts. Go is recommended next; no adapter was added.

### Polyglot protocol handshake

- `turch bridge` answers an optional `hello` request with protocol version 1 and capabilities.
- Regression tests for malformed and token-mismatched callback replies (both `E0336`, session survives).

### Polyglot shared references (prototype)

- Opt-in host references: `turchRef(obj)` (JS/TS) and `turch_ref(obj)` (Python) register an object; TURCH reads and writes its fields and array elements through the persistent bridge.
- Mutations are visible in both directions, nested objects keep their identity, and exported handles unwrap to the original host object.
- Copy semantics remain the default; one-shot mode rejects references.
- Each remote access costs a bridge round trip (measured: 100 reads in 64 ms vs 8 ms for local copies).
- No explicit release yet; the registry lives until the host program exits.
- Audit added regression coverage for host-to-TURCH mutation visibility, circular references, and unknown handle ids.
- Added `POLYGLOT_SHARED_REFERENCE_DESIGN.md`, `POLYGLOT_SHARED_REFERENCE_PROTOCOL.md`, `POLYGLOT_SHARED_REFERENCE_COMPATIBILITY.md`, and `POLYGLOT_SHARED_REFERENCE_TEST_REPORT.md`.

### Polyglot host callbacks

- Host functions (JavaScript, TypeScript, Python) can be passed into TURCH as callable values and invoked during execution.
- Callback registries are per program and deduplicated by function object; nothing persists after exit.
- Host exceptions and unsupported callback values surface as TURCH `E0336` with the original call span.
- Async callbacks and reentrant TURCH calls from a callback are rejected explicitly.
- One-shot bridge mode rejects callbacks.
- Added `POLYGLOT_CALLBACK_ARCHITECTURE.md`, `POLYGLOT_CALLBACK_COMPATIBILITY.md`, and `POLYGLOT_CALLBACK_TEST_REPORT.md`.

### Polyglot persistent bridge

- One `turch bridge` process per host program instead of one per TURCH segment (default for JavaScript/TypeScript and Python).
- `--bridge oneshot` keeps the previous per-segment mode as a tested fallback.
- JavaScript client: worker thread plus shared buffers, synchronous `Atomics.wait` on the host side; 30-second response timeout.
- Python client: one `Popen` session with an `atexit` shutdown.
- Bridge protocol: `shutdown` request and graceful EOF exit.
- Measured: 55% faster at 10 segments, 87% faster at 50 segments (JS), 56%/90% (Python), 73% faster for 20 repeated calls.
- Added `POLYGLOT_PERSISTENT_BRIDGE.md`, `POLYGLOT_BRIDGE_PROTOCOL.md`, and `POLYGLOT_BRIDGE_PERFORMANCE.md`.

### Polyglot stability audit

- Fixed TURCH call errors mapping to the wrong host line when several TURCH functions are hoisted; the adapter now carries an exact hoisted-line map.
- Fixed blank lines inside a TURCH block being reported as `E0508` ambiguity.
- Cyclic host values now report a clear mapped error instead of a raw JSON `TypeError`.
- TURCH functions returning unconvertible values (closures) now raise an explicit error in JavaScript and Python instead of yielding `undefined`.
- Integral `Float` values keep their type through the JSON bridge (`29.0`, not `29`).
- A missing `TURCH_BIN` now reports `cannot start the TURCH bridge` instead of a raw `ENOENT` stack.
- Added deterministic fuzz tests for host scanning, the JSON parser, and JSON round-tripping (`tests/polyglot_fuzz.rs`).
- Added `POLYGLOT_STABILITY_AUDIT.md`, `POLYGLOT_COMPATIBILITY_MATRIX.md`, `POLYGLOT_SECURITY_BOUNDARIES.md`, `POLYGLOT_PERFORMANCE_REPORT.md`, and `POLYGLOT_REMAINING_LIMITATIONS.md`.

### Polyglot TypeScript and Python adapters

- TypeScript host files (`.ts`/`.mts`/`.cts`) are type-checked with `tsc --noEmit` and executed by Node type stripping; `tsc` errors are remapped to the original host line. TSX/JSX is rejected.
- Python host files (`.py`) generate a `.polyglot.py` module executed with `$PYTHON` (or `python`).
- Python generation pads blocks to their original line count when possible, keeping tracebacks aligned.
- Rust and C/C++ integration remains research: `research/polyglot-rust-and-c.md`.

### Polyglot JavaScript adapter

- `turch polyglot build <file.js>` generates `<file>.polyglot.mjs` and a line-level source map.
- `turch polyglot run <file.js>` builds the module and executes it with Node.js (requires `node` on PATH).
- Shared scope: TURCH `let` bindings become module-scope JavaScript `var`s, and in-scope JavaScript values are readable inside TURCH segments.
- TURCH functions become callable JavaScript wrappers; JSON values (numbers, strings, booleans, arrays, objects) cross in both directions by copy.
- Host objects are readable as field-accessible structures; TURCH `Result` exports as `{ok, value|error}`.
- Host/TURCH name collisions are rejected with `E0509`; TURCH errors map back to the original host line and column; JavaScript stack traces use the emitted source map.
- Superseded later by host callbacks and shared references (see above).

### Polyglot subsystem (embedded TURCH blocks)

- New `src/polyglot/` subsystem: marker configuration, host lexical scanner, block extractor, source map, and host interface IR.
- `turch polyglot scan|check|extract|languages` commands.
- 16 host-language presets with language-specific comment wrappers (`//`, `#`, `<!-- -->`, `/* */`, `--`, `;`, bare).
- UTF-8 BOM, Unicode columns, CRLF/LF, multiple and empty blocks, and marker-like text inside strings and comments.
- Bridge directives `@import name: Type` and `@export name [as hostName]` with duplicate detection (`E0506`) and scalar type validation (`E0507`).
- Polyglot diagnostics `E0501`-`E0507`, mapped back to host line and column.
- Mixed TURCH/host syntax in one block (`--mixed`) followed later.

### Engineering audit 0.2 fixes

- Fixed a VM panic on `Int` minimum divided or reduced by `-1`; both now report `E0401`.
- Implemented short-circuit `&&`/`||` in the bytecode VM.
- The VM now rejects imports, qualified calls, function values, and nested-scope shadowing with `E0400` instead of failing later at runtime.
- Added parser/checker nesting limits (`E0106`, `E0239`) to prevent native stack overflow on deeply nested input.
- Closures now require a return on every non-`Void` path (`E0213`) and cannot `break`/`continue` out of an enclosing loop (`E0217`/`E0218`).
- Local bindings consistently shadow named functions; `print`, `Ok`, and `Err` are reserved names (`E0207`).
- Imported functions require qualified calls; modules containing their own imports are rejected with `E0242`.
- `math.pow` no longer wraps the exponent during conversion to 32 bits.
- `turch fmt` ignores braces inside strings/comments and validates before rewriting.
- `turch build`, `turch test`, and `turch run --vm` resolve imports relative to the source file.
- A leading UTF-8 BOM is accepted instead of rejected as an invalid character.
- `Float as Int` rejects out-of-range and non-finite values (`E0330`) instead of silently saturating.
- Added regression and deterministic differential/lexer fuzz tests in `tests/audit.rs`.

### Structures and collections

- Structure declarations, construction, field access, nested structures, and field assignment.
- Arrays, fixed tuples, typed maps, indexing, and element assignment.
- Structural type expressions `[T]`, `(A, B)`, and `Map[K, V]`.
- Static diagnostics for duplicate structures, duplicate fields, unknown fields, missing fields, invalid map keys, and collection type mismatches.
- Runtime bounds checks and map-key lookup errors.
- Two new complete examples and two new tested documentation snippets.

### Execution and toolchain

- Experimental stack-based bytecode VM with `turch run --vm`.
- `turch build` writes a readable `.tbc` bytecode listing.
- `turch test` runs `test_*` functions returning `Bool`.
- `turch fmt` reindents source files in place.
- Research notes for memory management, native compilation, WebAssembly, and the VM.

### Standard library

- New `path` module: `join`, `file_name`, `parent`, `extension`, `exists`.
- New `string` helpers: `trim`, `starts_with`, `ends_with`, `replace`, `split`, `parse_int`.
- New `collections` helpers: `contains`, `reverse`.
- New `testing` module: `assert`, `assert_eq`, `assert_eq_str`.
- JSON parsing is not exposed: TURCH has no dynamic/JSON value type, so a typed design is required first.

### Modules and imports

- Imports are transitive: a module may import other modules, and every module alias is visible program-wide (the previous `E0242` rejection is retired). Diamond imports load once; conflicting aliases for different files are `E0207`.
- A module may use standard-library modules.

### Closures and first-class functions

- Closure expressions with lexical capture by value.
- Function types `fn(A) -> R` and first-class function values.
- Higher-order functions: closures can be stored, passed, and returned.
- Audit added regression tests for capture semantics, nested and escaping closures, and VM rejection.

### Result and error propagation

- `Result[T, E]` with `Ok(value)` and `Err(error)` constructors.
- Postfix `?` propagation from `Result`-returning functions.
- Diagnostics `E0237`/`E0238` for contextual and placement errors.

### Enums and pattern matching

- Enum declarations with payload-free variants and `Enum.Variant` construction.
- `match` expressions with variant and wildcard patterns.
- Exhaustiveness checking (`E0231`), unreachable-pattern diagnostics (`E0232`), and enum equality/printing.

### Explicit conversions

- Explicit scalar conversions with `as` between `Int`, `Float`, `String`, and `Bool`.
- Runtime conversion error `E0330` for invalid string parsing or unsupported targets.
- One new tested documentation snippet for conversions.

### Versioning

This snapshot contains far more than the original beta. The version is
prepared as `0.2.0-beta` in `Cargo.toml` and `LANGUAGE_VERSION`; it is not yet
published (the last published release remains `0.1.0-beta`, 2026-11-30). See
`RELEASE_HISTORY_AUDIT.md` for the history behind this split.

## 0.1.0-beta — 2026-11-30

The first working beta. It establishes the compiler frontend, static checker,
tree-walking interpreter, CLI, test suite, examples, and documentation. It is
not production-ready and does not implement the full long-term language design.

### Added

**Language**

- `let` declarations with optional type annotations and local inference.
- Types `Int` (i64), `Float` (f64), `String`, `Bool`, and `Void`.
- Reassignment with a fixed binding type.
- Block scope, shadowing, and duplicate-name detection.
- Integer, float, string, and boolean literals.
- String escapes `\n`, `\r`, `\t`, `\\`, and `\"`.
- Line comments and nested block comments.
- Arithmetic, comparison, equality, logical, and unary operators.
- Short-circuit `&&` and `||`.
- `if`, `else if`, and `else` with mandatory braces.
- Exclusive integer ranges in `for`, plus `while`, `break`, and `continue`.
- Top-level functions with typed parameters and return types.
- Bounded recursion up to 32 nested calls.
- Built-in `print` with one argument.
- Checked integer arithmetic, division-by-zero errors, and float
  division-by-zero errors.

**Compiler and runtime**

- Hand-written UTF-8 lexer with byte-offset spans.
- Recursive-descent parser with explicit precedence levels and structured AST.
- Two-phase semantic checker: signatures, then bodies and top-level statements.
- Return-path analysis for non-`Void` functions.
- Tree-walking interpreter with block and function environments.
- Stable diagnostic codes E0001–E0005, E0101–E0105, E0201–E0219, and
  E0301–E0315.
- Terminal diagnostics with file name, line, column, source line, caret range,
  and help.
- Defensive runtime checks that return diagnostics instead of panicking.

**CLI**

- `turch run <file>` compiles and executes one source file.
- `turch check <file>` validates without executing.
- `turch version`, `--version`, `-V`.
- `turch help`, `--help`, `-h`.
- Exit codes 0 (success), 1 (program failure), 2 (CLI or I/O failure).
- stdout/stderr separation for program output versus diagnostics.

**Tests and documentation**

- Unit tests for lexer, parser, checker, interpreter, and diagnostics.
- End-to-end language tests and process-level CLI tests.
- Executable examples with asserted output.
- Documentation snippet verification tests.
- Single-file offline documentation site with search, themes, TOC, copy
  buttons, responsive navigation, and a browser playground.
- Reproducible benchmark workloads and a measured baseline.

### Changed

No prior public release exists, so there are no compatibility changes. The
syntax proposals from the original project brief were reconciled into the
implemented grammar: semicolons are rejected, and function declarations take an
explicit return type after `->`.

### Fixed

Initial release; no bug-fix history. During development the test suite caught
and resolved an uninitialized interpreter environment, incorrect lexer span
assertions, a PowerShell-specific CLI help assertion, and a recursion limit
that exceeded the host test-thread stack.

### Breaking changes

None. This is the first release.

### Known issues and limitations (at 0.1.0-beta)

This list describes the 0.1.0-beta binary. Later development addressed many of
these; see Unreleased above.

- **No standard library beyond `print`.** No input, file I/O, time, math, or
  networking.
- **No modules or imports.** One file per program.
- **Functions cannot read top-level variables.** Values must be passed as
  parameters.
- **No closures or first-class functions.**
- **No error values or exceptions.** Runtime failures abort with exit code 1.
- **Bare `return` is position-sensitive.** It is recognized only before `}` or
  end of file; otherwise the following expression becomes the return value.
- **The `i64` minimum literal cannot be written directly** because the magnitude
  overflows during tokenization.
- **No numeric conversions.** `Int` and `Float` cannot be mixed or converted.
- **Recursion is capped at 32 calls** to protect the host stack. There is no
  tail-call optimization.
- **Syntax errors are fail-fast.** One syntax error is reported per run;
  semantic checking can report multiple independent errors.
- **No newline sensitivity.** Statements do not require line breaks
  syntactically, though one statement per line is recommended.
- **No optimization.** Execution is tree-walking interpretation; there is no
  bytecode or native backend.
- **No TURCH garbage collector.** Memory is Rust ownership inside the
  interpreter.
- **No REPL, formatter, test runner, language server, or package manager.**
  The website playground is a separate JavaScript demo, not a CLI REPL.
- **No prebuilt binaries or installers.** Build from source with Cargo.
- **Documentation regeneration needs Node.js.** Viewing the committed
  single-file site does not.

### Verification

```
cargo fmt --check
cargo check
cargo test
cargo build --release
```

All tests pass. See `IMPLEMENTATION_REPORT.md` for exact counts, measured
benchmarks, and reproduction commands.
