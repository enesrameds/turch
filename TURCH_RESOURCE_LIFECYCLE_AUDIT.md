# TURCH Resource Lifecycle Audit

Phase 06 of the integration marathon. Date: 2026-12-13.
Scope: runtime values, closure captures, reference counting, shared-reference
handles, session cleanup, temporary allocations, recursive data, cyclic
references, VM stack growth, large collections, and error paths.

## 1. What was inspected

| Area | Finding |
| --- | --- |
| Scalar values | Owned Rust values, freed at scope exit |
| Structures, arrays, tuples, maps | `Rc<RefCell<...>>`; freed when the last `Rc` drops |
| Closures | `Rc<ClosureValue>` holding a **cloned** `Environment` (scope maps cloned at capture) |
| Reference cycles | `Rc` cannot free cycles: a struct holding a closure that captured it leaks. Documented, unchanged |
| Bridge `Session` | Lives for the bridge process; state is a single top-level scope reused per request |
| `Session::bindings` | Serializes the whole top-level scope on every request: O(scope) per request, not a leak |
| Bridge `capture` buffer | Cleared and reused per request (no per-request allocation growth) |
| Bridge process | One per host program (persistent mode); exits on EOF; no session outlives the host |
| Shared-reference registries (host) | Deduplicated by object identity; never released before program exit (no `ref_release` yet) |
| Callback registries (host) | Deduplicated by function identity; live until program exit |
| JS persistent client buffers | Two `SharedArrayBuffer`s (16 MiB request, 64 MiB response) allocated once per program |
| VM operand stack | `Vec` grows with program needs; bounded by code length; pre-sized to 16 |
| VM call frames | One `HashMap` per call, now `with_capacity(params)` (improvement in this phase) |
| VM call depth | Capped (`VM_CALL_DEPTH`) |
| Polyglot generators | Build strings once per file; source maps are size-proportional |
| Error paths | A failed request leaves the session intact; the bridge keeps running (tested) |

## 2. Repeated-execution evidence

- 20 repeated `polyglot run` executions of the same file produced identical
  output (`distinct_outputs=1`).
- No leftover `turch` or `node` processes after the runs (`leftover_processes=0`).
- 30 sequential bridge requests (`let counter = 0` followed by 30 increments)
  ended with exactly one binding, `counter = 30` - the binding set does not
  accumulate per request (regression test
  `repeated_bridge_requests_do_not_accumulate_state`).
- Large values (100,000-element array and a 1 MB string) transferred in one
  request without abnormal memory behavior.

## 3. Improvements made

1. VM call frames are allocated with the exact parameter capacity
   (`HashMap::with_capacity`) instead of growing repeatedly.

No other change was justified by evidence: the allocator and value model are
already deterministic for acyclic data, and the remaining retention
(registries, shared buffers) is bounded by design and released at process
exit.

## 4. Known retention (documented, not leaks in the running program)

| Item | Lifetime | Reason |
| --- | --- | --- |
| Reference-callback registries | Host program | No explicit release; needed for later segments |
| Shared buffers (JS) | Host program | Fixed allocation for the worker protocol |
| TURCH bindings in the bridge | Bridge process | The session is the program's state |
| Cyclic TURCH values | Forever (leak) | No cycle collector |

## 5. Not audited / not measurable here

- Per-allocation counts (no allocator instrumentation in the repository).
- Peak memory of child processes (sampling covers only the CLI process:
  ~11 MiB; Node ~32 MiB).
- Cross-platform allocator behavior (Windows only).
- Thread-level races (the bridge is single-threaded).

## 6. Verification

Full suite after the change: 405 passed, 0 failed, 0 ignored.
