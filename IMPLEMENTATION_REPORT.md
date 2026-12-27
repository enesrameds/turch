# TURCH 0.1.0-beta — Implementation Report

Date: 2026-11-30
Scope: the first working beta of the TURCH language.

This report records what was built, what was measured, what was deliberately
left out, and how to reproduce every result. It is written against the actual
implementation, not against the long-term language vision.

---

## 1. Deliverables

| Deliverable | Location | State |
| --- | --- | --- |
| Compiler + interpreter source | `src/` (11 Rust modules) | Complete for the beta scope |
| Cargo project | `Cargo.toml`, `Cargo.lock` | Builds with Rust 1.75+ |
| Runnable examples | `examples/` (7 programs) | All executed, output asserted |
| Automated tests | `src/` unit tests, `tests/` integration tests | 114 tests, all passing |
| Documentation website | `docs/index.html` | Single self-contained file |
| README | `README.md` | Written and verified |
| Changelog | `CHANGELOG.md` | 0.1.0-beta entry |
| Technical architecture doc | Website "Compiler Architecture" page | Complete |
| Benchmarks | `benchmarks/`, roadmap page | Measured and reproducible |

The project has **zero external Rust dependencies**.

---

## 2. Architecture as built

Pipeline: source → lexer → tokens → parser → AST → semantic checker →
tree-walking interpreter.

| Module | Lines | Responsibility |
| --- | ---: | --- |
| `src/token.rs` | 138 | Spans, token kinds, stable labels |
| `src/lexer.rs` | 422 | UTF-8 scanner, literals, comments, escapes |
| `src/ast.rs` | 206 | Program, statements, expressions, operators |
| `src/parser.rs` | 700 | Recursive descent, precedence, syntax diagnostics |
| `src/types.rs` | 50 | Closed built-in type set |
| `src/checker.rs` | 872 | Signatures, scopes, type rules, return paths |
| `src/interpreter.rs` | 701 | Values, environments, control flow, checked arithmetic |
| `src/diagnostics.rs` | 200 | Diagnostic data and terminal rendering |
| `src/cli.rs` | 139 | Commands, file loading, exit codes |
| `src/lib.rs` | 36 | Public `compile` / `check_source` / `run_source` |
| `src/main.rs` | 3 | Binary entry point |

Line counts include unit tests. No `unsafe` code is used.

### Design decisions

- **Rust implementation.** Memory safety without a garbage collector, no
  dependencies, straightforward single-binary distribution.
- **Hand-written lexer and parser.** Precise spans and tailored diagnostics;
  no parser generator.
- **Fail-fast lexing/parsing, accumulating semantic checking.** A malformed
  file produces one precise syntax error; a well-formed file can report several
  independent semantic errors at once.
- **Tree-walking interpreter.** The fastest path to a correct, testable
  execution model, with the AST kept as the backend boundary.
- **Closed static type set.** Clear rules and high-quality errors before
  adding user-defined types or generics.
- **Functions cannot see top-level variables.** Avoids implicit capture and
  keeps the environment model explicit; values must be passed as parameters.
- **Checked integer arithmetic.** Silent overflow is unacceptable for a
  beginner-facing language; overflow and division by zero are diagnostics.

Alternatives considered and deferred: bytecode VM, LLVM/Cranelift backend,
Hindley–Milner inference, modules, and a garbage collector. None were
half-implemented.

---

## 3. Implemented language features

1. Integer, float, string, and boolean literals.
2. String escapes `\n`, `\r`, `\t`, `\\`, `\"`.
3. Line comments and nested block comments.
4. Variables with `let`, optional annotation, local type inference.
5. Reassignment with fixed binding types.
6. Block scope and shadowing.
7. Structures with named fields, nesting, construction, field access, and field
   assignment.
8. Arrays, fixed tuples, typed maps, indexing, and element assignment.
9. Built-in `print`.
10. `if` / `else if` / `else`, boolean conditions required.
11. `for` over exclusive integer ranges, `while`, `break`, `continue`.
12. Top-level functions with typed parameters and return types.
13. Bounded recursion (32 nested TURCH calls).
14. Static checking of names, types, arity, operators, conditions, loop bounds,
    returns, duplicates, loop control, fields, and collection element types.
15. Checked integer arithmetic, division-by-zero and float-division-by-zero
    errors.
16. Short-circuit `&&` and `||`.
17. String concatenation and lexicographic ordering.
18. Diagnostics with codes, file/line/column, snippets, carets, and help.
19. CLI commands `run`, `check`, `version`, `help` with defined exit codes.

### Grammar (as implemented)

```
program    = { item } ;
item       = struct_decl | function | statement ;
struct_decl = "struct" ident "{" [ field { "," field } [ "," ] ] "}" ;
field      = ident ":" type ;
function   = "fn" ident "(" [ params ] ")" "->" type block ;
params     = param { "," param } [ "," ] ;
param      = ident ":" type ;
type       = ident | "[" type "]" | "(" [ type { "," type } ] ")"
           | "Map" "[" type "," type "]" ;
block      = "{" { statement } "}" ;
statement  = let | if | while | for | return | "break" | "continue"
           | expression [ "=" expression ] ;
let        = "let" ident [ ":" type ] "=" expression ;
if         = "if" expression block [ "else" ( if | block ) ] ;
while      = "while" expression block ;
for        = "for" ident "in" expression ".." expression block ;
return     = "return" [ expression ] ;
expression = or ;
or         = and { "||" and } ;
and        = equality { "&&" equality } ;
equality   = comparison { ( "==" | "!=" ) comparison } ;
comparison = term { ( "<" | "<=" | ">" | ">=" ) term } ;
term       = factor { ( "+" | "-" ) factor } ;
factor     = unary { ( "*" | "/" | "%" ) unary } ;
unary      = ( "-" | "!" ) unary | postfix ;
postfix    = primary { "[" expression "]" | "." ident | "." INT } ;
primary    = INT | FLOAT | STRING | "true" | "false"
           | ident [ "(" [ args ] ")" ]
           | ident "{" [ field_init { "," field_init } [ "," ] ] "}"
           | "struct" ident "{" [ field_init { "," field_init } [ "," ] ] "}"
           | "[" [ expression { "," expression } [ "," ] ] "]"
           | "Map" "[" [ expression ":" expression { "," expression ":" expression } ] "]"
           | "(" [ expression { "," expression } [ "," ] ] ")" ;
field_init = ident ":" expression ;
args       = expression { "," expression } [ "," ] ;
```

---

## 3a. Phase A expansion — core data structures

Implemented after the original beta snapshot while preserving all earlier
behavior. The version number is unchanged because no new release has been
published.

**Features**

- Structures: declarations, literals with explicit or uppercase implicit names,
  named field access, nested structures, field assignment, and static checks for
  duplicate structures/fields, unknown fields, missing fields, and field type
  mismatches.
- Collections: arrays `[a, b]`, fixed tuples `(a, b)`, typed maps
  `Map[k: v, ...]`, indexing with `[i]` or `.0`, element assignment, bounds
  checks, and map-key lookup errors.
- Structural type expressions `[T]`, `(A, B)`, and `Map[K, V]`, including
  annotation-driven inference for empty collections.
- New diagnostic codes E0220–E0230 (static) and E0320–E0329 (runtime).
- New examples `structures.turch` and `collections.turch`; new tested snippets
  `structures.turch` and `collections.turch`.

**Files modified**

`src/token.rs`, `src/lexer.rs`, `src/ast.rs`, `src/types.rs`, `src/parser.rs`,
`src/checker.rs`, `src/interpreter.rs`, `tests/language.rs`, plus all site
content pages that document these features and `README.md`, `CHANGELOG.md`.

**Architecture changes**

`Type` became a recursive owned enum; `TypeRef` became `TypeExpr`; `Item` gained
`Struct`; `Expr` gained literals/access/index nodes; `Stmt::Assign` remains for
variables while field/index assignment is represented as a binary `Assign`
expression evaluated by the interpreter. Composite runtime values use
`Rc<RefCell<_>>`, giving predictable alias semantics for field and element
writes. The checker now collects structures before function signatures.

**Tests added and passed**

Five new integration tests cover positive execution, nested mutation, negative
field diagnostics, bounds/key/index errors, and annotated empty collections.
All 114 tests pass; `cargo fmt --check` and `cargo check` are clean.

**Known limitations**

No methods, visibility, inheritance, iteration over collections, growth
operations, generics, or user-defined sum types. Implicit structure literals
require an uppercase type name to avoid ambiguity with block starts. Unannotated
empty collections cannot be inferred.

**Documentation updated**

Home, Language Tour, Language Reference, Examples, Roadmap, Changelog, Compiler
Architecture, README, CHANGELOG. Every example and snippet is executed by tests.

**Dependencies**

None added. Source tree excluding `target/` grew from ≈583 KiB to ≈752 KiB
(70 → 79 files). Release binary grew from 474,112 to 591,360 bytes; the
generated site from 311.7 to 329.9 KiB.

**Next recommended phase**

Phase B: type-system expansion (conversions, better inference, and foundations
for generics), followed by Phase C enums and pattern matching.

## 3b. Phases B–G and execution/toolchain expansion

All phases were implemented in order and verified before moving on.

| Phase | Implemented | Evidence |
| --- | --- | --- |
| B — type system | Explicit `as` conversions between Int/Float/String/Bool; E0330 | Language tests, reference and tour sections |
| C — enums | Enum declarations, `Enum.Variant`, exhaustive `match`, E0231/E0232 | Positive and negative language tests |
| D — errors | `Result[T, E]`, `Ok`, `Err`, `?` propagation, E0237/E0238 | Language tests with nested propagation |
| E — functions | Closure expressions, `fn(A) -> R` types, first-class and higher-order functions | Language tests |
| F — modules | `import`, aliases, qualified calls, E0240/E0241 | `tests/modules.rs` |
| G — standard library | math, string, collections, io, time, system; file I/O via Result | `tests/stdlib.rs` |
| Execution | Experimental stack VM, `turch build`, `turch run --vm`, E0400/E0401 | `tests/vm.rs`, `tests/cli_tools.rs` |
| Toolchain | `build`, `test`, `fmt` commands | `tests/cli_tools.rs` |

**Research documents added:** `research/memory-management.md`,
`research/native-compilation.md`, `research/webassembly.md`,
`research/bytecode-vm.md`. Native compilation and WebAssembly remain research;
no LLVM or WASM dependency was added.

**Measured VM comparison:** on `loop_1m.turch`, the interpreter median was
262.5 ms and the experimental VM 497.0 ms (end-to-end process time, five runs,
release build). The slower VM result is published without spin.

---

## 4. Test results

Executed on 2026-11-30 with Rust 1.100.0.

```
cargo fmt --check    -> clean (exit 0)
cargo check          -> no warnings, no errors
cargo test           -> 114 passed, 0 failed, 0 ignored
cargo build --release -> success
```

Test breakdown:

| Suite | Tests | Coverage |
| --- | ---: | --- |
| Library unit tests | 37 | Lexer, parser, checker, interpreter, diagnostics |
| `tests/language.rs` | 30 | Core language, conversions, enums, Result, closures, structures, collections, examples |
| `tests/cli.rs` | 9 | Basic CLI commands |
| `tests/cli_tools.rs` | 4 | build, fmt, test, run --vm |
| `tests/docs.rs` | 3 | Documentation snippets, page/directive integrity, embedded playground |
| `tests/modules.rs` | 4 | Local modules, aliases, missing/circular imports |
| `tests/stdlib.rs` | 2 | Standard library functions and file I/O |
| `tests/vm.rs` | 4 | VM/interpreter parity, loop control, disassembly, unsupported features |
| `tests/release.rs` | 3 | README example, changelog version, release binary |

Documentation snippet verification: 10/10 snippets used, all executed, all
outputs matched. Examples: 7/7 executed with asserted output.

No test was removed or ignored to obtain a passing run.

---

## 5. Benchmark results

Environment: Windows 11 Home 10.0.26300, Intel Core i5-13400F (10 cores / 16
threads), 32 GB RAM, Rust 1.100.0, release profile with LTO, one codegen unit,
stripped symbols.

Method: seven end-to-end process runs per case, median reported, output
discarded. Timing driver `benchmarks/run_bench.py` using `subprocess` and
`perf_counter`.

| Workload | Median | Min |
| --- | ---: | ---: |
| `turch version` | 21.6 ms | 20.5 ms |
| `turch run` empty program | 21.6 ms | 21.0 ms |
| `turch run` loop_1m (1,000,000 iterations) | 219.4 ms | 214.3 ms |
| `turch run` calls_100k (100,000 calls) | 136.6 ms | 135.4 ms |
| Rust `rustc -O` loop_1m | 39.6 ms | 38.8 ms |
| Python 3 loop_1m | 102.5 ms | 96.5 ms |

> **Historical.** These numbers were measured for an earlier snapshot, before
> the VM and standard library work. The current baseline is in
> `BENCHMARK_REPORT.md`: interpreter `loop_1m` 245.6 ms, VM 462.7 ms,
> interpreter `calls_100k` 153.1 ms, VM 134.0 ms.

Footprint:

| Metric | Value |
| --- | --- |
| Release binary | 474,112 bytes |
| Clean release build (`cargo clean` first) | 6.26 s |
| Incremental release build | 0.33 s |
| Peak working set, loop_1m | ≈9.7 MiB (sampled, approximate) |
| Peak working set, calls_100k | ≈9.7 MiB (sampled, approximate) |
| Project source tree (excluding `target/`) | ≈583 KiB, 70 files |
| Documentation site | 282,259 bytes, one file |
| Cargo `target/` after debug + release builds | ≈121 MiB |

The Rust and Python rows use different runtimes and include their own startup
costs. They are context for reproducibility, not a ranking. TURCH is a
tree-walking interpreter and is not claimed to be faster than any compiled
language. Derived interpreter-only time for one million iterations is roughly
198 ms (loop median minus empty-program median).

---

## 6. Documentation website

The site is generated as **one self-contained `docs/index.html`**. It requires
no server, bundler, package manager, or network access. All HTML for ten pages,
CSS, JavaScript, search index, and page metadata are embedded; navigation uses
hash-based client-side routing with real anchors.

Pages: Home, Getting Started, Language Tour, Language Reference, Examples,
Compiler Architecture, CLI Reference, Roadmap, Contributing, Changelog.

UX features that were verified in a real Chromium session:

- Hash routing between pages and in-page anchors, with header offset applied
  correctly (`targetTop = 80` px after navigation).
- Per-page sidebar highlighting, page title updates, and skip-link target
  updates.
- Persistent desktop sidebar, responsive mobile drawer with focus handling.
- Per-page table of contents with active-section tracking.
- Search over all pages and headings, keyboard navigation
  (`/`, `Ctrl+K`, arrows, Enter, Escape), result highlighting, and plural
  folding.
- Light and dark themes with persistence, following the system preference by
  default.
- Copy buttons, syntax highlighting, previous/next navigation.
- An in-browser playground on the home page: editable source, Run/Reset/Clear,
  example selector, `Ctrl+Enter`, and diagnostics with line/column. The demo
  is a small JavaScript interpreter for a subset of TURCH, explicitly labeled
  as not being the Rust compiler. Its own Node check script
  (`website/test-demo.mjs`) passes seven execution cases plus an error-location
  case.
- No console errors in any tested state.

The build script (`website/build.mjs`) validates links, anchors, heading IDs,
directives, and page count and fails on violations. The Rust test suite
additionally executes every snippet and example.

Honesty rules applied throughout: planned features (`struct`, collections,
modules, error values, bytecode/native/WASM backends, GC, package manager) are
labeled **Planned** or **Research**, never presented as working. The CLI page
lists commands that do not exist. The roadmap publishes measured numbers without
marketing claims.

---

## 7. Incomplete features

Not implemented, by design, in 0.1.0-beta:

- Collection iteration and growth operations; string indexing.
- Generics beyond built-in `Result`, traits, and user-defined sum types with
  payloads.
- Exceptions, `try`/`catch`, and `Option`.
- Remote modules, package paths, visibility modifiers, and namespaces.
- Methods, mutable shared capture, and first-class named function mutation.
- Random numbers, networking, and richer standard-library modules.
- Parser error recovery (one syntax error per run).
- Full bytecode coverage for composites and advanced language features.
- Native code generation, WebAssembly, and production garbage collection.
- REPL, documentation generator, LSP, and package manager commands.
- Prebuilt binaries, installers, release packages.
- Concurrency or async model.

---

## 8. Known bugs and limitations

1. **Bare `return` ambiguity.** Because newlines are not tokens, `return`
   followed by an expression returns that expression. A bare `return` is only
   recognized immediately before `}` or EOF.
2. **`i64` minimum literal.** `-9223372036854775808` cannot be written directly;
   the magnitude overflows during tokenization.
3. **Recursion cap.** 32 nested TURCH calls; deeper recursion is runtime error
   `E0303`. No tail-call optimization.
4. **Fail-fast parsing.** Only the first syntax error is reported per run.
5. **String cloning.** Reading a variable clones its value, including strings.
   Correct but not optimal; no interning or sharing.
6. **No implicit numeric mixing.** `1 + 2.0` is an error; conversion requires the
   explicit `as` operator.
7. **Float printing.** Integral finite floats print with one decimal place;
   there is no formatting control.
9. **Documentation regeneration needs Node.js.** Viewing the generated file
   does not. Node is not a build dependency of the compiler.
10. **No newline sensitivity.** `let a = 1 let b = 2` on one line is accepted;
    one statement per line is the recommended style.
11. **Implicit structure literals require an uppercase name.** This avoids
    ambiguity with block starts; `struct Name { ... }` has no such restriction.
12. **Collections cannot grow or be iterated.** Arrays and tuples have fixed
    lengths; maps support keyed insertion but no iteration.
13. **Unannotated empty collections cannot be inferred.** Use `[Int]`,
    `(Int, String)`, or `Map[String, Int]` annotations.

None of these are hidden: each is documented in the language reference,
changelog, or roadmap.

---

## 8b. Independent engineering audit 0.2

An independent audit inspected the implementation rather than trusting this
report. It found and fixed several defects; the full findings, evidence, and
remaining limitations are in `AUDIT_REPORT.md`, `SECURITY_REVIEW.md`,
`COMPILER_LIMITATIONS.md`, and `BENCHMARK_REPORT.md`.

Fixed in this snapshot:

- VM panic on `Int` minimum divided/reduced by `-1` (now `E0401`).
- VM missing short-circuit evaluation for `&&` and `||`.
- VM silently diverging on block scoping and loop-variable shadowing; unsupported
  shadowing/imports/qualified calls/function values now report `E0400`.
- Native stack overflow on deeply nested expressions/blocks/types; parser and
  checker now enforce 32-level limits (`E0106`, `E0239`).
- Closure bodies were not checked for guaranteed returns or illegal
  `break`/`continue`; both are now static errors.
- Local bindings did not consistently shadow named functions; resolution is now
  local-first. `print`, `Ok`, and `Err` are reserved names.
- Imported functions were silently callable without a qualifier, with collisions
  resolved by import order; qualified calls are now required.
- Module files with their own imports were accepted but never resolved; they now
  report `E0242`.
- `math.pow` wrapped large exponents during the `u32` conversion.
- `turch fmt` counted braces inside strings/comments and rewrote invalid files.
- `turch build`, `turch test`, and `turch run --vm` resolved imports relative to
  the current directory instead of the source file.
- A leading UTF-8 BOM was rejected as an invalid character.
- `Float as Int` silently saturated on overflow and mapped NaN to `0`; it now
  reports `E0330` for out-of-range or non-finite values.

The audit added `tests/audit.rs` with deterministic regression, differential, and
lexer-fuzz tests. The suite is now **114 tests**, all passing.

---

## 9. Reproduction instructions

```sh
# Build
cargo build --release

# Verify
cargo fmt --check
cargo check
cargo test

# Run
./target/release/turch version
./target/release/turch run examples/hello.turch
./target/release/turch check examples/functions.turch

# Run every example (PowerShell)
Get-ChildItem examples\*.turch | ForEach-Object { .\target\release\turch.exe run $_.FullName }

# Regenerate the documentation site and check the browser demo (optional, Node.js)
node website/build.mjs
node website/test-demo.mjs

# Benchmarks (needs Python 3 for the timing driver)
python benchmarks/run_bench.py
```

Open `docs/index.html` directly in a browser to read the documentation and use
the playground.

Windows equivalents: `.\target\release\turch.exe run examples\hello.turch`.

---

## 10. Final assessment

TURCH 0.1.0-beta is a real, working, tested foundation:

- The compiler pipeline is complete for the beta language and produces
  structured diagnostics with real source locations.
- The interpreter executes every documented example, and all documented outputs
  are asserted by tests.
- The documentation is generated from the same repository and verified against
  the implementation; planned features are labeled as planned.
- The build has no external Rust dependencies and completes in seconds.
- The beta makes no claims about performance, memory management, or platform
  support beyond what was measured and implemented.

It is a starting point for a long-running language project, not a finished
language.

**TURCH — One language. Every possibility.**
