# TURCH Compiler and Language Limitations

Version: `0.2.0-beta` (prepared, not published; last published release is `0.1.0-beta`, 2026-11-30)
This document records what TURCH does **not** do. It is deliberately blunt: a
limitation that is written down cannot be mistaken for a bug, and a feature
that is absent cannot silently misbehave.

Everything listed here was verified against the implementation. Features that
are implemented are documented in `website/content/language-reference.html`.

## 1. Execution model

- **There is no `main` entry point.** A program is its top-level statements,
  executed in source order. `fn main() -> Void { ... }` is an ordinary function
  declaration that is never called automatically. (The documentation already
  says this; the audit confirmed it.)
- **Named functions cannot read top-level variables.** They receive a fresh
  environment containing parameters and locals only. Values must be passed as
  arguments, captured by a closure expression, or stored in a structure.
- **Function declarations have no runtime effect.** They are collected before
  top-level statements run, so functions may be called before their declaration.
- **No tail-call optimization.** Every call consumes one of the 32 available
  frames, including calls in tail position.
- **Recursion is capped at 32 nested calls** (`MAX_CALL_DEPTH` in
  `src/interpreter.rs`). The 33rd call reports `E0303`. This is a deliberate
  guard against native stack exhaustion, not a temporary bug.
- **No exceptions, `try`/`catch`, or stack unwinding.** Recoverable failures use
  `Result[T, E]`; an unhandled `Err` is a value, not a thrown error.

## 2. Type system

- **Generics are limited to functions and structures.** `Result[T, E]` and
  `Option[T]` are built in; functions and structures may declare type parameters
  and trait bounds, but traits themselves cannot be generic.
- **No implicit numeric conversion.** `1 + 2.0` is `E0214`; use `as`. `Int as
  Float` may lose precision above 2^53 because `Float` is IEEE-754 binary64.
  `Float as Int` truncates toward zero but rejects NaN, infinities, and values
  outside the `Int` range (`E0330`).
- **No uninitialized or nullable values.** Every binding has an initializer.
  There is no `null`; absence is modelled with `Option[T]`, `Result`, or a
  structure.
- **Enum payloads are positional only.** Variants may carry payloads and `match`
  supports nested patterns and guards, but patterns have no literal/range
  matching, no rest patterns (`..`), and structures/tuples cannot be
  destructured by `let`.
- **Traits are static-dispatch contracts on structures.** There are no trait
  objects with associated functions, no operator overloading, no inheritance,
  and no generic trait implementations (`impl Iterator for Box[T]`).
- **No type inference across function boundaries.** Parameters and return types
  are always written out; only local `let` initializers are inferred.
- **Type aliases are non-generic.** `type Score = Int` works; there are no
  generic aliases or newtypes (a one-field structure is the closest).

## 3. Lexical and syntactic limits

- **Nesting is capped at 32 levels** in the parser (`MAX_PARSER_DEPTH`, `E0106`)
  and independently in the checker (`MAX_EXPR_DEPTH`, `E0239`). This applies to
  parenthesized expressions, blocks, and type expressions. The limit exists
  because the frontend is recursive descent and 100 levels still overflowed the
  debug-build stack on the audit machine.
- **No semicolons and no newline sensitivity.** `let a = 1 let b = 2` on one
  line is accepted. One statement per line is a style rule, not a syntax rule.
- **No string interpolation, raw strings, or multi-line string literals.**
  Escapes are limited to `\n`, `\r`, `\t`, `\\`, and `\"`.
- **No implicit structure literals with lowercase names.** `Name { ... }`
  requires an uppercase name to avoid ambiguity with block starts.
- **No macros, attributes, decorators, or compile-time evaluation.**
- **Imports must be identifiers.** `import ../evil` is a lex error; there is no
  relative-path or URL import syntax.

## 4. Modules

- **Module aliases are global.** Imports are transitive, but every alias shares
  one flat namespace; two different files imported under the same alias are
  rejected (`E0207`).
- **Modules are files named `<identifier>.turch` next to the importing source.**
  There are no search paths, environment variables, or package directories.
- **Only top-level functions are exported**, and only under the module
  qualifier (`helper.double(...)`). Module structures, enums, and `let`
  declarations are not exported. An unqualified call is `E0203`.
- **Module bodies are checked but not executed.** Top-level statements in a
  module have no runtime effect.
- **No visibility keywords.** Anything exported is exported to every importer.
- **Circular imports are rejected (`E0240`)**, and a missing module is `E0241`.
- **Standard-library module names are reserved.** `import math` refers to the
  built-in module, not a local file.

## 5. Collections and strings

- **Maps iterate their keys only.** `for key in map` works, but there is no
  values/entries iteration and no growth (`insert` is by keyed assignment).
- **Arrays and tuples are fixed length.** `for value in array` works; there is
  no push/pop/insert/remove and no slicing.
- **Strings are UTF-8 scalar values.** `string` offers length, upper/lower,
  contains, trim, starts_with, ends_with, replace, split, parse_int, index_of,
  repeat, chars, char_at and reverse; there is no indexing syntax, no
  grapheme-cluster segmentation and no format syntax.
- **No sorting or searching helpers beyond `collections`.** `sort_int` and
  `index_of_int` exist for `[Int]`; other element types are by hand.

## 6. Memory and runtime

- **Reference cycles leak.** `Struct`, `Array`, `Tuple`, `Map`, and `Closure`
  values are `Rc<RefCell<...>>`. A cycle (for example a structure whose field is
  a closure that captured that structure) is never freed. There is no cycle
  collector and no `Weak` support.
- **No garbage collector and no manual `free`.** Memory is reclaimed by
  reference counting when values become unreachable, except for cycles.
- **Values are cloned eagerly in several paths.** This is simple and safe, but
  it costs performance and makes large structure copies visible.
- **Arithmetic is checked.** Overflow reports `E0302`, division by zero
  `E0301`, and array/map bounds errors at runtime. There is no wrapping or
  saturating mode.
- **No resource limits.** An infinite loop runs forever; memory growth is
  bounded only by the OS. See `SECURITY_REVIEW.md`.
- **`turch build` produces a text listing, not an executable artifact.** The
  `.tbc` file is readable bytecode for inspection; there is no command that
  loads and runs it, and the format is not stable between versions.

## 7. Bytecode VM

The experimental VM (`turch run --vm`, `turch build`) supports a scalar subset.
It rejects, with `E0400`, rather than silently diverging:

- composite values (structures, arrays, tuples, maps),
- closures and enums, `Result`, and `Ok`/`Err`,
- imports, standard-library calls, and qualified calls,
- named functions used as values,
- variable shadowing in nested scopes and shadowing of named functions.

Additional VM limits:

- **Flat variable storage** with eager clones; there are no register frames or
  constant pool.
- **No optimized path for loops.** The VM is slower than the interpreter on the
  one-million-iteration benchmark (483.5 ms vs 262.6 ms) and faster on 100,000
  calls (135.2 ms vs 155.9 ms).
- **VM runtime errors carry no source span** (`E0401`), unlike interpreter
  diagnostics such as `E0302`.
- **The interpreter is the semantic reference.** Where the two disagree, the
  interpreter is correct and the VM is the bug.

## 8. Tooling

- **`turch fmt` reindents only.** It does not wrap lines, normalize spacing,
  reorder imports, or format expressions. It validates the file before writing.
- **`turch test` runs `test_*` functions returning `Bool`.** There are no
  assertions, fixtures, parameterized tests, or test discovery across files.
- **No REPL, language server, debugger, profiler, or package manager.**
- **No compiler flags** for optimization levels, output paths, include paths, or
  diagnostic formats. `run`, `check`, `build`, `test`, `fmt`, `version`, and
  `help` are the whole CLI.
- **No cross-platform guarantee.** The audit ran on Windows 11; path handling
  uses `Path`/`PathBuf`, but macOS and Linux are not exercised by CI here.

## 9. Known inconsistencies that remain

These are documented rather than fixed because fixing them requires design
work beyond a bug fix:

1. **Diagnostic code split between engines.** The interpreter reports `E0302`
   for integer overflow; the VM reports `E0401`. Both are correct for their
   engine, but scripts that match on codes must handle both.
2. **VM source spans.** `E0401` has no location (see section 7).
3. **`system.args` always returns an empty array.** Command-line arguments are
   not plumbed through.
4. **No `len` for strings in the language itself.** `string.length` exists, but
   there is no indexing, so iterating characters is not possible.
5. **Module structures and enums are invisible to importers**, which limits
   modules to collections of functions.

## 10. What this means in practice

TURCH is suitable for small, self-contained programs: examples, teaching,
language experiments, and scripts that fit in one file plus flat helper
modules. It is not suitable for:

- untrusted code execution (no sandbox, no limits),
- long-running services that build cyclic data (leaks),
- large programs that need packages, generics, or modular types,
- performance-sensitive loops through the current VM,
- anything that needs networking, process control, or standard input.

These are boundaries of the current beta, not promises about the final
language. The roadmap records which ones are planned and which remain research.
