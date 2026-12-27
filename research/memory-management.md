# Memory management research notes

Status: **RESEARCH**. TURCH does not have a language-level garbage collector.

## Current model

The interpreter owns values in Rust data structures:

- Scalars are copied into `Value`.
- Strings are owned `String` values; reading a variable clones the string.
- Structures, arrays, tuples, and maps are `Rc<RefCell<_>>`, so assignment to a
  field or element is visible through aliases.
- Closures capture a cloned environment containing cloned values.
- Environments are dropped by Rust when a call or block exits.

This is memory-safe and predictable. It is **not** automatic memory management
for TURCH programs: there is no tracing, no compaction, and no allocation policy
exposed to the language.

## Options considered

| Strategy | Overhead | Pause time | Complexity | Safety | Fit |
| --- | --- | --- | --- | --- | --- |
| Rust ownership (current) | Cloning of strings and values | None | Low | Compile-time, no unsafe | Interpreter only |
| Reference counting | Increment/decrement per alias | Incremental | Medium | Cycle leak risk | Natural for shared composites |
| Tracing mark-sweep | Mark traversal per collection | Stop-the-world | High | Safe if roots are precise | General default |
| Generational tracing | Minor collections frequent | Short pauses | Very high | Safe if write barriers correct | Long-running programs |
| Region/arena | Cheap allocation, bulk free | Bulk pause | Medium | Lifetime must be proven | Short-lived call frames |
| Custom allocators | Low steady-state cost | Depends | Very high | Requires unsafe audit | Native backend only |

## Decision

Do not implement a GC before a native or bytecode object model is stable.
Rust ownership is adequate for the tree-walking interpreter and the beta VM.
For a future VM, a precise mark-sweep collector over a typed object header is
the simplest credible first step; generational collection can be layered later
if benchmarks show allocation pressure.

## Open questions

- How should closures and cycles be represented under reference counting?
- What is the root set for a bytecode VM with stack frames and globals?
- Can regions map onto TURCH scopes without exposing lifetime syntax?
- What allocation failure behavior should programs observe?
