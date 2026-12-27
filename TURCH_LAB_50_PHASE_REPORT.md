# TURCH 50-Phase Independent Lab - Final Report

- **Mission:** independent verification, quality research, and performance assessment
- **Date:** 2026-12-16
- **Version:** `0.1.0-beta`
- **Environment:** Windows 11, Intel i5-13400F, ~32 GiB, rustc/cargo 1.100.0,
  Node v22.23.5, Python 3.12.10, gcc 16.2.0
- **Ownership:** only `lab/**` and `TURCH_LAB_50_PHASE_*` files were written.
  Production code, production tests, docs, examples, manifests, and the other
  agents' progress files were read-only.
- **Evidence:** `TURCH_LAB_50_PHASE_FINDINGS.md` has the detailed findings;
  this report organizes the 50 phases and their results.

## 1. Executive summary

The current TURCH tree is broad and healthy: **681 production tests pass**,
the lab adds **45 passing tests with 4 ignored regressions**, `cargo fmt
--check` and `cargo check` pass, and both IR-001 and IR-002 are resolved.

The most important unresolved issue is a **HIGH-severity VM semantic
divergence**: assigning to the `for` loop variable changes the VM's iteration
count, while the interpreter follows the documented per-iteration fresh
binding. The VM accepts the program and silently prints different output.

Other confirmed open issues are a debug-build stack overflow before the
documented recursion guard, two package-manager path/encoding defects, a
`math.lcm` overflow hole, stale limitation documentation, and the fact that
resolved packages are invisible to `import`. There are no CRITICAL findings.

## 2. Phase completion table

All 50 phases were attempted. "DONE" means the phase's assessment or bounded
probe was completed; blocked live verification is listed in §9.

| # | Phase | Status | Evidence |
| --- | --- | --- | --- |
| 01 | Audit Lab structure | DONE | Separate `lab` crate: `src/lib.rs`, benchmark bin, 9 test files |
| 02 | Test organization | DONE | 681 production tests across 46 binaries; ~100 unit + ~532 integration functions |
| 03 | Ownership boundaries | DONE | Core = src/production tests, Ecosystem = docs/stdlib/CLI, Lab = lab/**; no violations |
| 04 | Regression conventions | DONE | Data-driven cases asserting output or stable diagnostic codes; ignored tests while a defect is open |
| 05 | Determinism | DONE | Fixed-seed bounded fuzz; no time/network/random dependence in lab |
| 06 | Isolation | DONE | Temp dirs use process id + atomic counter; no shared mutable state |
| 07 | Redundant coverage | DONE | Overlap is intentional (spec conformance vs feature suites, lab vs production parity); no harmful duplication found |
| 08 | Missing coverage | DONE | CI, cross-platform, LSP edges, package edges, VM loop mutation, MSRV, leak measurement |
| 09 | Error-message assertions | DONE | Code-first assertions; IR-001 was the one wrong message assertion and is fixed |
| 10 | Architecture assessment | DONE | Strong layering; main weaknesses are environment-dependent skips and no CI |
| 11 | Lexer boundaries | DONE | 12 integration + 8 unit tests; 2,500-input lab fuzz; BOM/CRLF/Unicode/overflow probes; no panic |
| 12 | Parser boundaries | DONE | Depth limit 32, recovery capped at 20, malformed corpus; no panic |
| 13 | Type-checking edges | DONE | 113 generics/traits/aliases + 31 type tests; no soundness defect found |
| 14 | Interpreter evaluation | DONE | 30 language + 68-case conformance + integration combinations |
| 15 | Runtime error propagation | DONE | Codes and spans verified; VM error-code split documented; debug stack overflow found |
| 16 | Collection boundaries | DONE | Bounds/missing key/shared mutation; Int map ordering wart found |
| 17 | JSON stdlib | DONE | Depth limit 64; typed parsers; canonical text; IR-002 fixed and regression-tested |
| 18 | Module/import behavior | DONE | Transitive imports, cycle/missing/duplicate alias, cross-module generics; package disconnect found |
| 19 | VM/interpreter consistency | DONE | 300 generated scalar programs identical; ordinary control flow identical; loop-variable divergence found |
| 20 | Reproducible discrepancies | DONE | LAB50-001, LAB50-005, LAB50-010 |
| 21 | Core integration requests | DONE | IR-001 FIXED; CORE-008..015 reviewed |
| 22 | Ecosystem integration requests | DONE | IR-002 FIXED; remaining stdlib/path/package items reviewed |
| 23 | Stdlib interface consistency | DONE | Dual signature/dispatch source of truth; `lcm` bug; `io.write_file` shape inconsistency |
| 24 | Program arguments | DONE | `turch run file a b` exposes `[a, b]` through `system.args`; `check` rejects args; docs stale |
| 25 | Import search path | DONE | Sibling files only; `import ../evil` rejected; resolved packages not visible |
| 26 | Test ownership | DONE | Shared polyglot test file is the main ambiguity; cross-agent requests are used |
| 27 | Polyglot boundaries | DONE | 108 polyglot tests pass; no sandbox by design; no shell interpolation found |
| 28 | Native backend | DONE | `turch native` scalar program built and ran, output 14 matching the interpreter; IR subset rejects `for` |
| 29 | WASM backend | DONE | Lab Node test validates generated module, ABI global 0, and execution; straight-line subset only |
| 30 | Integration risk | DONE | Overall MEDIUM with one HIGH semantic risk (VM); package/import disconnect and docs drift |
| 31 | Benchmark infrastructure | DONE | `benchmarks/run_bench.py` plus `lab-bench`; both bounded |
| 32 | Missing benchmarks | DONE | Memory RSS, startup, bridge, LSP/REPL, native, cycle leaks, VM composites |
| 33 | Safe benchmark run | DONE | `lab-bench` release, two runs; native probe; no unbounded jobs |
| 34 | Interpreter performance | DONE | See §6 |
| 35 | VM performance | DONE | See §6 |
| 36 | Interpreter vs VM | DONE | VM is comparable to slower; `fib_25` consistently slower |
| 37 | Memory-growth risks | DONE | Rc cycles, polyglot registry, LSP length, flat VM locals; no resource-intensive leak run |
| 38 | Panic/failure boundaries | DONE | Frontend/CLI fuzz found no panic; debug stack overflow is a process abort |
| 39 | Build/test reproducibility | DONE | 681 tests green; fmt/check green; no CI, no pinned toolchain, MSRV unverified |
| 40 | Performance/reliability assessment | DONE | Reliable for small programs; VM needs semantic work before optimization |
| 41 | Existing regression reports | DONE | AUDIT_REPORT, SECURITY_REVIEW, 100-phase final report, overnight audit, polyglot reports reviewed |
| 42 | IR-001 status | DONE | RESOLVED (assertion now `isinstance(error, RuntimeError)`) |
| 43 | IR-002 status | DONE | RESOLVED (`usize::try_from`, regression test) |
| 44 | High-impact defects | DONE | VM loop counter, debug stack, package lock/BOM, `lcm` |
| 45 | Low-risk improvements | DONE | Help text, map order, LSP cap, `test_*` diagnostics, CRLF preservation |
| 46 | Cross-platform coverage | DONE (assessment) | No CI; Windows only; live Unix verification BLOCKED |
| 47 | Stdlib edge coverage | DONE | Lab stdlib suite plus regression suite; gaps listed in §8 |
| 48 | Prioritized defect register | DONE | §7 |
| 49 | Final verification | DONE | 681 production pass; 45 lab pass / 4 ignored; fmt + check pass |
| 50 | Final Lab report | DONE | This document |

## 3. Track A - Test architecture

### Structure

The production project is a single dependency-free Rust crate. Tests are split
between unit modules in `src/` (about 100 `#[test]` functions across 19 files)
and 44 integration files in `tests/` (about 532 functions). The independent
lab is a separate crate under `lab/`, with a path dependency on `turch`, its
own harness library, a benchmark binary, and nine test files.

### Ownership boundaries

| Owner | Files | This mission's access |
| --- | --- | --- |
| Core | `src/**`, production tests for compiler/VM/interpreter | read-only |
| Ecosystem | stdlib/CLI/tooling/docs/examples, `website/**` | read-only |
| Lab | `lab/**`, `TURCH_LAB_50_PHASE_*` | write |

No ownership violation was observed. The ambiguous case is
`tests/polyglot.rs`, which tests core-owned adapters but lives in the shared
test directory; it is handled by requests rather than unilateral edits.

### Regression conventions

- Cases are data-driven and assert exact output or a stable diagnostic code.
- Negative tests assert the code, not fragile full message text (IR-001 was the
  exception and was corrected).
- Backend capability claims are bound to accept/reject behavior.
- Lab regressions for open defects are `#[ignore]`d with a reason, so the suite
  stays green while the reproduction remains executable.

### Determinism and isolation

- Fuzz suites use fixed-seed LCGs and bounded iteration counts.
- Temp workspaces use process id plus an atomic counter and clean up.
- No test depends on network access.
- The main nondeterminism is what executes: missing Node/Python/tsc/gcc makes
  tests return early with a passing result (LAB50-009).

### Redundancy and gaps

Redundancy is low: `conformance` maps the specification while feature suites
pin details; generic suites target different mechanisms. The lab deliberately
duplicates some parity checks to remain independent.

Gaps: no CI matrix, no coverage instrumentation, no MSRV job, thin LSP/REPL
coverage (partly addressed by the lab), package edge cases (addressed by
ignored lab regressions), and no memory-leak measurement.

## 4. Track B - Behavioral verification

- **Lexer:** all existing lexer/frontend tests pass. Random Unicode and mutated
  sources produced no panic in the lab fuzz suites. BOM, CRLF, nested comments,
  escapes, ranges vs floats, and i64 overflow behave as documented.
- **Parser:** depth is capped at 32, recovery at 20 diagnostics; malformed
  input returns structured errors, never a panic. No defect found.
- **Types:** the full generics/traits/aliases suite passes; no soundness defect
  was found in this pass.
- **Interpreter:** conformance and integration programs match expected output.
  The `for` variable is a fresh binding per iteration.
- **Runtime errors:** diagnostics carry stable codes and spans. The VM has its
  own `E0401` overflow code and now carries spans. The debug CLI crash is
  LAB50-002.
- **Collections:** bounds and missing keys are diagnostics. Int map keys sort
  lexicographically (`-1, 10, 2`) - LAB50-010.
- **JSON:** depth-limited at 64; typed parsers and canonical text work;
  negative `json.at` is fixed.
- **Modules:** transitive imports, cycle/missing/duplicate-alias errors, and
  cross-module generics work. Package dependencies are not visible to imports
  (LAB50-007).
- **VM consistency:** 300 generated scalar programs were identical in both
  engines, and ordinary control flow agrees. Loop-variable assignment diverges
  (LAB50-001).

## 5. Track C - Integration research

### Status of the two tracked requests

| Request | Owner | Status | Evidence |
| --- | --- | --- | --- |
| IR-001 - polyglot exception assertion | Core | **RESOLVED** | `isinstance(error, RuntimeError)`; polyglot test passes |
| IR-002 - negative `json.at` | Ecosystem | **RESOLVED** | `usize::try_from`; regression test in `tests/stdlib.rs`; lab regression passes |

### Interface and integration risks

1. **Package/import disconnect (MEDIUM):** `turch deps` resolves and locks
   packages, but `import` only searches the source file's directory. A package
   graph cannot supply code to a program.
2. **Two stdlib sources of truth:** `checker::register_stdlib` and
   `interpreter::call_stdlib` can drift; the `math.lcm` overflow hole and the
   historical `collections.contains` mismatch are evidence.
3. **VM semantic divergence (HIGH):** the VM accepts a program with different
   behavior, which is worse than an explicit `E0400` rejection.
4. **Shared-file ownership:** `src/cli.rs`, `src/interpreter.rs` stdlib
   dispatch, and `tests/polyglot.rs` are touched by both missions. Integration
   requests are the right mechanism.
5. **Polyglot trust boundary:** host code and TURCH blocks run with user
   permissions; no sandbox. The bridge uses argument arrays, not shells; no
   command-injection path was found. The reference registry and cycles remain
   documented residual risks.
6. **Documentation drift:** limitation docs lag implementation, including
   `system.args`, VM spans/error codes, generics, traits, and tooling.

## 6. Track D - Performance and reliability

### Method

`lab-bench` release build; one warm-up plus five measured runs per case,
in-process through the public library, medians with min/max. Two runs were
performed on 2026-12-16. Full tables are in `TURCH_LAB_BENCHMARKS.md` (earlier
mission) and the numbers below are the current re-measurement.

### Interpreter vs VM (median ms; run 2 / run 1)

| Workload | Interpreter | VM | VM / interpreter |
| --- | ---: | ---: | ---: |
| `arith_1m` | 386 / 390 | 394 / 428 | ~1.02 / 1.10 |
| `calls_100k` | 110 / 111 | 121 / 167 | ~1.10 / 1.50 |
| `fib_25` | 198 / 195 | 290 / 335 | ~1.46 / 1.72 |

The VM is not faster on these workloads in the current build. The older claim
that it wins on named calls was not reproduced. Machine variance is real, but
`fib_25` is slower in both runs.

### Frontend scaling (one run, ms)

| Statements | Median |
| ---: | ---: |
| 1,000 | 1.17 |
| 5,000 | 6.26 |
| 10,000 | 13.66 |
| 20,000 | 26.66 |

Scaling is linear. At 10,000 statements: lex 2.78, parse 6.35, full check
11.46 ms.

### Memory-growth risks

- `Rc<RefCell<...>>` reference cycles leak; the trial-deletion collector is an
  isolated prototype only.
- The polyglot reference registry lives until process exit.
- LSP `Content-Length` is unbounded (LAB50-012).
- The VM uses a flat variable map; it rejects shadowing but retains names.
- `string.repeat` is capped at 64 MiB; JSON export is depth-limited.

No long-running leak measurement was performed (resource-intensive and not
safe to run to exhaustion).

### Reliability

Frontend and CLI fuzzing (700 random CLI runs and 2,500 lab inputs) found no
panic. Invalid bytecode is rejected. The remaining failure boundaries are the
debug stack overflow (a process abort), the unbounded LSP allocation, and the
intentional absence of sandbox/resource limits.

## 7. Prioritized defect register

| Priority | ID | Issue | Owner |
| --- | --- | --- | --- |
| 1 | LAB50-001 | VM loop variable doubles as counter | Core |
| 2 | LAB50-002 | Debug CLI stack overflow before `E0303` | Core |
| 3 | LAB50-005 | `math.lcm` misses 2^63 overflow | Ecosystem |
| 4 | LAB50-003 | Lockfile breaks on spaces in paths | Ecosystem |
| 5 | LAB50-004 | Manifest rejects UTF-8 BOM | Ecosystem |
| 6 | LAB50-006 | Limitation documentation is stale | Ecosystem/Core |
| 7 | LAB50-007 | Package graph not used by imports | Core/Ecosystem |
| 8 | LAB50-008 | No CI or cross-platform run | Ecosystem/process |
| 9 | LAB50-009 | Runtime tests silently skip | Both test owners |
| 10 | LAB50-010 | Int map iteration is lexicographic | Core |
| 11 | LAB50-011 | Help omits commands | Ecosystem |
| 12 | LAB50-012 | LSP length allocation (suspected impact) | Ecosystem |
| 13 | LAB50-013 | Non-Bool `test_*` silently skipped | Ecosystem |

## 8. Standard-library edge coverage

Covered by the lab: Unicode string operations, `char_at` bounds, repeat limits,
collection helpers, JSON typed parsing and bounds, file I/O round trips, path
helpers, error contexts, and testing assertions.

Gaps / open concerns:

- `math.lcm` extreme values (defect found).
- `io.write_file` returns `Result[Int, String]` whose success value is always
  0, unlike `read_file`'s `Result[String, String]` - an interface inconsistency.
- `path.parent("file.txt")` returns `""` (Rust semantics); no `Option` model.
- `string.length` counts scalar values, not grapheme clusters (documented).
- Missing file-system APIs: metadata, directories, listing, removal.
- `system.args` now works, but the documentation still says it is always empty.

## 9. Blocked investigations

| Investigation | Why blocked |
| --- | --- |
| Live Linux/macOS execution | No such environment available; no CI |
| MSRV (1.75) verification | Only rustc 1.100.0 installed |
| LSP allocation OOM | Deliberately not run; resource-intensive |
| Long-running memory/cycle leak measurement | Resource-intensive and unbounded |
| Full VM composite parity | VM does not support composites by design |
| WASM beyond the straight-line subset | Prototype limitation |

## 10. Recommended priorities for the next session

1. Fix the VM `for` counter (LAB50-001) and add parity coverage.
2. Make the debug CLI's recursion handling stack-safe (LAB50-002).
3. Fix `math.lcm` overflow (LAB50-005).
4. Repair lockfile path encoding and manifest BOM handling (LAB50-003/004).
5. Refresh limitation docs and add documentation assertions (LAB50-006).
6. Decide whether package dependencies should feed imports (LAB50-007).
7. Add CI across platforms and make runtime-dependent tests explicit
   (LAB50-008/009).
8. Only then optimize the VM: performance work is premature while it is
   semantically divergent.

## 11. Final verification (phase 49)

```text
cargo test --all-targets --no-fail-fast  -> 681 passed, 0 failed, 0 ignored
cargo test --manifest-path lab/Cargo.toml -> 45 passed, 0 failed, 4 ignored
cargo fmt --check                       -> exit 0
cargo check                             -> exit 0
```

The 4 ignored lab tests are the two VM-loop regressions and the two package
path/BOM regressions; each has a documented reason and is ready to un-ignore
when its owner fixes the defect.
