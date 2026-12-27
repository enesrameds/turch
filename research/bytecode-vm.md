# Bytecode VM notes

Status: **EXPERIMENTAL**.

## Format

`src/vm.rs` defines a stack machine with instructions for literals, variable
load/store, arithmetic, comparison, logical operators, jumps, calls, return,
and output. `turch build <file>` writes a readable `.tbc` listing; `turch run
--vm <file>` compiles and executes it directly.

## Supported subset

Scalars, variables, arithmetic, comparisons, conditions, `for`, `while`,
`break`, `continue`, and named function calls. Composite values, closures,
structs, enums, pattern matching, `Result`, and standard-library modules are
rejected with `E0400`. The tree-walking interpreter remains the complete
reference engine.

## Verification

`tests/vm.rs` compares VM output with interpreter output for representative
programs, tests loop control, checks disassembly, and verifies that unsupported
features produce `E0400`.

## Measured baseline

On the development machine (Windows 11, i5-13400F, release build, five runs,
median, end-to-end process time):

| Engine | `loop_1m.turch` |
| --- | ---: |
| Tree-walking interpreter | 262.5 ms |
| Bytecode VM | 497.0 ms |

The VM is currently slower because it uses an unoptimized instruction dispatch
and clones values eagerly. This result is published to keep the project honest;
it is not a claim that bytecode is inherently slower.
