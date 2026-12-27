# TURCH Second-Wave Lab - Assessment

Date: 2026-12-16
Mission: continuous second-wave research after the completed 50-phase Lab mission.
Scope: cross-agent verification, deep language quality, independent validation,
research from agent progress, and continuous improvement.
Ownership: `lab/**` and Lab reports only.

## 1. Result at a glance

- Production suite at last run: **687 passed, 0 failed, 0 ignored**.
- Lab: new independent AST-printer test passes; existing VM and package
  regressions remain ignored while unresolved.
- IR-001 and IR-002: **RESOLVED**.
- New confirmed issues: two checker/runtime or manifest/lock mismatches, a BOM
  diagnostic offset, and a silently ignored `--vm` flag.
- Highest unresolved defect remains the **HIGH** VM `for`-loop counter
  divergence.
- No CRITICAL issue was found.

## 2. Cross-agent verification

### Core's newest work

Core's 50-phase report records 681 tests, then 686 after the post-mission AST
printer; the current tree measured **687**. The difference is timeline drift,
not a contradiction. The new `src/pretty.rs` printer was independently
validated with 14 construct-heavy programs: compile -> print -> compile ->
print is accepted and idempotent (`lab/tests/pretty_roundtrip.rs`). Core's own
file has 6 unit tests, while the progress note says 5 - a minor count drift.

Core's claim that there are no remaining low-risk core defects is not fully
supported by this wave: the VM loop-variable divergence and the debug stack
overflow are still reproducible in the current tree.

### Ecosystem's newest work

All 13 flat examples run successfully. The module example runs
(`25, 7, squared=25 manhattan=7`). The project's five tests pass. The project
main program only succeeds when launched from `examples/project`; from the
repository root it prints an `Err` for the data path and still exits 0
(W2-006). This is a CWD-relative `io` path plus an unhandled `Err` value, not a
compiler crash.

The Ecosystem report's own list of mismatches was rechecked:

| Reported item | Current status |
| --- | --- |
| Cross-module call runtime `E0308` | NOT REPRODUCED with a transitive helper; no exact source supplied |
| `collections.contains(Map, key)` | FIXED; returns `true` |
| `string.keys` / `string.array_length` | STILL BROKEN: type-check, runtime `E0336` (W2-001) |
| `io.write_file` returns `Ok(0)` | STILL TRUE (W2-005) |
| `system.args()` always empty | NO LONGER TRUE; `run file a b` exposes `[a, b]` |
| `check --vm` ignored | STILL TRUE (W2-003) |
| Help lists 8 of 16 | STILL TRUE |
| `fmt` refuses type-invalid files / CRLF -> LF | CRLF normalization confirmed; type-invalid refusal is a design choice |
| BOM shifts the diagnostic | STILL TRUE; column 14 -> 15 (W2-004) |
| Lock absolute paths / added dependency not detected | BOTH CONFIRMED (W2-002) |

## 3. Deep language quality

- **Parser/lexer:** no new defect. Existing depth and recovery limits hold, and
  the prior fuzz runs found no panic.
- **Types:** the broad generics/traits suites pass. The new stdlib mismatch is
  a signature/dispatch consistency problem, not a type-soundness hole.
- **Interpreter:** conformance and examples pass. Int map iteration remains
  lexicographic (`-1, 10, 2`), carried forward as LAB50-010.
- **VM:** the `for` loop counter is still aliased to the user variable:
  interpreter `0, 1`; VM `0`. This is the most serious new-wave evidence.
- **Backends:** `turch native` built and ran a supported scalar program
  (output `14`); the IR correctly rejects `for`. WASM was previously validated
  through Node with ABI version 0. Both remain research prototypes.
- **Stdlib:** `math.lcm(MIN, 1)` still returns `MIN` instead of `E0302`;
  `string.keys`/`array_length` still lack dispatch.
- **Errors:** the BOM column offset is confirmed. The debug recursion crash is
  still a process abort, not a diagnostic.
- **Modules:** the package graph still does not feed import resolution.
- **Polyglot:** the current suite includes 112 polyglot tests, all green; the
  documented trust boundary (no sandbox) is unchanged.

## 4. Independent validation and test health

- `cargo test --all-targets --no-fail-fast`: 687 pass.
- `cargo fmt --check`: pass.
- `cargo check`: pass.
- Lab suite: new printer validation passes; 4 regressions remain ignored
  (2 VM loop, 2 package path/BOM).
- Determinism: fixed seeds and bounded loops; no network.
- Isolation: temp directories use process id plus atomic counters.
- Flaky risk: runtime-dependent tests still skip silently when Node, Python,
  tsc, or gcc is absent.
- Platform: Windows only; no CI matrix.

## 5. Research from agent progress

New architectural facts:

1. A core AST printer now exists. This unblocks a real ecosystem formatter and
   removes the need for a second TURCH tokenizer in `fmt`.
2. The VM now carries source spans and validates bytecode before execution.
3. The IR remains a prototype outside the production path; C/WASM are emitted
   from it.
4. The package library now understands workspace members, but the CLI/module
   loader does not consume the resolved graph.
5. The stdlib still has two sources of truth, so checker/runtime drift keeps
   recurring.

Consequences and risks:

- Fixing the VM loop counter is a prerequisite for trusting VM benchmarks.
- A structured lock format and import search path are needed before packages
  are useful end-to-end.
- Documentation assertions would catch claims like "system.args is empty"
  after they become false.
- Two execution engines and duplicate stdlib tables remain the main long-term
  maintenance cost.

## 6. Performance observations

Available process-level benchmark data (`TURCH_BENCHMARK_REPORT.md` section 10)
and in-process lab measurements both show the VM is not clearly faster:
`calls_100k` and `fib_25` are slower in the VM, while tight arithmetic loops are
close. `TURCH_BENCHMARK_REPORT.md` section 1 still says the VM wins on
call-heavy code, which its own section 10 contradicts. Absolute values differ
by methodology and machine load; the direction is consistent.

No new heavy benchmark was launched while other agents were active. Frontend
scaling remains linear from the prior measurements.

## 7. Defect register (wave 2 delta)

| Priority | ID | Issue | Owner |
| --- | --- | --- | --- |
| 1 | LAB50-001 | VM loop variable doubles as counter | Core |
| 2 | LAB50-002 | Debug stack overflow before `E0303` | Core |
| 3 | LAB50-005 | `math.lcm` misses 2^63 overflow | Ecosystem |
| 4 | W2-001 | `string.keys`/`array_length` type-check but do not exist | Ecosystem/Core |
| 5 | W2-002 | `deps --check` ignores added manifest dependencies | Ecosystem |
| 6 | LAB50-003 | Lockfile breaks on spaces in paths | Ecosystem |
| 7 | LAB50-004 | Manifest rejects UTF-8 BOM | Ecosystem |
| 8 | LAB50-006 | Limitation docs are stale | Ecosystem/Core |
| 9 | LAB50-007 | Package graph not used by imports | Core/Ecosystem |
| 10 | LAB50-008 | No CI / cross-platform run | Ecosystem/process |
| 11 | LAB50-009 | Runtime tests silently skip | Both |
| 12 | W2-003 | `check --vm` silently ignored | Ecosystem |
| 13 | W2-004 | BOM shifts diagnostic column | Core |
| 14 | LAB50-010 | Int map iteration order | Core |
| 15 | LAB50-011 | Help omits commands | Ecosystem |
| 16 | LAB50-012 | LSP unbounded message allocation (suspected impact) | Ecosystem |
| 17 | LAB50-013 | Non-Bool `test_*` ignored | Ecosystem |

## 8. Blocked / unverified

- Linux/macOS behavior: no environment and no CI.
- MSRV 1.75: only rustc 1.100.0 installed.
- LSP OOM: deliberately not reproduced.
- Long-running cycle/leak growth: resource-intensive.
- Ecosystem's exact cross-module `E0308` case: no source supplied; the tested
  transitive case passes.

## 9. Recommended next actions

1. Fix the VM loop counter and add the two ignored lab regressions to parity.
2. Make the debug CLI's recursion handling stack-safe.
3. Add a stdlib contract test that every checker signature has a dispatch arm;
   fix `string.keys`/`array_length` and `math.lcm`.
4. Repair lockfile encoding and manifest BOM handling; make `--check` compare
   the manifest's resolved set.
5. Decide whether package dependencies should participate in import search.
6. Refresh limitation docs and add documentation assertions.
7. Add CI with explicit runtime-dependent test gating.
8. Only then optimize the VM.

## 10. Checkpoint

This wave can resume from `TURCH_LAB_WAVE2_PROGRESS.md`. Completed evidence is
in `TURCH_LAB_WAVE2_FINDINGS.md`; no production file was edited. The only
outside side effect was the project example regenerating its own
`summary.txt` with identical content, disclosed in the findings.
