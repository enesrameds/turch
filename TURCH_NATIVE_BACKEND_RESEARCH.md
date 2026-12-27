# TURCH Native Backend Research

Phase 17 of the 30-phase mission. Date: 2026-12-13.
Status: RESEARCH. No native backend is shipped. The interpreter remains the
reference engine and the bytecode VM remains experimental.

## 1. Current state

- Execution today: tree-walking interpreter (complete) and a stack VM (scalar
  subset).
- A minimal CFG IR prototype exists (`src/ir.rs`, `TURCH_IR_DESIGN.md`) for a
  scalar subset.
- The project has **zero third-party Rust dependencies** and must stay
  lightweight and offline-first.
- Platform: Windows 11 is the audit machine; Linux and macOS are not tested.

## 2. Options compared

| Criterion | LLVM | Cranelift | Custom backend | C code generation |
| --- | --- | --- | --- | --- |
| Dependency size | Very large (hundreds of MB of toolchain) | Large Rust crates, but self-contained | None (own code) | None in Rust; needs a C compiler |
| Compile speed | Slow | Fast | Fast | Depends on the C compiler |
| Runtime performance | Best | Good | Depends on the effort | Good (C compiler optimizes) |
| Binary size | Large | Medium | Small | Small |
| Platform support | Excellent | Good (x86-64, aarch64) | Must implement each ABI | Wherever a C compiler exists |
| Debugging | Good tooling | Moderate | Painful | Easy (readable C, gdb) |
| Windows support | Good | Good | Must handle MSVC ABI | gcc/MSVC/clang |
| Maintenance burden | Low (upstream) | Low-medium | Very high | Low |
| Fits "no large SDK" rule | No | Borderline | Yes | Yes |
| Reuses the IR | Yes | Yes | Yes | Yes |

## 3. Analysis

### LLVM
The most powerful option and the most expensive. It conflicts with the
project's lightweight, offline-first, dependency-free constraint, and its
toolchain size is measured in hundreds of megabytes. It would be justified
only if maximum optimization were a hard requirement later.

### Cranelift
A Rust-native code generator, the realistic choice if TURCH wants a JIT or an
in-process backend. It is still a large dependency tree and the project rule
forbids adding it without measurable justification. It is the recommended
serious option *after* the IR is complete.

### Custom backend
Full control and no dependencies, but it means implementing instruction
selection, register allocation, calling conventions, object file emission, and
every platform ABI. That is a multi-year effort for one developer and is not
justified now.

### C code generation
Generate C from the IR and let a system C compiler do optimization and object
emission. No Rust dependency, readable output, easy debugging, and it reuses
the IR directly. The C compiler is an external tool (optional at runtime, not
a cargo dependency). It is the best prototype path today.

## 4. Recommendation

1. **Prototype:** C code generation from the scalar IR subset. It is safe,
   dependency-free, and can be differentially tested against the interpreter
   when a C compiler is available. Checked arithmetic must use compiler
   builtins (`__builtin_*_overflow`) or explicit checks so the prototype does
   not silently change TURCH semantics.
2. **Production path (later):** Cranelift once the IR covers the full
   language and benchmarks justify the dependency.
3. **LLVM:** only if maximum code quality becomes a product requirement.

No Rust dependency is added in this phase.

## 5. Prototype status

A C backend for the Phase 16 IR was implemented as an experimental function
(`IrProgram::emit_c`) with a gcc-gated differential test. It is not wired into
the CLI and is not a supported backend:

- It supports the IR scalar subset only (Int arithmetic, comparisons, bool,
  `print`, `if`, `while`).
- It requires a C compiler (`gcc`) at test time; the test is skipped with a
  message when none is installed.
- It does not implement TURCH's full semantics (strings, structures,
  collections, closures, errors).
- It must never be described as "TURCH compiles natively" - it is a research
  prototype that turns a small IR subset into C.

## 6. Non-goals

- No replacement of the interpreter or the VM.
- No new dependency.
- No claim of production native support, WASM support, or platform coverage
  beyond what the test actually verifies.
