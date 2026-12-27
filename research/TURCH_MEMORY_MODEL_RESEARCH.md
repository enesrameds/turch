# TURCH Memory Model Research

Phase 13 of the 30-phase mission. Date: 2026-12-13.
Status: RESEARCH. No memory-management code was changed in this phase.

## 1. Current model (implemented, verified from `src/interpreter.rs`)

| Kind | Representation | Lifetime |
| --- | --- | --- |
| Scalars (`Int`, `Float`, `Bool`, `String`, `Void`) | Owned Rust values | Rust scope |
| Structures, arrays, tuples, maps | `Rc<RefCell<...>>` | Reference counted |
| Closures | `Rc<ClosureValue>` holding a cloned `Environment` | Reference counted |
| Environments | `Vec<HashMap<String, Value>>`, cloned on capture | Stack-like per scope |

Consequences:

- **No garbage collector.** Values are freed when the last `Rc` drops.
- **Reference cycles leak.** A structure containing a closure that captured
  that structure (or two structures pointing at each other) is never freed.
  This is documented in `COMPILER_LIMITATIONS.md` and the polyglot reports.
- **Closures capture by clone.** Scalars are copied; composites share the same
  `Rc`, so mutations are visible. Capturing a large environment clones the maps
  (cheap for scalars, reference-count bumps for composites).
- **No `unsafe` code.** Memory safety rests on Rust's ownership and `Rc`.
- **Deterministic destruction for acyclic data.**

Measured context: the interpreter benchmark `loop_1m` runs in about 246 ms; no
allocation profile tooling is available in the repository, so this document
does not claim allocation counts.

## 2. Approaches compared

Scoring: 5 = best.

| Criterion | (A) Rc + cycle collector | (B) Tracing GC | (C) Arena / region | (D) Copy-on-write values |
| --- | --- | --- | --- | --- |
| Implementation complexity | 3 (Bacon-Rajan collector is intricate) | 2 (roots, stack maps, integration with Rust) | 4 (simple bump allocation) | 4 |
| Performance | 4 (pause only for cycles) | 2-3 (stop-the-world or incremental) | 5 (fast allocation, bulk free) | 3 (copies on mutation) |
| Predictability | 4 | 2 | 5 | 4 |
| Cyclic data | 5 | 5 | 2 (only if the region outlives the cycle) | 2 |
| Native compilation fit | 3 | 4 (needs stack maps) | 3 (region lifetimes) | 5 |
| WASM fit | 3 | 3 (linear memory GC possible) | 4 | 5 |
| Debugging complexity | 3 | 1 | 4 | 4 |
| Keeps current semantics | 5 | 5 | 2 (lifetimes change) | 3 (identity changes) |

## 3. Analysis

### A. Keep `Rc` and add a cycle collector
A trial-deletion collector (Bacon & Rajan) can run on top of the existing
reference counts without changing the value representation. It only runs when
a suspected cycle exists, so the common acyclic case keeps today's speed and
determinism. It is the smallest change that fixes the documented leak, but it
is a real implementation project (buffers, color marks, root scanning) and
must be carefully tested.

### B. Tracing GC
The most general answer, but it requires the interpreter to expose roots
(environment stack, temporaries) and would replace `Rc<RefCell>` throughout. It
also complicates embedding, WASM, and native backends. Too large for the
current architecture; it is the long-term option if TURCH grows a runtime of
its own.

### C. Arena / region allocation
Fast and predictable, and it fits a compiler pipeline (AST nodes), but it
changes value lifetimes for user programs: data would be freed when a region
ends, not when unreachable. It does not fit the current "values are first-class
and can escape scopes" semantics without region inference.

### D. Copy-on-write values
Would remove shared mutation (which the language currently documents as
shared) and change identity semantics. Rejected as a default; it is what the
polyglot bridge does at its boundary.

## 4. Recommendation

1. **Short term:** keep the current model. It is safe, deterministic for the
   common case, and dependency-free. The cycle leak is documented, not hidden.
2. **Medium term:** implement a trial-deletion cycle collector behind a
   feature flag if cyclic data becomes a practical problem. This preserves
   identity, mutation, and the existing semantics.
3. **Long term:** a tracing GC only if TURCH builds its own runtime for native
   or WASM execution; the design must then cover stack maps and embedding.

## 5. Why no code was changed in this phase

The only safe, testable improvements would be a cycle collector (a multi-week
project, not a drive-by patch) or weaker references in closures (which would
change capture semantics). Neither is safe to land without a design review and
extensive tests. The phase rule is explicit: do not blindly replace the memory
model.

## 6. Verification performed

- Read the `Value`, `Environment`, and `Session` implementations.
- Confirmed no `unsafe` blocks in `src/`.
- Confirmed composite values use `Rc<RefCell<...>>` and closures clone the
  environment.
- Re-ran the full suite: 347 passed, 0 failed (documentation-only change).

## 7. Measured requirements (Phase 35 of the 100-phase mission, 2026-12-13)

The choice must follow measured needs, not fashion. Evidence gathered on this
machine (Windows 11, release build):

| Measurement | Value | Meaning |
| --- | ---: | --- |
| `loop_1m` (interpreter) | 257.7 ms | Arithmetic/loop-heavy baseline |
| `structs_100k` (Rc allocation + field access) | 127.4 ms | Composite allocation is not the dominant cost |
| `fib_25` after the function-table fix | 142.1 ms | Call overhead mattered far more than memory |
| `calls_100k` after the function-table fix | 95.1 ms | Same |
| Release binary | ~1.16 MB | Zero-dependency posture |
| Cyclic leak | Reproducible | `Rc` cycles are never freed (documented) |

Conclusions:

1. The measured bottlenecks so far were **dispatch and cloning**, not the
   allocator: replacing a per-call `FunctionDecl` clone with an `Rc` clone cut
   `fib_25` by ~72%. A garbage collector would not have helped there.
2. The only demonstrated memory defect is the **cyclic leak**, which a
   trial-deletion collector addresses without changing the value model.
3. No measurement justifies a full tracing GC today: it would add runtime
   complexity and a new subsystem without addressing a measured cost.

Decision (unchanged): keep `Rc<RefCell<...>>`; a cycle collector is the next
memory project if cyclic data becomes common; a tracing GC requires a
dedicated runtime for native/WASM targets.