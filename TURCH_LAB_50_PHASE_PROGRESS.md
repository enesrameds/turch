# TURCH 50-Phase Independent Lab - Progress

Persistent handoff for the independent lab / QA / research mission.
Ownership: `lab/**`, this file, `TURCH_LAB_50_PHASE_REPORT.md`, and
`TURCH_LAB_50_PHASE_FINDINGS.md`. Nothing outside that boundary was modified.

## Baseline and final state

- Repository: `C:\Users\User\Desktop\Projects\turch`.
- Version: `0.1.0-beta`; environment: Windows 11, i5-13400F, rustc/cargo
  1.100.0, Node v22.23.5, Python 3.12.10, gcc 16.2.0.
- Production suite at mission start: **680 passed, 0 failed**.
- Production suite at final verification: **681 passed, 0 failed, 0 ignored**
  (`cargo test --all-targets --no-fail-fast`).
- Lab suite at final verification: **45 passed, 0 failed, 4 ignored**.
- `cargo fmt --check`: exit 0. `cargo check`: exit 0.
- IR-001: RESOLVED. IR-002: RESOLVED.
- Core mission final report: `TURCH_100_PHASE_FINAL_REPORT.md` (97/100 DONE,
  3 PARTIAL, none blocked).
- Ecosystem mission: `TURCH_ECOSYSTEM_PROGRESS.md`.

## Phase status - all attempted

| # | Phase | Status | Evidence |
| --- | --- | --- | --- |
| 01 | Audit Lab structure | DONE | `lab/` separate crate: harness lib, benchmark bin, 9 test files |
| 02 | Test organization | DONE | 681 production tests / 46 binaries; unit + integration split audited |
| 03 | Ownership boundaries | DONE | Core/src, Ecosystem/docs+stdlib+CLI, Lab/lab**; no violations |
| 04 | Regression conventions | DONE | Data-driven output/code assertions; ignored lab regressions while open |
| 05 | Determinism | DONE | Fixed-seed bounded fuzz; no network/time dependence |
| 06 | Isolation | DONE | Temp dirs use pid + atomic counter; no shared state |
| 07 | Redundant coverage | DONE | Overlap is intentional; no harmful duplication found |
| 08 | Missing coverage | DONE | CI, cross-platform, LSP, package edges, VM loop mutation, MSRV, leaks |
| 09 | Error-message assertions | DONE | Code-first assertions; IR-001 was the exception, now fixed |
| 10 | Test architecture assessment | DONE | Strong; main gaps are environment skips and no CI |
| 11 | Lexer boundaries | DONE | Existing tests + 2,500-input fuzz + CLI fuzz; no panic |
| 12 | Parser boundaries | DONE | Depth 32, recovery cap 20, malformed corpus; no panic |
| 13 | Type-checking edges | DONE | 113 generics/traits/aliases + 31 type tests; no soundness defect found |
| 14 | Interpreter evaluation | DONE | Language, conformance, integration combinations |
| 15 | Runtime error propagation | DONE | Codes/spans verified; VM code split; debug stack overflow found |
| 16 | Collection boundaries | DONE | Bounds/missing key/shared mutation; Int map order wart |
| 17 | JSON stdlib | DONE | Depth 64; typed parsers; IR-002 fixed |
| 18 | Module/import behavior | DONE | Transitive/cycle/missing/alias/generics; package disconnect |
| 19 | VM/interpreter consistency | DONE | 300 generated programs identical; loop-variable divergence |
| 20 | Reproducible discrepancies | DONE | LAB50-001, LAB50-005, LAB50-010 |
| 21 | Core integration requests | DONE | IR-001 fixed; CORE-008..015 reviewed |
| 22 | Ecosystem integration requests | DONE | IR-002 fixed; stdlib/path/package items reviewed |
| 23 | Stdlib interface consistency | DONE | Dual source of truth; `lcm` bug; `io.write_file` shape |
| 24 | Program-argument handling | DONE | `run file a b` -> `[a, b]`; check rejects args; docs stale |
| 25 | Import search path | DONE | Sibling only; path imports rejected; package graph unused |
| 26 | Test ownership boundaries | DONE | Shared polyglot test ambiguity; requests used |
| 27 | Polyglot integration | DONE | 108 tests pass; no sandbox by design; no shell interpolation |
| 28 | Native backend validation | DONE | `turch native` scalar output 14 matches interpreter |
| 29 | WASM backend validation | DONE | Lab Node test: valid module, ABI 0, executes |
| 30 | Integration risk assessment | DONE | MEDIUM overall, one HIGH semantic risk (VM) |
| 31 | Benchmark infrastructure | DONE | `benchmarks/run_bench.py` and `lab-bench` inspected |
| 32 | Missing benchmark scenarios | DONE | Memory RSS, startup, bridge, LSP/REPL, native, cycles |
| 33 | Run safe benchmarks | DONE | Two bounded `lab-bench` runs; native probe |
| 34 | Interpreter performance | DONE | Recorded in final report §6 |
| 35 | VM performance | DONE | Recorded in final report §6 |
| 36 | Interpreter vs VM | DONE | VM comparable to slower; `fib_25` slower in both runs |
| 37 | Memory-growth risks | DONE | Rc cycles, reference registry, LSP length, VM locals |
| 38 | Panic/failure boundaries | DONE | No frontend/CLI panic; debug stack overflow is an abort |
| 39 | Build/test reproducibility | DONE | 681 green; fmt/check green; no CI/pinned toolchain/MSRV check |
| 40 | Performance/reliability assessment | DONE | Reliable for small programs; fix VM semantics before optimizing |
| 41 | Existing regression reports | DONE | Audit, security, 100-phase, overnight audit, polyglot reports reviewed |
| 42 | IR-001 status | DONE | RESOLVED |
| 43 | IR-002 status | DONE | RESOLVED |
| 44 | High-impact unresolved defects | DONE | VM loop counter, debug stack, package lock/BOM, lcm |
| 45 | Low-risk improvements | DONE | Help, map order, LSP cap, test_* diagnostics, CRLF |
| 46 | Cross-platform coverage | DONE (assessment) | No CI; Windows only; live Unix verification blocked |
| 47 | Stdlib edge coverage | DONE | Lab suite; gaps documented in report §8 |
| 48 | Prioritized defect register | DONE | Final report §7 |
| 49 | Final verification | DONE | 681 production pass; 45 lab pass / 4 ignored; fmt/check pass |
| 50 | Final independent Lab report | DONE | `TURCH_LAB_50_PHASE_REPORT.md` |

## Deliverables

- `TURCH_LAB_50_PHASE_REPORT.md` - full 50-phase report.
- `TURCH_LAB_50_PHASE_FINDINGS.md` - LAB50-001..017 register with evidence,
  expected/observed behavior, impact, recommendations, owners, and status.
- `lab/tests/vm_divergence.rs` - passing control-flow parity + 2 ignored
  regressions for the confirmed VM divergence.
- `lab/tests/package_regressions.rs` - 2 ignored package-manager regressions.
- `lab/tests/lsp_robustness.rs` - LSP malformed-input and UTF-16 position tests.
- `lab/tests/repl_session.rs` - REPL persistence, multiline, error recovery,
  `:env`, and `:reset` tests.

## Blocked / unverified

- Live Linux/macOS execution: blocked by environment; no CI.
- MSRV 1.75: blocked; only rustc 1.100.0 installed.
- LSP OOM impact: not reproduced (resource-intensive); code path verified.
- Long-running cycle/leak growth: not run to exhaustion.
- VM composite parity: not applicable; VM rejects composites by design.

## Checkpoints

- 2026-12-16: mission started; baseline 680 production tests green.
- 2026-12-16: lab expectation defects corrected; lab 37 green.
- 2026-12-16: additional VM/package/LSP/REPL lab tests added; lab 45 pass,
  4 ignored.
- 2026-12-16: final verification 681 production pass; fmt/check pass; report
  and findings completed.
- 2026-12-16 (wave 2): production advanced to 687 pass; independent printer
  round-trip added; cross-agent claims rechecked; lab reformatted and re-run
  (46 pass, 4 ignored).
