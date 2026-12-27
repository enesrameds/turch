# TURCH WebAssembly Research

Phase 18 of the 30-phase mission. Date: 2026-12-13.
Status: RESEARCH plus an experimental prototype (`IrProgram::emit_wasm` in
`src/ir.rs`). Not wired into the CLI.

## 1. Current output path

`AST -> checker -> interpreter` (complete) and `AST -> VM compiler -> bytecode`
(scalar subset). A minimal CFG IR exists (`src/ir.rs`) for a scalar subset.
There is no native or WASM backend in the CLI; `turch build` writes a text
bytecode listing, not an executable.

## 2. Target designs compared

| Design | Shape | Pros | Cons |
| --- | --- | --- | --- |
| Browser embedding | WASM module + JS glue, `print` via import | Runs in the existing website playground; no OS access needed | Needs JS glue and a browser test harness |
| WASI command module | `wasi_snapshot_preview1` imports (`fd_write`, `proc_exit`) | Runs in Node (`--experimental-wasi-unstable-preview1`), wasmtime, wasmer | Depends on WASI version; file I/O semantics must be mapped |
| Linear-memory runtime | TURCH values laid out in a WASM memory; allocator in WASM | Needed for strings, arrays, structs, maps | Requires an allocator and a value representation design |
| Host-import bridge | Every stdlib function is a JS import | Fast to prototype | Ties the module to one host; not portable |

## 3. Key design questions

- **Value representation.** `Int` is `i64`, `Float` is `f64`, `Bool` is `i32`.
  `String`, arrays, structures, maps, and `Result` need linear-memory layouts
  (pointer + length) and an allocator, or host imports.
- **Host imports.** `print` is the only output primitive. `io.read_file` /
  `io.write_file` would be WASI or host imports; networking does not exist in
  TURCH, so nothing to map there.
- **Error handling.** TURCH diagnostics abort with a message and exit code.
  WASM has traps; a `proc_exit` import or a host error channel is needed to
  reproduce the same behavior.
- **Memory management.** TURCH uses Rust `Rc<RefCell>` today. A WASM backend
  would need its own allocator and reference strategy (arena or GC proposal).
- **Standard library.** The scalar modules (`math`) map directly; `string`,
  `collections`, `io`, `time`, `system`, and `path` need memory/host work.
- **Runtime dependencies.** None in Rust for the emitter; validation and
  execution use an existing runtime (Node's `WebAssembly`).

## 4. Prototype (implemented, validated)

`IrProgram::emit_wasm(name)` emits a real WASM binary for the **straight-line
scalar IR subset**:

- one block ending in `Return`, no branches;
- `Int`/`Bool` constants, locals, arithmetic (`i64.add/sub/mul/div_s/rem_s`),
  unary negation, `print`, `pop`;
- imports `env.print: (i64) -> ()`, exports `run: () -> ()`;
- no strings, no memory, no comparisons (they yield `i32` in WASM).

Validation: the test writes the binary to disk and runs a Node harness that
does `new WebAssembly.Module(bytes)` (real validation) and
`new WebAssembly.Instance(...)`, calls `run()`, and compares captured output
with the tree-walking interpreter. It is skipped with a message if Node is
absent.

## 5. What the prototype does NOT prove

- No linear memory, no strings, no collections, no structures, no closures,
  no `Result`, no file I/O, no error mapping, no WASI.
- It is not a TURCH compiler: it is a small IR subset to WASM.
- No browser test and no WASI runtime test have been run.

## 6. Recommendation

1. Keep the prototype as an IR-to-WASM feasibility proof.
2. Before a real WASM target, finish the IR for the full scalar subset and
   decide the memory layout for strings and collections (Phase 16-19 work).
3. Prefer a WASI command module for CLI parity and a browser module with a JS
   `print` import for the playground; share one core module.
4. Do not claim WASM support until a real program using TURCH features runs
   under a real runtime.

## 7. Verification

- `cargo test --lib ir::` includes the Node-validated WASM test.
- Full suite: 355 passed after this phase.

## 8. Host interface (prototype, Phase 57)

The emitted module has a small, explicit contract:

| Direction | Name | Signature | Notes |
| --- | --- | --- | --- |
| Import | `env.print` | `(i64) -> ()` | The only host dependency; output goes through it |
| Export | `run` | `() -> ()` | Entry point |
| Export | `abi_version` | immutable `i64` global = 0 | Version negotiation |

- No memory is exported or imported yet.
- The JS harness that validates the module also asserts `abi_version === 0n`
  and that `run` is a function, so the contract is tested, not just documented.
- Division by zero traps (WASM semantics) instead of producing TURCH's
  `E0301`; the host sees a trap, which is a documented difference.
- Planned host interfaces (not implemented): `env.abort(code)`, a linear
  memory with `env.alloc`, and WASI for file access.
## 9. Memory model (prototype, Phase 58)

| Aspect | Prototype |
| --- | --- |
| Linear memory | One memory, minimum 1 page (64 KiB), no maximum, exported as `memory` |
| Data representation | `i64` values on the WASM stack; the data section holds the static bytes `TURCH ABI 0` at offset 0 |
| Pointers | `i32` offsets into linear memory (strings will be `(ptr, len)` pairs, UTF-8) |
| Resource boundaries | No filesystem, network, or clock access; the only host import is `env.print` |
| Allocation | None yet: only the static data segment |
| Garbage collection | None: the future design is a bump/heap allocator owned by the module or the host |
| Host interaction | `env.print (i64) -> ()`; memory is exported so the host can inspect or (later) share buffers |

Implemented and validated: the memory section, the data segment, the `memory`
export, and the `abi_version` global. The Node harness checks the page size
and the banner bytes before calling `run`.

Not implemented: TURCH string values lowered to memory, `env.alloc`,
`env.print_string`, WASI, or any heap management. Those need the IR to carry
string constants and a runtime allocator (see `TURCH_ABI_DESIGN.md` for the
native counterpart).