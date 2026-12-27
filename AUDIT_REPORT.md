# TURCH Independent Engineering Audit 0.2

Audit date: 2026-12-09
Scope: `0.1.0-beta`, current development snapshot
Verdict: **not production-ready**, but a genuine working compiler and
tree-walking interpreter. Serious defects were found; the straightforward ones
were fixed and covered by regression tests. Remaining limitations are recorded
in `COMPILER_LIMITATIONS.md`.

`IMPLEMENTATION_REPORT.md` was not trusted. Every claim below was reproduced
against a binary built from the inspected source.

## 1. Method and environment

- Windows 11, Intel i5-13400F, Rust/Cargo 1.100.0, release profile
  (LTO, one codegen unit, stripped).
- Inspected every file in `src/`: lexer, parser, AST, tokens, types, checker,
  interpreter, bytecode VM, CLI, diagnostics, and module loader.
- Ran the existing suite, then wrote independent probe programs for lexer,
  parser, checker, interpreter, modules, standard library, VM, CLI, and tooling.
- Compared interpreter and VM output on identical programs.
- Added `tests/audit.rs` with regression tests, differential VM tests, and two
  deterministic fuzz-style tests (random scalar programs, random lexer input).
  No existing test was deleted or weakened.
- Re-ran the whole suite after every fix.

Final verification: `cargo fmt --check`, `cargo check`, `cargo test`
(**114 passed, 0 failed, 0 ignored**), `cargo build --release`,
`node website/test-demo.mjs`, `node website/build.mjs`.

## 2. Findings summary

| ID | Severity | Finding | Status |
| --- | --- | --- | --- |
| C1 | CRITICAL | VM panicked on `Int` minimum divided or reduced by `-1` | Fixed |
| C2 | CRITICAL | Deep nesting overflowed the native stack and aborted the process | Fixed |
| C3 | CRITICAL (security) | No sandbox, capability model, or resource isolation | Documented |
| H1 | HIGH | VM evaluated both operands of `&&` / `\|\|` | Fixed |
| H2 | HIGH | VM flat namespace diverged on block scope and loop variables | Fixed by rejection |
| H3 | HIGH | Closure bodies skipped return-path and loop-control checks | Fixed |
| H4 | HIGH | Imports resolved against the working directory, not the source file | Fixed |
| H5 | HIGH | Module functions were callable without a qualifier | Fixed |
| H6 | HIGH | Nested module imports were silently never resolved | Fixed by rejection |
| M1 | MEDIUM | `turch fmt` counted braces inside strings/comments and rewrote invalid files | Fixed |
| M2 | MEDIUM | `math.pow` wrapped the exponent during the `u32` conversion | Fixed |
| M3 | MEDIUM | Checker, interpreter, and VM disagreed on local shadowing of functions | Fixed |
| M4 | MEDIUM | Built-in names `Ok` / `Err` were not reserved consistently | Fixed |
| M5 | MEDIUM (security) | No execution time or memory limits; untrusted code can hang the host | Documented |
| M6 | MEDIUM | `Float as Int` silently saturated and mapped NaN to 0 | Fixed |
| L1 | LOW | Documentation claimed no imports, a 64-call limit, and `VM (planned)` | Fixed |
| L2 | LOW | `E0401` VM errors carry no source span | Open |
| L3 | LOW | `turch fmt` only reindents; it is not a real formatter | Documented |
| L4 | LOW | `Int`/`Float` cannot mix without an explicit `as` conversion | Documented |
| L5 | LOW | A leading UTF-8 BOM was rejected as an invalid character | Fixed |
| I1 | INFORMATIONAL | Reference cycles between structures leak (no cycle collector) | Documented |
| I2 | INFORMATIONAL | VM is slower than the interpreter on loop-heavy code | Reported honestly |
| I3 | INFORMATIONAL | No `main` entry point; top-level statements are the program | Documented |

## 3. CRITICAL findings

### C1 — VM panic on `Int` minimum divided or reduced by `-1`

Affected: `src/vm.rs` (`Op::Div`, `Op::Rem`), `turch run --vm`.

Reproduction:

```turch
let a = -9223372036854775807 - 1
print(a / -1)
```

(The literal `-9223372036854775808` is itself rejected as out of range, so the
minimum value must be built by arithmetic.)

Before the fix the Rust runtime aborted with `attempt to divide with overflow`
and exit code 101 — a host panic, not a TURCH diagnostic. The interpreter
already reported `E0302` for this case. The VM now uses `checked_div` /
`checked_rem` and reports `E0401` ("VM integer overflow") with a normal exit
code.

Regression test: `tests/audit.rs::vm_reports_division_overflow`.

### C2 — Unbounded nesting aborts the process

Affected: `src/parser.rs`, `src/checker.rs`.

Reproduction: a file containing roughly 400 nested parentheses, or 5,000
chained additive terms, crashed the debug binary with a native stack overflow
(SIGABRT / 0xC00000FD on Windows) before any diagnostic was produced. The
checker recursed over the same shapes, so adding a parser limit alone was not
sufficient.

Both stages now enforce a depth of 32 (`MAX_PARSER_DEPTH`, `MAX_EXPR_DEPTH`)
and emit `E0106` / `E0239` instead of recursing without bound. 32 was chosen
empirically: 100 still overflowed the debug-build stack on the audit machine.

Regression tests: `tests/audit.rs::deep_nesting_is_a_diagnostic_not_a_crash`,
`parser_rejects_deep_nesting`.

### C3 — No sandbox or resource isolation

Affected: `io` and `system` standard-library modules, the whole runtime.

`io.read_file` and `io.write_file` accept any path the process can reach, and
the runtime imposes no CPU, memory, or filesystem boundary. Running an
untrusted `.turch` file is equivalent to running an untrusted native program
with the invoking user's permissions. See `SECURITY_REVIEW.md`; this audit does
**not** claim TURCH is sandboxed, because it is not.

## 4. HIGH findings

### H1 — VM did not short-circuit `&&` and `||`

Affected: `src/vm.rs` expression compiler.

The VM emitted code for both operands and then combined the values, so a call
on the right-hand side ran even when the left-hand side decided the result:

```turch
fn side() -> Bool {
    print("evaluated")
    return true
}

print(false && side())
print(true || side())
```

The interpreter prints only the two results; the old VM printed `evaluated`
twice as well. A correctness bug with observable side effects. The VM now
emits conditional jumps (`JumpIfFalse` / `JumpIfTrue`) and leaves the deciding
operand on the stack.

Regression test: `tests/audit.rs::vm_short_circuit_matches_interpreter`, plus a
differential fuzz test over random boolean expressions.

### H2 — VM flat namespace diverged on block scope and loop variables

Affected: `src/vm.rs` variable storage.

The VM kept every local in a single flat map, so this valid program:

```turch
let x = 1
if true {
    let x = 2
    print(x)
}
print(x)
```

printed `2` then `2` in the VM instead of the interpreter's `2` then `1`. A
`for` loop variable likewise overwrote an outer binding of the same name.

Two options were considered: implement real scope frames, or reject what the
flat model cannot represent. The second was chosen because it is a small,
verifiable change and does not disguise the VM's experimental status. The VM
now tracks lexical scopes during compilation and reports `E0400` for shadowing
in nested scopes and for shadowing a named function. Programs the VM accepts
therefore agree with the interpreter on scoping.

Regression test: `tests/audit.rs::vm_rejects_features_it_cannot_model`.

### H3 — Closure bodies skipped return-path and loop-control checks

Affected: `src/checker.rs`.

Closure expressions were checked for parameter and expression types but not as
function bodies, so both of these passed the checker and failed at runtime:

```turch
let f = fn(x: Int) -> Int {
    if x > 0 {
        return 1
    }
}
print(f(1))
```

```turch
for i in 0..3 {
    let f = fn() -> Void {
        break
    }
    f()
}
```

The first now reports `E0213` ("Closure may finish without returning a `Int`
value"); the second reports `E0217` (`break` outside a loop). `continue` is
handled symmetrically with `E0218`. Loop control inside a closure is rejected
because the closure may outlive or run outside the loop.

Regression test: `tests/audit.rs::closures_must_return_and_cannot_break_out_of_enclosing_loops`.

### H4 — Imports resolved against the working directory

Affected: `src/cli.rs` (`run --vm`, `build`, `test`).

`turch run` resolved modules relative to the source file, but the other
file-based commands passed the raw path to the frontend, which joined the
import name onto the current directory. Running

```sh
turch test examples/nested/tests.turch
```

from the repository root failed with `E0241` even though `tests.turch` sat next
to its module. All commands now go through `compile_file` / `load_path` and
resolve imports relative to the importing file.

Regression tests: `test_command_resolves_imports_relative_to_source_file`,
`build_uses_file_relative_import_resolution`.

### H5 — Module functions were callable without a qualifier

Affected: `src/interpreter.rs` function collection, `src/checker.rs` name
resolution.

After `import helper`, a call to `double(21)` resolved to `helper.double`
because imported functions were injected into the global function table. Two
modules exporting the same name silently shadowed each other according to
import order. This made the "qualified call" design unenforced and hid
collisions.

Imported functions are now visible only as `helper.double(...)`. An unqualified
call reports `E0203` ("Undefined function"). Local `fn` declarations still win
over imported names because they are declared in the program itself.

Regression test: `tests/audit.rs::module_functions_require_a_qualified_call`.

### H6 — Nested module imports were silently never resolved

Affected: `src/lib.rs` module loader.

If `main.turch` imported `a` and `a.turch` itself contained `import b`, the
loader parsed and checked `a` but never loaded `b`; the call `b.f(...)` then
failed confusingly or, worse, resolved to nothing. Imports are flat by design
in this beta, so the loader now detects an import inside a loaded module and
reports `E0242` with a note naming the offending file.

Regression tests: `tests/audit.rs::nested_module_imports_are_rejected_explicitly`.

## 5. MEDIUM findings

### M1 — `turch fmt` counted braces inside strings and comments

Affected: `src/cli.rs` (`indentation_info`, `fmt`).

The formatter tracked nesting by counting `{` and `}` characters in the raw
line, so a string containing a brace or a comment mentioning one corrupted the
indentation for the rest of the file:

```turch
fn main() -> Void {
    print("{")
    print("still indented correctly")
}
```

It also rewrote the file without first parsing it, so running `fmt` on a file
with a syntax error destroyed the original layout. The fix scans strings,
line comments, and nested block comments when counting braces, and compiles the
file before writing. A file that does not check is left untouched.

Regression tests: `fmt_ignores_braces_in_strings_and_comments`,
`fmt_rejects_invalid_source_before_writing`.

### M2 — `math.pow` wrapped large exponents

Affected: `src/interpreter.rs` standard library.

`math.pow(base, exponent)` converted the `Int` exponent with `as u32`, so a
negative or very large exponent wrapped and produced a surprising result
instead of an error. The conversion now uses `u32::try_from` and reports
`E0302` ("Integer overflow") when the exponent is outside the usable range.

Regression test: `tests/audit.rs::pow_exponent_is_checked_before_cast`.

### M3 — Inconsistent shadowing of function names

Affected: `src/checker.rs`, `src/interpreter.rs`, `src/vm.rs`.

A local `let` whose name matched a top-level function was rejected by the
checker but accepted by the interpreter, and the two resolved calls
differently. Local bindings now consistently shadow named functions in the
checker and interpreter; the VM rejects the case with `E0400` because its call
model cannot express it. All three agree on which program is legal.

Regression test: `tests/audit.rs::local_bindings_shadow_named_functions`.

### M4 — Built-in names were not uniformly reserved

Affected: `src/checker.rs`.

`print` could not be redeclared, but `Ok` and `Err` could, which allowed a
binding named `Ok` to shadow the `Result` constructor. `print`, `Ok`, and `Err`
are now reserved for variables, parameters, and functions and report `E0207`.

Regression test: `tests/audit.rs::reserved_builtin_names_cannot_be_bound`.

### M5 — No execution limits for untrusted programs (security)

Affected: whole runtime.

An infinite loop runs until the user kills the process. There is no instruction
budget, memory cap, or wall-clock timeout, and arrays/maps can grow until the
machine runs out of memory. Recursion is bounded at 32 frames, which prevents
one class of stack exhaustion but not CPU or heap exhaustion. This is a design
limitation, documented in `SECURITY_REVIEW.md`, not fixed in the audit.

### M6 — `Float as Int` silently saturated

Affected: `src/interpreter.rs` (`convert_value`).

```turch
print(999999999999999999999999999999.0 as Int)
```

printed `9223372036854775807` because Rust's `as` cast saturates on overflow,
and a NaN would have become `0`. Both are silently wrong results. The
conversion now rejects non-finite values and values outside the `Int` range
with `E0330`, while in-range values still truncate toward zero (`2.9 as Int` is
`2`, `-2.9 as Int` is `-2`).

Regression test: `float_to_int_conversion_rejects_out_of_range_values`.

## 6. LOW and INFORMATIONAL findings

### L1 — Documentation contradicted the implementation (fixed)

Several pages still said TURCH had "no imports", "no standard library",
"call depth 64", and "bytecode VM (planned)", and omitted the new `E0242`
diagnostic. These were corrected in `README.md`, `CHANGELOG.md`,
`IMPLEMENTATION_REPORT.md`, and `website/content/*.html`; see the documentation
verification section below.

### L2 — VM errors carry no source span (open)

Affected: `src/vm.rs`.

Runtime VM failures such as `E0401` are constructed with an empty span, so the
diagnostic does not point at the failing instruction. The interpreter reports
spans for the equivalent errors. Fixing this needs the VM to track the source
span of each instruction, which is a small but real design change; it is left
as documented work rather than half-implemented.

### L3 — `turch fmt` is a reindenter, not a formatter (documented)

It normalizes leading whitespace and nothing else: it does not wrap long lines,
normalize spacing inside expressions, or sort imports. The command name is
accurate enough for a beta but should not be read as `rustfmt` parity.

### L4 — No implicit numeric conversion (documented)

`1 + 2.0` is `E0214`; conversion requires an explicit `as` expression. This is
a deliberate typed-language choice, noted here so it is not mistaken for a
checker bug.

### L5 — A leading UTF-8 BOM was rejected as an invalid character (fixed)

Affected: `src/lexer.rs`.

Files saved by some Windows editors begin with `U+FEFF`. The lexer reported
`E0001: Invalid character` at line 1, column 1, with no clue that the file was
otherwise valid. The lexer now treats one leading BOM as invisible whitespace
and keeps byte offsets aligned with the source.

Regression test: `tests/audit.rs::leading_utf8_bom_is_ignored`.

### I1 — Reference cycles leak (informational)

`Struct`, `Array`, `Tuple`, `Map`, and `Closure` values are `Rc<RefCell<...>>`.
A structure that points at itself, directly or through another value, forms a
cycle that is never freed. There is no cycle collector and no `Weak` support.
Long-running programs that build cyclic data will grow without bound. See
`COMPILER_LIMITATIONS.md`.

### I2 — The VM is slower on loop-heavy code (informational)

On the one-million-iteration loop the VM takes 462.7 ms against the
interpreter's 245.6 ms, while it is faster on 100,000 named calls (134.0 ms vs
153.1 ms). The VM clones values eagerly and has no constant pool or register
allocation. This is measured and published rather than hidden; see
`BENCHMARK_REPORT.md`.

### I3 — No `main` entry point (informational)

A TURCH program is its top-level statements, executed in source order. A
`fn main() -> Void` declaration is never called automatically. The language
reference states this, but it surprises reviewers coming from C-like languages,
so it is recorded here and in `COMPILER_LIMITATIONS.md`. It is a design choice,
not a defect.

## 7. Fixes applied

| File | Change |
| --- | --- |
| `src/vm.rs` | `checked_div`/`checked_rem`; short-circuit jumps; scope tracking and `E0400` for shadowing, imports, qualified calls, function values, composite values; `JumpIfTrue`/`JumpIfFalse` |
| `src/parser.rs` | `MAX_PARSER_DEPTH = 32`, `E0106`, depth guards on expressions, blocks, and type expressions |
| `src/checker.rs` | `MAX_EXPR_DEPTH = 32` with `E0239`; closure return-path and loop-control checks; local-first name resolution; reserved `print`/`Ok`/`Err`; qualified module export |
| `src/interpreter.rs` | local shadowing of functions; module functions only under their qualifier; checked `pow` exponent |
| `src/lib.rs` | nested import rejection (`E0242`) |
| `src/cli.rs` | file-relative imports for `run --vm`, `build`, `test`; string/comment-aware brace counting and compile-before-write in `fmt` |
| `src/lexer.rs` | leading UTF-8 BOM treated as whitespace |
| `tests/audit.rs` | 18 new regression, differential, and fuzz-style tests |
| `README.md`, `CHANGELOG.md`, `IMPLEMENTATION_REPORT.md`, `website/content/*.html` | corrected stale claims and documented the new behavior |

No new external dependency was added. The implementation remains pure `std`
Rust with no LLVM or WebAssembly target.

## 8. Tests added

`tests/audit.rs` covers:

- VM division/remainder overflow is a diagnostic, not a panic.
- VM short-circuit evaluation matches the interpreter.
- VM rejects features it cannot model with `E0400`.
- Local bindings shadow named functions consistently.
- Reserved built-in names are rejected.
- Deep nesting produces `E0106`/`E0239` instead of a crash.
- `math.pow` validates the exponent before conversion.
- `fmt` ignores braces in strings and comments and refuses invalid input.
- `test` and `build` resolve imports relative to the source file.
- Closures must return and cannot break out of an enclosing loop.
- Imported functions require a qualifier; nested imports report `E0242`.
- A deterministic differential fuzz test: 200 generated scalar programs are
  run through both engines and their output and exit status compared.
- A deterministic lexer fuzz test: 500 random inputs must never panic.
- A leading UTF-8 BOM is ignored.
- `Float as Int` rejects out-of-range and non-finite values (`E0330`).

The differential test is a fixed-seed generator, so failures are reproducible;
it is a regression net, not a proof of equivalence.

## 9. Verification

Commands run from the repository root on the audit machine:

```text
cargo fmt --check      clean
cargo check            clean, no warnings
cargo test             114 passed, 0 failed, 0 ignored
cargo build --release  succeeded
node website/test-demo.mjs   all browser demo checks pass
node website/build.mjs       single-file site generated
```

The suite count is the sum of the library unit tests, the integration suites,
and `tests/audit.rs`. No test was deleted or ignored to reach a green run.

## 10. Documentation verification

Every claim marked "Implemented" was exercised. The following contradictions
were found and corrected:

- `README.md` said modules, a standard library, and error values did not exist,
  and listed a four-command CLI. It now describes the actual surface and links
  to this audit and to `COMPILER_LIMITATIONS.md`.
- `getting-started.html` said "no imports" and "no standard library"; it now
  names the `math`, `string`, `collections`, `io`, `time`, and `system` modules.
- `home.html` listed modules and bytecode compilation as absent; both exist in
  experimental form.
- `language-reference.html` said "no imports" and "call depth 64" and described
  closures as capturing "by value" without the shared-reference exception. It
  now documents flat modules, the 32-call limit, reference sharing, `E0242`,
  `E0106`, `E0239`, and the VM subset.
- `language-tour.html` described functions as having no closures or function
  values, and said all module declarations are exported. It now matches the
  implementation.
- `compiler-architecture.html` labelled the VM "planned" and described it as
  interpreter-only; it now documents the experimental VM and its `E0400`
  boundary.
- `cli.html` and `roadmap.html` now list all seven commands and the
  file-relative import rule.
- `CHANGELOG.md` and `changelog.html` gained an audit entry and the `E0242`
  code; `IMPLEMENTATION_REPORT.md` was corrected where it claimed 96/78 tests,
  no `as` conversion, and no modules.

The static site still builds as one offline `docs/index.html` with no external
requests.

## 11. Residual risk and verdict

The compiler frontend is careful and mostly honest about its limits: checked
arithmetic, a real type checker, spans on nearly all diagnostics, and a test
suite that exercises the documented behavior. The most serious defects found
were in the experimental VM and in resource handling, not in the interpreter's
core semantics.

Remaining risks, in order:

1. **No sandbox.** Untrusted code has the user's filesystem and CPU. Do not run
   unknown `.turch` files.
2. **No execution budget.** A hostile or buggy program can loop or allocate
   until the host is exhausted.
3. **Experimental VM.** It is a scalar subset that rejects what it cannot
   model, but it is not the reference engine and is slower on loops.
4. **No cycle collector.** Cyclic structures leak.
5. **Flat modules.** No transitive imports, no package system, and module
   structures/enums are not exported.

TURCH 0.2 is a credible beta compiler and interpreter for small programs. It is
**not** production-ready, **not** sandboxed, and **not** a drop-in replacement
for a systems language. Those statements are now backed by reproducible
evidence rather than by the implementation report alone.

