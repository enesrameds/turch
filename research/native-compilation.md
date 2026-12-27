# Native compilation research notes

Status: **RESEARCH**. No native backend exists. No LLVM or Cranelift dependency
has been added.

## Candidates

| Backend | Compile speed | Binary size | Runtime performance | Portability | Complexity |
| --- | --- | --- | --- | --- | --- |
| Cranelift | Fast | Small–medium | Good | Good | Medium |
| LLVM | Slower | Medium–large | Excellent | Excellent | High |
| Custom x86-64 | Fast | Small | Unknown until optimized | Poor | Very high |
| C as intermediate | Depends on C compiler | Medium | Good | Good | Low–medium |

## Current constraint

TURCH's type system is still growing. A native backend must know object layout,
calling convention, closure representation, error propagation, and collection
semantics before code generation. Freezing those prematurely would create a
backend that must be rewritten after every language phase.

## Recommendation

When execution semantics stabilize, add a checked intermediate representation
and evaluate Cranelift first: it is lightweight, compiles quickly, and avoids
the dependency weight of LLVM. LLVM should remain an option for an optimizing
profile, not a default. A C backend could be evaluated as a portability escape
hatch, but it would add a toolchain requirement.

## Required measurements before choosing

- Compile time for a 10k-line source file.
- Emitted binary size for hello-world and a medium program.
- Runtime on `benchmarks/loop_1m.turch` and `calls_100k.turch`.
- Cross-platform build matrix on Windows, Linux, and macOS.
- Debug information quality and stack trace fidelity.
