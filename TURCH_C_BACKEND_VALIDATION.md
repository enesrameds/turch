# TURCH C Backend Validation

Phase 52 of the 100-phase mission. Date: 2026-12-14.
Status: RESEARCH prototype, validated for the IR scalar subset with a real C compiler (gcc on this machine).

## What is validated (`tests/c_backend.rs`, 6 tests)

| Case | Result |
| --- | --- |
| Arithmetic + `while`/`if` against the interpreter | Same output (`26`) |
| Nested conditions | Same output (`12`) |
| Integer overflow | Trapped: non-zero exit, `turch overflow` on stderr |
| Division by zero | Trapped: non-zero exit, `division by zero` on stderr |
| Boolean printing | KNOWN DIFFERENCE: C prints `1`, the interpreter prints `true` |
| Function calls | Rejected explicitly by `emit_c` |

Every test compiles the generated C with gcc and executes the binary. Tests are skipped with a message when gcc is absent.

## Coverage of the IR subset

Supported: Int/Bool constants, variables, arithmetic with checked helpers, comparisons, `if`/`else`, `while`, `print`, constant folding input.

Rejected explicitly: function calls (the IR supports them since Phase 50, the C emitter does not), strings, structures, collections, closures, enums, `Result`/`Option`.

## Known limitations

- `Bool` is represented as `int64_t`, so `print(1 < 2)` writes `1` instead of `true`.
- Values are untyped `int64_t` on one stack; there is no heap, no strings.
- Only one function (`main`) is emitted.
- Requires a C compiler; not wired into the CLI.
- This is not a native TURCH backend: it is an IR-to-C research prototype.

## Reproduction

```sh
cargo test --test c_backend
```
Requires `gcc` on PATH.