# TURCH ABI Design

Phase 54 of the 100-phase mission. Date: 2026-12-14.
Status: ABI **v0 is emitted and tested** by the C prototype; ABI **v1 is a
design** and is not implemented.

## 1. Scope

The ABI covers the boundary between generated native code (currently C from the
IR) and the TURCH runtime. The interpreter and VM are internal Rust and have no
external ABI.

## 2. ABI v0 (implemented)

Emitted header of every generated C file:

```c
/* TURCH ABI 0: int64 stack machine (stack/sp), turch_* runtime helpers,
   exit(1) on trapped errors. See TURCH_ABI_DESIGN.md. */
```

| Aspect | v0 |
| --- | --- |
| Value representation | `int64_t` only; `Bool` is 0/1 (so printing a Bool writes `1`/`0`, not `true`/`false`) |
| Operand stack | `static int64_t stack[1024]; static int sp = 0;` |
| Variables | C locals `int64_t vN` inside `main` |
| Functions | Only `main` is emitted; `Call` is rejected |
| Runtime helpers | `turch_add`, `turch_sub`, `turch_mul`, `turch_divide`, `turch_remainder` (checked; names are `turch_`-prefixed to avoid C builtin collisions) |
| Errors | Trapped errors write a message to stderr and `exit(1)` |
| String/struct/collection | none |

v0 is enough to prove the pipeline (`turch native`) for the scalar subset, and
its limits are tested (`tests/c_backend.rs`).

## 3. ABI v1 (design, not implemented)

### 3.1 Values

```text
Value = { tag: u8, payload: u64 }
tags: 0 Void, 1 Int(i64), 2 Float(f64), 3 Bool, 4 String{ptr,len},
      5 Struct{ptr}, 6 Array{ptr}, 7 Map{ptr}, 8 Enum{ptr,name,variant},
      9 Result{ok,ptr}, 10 Option{some,ptr}, 11 Function{ptr}
```

Alternatives considered: NaN-boxing (fast, but loses full f64 range and is
fragile across platforms), a pure tagged union struct (simple, 16 bytes),
pointer tagging for heap values (adds complexity). Recommendation: the 16-byte
tagged union first; optimize later only with measurements.

### 3.2 Calling convention

```text
fn turch_<mangled>(args*) -> Value
```

- Arguments are pushed left to right onto the operand stack; the callee
  consumes them in reverse.
- The return value is left on the stack.
- The callee owns its frame; locals are slots in a frame array, not a hash map.
- Name mangling: `turch_<module>_<function>` (module `main` when absent).

### 3.3 Error protocol

Errors are values, not C exceptions:

```text
Status = { code: u32, message: String }
```

- A function that can fail returns `Result` (tag 9) or sets a thread-local
  status slot; the generated code checks it after each call.
- Numeric codes mirror the language diagnostic families (`E0301`, `E0302`,
  `E0400`...).
- Traps (overflow, division by zero) become `Result` errors instead of
  `exit(1)` so host code can recover; `exit(1)` remains for unrecoverable
  runtime failures.

### 3.4 Runtime interactions

| Interaction | v1 |
| --- | --- |
| `print` | `turch_runtime_print(Value)` |
| Allocation | `turch_runtime_alloc(size)` / reference counting |
| Host callbacks | function pointer table passed at startup |
| Host references | opaque `u64` handle plus the existing bridge protocol |
| Panic/unrecoverable | `turch_runtime_abort(code, message)` |

### 3.5 Versioning and stability

- A `turch_runtime_version()` constant and a `TURCH_ABI_VERSION` macro.
- The ABI is internal and experimental until a runtime library is published;
  no binary compatibility is promised across versions yet.

## 4. Implementation status

| Item | Status |
| --- | --- |
| v0 emitted C | IMPLEMENTED (`turch native`) |
| v0 documented header | IMPLEMENTED (tested by `c_abi_header_is_emitted`) |
| Value tags / 16-byte values | DESIGN |
| Calling convention for multiple functions | DESIGN |
| Result-based error protocol | DESIGN |
| Runtime library | PARTIAL: runtime is a separate translation unit (`turch_runtime.c`/`.h`) linked by `turch native` |
| Version constant | DESIGN |

No part of v1 is claimed as implemented.
