# TURCH Second-Wave Lab - Progress

Checkpoint file for the continuous second-wave research mission.
Ownership: `lab/**` and Lab reports only. Production, docs, examples, tests,
manifests, and other agents' reports are read-only.

## Session checkpoint (2026-12-16)

- Production suite: **687 passed, 0 failed, 0 ignored** at last run.
- Lab suite: **46 passed, 0 failed, 4 ignored** at last run; `cargo fmt
  --check` and `cargo check` pass.
- Core reports read: `TURCH_CORE_50_PHASE_PROGRESS.md`,
  `TURCH_CORE_50_PHASE_FINAL_REPORT.md`, `TURCH_CORE_INTEGRATION_REQUESTS.md`.
- Ecosystem reports read: `TURCH_ECOSYSTEM_50_PHASE_PROGRESS.md`,
  `TURCH_ECOSYSTEM_50_PHASE_REPORT.md`, `TURCH_ECOSYSTEM_PROGRESS.md`.
- Prior Lab reports read: `TURCH_LAB_50_PHASE_*`, `TURCH_LAB_WAVE2_FINDINGS.md`.
- New wave-2 work: rechecked unresolved defects, verified new examples, checked
  Core's AST printer, reproduced checker/runtime and package drift issues.

## Track status

| # | Phase | Status | Evidence |
| --- | --- | --- | --- |
| 01 | Review newly completed Core phases | DONE | Core 50-phase progress/final report read; claims sampled |
| 02 | Test opportunities for each implementation | DONE | Pretty-printer round-trip added; VM/package regressions retained |
| 03 | Review new Ecosystem examples | DONE | All 13 flat examples ran; modules and project verified |
| 04 | Verify examples against behavior | DONE | Flat examples exit 0; project needs its directory; tests pass |
| 05 | Documentation/implementation mismatches | DONE | W2-001..006, stale docs carried forward |
| 06 | Revisit prior defects | DONE | VM loop, debug stack, lock spaces, BOM, lcm still open |
| 07 | Regressions from recent changes | DONE | Production 687 green; no new regression found |
| 08 | Compare reports with test evidence | DONE | 687 current vs Core's 681/686 claims; timeline drift |
| 09 | Unverified claims | DONE | `system.args`, cross-module E0308, VM error code, docs |
| 10 | Actionable cross-agent findings | DONE | See `TURCH_LAB_WAVE2_FINDINGS.md` |
| 11 | Parser edge cases | DONE | Existing parser/frontend suites + prior fuzz; no new defect |
| 12 | Type-system edge cases | DONE | Generics/traits suites pass; stdlib type drift found |
| 13 | Interpreter consistency | DONE | Examples, conformance, map-order probe |
| 14 | VM correctness | DONE | Loop-variable divergence re-confirmed |
| 15 | Backend consistency | DONE | Native scalar probe; WASM Node test from prior mission |
| 16 | Stdlib boundaries | DONE | `string.keys`/`array_length`, `lcm`, `io.write_file` |
| 17 | Error propagation | DONE | BOM column offset; VM/debug stack issue |
| 18 | Module resolution | DONE | Package/import disconnect still open |
| 19 | Polyglot boundaries | DONE | 112 polyglot tests in current suite; no new boundary defect |
| 20 | New regression-test opportunities | DONE | `pretty_roundtrip.rs`; ignored VM/package regressions |
| 21 | Run relevant safe suites | DONE | Full production and lab suites |
| 22 | Compare with earlier reports | DONE | Defect statuses updated in findings |
| 23 | Test determinism | DONE | Fixed seeds, bounded loops, no network |
| 24 | Test isolation | DONE | pid + atomic temp dirs; examples run from temp where possible |
| 25 | Flaky-test risks | DONE | Runtime-dependent skips are the main risk |
| 26 | Failure-reporting quality | DONE | Code-first assertions; two silent-skip classes remain |
| 27 | Platform-specific assumptions | DONE | Windows-only execution; no CI |
| 28 | Performance claims vs measurements | DONE | VM slower on calls/fib; benchmark report internally inconsistent |
| 29 | Untested integration paths | DONE | Package->import, LSP cap, MSRV, cross-platform |
| 30 | Verified defect register | DONE | Wave-2 findings + carried register |
| 31 | Core newest decisions | DONE | Pretty printer, VM spans, IR subset, package/workspace library |
| 32 | Consequences | DONE | Formatter unblocked; still no shared production IR |
| 33 | Ecosystem newest docs | DONE | Guides and six website pages updated |
| 34 | Missing examples/explanations | DONE | Debugger, LSP setup, workspace docs still thin |
| 35 | Cross-check Core vs Ecosystem claims | DONE | Several stale claims identified |
| 36 | Testability opportunities | DONE | Stdlib signature/dispatch contract test; doc assertions |
| 37 | Observability opportunities | DONE | Deps drift, VM divergence, stack failures need tests/metrics |
| 38 | Unnecessary complexity | DONE | Two engines, dual stdlib tables, duplicated adapter logic |
| 39 | Compatibility risks | DONE | Lock format, CWD-relative examples, VM semantics |
| 40 | Prioritized recommendations | DONE | See wave-2 report |
| 41 | Unresolved high-priority findings | DONE | VM loop counter, debug stack, package, lcm |
| 42 | Possible solutions (research only) | DONE | Hidden VM counter, large-stack thread, structured lock |
| 43 | Alternative designs | DONE | Documented in findings/report |
| 44 | Trade-offs | DONE | Hidden counter complexity vs semantic correctness; lock format migration |
| 45 | Migration risks | DONE | Lock format is machine-specific; docs need coordinated refresh |
| 46 | Long-term maintenance risks | DONE | Dual stdlib truth; two engines; no CI |
| 47 | Targeted verification scenarios | DONE | Loop assignment, package spaces/BOM, lcm extremes, BOM column |
| 48 | Re-run when new evidence appears | DONE | Current 687-test baseline; IR-001/002 resolved |
| 49 | Update owned findings/progress | DONE | `TURCH_LAB_WAVE2_FINDINGS.md`, this file, report |
| 50 | Second-wave assessment | DONE | `TURCH_LAB_WAVE2_REPORT.md` |
| 51 | Validate new AST printer | DONE | 14 construct-heavy programs round-trip and are idempotent |
| 52 | Validate new examples | DONE | 13 flat examples, modules, project tests |
| 53 | Cross-agent claim audit | DONE | `system.args`, string helpers, `check --vm`, BOM, lock drift |
| 54 | New package-manager evidence | DONE | Added dependency not detected by `--check` |
| 55 | New stdlib evidence | DONE | `string.keys`/`array_length` type-check then fail |
| 56 | New diagnostics evidence | DONE | BOM shifts column 14 -> 15 |
| 57 | Performance evidence review | DONE | In-process and process-level runs agree the VM is not clearly faster |

## Blocked / unverified

- Live Linux/macOS execution: no environment, no CI.
- MSRV 1.75: only rustc 1.100.0 installed.
- LSP OOM impact: not reproduced (resource-intensive).
- Long-running cycle/leak growth: not run to exhaustion.
- Ecosystem's exact cross-module E0308 case: no reproduction supplied; the
  transitive-module scenario passes.

## Side-effect disclosure

- Running `examples/project/src/main.turch` from `examples/project` regenerated
  `examples/project/data/summary.txt` (Ecosystem-owned) with identical
  27-byte content. Its timestamp changed. No further example runs that write
  outside the lab will be performed.
