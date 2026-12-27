# TURCH Memory Model Specification

Phase 31 of the 100-phase mission. Date: 2026-12-13.
Status: SPECIFICATION of the implemented model. Nothing is proposed as
implemented unless it is listed under "Implemented".

## 1. Scope

TURCH has no ownership or borrowing syntax. Programs never write `&`, `*`,
lifetimes, or `move`. This document therefore specifies the *observable*
semantics: when values are copied, when they are shared, when mutations are
visible, and when memory is released.

## 2. Implemented model

### 2.1 Value kinds

| Kind | Representation | Copy behavior |
| --- | --- | --- |
| `Int`, `Float`, `Bool` | Machine scalar | Copied |
| `String` | Owned text | Cloned on assignment/capture |
| `Void` | Unit | - |
| Structures, arrays, tuples, maps | `Rc<RefCell<...>>` | The reference is copied; the data is shared |
| Closures | `Rc<ClosureValue>` holding a cloned environment | Shared closure object; captured scalars are copies, captured composites share their `Rc` |
| `Result`, `Option`, enums | Boxed values | Owned; payloads follow their own kind |

### 2.2 Binding and mutability

- Every `let` binding is mutable: `x = newValue` is allowed, but the binding's
  type is fixed (`E0206`).
- Block scopes shadow; no lifetime annotations exist.
- Structure fields and collection elements are mutable through the shared
  reference: `p.x = 1`, `items[0] = 2`.

### 2.3 Sharing rules

1. Assigning or passing a structure/array/tuple/map copies the `Rc`, so all
   holders observe mutations (verified: a struct mutated inside a closure is
   changed outside).
2. Scalars are copied: later reassignment of the outer variable is not seen by
   a closure created earlier (documented and tested).
3. Function parameters receive copies of the references; a parameter mutation
   of a structure field is visible to the caller.
4. Host bridge values are JSON copies: no shared identity unless the host
   explicitly registers a value with `turchRef`/`turch_ref`.

### 2.4 Release

- Acyclic values are freed deterministically when their last `Rc` drops
  (scope exit, end of binding, end of program).
- The bridge `Session` keeps top-level bindings for the lifetime of the bridge
  process.
- Host callback/reference registries live until the host program exits.

## 3. Guarantees and non-guarantees

Guaranteed:

- Memory safety: no use-after-free, no double free, no data races in the
  single-threaded runtime (Rust ownership + `Rc`; no `unsafe` code exists).
- Deterministic release of acyclic data.
- Mutations through shared composite values are visible to every holder.

Not guaranteed:

- Collection of reference cycles. A cycle leaks for the lifetime of the
  process (documented in `COMPILER_LIMITATIONS.md`).
- Bounded memory use: a program can allocate until the OS stops it.
- Object identity across the bridge unless a shared reference is used.
- Thread safety: the runtime and the bridge are single-threaded.
- Any ownership transfer or borrow syntax: not part of the language.

## 4. Approaches compared (decision record)

The detailed comparison is in `TURCH_MEMORY_MODEL_RESEARCH.md`. Summary:

| Approach | Decision |
| --- | --- |
| `Rc` + trial-deletion cycle collector | RECOMMENDED for the medium term (preserves semantics, only runs on cycles) |
| Tracing GC | Deferred: needs roots and stack maps; only with a dedicated runtime |
| Arena/region allocation | Rejected for user values: changes lifetimes; suitable only for compiler internals |
| Copy-on-write values | Rejected as default: removes documented shared mutation |

**Decision for now:** keep the implemented `Rc<RefCell<...>>` model. No code
was changed in this phase because the only safe improvement - a cycle
collector - is a multi-week project, and the phase rule forbids blindly
replacing the memory model.

## 5. Resource lifetime rules

| Resource | Lifetime |
| --- | --- |
| File handles opened by `io` | Within the single call; no handle escapes |
| Bridge child process | Host program (persistent mode) or one request (one-shot) |
| Shared buffers (JS client) | Host program |
| Callback/reference registries | Host program |
| Temporary generated modules | Written next to the source; removed by `turch clean` |

## 6. Verification

- No `unsafe` in `src/`.
- The full suite passes (566 tests) - the document changes no behavior.
- Sharing and copy semantics are pinned by `tests/closures.rs`,
  `tests/types.rs`, and the polyglot reference tests.

## 7. Cycle handling (Phase 37)

### Today

Reference cycles are **never collected**. A cycle exists when a value can reach
itself:

```turch
struct Node {
    next: Option[Node],
}

let a = Node { next: None }
a.next = Some(a)   // a -> a
```

The `Rc` counts of the nodes in the cycle never reach zero, so the memory is
retained until the process exits. Consequences:

- A long-running program that repeatedly builds cyclic data grows without
  bound.
- Exporting a cyclic value to the host is **detected**, not collected: the
  bridge's depth limit reports `value is nested too deeply (a reference
  cycle?)` (regression test
  `cyclic_turch_values_are_reported_not_overflowed`).
- Equality and rendering of a cyclic value would recurse - `values_equal` and
  `render` have no cycle guard. This is a known risk; the export path is
  guarded, the others are not rewritten in this phase.

### Prototype

`tests/cycle_collector.rs` implements trial deletion on a graph model and
proves the difference:

| Graph | Plain `Rc` | Trial deletion |
| --- | --- | --- |
| Unreachable 2-node cycle | leaked | collected |
| Cycle reachable from a root | kept | kept |
| Self-cycle | leaked | collected |
| Acyclic unreachable chain | cascades from the zero-count node | all collected |

### Integration requirements (not done)

1. **Candidate registration.** Each composite value insertion into another
   composite would mark the target as a candidate (the "purple buffer" in
   Bacon-Rajan).
2. **Root scanning.** Roots are the interpreter environments, the operand
   stack, function values, and the bridge session bindings.
3. **Trial deletion over real values.** Requires walking `Struct`/`Array`/
   `Tuple`/`Map`/`Closure` children and temporarily mutating counts.
4. **Breaking cycles.** After identifying garbage, the collector must clear
   the fields (inside `RefCell`) to drop the references.
5. **Borrow safety.** Collection must never run while a `RefCell` borrow is
   active, or it would panic; it should run at safe points (after a statement
   or when a container is dropped).
6. **Tests for leaks.** Requires an allocation counter or observable drop
   counters - not present today.

Estimated effort: a substantial project. The research decision stands: keep
`Rc`, add the collector behind a flag when cyclic data becomes a practical
problem.