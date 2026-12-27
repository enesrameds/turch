# TURCH Error Model

Phase 08 of the 30-phase mission. Date: 2026-12-13.
Status: describes the IMPLEMENTED model. Evidence: `tests/errors.rs`
(10 tests), `tests/types.rs`, `tests/polyglot.rs`.

## 1. Two kinds of failure

| Kind | Mechanism | Example |
| --- | --- | --- |
| Recoverable | `Result[T, E]` values | `io.read_file` on a missing file |
| Unrecoverable (diagnostic) | Compiler/runtime diagnostics with codes and spans | type error, division by zero |

TURCH has no exceptions, no `throw`, no `try`/`catch`. A `Result` is an ordinary
value; a diagnostic aborts the program (or the compilation) with a non-zero exit
code.

## 2. Result

```turch
fn parse(value: Int) -> Result[Int, String] {
    if value < 0 {
        return Err("negative")
    }
    return Ok(value)
}
```

- `Ok(value)` and `Err(error)` construct `Result[T, E]`.
- `Ok`/`Err` require a `Result` return type in context (`E0237`).
- `Result` supports equality and printing (`Ok(11)`, `Err("negative")`).
- `?` propagates an `Err` from a `Result`-returning function:
  - only valid where the enclosing function returns `Result` (`E0237`/`E0238`);
  - the propagated error type must match the function's error type (`E0238`);
  - works inside closures and nested calls (tested).

## 3. Diagnostics

A diagnostic carries:

- a stable code (`E0001`-`E0509` by area),
- a message,
- an optional byte span into the source,
- optional help and notes.

The CLI renders the file name, line, column, the source line, a caret range,
help, and notes. Line and column are computed in characters, not bytes.

Code families:

| Range | Area |
| --- | --- |
| `E0001`-`E0005` | Lexer |
| `E0101`-`E0106` | Parser |
| `E0201`-`E0252` | Checker (names, types, structures, enums, modules, generics, traits) |
| `E0301`-`E0337` | Interpreter runtime |
| `E0400`-`E0401` | Bytecode VM |
| `E0501`-`E0509` | Polyglot scanner, bridge, and adapters |

## 4. Static versus runtime

The checker rejects as much as it can statically. The interpreter keeps
defensive runtime checks for what the checker cannot prove (bounds,
division by zero, overflow, missing fields at runtime) and always returns a
diagnostic instead of panicking. A checked program can still fail at runtime;
the code differs (`E03xx` versus `E02xx`).

## 5. VM differences (documented, not hidden)

- The VM consumes the checked AST and supports only the scalar core.
- Unsupported constructs are rejected at compile time with `E0400`
  (imports, qualified calls, `Result` values including `Ok`/`Err`, closures,
  enums, composites, method dispatch, function values, nested-scope
  shadowing).
- Internal VM failures are `E0401`.
- Integer overflow is `E0302` in the interpreter but `E0401` in the VM.
  This is a known inconsistency, documented rather than silently unified.
- Division by zero is `E0301` in both engines (the VM was aligned in the
  integration marathon).

## 6. Polyglot and host boundaries

- Host callbacks that fail become TURCH `E0336` with the host message and the
  TURCH call span.
- Host reference operations that fail become `E0337`.
- Marker and bridge errors are `E0501`-`E0509`, with spans in the host file.
- TURCH errors inside embedded blocks are mapped back to the host file, line,
  and column through the source map.
- JavaScript, TypeScript, and Python errors keep their own reporting; the
  adapters add source maps (Node) or line-preserving generation (Python) rather
  than rewriting host errors.
- Host exceptions never become a generic TURCH error without their message.

## 7. Known gaps

- No error chaining or context API; `Err` carries whatever value the author chose.
- No stack traces for TURCH runtime errors (only the failing span).
- The interpreter/VM overflow code split (`E0302` vs `E0401`).
- No `?` on `Option`-like types (no such types).
- Python tracebacks can shift when a block expands more lines than it consumed.
- Error codes are stable strings but there is no machine-readable error schema
  beyond the bridge's JSON error objects.

## 8. Improvements made in this phase

- The VM now rejects `Ok(...)` and `Err(...)` at compile time with `E0400`
  instead of failing at runtime with `E0401: VM undefined function`.
- Added `tests/errors.rs` covering `?` chains, wrong error types, `?` outside a
  `Result` context, `?` in closures, runtime spans, arithmetic codes, `io`
  errors as values, VM rejection, and the VM overflow code.
