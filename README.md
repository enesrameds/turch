# TURCH

**One language. Every possibility.**

TURCH is a statically typed, general-purpose programming language in early
development. The last published release before it is `0.1.0-beta` (2026-11-30); the
current source tree is `0.2.0-beta` (published 2026-12-28) with many later
features, written in Rust with no third-party dependencies.

This repository contains the language implementation, its test suite, runnable
examples, and the official documentation site (a single offline HTML file).

> **Status:** pre-release. TURCH is not production-ready and is **not a
> sandbox**: a program runs with your permissions, can read and write files
> through `io`, and has no CPU or memory limits. The unreleased development
> snapshot implements structures, collections, enums, `Result`, closures,
> generics, traits, modules, an expanded standard library, and an experimental
> scalar bytecode VM, plus experimental native (IR to C to gcc) and WebAssembly
> backends and a local package prototype (no network registry). Automatic
> memory management remains future work. Everything documented as
> implemented is tested; see `AUDIT_REPORT.md` and `SECURITY_REVIEW.md`.

---

## Quick start

Requirements: Rust 1.75 or newer. Nothing else is needed to build or run TURCH.

```sh
cargo build --release
./target/release/turch version
./target/release/turch run examples/hello.turch
```

On Windows PowerShell the binary is `.\target\release\turch.exe`.

Expected output:

```
turch 0.2.0-beta
Hello, TURCH!
```

## The language in 20 lines

```turch
fn factorial(n: Int) -> Int {
    if n <= 1 {
        return 1
    }
    return n * factorial(n - 1)
}

fn label(name: String) -> String {
    return "Hello, " + name
}

let total = 0
for n in 1..6 {
    if n % 2 == 0 {
        continue
    }
    total = total + n
}

print(label("TURCH"))
print(factorial(6))
print(total)
```

Output:

```
Hello, TURCH
720
9
```

## CLI

```
turch                          Print help
turch run [--vm] <file.turch>  Compile and execute (interpreter or experimental VM)
turch check <file.turch>       Type-check without executing
turch build <file.turch>       Write a readable .tbc bytecode listing
turch test <file.turch>        Run test_* functions returning Bool
turch fmt <file.turch>         Validate and reindent whitespace only
turch lint <file.turch>        Warn about suspicious code (unreachable statements)
turch polyglot <cmd>           Embed TURCH blocks in host files (scan, check, extract, build, run, languages)
turch clean [dir]              Remove generated .tbc and .polyglot.* artifacts
turch deps [--check] [dir]      Resolve local path dependencies and turch.lock
turch lsp                      Experimental LSP server (diagnostics, hover, definition)
turch repl                     Interactive session (persistent variables, expression echo)
turch version                  Print the version
turch help                     Print help
```

Exit codes: `0` success, `1` compile/runtime error, `2` CLI or I/O error.
Program output goes to stdout; diagnostics go to stderr.

## Polyglot

TURCH blocks can be embedded in host-language files and checked in place:

```javascript
// @turch
let x = 41
// @endturch
console.log(x);
```

```
turch polyglot scan demo.js       List blocks and the host interface
turch polyglot check demo.js      Extract, type-check, and map errors back
turch polyglot extract demo.js    Print the extracted TURCH source (--map for the map)
turch polyglot languages         List the 16 host-language presets
turch polyglot build demo.js     Generate demo.polyglot.mjs and its source map
turch polyglot run demo.js       Build and execute the module with Node.js
turch polyglot run typed.ts      Type-check with tsc, then run with Node type stripping
turch polyglot run script.py     Build and execute the module with Python ($PYTHON)
turch polyglot run demo.js --bridge oneshot   Fall back to one bridge process per segment
```

Marker comment syntax follows the host language (`//`, `#`, `<!-- -->`, ...).
This release implements scanning, extraction, TURCH checking with source
mapping, mixed TURCH/host classification (`--mixed`), and end-to-end execution
for JavaScript/TypeScript (Node.js) and Python: TURCH and the host share values
in both directions, TURCH functions are callable from the host, and host
functions are callable from TURCH through the persistent bridge. Values cross
as JSON copies, and Rust/C adapters are research only. See
`POLYGLOT_ARCHITECTURE.md`, `POLYGLOT_COMPATIBILITY.md`, and
`POLYGLOT_TEST_REPORT.md`. The 0.2 stability
audit is in `POLYGLOT_STABILITY_AUDIT.md`, with
`POLYGLOT_COMPATIBILITY_MATRIX.md`, `POLYGLOT_SECURITY_BOUNDARIES.md`,
`POLYGLOT_PERFORMANCE_REPORT.md`, and `POLYGLOT_REMAINING_LIMITATIONS.md`.

## What is implemented

- UTF-8 source, line comments, nested block comments.
- `Int` (i64), `Float` (f64), `String`, `Bool`, `Void`, structures, arrays,
  tuples, and typed maps.
- `let` with optional annotation and local type inference; reassignment.
- Block scope, shadowing, duplicate-name detection.
- Arithmetic, comparison, equality, logical, and unary operators with
  short-circuit `&&`/`||`.
- Explicit scalar conversions with `as`.
- `if` / `else if` / `else` with mandatory braces and boolean conditions.
- Exclusive integer `for` ranges, `while`, `break`, `continue`.
- Top-level functions with typed parameters and return types; bounded recursion.
- Structures with named fields, nesting, construction, field access, and field
  assignment.
- Enums with exhaustive pattern matching.
- `Result[T, E]` with `Ok`/`Err` and `?` error propagation.
- Closures and first-class function values.
- Local file modules with `import`.
- A small standard library: math, string, collections, io, time, system.
- Arrays, fixed tuples, typed maps, indexing, and element assignment.
- Experimental stack bytecode VM and CLI tools `build`, `test`, and `fmt`.
- Built-in `print`.
- Hand-written lexer, recursive-descent parser, structured AST.
- Three-phase static checker (structures, signatures, bodies) with
  return-path analysis and collection/field type rules.
- Tree-walking interpreter with reference-backed composites, checked integer
  arithmetic, and division-by-zero errors.
- Stable diagnostic codes with real spans, source snippets, and help text.
- Automated unit, integration, CLI, example, and documentation-snippet tests.
- A single-file documentation site with search, themes, TOC, copy buttons,
  and an in-browser playground (a small JavaScript subset interpreter).

## What is not implemented

Collection growth (`push`/`pop`), a general JSON value type, random
numbers, networking, a garbage collector (reference cycles leak), a package
registry, and a full ownership/borrowing system. Native code exists only as the
experimental `turch native` subset (IR -> C -> system C compiler); WebAssembly
is a research prototype, not a supported backend. The REPL and LSP are
experimental; the package manager is local-only (`turch deps`). Module imports
are transitive (a module can import another module), module structures/enums
are not exported, and the experimental bytecode VM does not cover composites,
closures, enums, `Result`, imports, function values, or nested-scope shadowing.
See `COMPILER_LIMITATIONS.md`, `TURCH_BACKEND_MATRIX.md`, and the roadmap page
for status labels.

## Project layout

```
src/        compiler, checker, interpreter, diagnostics, CLI
tests/      language, CLI, and documentation tests
examples/   runnable .turch programs (output asserted by tests)
website/    documentation sources and the single-file site generator
docs/       generated single-file documentation site (open index.html)
benchmarks/ workloads and measurement scripts
```

## Documentation

Open `docs/index.html` directly in a browser. It is one self-contained file: no
server, bundler, or `npm install` is required. It includes all ten pages
(Home, Getting Started, Language Tour, Language Reference, Examples, Compiler
Architecture, CLI Reference, Roadmap, Contributing, Changelog), client-side
search, light/dark themes, per-page tables of contents, copy buttons, and a
browser playground where you can edit and run a small subset of TURCH locally.

To regenerate it after editing `website/`:

```sh
node website/build.mjs
node website/test-demo.mjs
```

The generator validates links, anchors, headings, directives, and page count and
fails on violations. The browser demo has its own Node-based check script. The
Rust test suite executes every documentation snippet and every example, and
verifies that the generated site embeds the playground.

## Audit documents

- `AUDIT_REPORT.md` — findings, evidence, fixes, and verification.
- `SECURITY_REVIEW.md` — trust model and the explicit no-sandbox statement.
- `COMPILER_LIMITATIONS.md` — what the language and tools do not do.
- `BENCHMARK_REPORT.md` — measured execution, frontend, and artifact numbers.
- `POLYGLOT_ARCHITECTURE.md` — embedded-TURCH subsystem design and layering.
- `POLYGLOT_COMPATIBILITY.md` — per-language status matrix (scan is not integration).
- `POLYGLOT_IMPLEMENTATION_PLAN.md` — phased plan for mixed syntax and host adapters.
- `POLYGLOT_TEST_REPORT.md` — what was actually executed and what remains untested.
- `IMPLEMENTATION_REPORT.md` — the original implementation report, kept for
  comparison with the independent audit.

## Development

```sh
cargo fmt --check
cargo check
cargo test
cargo build --release
```

All four must pass. The project currently has zero external Rust dependencies.

## Measured baseline

Windows 11, Intel i5-13400F, Rust 1.100.0, release profile (LTO, one codegen
unit, stripped). Seven process runs per case, median reported. Re-measured for
the 0.2 audit:

| Workload | Interpreter | Experimental VM |
| --- | ---: | ---: |
| Empty program (startup included) | 23.6 ms | 22.2 ms |
| `loop_1m` (1,000,000 iterations) | 245.6 ms | 462.7 ms |
| `calls_100k` (100,000 function calls) | 153.1 ms | 134.0 ms |

| Measurement | Value |
| --- | --- |
| Release binary | 1,162,752 bytes |
| `turch check` on 10,000 flat statements | 33.5 ms |
| Source directories (`src/`, `tests/`, `website/`, `examples/`, `benchmarks/`, `polyglot/`, `research/`) | 748,878 bytes |
| Generated documentation site | 396,121 bytes |

The VM is slower on the loop workload and faster on the call workload in this
build. Both results are published without spin; the interpreter remains the
complete reference. See `BENCHMARK_REPORT.md` for methodology and context.

## Memory model

TURCH has no garbage collector. Scalar values and environments are owned Rust
values; structures, arrays, tuples, maps, and closures use `Rc<RefCell<...>>`
with reference counting. Reference cycles therefore leak. This is memory safety
via Rust ownership inside the interpreter, not language-level automatic memory
management. See `COMPILER_LIMITATIONS.md`.

## Roadmap

The current development snapshot already includes error values, closures, flat
modules, a standard library, and an experimental scalar VM. Next work targets
collection iteration and growth, parser error recovery, broader module support,
and full generics. Native and WASM backends, concurrency, and a memory-management
strategy remain research. No dates are promised.

## License

MIT. See `LICENSE`.
