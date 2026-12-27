# Polyglot Host Research: Rust and C/C++

Status: RESEARCH. No Rust or C/C++ adapter is implemented. This document
records what a technically valid integration would require. It makes no
completeness claims.

Context: the JavaScript and Python adapters run TURCH segments through
`turch bridge` (one process per segment, JSON values, copied not shared). Any
Rust or C/C++ adapter must decide how values and ownership cross that boundary
without breaking the host's safety guarantees.

## 1. Rust

### 1.1 What TURCH blocks in Rust could look like

```rust
// @turch
let scale = 2
let doubled = scale * 21
// @endturch
println!("{}", doubled);
```

The host code around the block is ordinary Rust. TURCH declarations would need
Rust bindings of concrete types, which Rust requires to be known at compile
time.

### 1.2 Candidate mechanisms

| Mechanism | How | Problems |
| --- | --- | --- |
| Build-script source transformation | `build.rs` scans `.rs` files, generates a `polyglot.rs`, includes it | Changes the crate layout; generated code needs `include!`; compile errors point at generated code |
| Procedural macro | `turch! { ... }` expands a block into Rust plus bridge calls | TURCH syntax inside a macro is fine, but declarations must map to Rust items with explicit types |
| Preprocessing before `rustc` | External `turch polyglot build file.rs` produces a Rust file | Toolchain integration outside Cargo; incremental builds; IDE support |
| Runtime-only bridge | Rust code calls the TURCH bridge library at runtime | No shared lexical scope; values cross as dynamic data |

The build-script approach is the only one that preserves the "block inside the file" shape, and it has the fewest ownership questions because the generated code is plain Rust compiled by `rustc`.

### 1.3 Ownership and types

- TURCH values crossing into Rust would be owned Rust values (`i64`, `f64`,
  `bool`, `String`, `Vec<Value>`, `HashMap<String, Value>`).
- Mutability: a TURCH mutation cannot be visible through a Rust reference
  unless the bridge passes `&mut` values, which the JSON boundary cannot do.
  Copies are the only sound default.
- Lifetimes: TURCH closures and Rust references cannot be unified. Function
  values should cross as opaque handles with a documented lifetime bound to the
  bridge session, or not at all.
- A TURCH `let x = ...` would have to become a Rust `let x: T = ...` with an
  inferred or annotated type; TURCH's dynamic host values would be
  `turch_bridge::Value`, not native Rust types.

### 1.4 Recommended first step

A prototype that supports only scalar TURCH values and generates Rust `let`
bindings via a build script, with all TURCH execution at runtime through
`turch bridge`. No attempt to expose arbitrary Rust variables to TURCH until a
typed handle design exists and is tested. Estimated effort: substantial; not
attempted in 0.2.

## 2. C / C++

### 2.1 Candidate mechanisms

- Preprocessing before the compiler: `turch polyglot build file.c` emits
  `file.polyglot.c` with TURCH blocks replaced by bridge calls.
- Generated helper header (`polyglot_bridge.h`) declaring the bridge functions.
- A tiny runtime that spawns `turch bridge` or links a TURCH runtime library.

### 2.2 Type conversion

| TURCH | C | C++ |
| --- | --- | --- |
| `Int` | `int64_t` | `std::int64_t` |
| `Float` | `double` | `double` |
| `Bool` | `bool` (stdbool.h) | `bool` |
| `String` | `const char*` + length | `std::string` |
| `[T]` | struct with pointer + length | `std::vector<T>` |
| struct | generated C struct | generated struct / class |
| `Result` | tagged union | `std::variant` / expected-like |

### 2.3 Hard limits

- **Pointers cannot cross into TURCH.** TURCH has no pointer type. A C pointer could only be an opaque integer handle, which invites misuse (`(void*)42`). This project does not implement unsafe pointer interoperability without an explicit design and tests.
- **Manual memory management.** Who frees a value returned from TURCH? A first design would copy everything into caller-owned buffers.
- **Macros and preprocessor.** `#define`, `#include`, and conditional compilation must be preserved for host lines; a TURCH block inside a macro body is out of scope.
- **Headers.** A TURCH block in a header would be included in every translation unit; bridge state is per process, so this needs an explicit design.
- **C++ exceptions** cannot be converted into TURCH errors without a documented boundary; TURCH has no exceptions.

### 2.4 Recommended first step

A standalone C prototype: one TURCH block in a `.c` file, scalar values only, generated bridge calls, executed with the real C compiler. C++ is deferred until the C bridge is stable.

## 3. Common risks

- Claiming "integration" when only scanning works.
- Letting host pointers or references cross as integers.
- Silent truncation of `Int` to host narrower types.
- Bridge process cost per segment (measured at roughly 25 ms per call in the
  JavaScript adapter).
- Generated code diverging from the original in stack traces; Rust and C have
  no source-map facility comparable to Node's.

## 4. Summary

| Host | Adapter | Evidence needed before claiming support |
| --- | --- | --- |
| Rust | RESEARCH | Build-script prototype, `cargo test` end-to-end, ownership rules |
| C | RESEARCH | Preprocessed prototype, `cc` end-to-end, memory rules |
| C++ | RESEARCH | Deferred until C works; exception and RAII rules |

No Rust or C/C++ integration is claimed in this release.
