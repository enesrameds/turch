# TURCH Bytecode Validation

Phase 11 of the integration marathon. Date: 2026-12-13.
Status: IMPLEMENTED (`vm::validate`, called by `vm::run`).
Tests: `tests/vm_validation.rs` (9), `tests/vm_fuzz.rs` (2).

## 1. Why

Before this phase the VM executed whatever bytecode it was given. Stack
underflow, jumps outside the chunk, and calls to missing functions were
detected at runtime (or worse, trusted). The bytecode is normally produced by
`vm::compile` from a checked AST, but `Bytecode` is a public type and
`turch build` writes a listing that a user could tamper with. A static
validation pass makes malformed bytecode an explicit diagnostic instead of
undefined execution.

## 2. What is validated

`validate(bytecode)` checks the main chunk and every function chunk:

1. **Non-empty chunk** - an empty chunk cannot execute.
2. **Stack safety** - abstract interpretation over the control-flow graph,
   tracking the stack height at each instruction:
   - underflow: an instruction needs more operands than the path provides;
   - inconsistent heights: two paths reaching the same instruction with
     different heights (which would corrupt the operand stack).
3. **Jump targets** - every `Jump`, `JumpIfTrue`, `JumpIfFalse` target is a
   real instruction index inside the chunk.
4. **Call targets** - every `Call(name, argc)` refers to a known function or
   the built-in `print`.
5. **No fall-through past the end** - every path ends in `Return` or `Halt`.

The stack effect table covers every opcode, including `Cast` (1 -> 1),
`Call(name, argc)` (argc -> 1), and `Return` (1 -> 0, terminal).

## 3. Behavior

- `vm::run` calls `validate` first; invalid bytecode returns `E0400` with a
  message such as:
  - `Invalid bytecode in `main`: stack underflow at instruction 0: needs 2, has 0`
  - `Invalid bytecode in `main`: jump target 99 is outside the chunk (length 2)`
  - `Invalid bytecode in `main`: call to undefined function `ghost``
  - `Invalid bytecode in `main`: inconsistent stack height at instruction 5: 2 and 1`
- Valid bytecode from `vm::compile` is unaffected; the whole VM test suite
  passes unchanged.

## 4. What validation does not do

- It does not type-check operands (the VM assumes a checked AST): a chunk that
  pushes a `String` and executes `Add` with an `Int` is caught only at
  runtime by the VM's operator checks.
- It does not prove termination. A backward jump is a legal loop, and the VM
  has no instruction budget (documented in `TURCH_SECURITY_BOUNDARIES.md`).
- It does not protect against resource exhaustion from long-running but valid
  programs.

## 5. Testing

| Case | Expectation |
| --- | --- |
| Real compiled program | passes validation and runs |
| `Add` on an empty stack | stack-underflow diagnostic |
| `Jump(99)` | invalid jump target |
| Conflicting branch heights | inconsistent-height diagnostic |
| `Call("ghost", 0)` | undefined function |
| Empty chunk | rejected |
| Chunk falling off the end | rejected |
| `print` call | accepted |
| `vm::run` with invalid bytecode | returns `E0400` before executing |

Deterministic random bytecode fuzzing (`tests/vm_fuzz.rs`, 300 chunks) also
runs through `vm::run`, so it now exercises the validator as well.
