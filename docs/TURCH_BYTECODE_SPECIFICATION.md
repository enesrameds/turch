# TURCH Bytecode Specification

Phase 42 of the 100-phase mission. Date: 2026-12-13.
Source of truth: `src/vm.rs` (`enum Op`, `Chunk`, `Bytecode`, `validate_chunk`).
Status: IMPLEMENTED (internal, experimental).

## 1. Structure

```text
Bytecode
├── main: Chunk
└── functions: Map<String, Chunk>     // named functions, keyed by their call name

Chunk { name: String, params: Vec<String>, code: Vec<Op> }
```

- Instructions are Rust enum values in a `Vec`, not a serialized binary format.
  There is no bytecode file format: `turch build` writes a human-readable text
  listing (`.tbc`), which is not loadable.
- Values are dynamic `Value`s (Int, Float, String, Bool, Void). The VM assumes a
  checked AST; operand types are verified at runtime by each operator.

## 2. Instruction set

`Δ` = stack effect (`pops -> pushes`).

| Op | Operand | Δ | Control flow | Notes |
| --- | --- | --- | --- | --- |
| `PushInt(v)` | i64 | 0 -> 1 | | |
| `PushFloat(v)` | f64 | 0 -> 1 | | |
| `PushString(v)` | String | 0 -> 1 | | |
| `PushBool(v)` | bool | 0 -> 1 | | |
| `PushVoid` | | 0 -> 1 | | |
| `Load(slot)` | usize | 0 -> 1 | | Local slot in the current frame; slot must be `< Chunk.locals` (validator `E0400`) |
| `Store(slot)` | usize | 1 -> 0 | | Local slot in the current frame; slot must be `< Chunk.locals` (validator `E0400`) |
| `Pop` | | 1 -> 0 | | |
| `Print` | | 1 -> 0 | | Writes `render()` + newline |
| `Add` | | 2 -> 1 | | Int+Int (checked), Float+Float, String+String |
| `Subtract` | | 2 -> 1 | | |
| `Multiply` | | 2 -> 1 | | |
| `Divide` | | 2 -> 1 | | Division by zero is `E0301`; overflow `E0401` |
| `Remainder` | | 2 -> 1 | | |
| `Equal` | | 2 -> 1 | | Structural equality |
| `NotEqual` | | 2 -> 1 | | |
| `Less` / `LessEqual` / `Greater` / `GreaterEqual` | | 2 -> 1 | | Int, Float, String |
| `And` / `Or` | | 2 -> 1 | | Non-short-circuit; the compiler emits jumps for `&&`/`||` |
| `Negate` | | 1 -> 1 | | Checked for Int |
| `Not` | | 1 -> 1 | | Bool only |
| `Cast(target)` | type name | 1 -> 1 | | Int/Float/String/Bool; range-checked |
| `Jump(target)` | pc | 0 -> 0 | unconditional | Target must be in range |
| `JumpIfTrue(target)` | pc | 1 -> 0 | conditional | Pops a Bool |
| `JumpIfFalse(target)` | pc | 1 -> 0 | conditional | Pops a Bool |
| `Call(name, argc)` | String, usize | argc -> 1 | call | `print` is built in; others must exist in `functions` |
| `Return` | | 1 -> 0 | terminal | Returns the top of the stack |
| `Halt` | | 0 -> 0 | terminal | Ends `main` |

## 3. Control flow

- Execution starts at `pc = 0` of `main`.
- `Jump` sets `pc`; `JumpIf*` pops a `Bool` and sets `pc` when the condition holds.
- `Call` pushes a new frame (a `Vec<Value>` of `Chunk.locals` slots; parameters
  occupy slots `0..argc`), executes the callee chunk to `Return`, then pushes
  the result. Call depth is capped (`VM_CALL_DEPTH`).
- `Return`/`Halt` end the current chunk.

## 4. Validation (see `TURCH_BYTECODE_VALIDATION.md`)

Before execution `vm::validate` performs abstract interpretation over the CFG:

- stack underflow and inconsistent stack heights are `E0400`;
- jump targets outside the chunk are `E0400`;
- calls to unknown functions are `E0400`;
- falling off the end of a chunk is `E0400`.

`turch build` prints the maximum operand-stack depth per chunk.

## 5. Error codes

| Code | Meaning |
| --- | --- |
| `E0400` | Unsupported construct (compile time) or invalid bytecode (validation) |
| `E0401` | Internal VM failure (type confusion that the checker should prevent, overflow) |
| `E0301` | Division by zero (shared with the interpreter) |

## 6. Versioning

There is no versioned bytecode format. `Op` is an internal in-memory enum
tied to the crate version (`0.1.0-beta`); `.tbc` listings are diagnostics, not
an interchange format. A future serialized format would need a version header
and a verifier before loading untrusted bytecode.

## 7. Tests

| Suite | What it pins |
| --- | --- |
| `tests/vm.rs` | End-to-end VM behavior |
| `tests/vm_compat.rs` | Accepted/rejected language constructs vs the interpreter |
| `tests/vm_validation.rs` | Validation: underflow, jumps, calls, heights, stack effects per opcode |
| `tests/vm_fuzz.rs` | Random and truncated bytecode never panic |
| `tests/parity.rs` | Interpreter vs VM output on the shared subset |
