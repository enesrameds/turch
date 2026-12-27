# TURCH Polyglot Language Expansion

Phase 21 of the 30-phase mission. Date: 2026-12-13.
Status: RESEARCH. No new adapter was implemented in this phase.

## 1. Current adapters

| Host | Adapter | Evidence |
| --- | --- | --- |
| JavaScript | IMPLEMENTED | Node v22.23.5 integration tests |
| TypeScript | IMPLEMENTED | `tsc` 5.8.3 + Node |
| Python | IMPLEMENTED | Python 3.12.10 |
| Rust, C, C++ | RESEARCH | `research/polyglot-rust-and-c.md` |

## 2. Runtimes actually available on this machine

| Runtime | Installed | Notes |
| --- | --- | --- |
| `go` | yes | Go toolchain |
| `java` | runtime only | no `javac` |
| `dotnet` | yes | no `csc` on PATH |
| `rustc` | yes | |
| `gcc` | yes | |

A runtime being installed is not enough: an adapter needs a generator, a
project layout, and real end-to-end tests.

## 3. Candidate evaluation

| Criterion | Go | Java | C# | Rust | C/C++ |
| --- | --- | --- | --- | --- | --- |
| Runtime present | yes | runtime only (no compiler) | SDK present, no `csc` | yes | yes |
| Process integration | Easy: `os/exec` synchronous pipes | Needs a compiler | Needs project setup | Easy (`Command`) | Easy (`popen`/`fork`) |
| Value conversion | `encoding/json` in the stdlib | manual | manual | manual | manual |
| Callbacks | Functions are first-class; map of ids is simple | Interfaces/objects | Delegates | Trait objects | Function pointers |
| Memory ownership | GC; copies are safe | GC | GC | Ownership: hardest model | Manual: hardest model |
| Error mapping | Exceptions via `panic`/`error` | Exceptions | Exceptions | `Result` | errno |
| Build dependencies | Go toolchain at test time | JDK at test time | .NET SDK | cargo | C compiler |
| Platform support | Good | Good | Good | Good | Good |

## 4. Analysis

- **Go is the best next candidate.** Its runtime is present, synchronous pipe
  I/O is trivial (`exec.Command` + `StdinPipe`/`StdoutPipe` + `bufio`), JSON is
  in the standard library, and functions are values, so the callback and
  reference registries would mirror the JavaScript design closely. A Go
  adapter would still be a substantial project: a Go preset in the marker
  table, a Go code generator (host code preserved, TURCH segments calling the
  bridge), shared-scope emission (TURCH bindings as package-level variables),
  and real `go run` tests.
- **Java and C#** are blocked on missing compilers on PATH; neither has an
  adapter design.
- **Rust** has an ownership model that makes shared scope genuinely hard; it
  stays research (`research/polyglot-rust-and-c.md`).
- **C/C++** has manual memory management and no safe value ownership; it stays
  research.

## 5. Recommendation

Add a **Go adapter** next, after the current phases finish, following the
JavaScript architecture (persistent bridge, JSON copies, function callbacks,
opt-in references). This phase adds no prototype: the existing
JavaScript/TypeScript/Python integrations are already the supported set, and a
half-finished Go adapter would be worse than none.

## 6. Verification

No code changed. Full suite re-run: 361 passed, 0 failed.

## 7. Re-evaluation (Phase 69 of the 100-phase mission, 2026-12-15)

The runtimes available on the machine are unchanged (go, java runtime only,
dotnet, rustc, gcc).

**Decision: no new adapter in this phase.** Go remains the best next host, but
the Phase 61 architecture audit (P1) found that the JavaScript and Python
clients already duplicate the send loop, registries, and error mapping. Adding
a third adapter before extracting that shared client logic would triple the
duplication and the maintenance risk. The recommended order is therefore:

1. Extract the shared client protocol logic (when the next adapter is built).
2. Implement the Go adapter following the JavaScript architecture
   (persistent bridge, JSON copies, callbacks, opt-in references).
3. Only then evaluate Java/C# (both currently blocked by missing compilers on
   PATH) or Rust/C (ownership and manual memory are separate design projects).

None of this changes the supported set: JavaScript, TypeScript, and Python.