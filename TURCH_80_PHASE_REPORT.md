# TURCH 80-Phase Mission — Final Report

Date: 2026-12-29 · Tree: `0.2.0-beta` (unchanged) · Detail:
`TURCH_80_PHASE_PROGRESS.md` (per-phase table) and
`TURCH_80_PHASE_FINDINGS.md` (defects F-8001…F-8010).

## 1. Phase statuses

| Status | Count | Phases |
| --- | ---: | --- |
| DONE | 9 | 01, 09, 14, 25, 29, 34, 78, 79, 80 |
| VERIFIED_EXISTING | 50 | 02–07, 10, 11, 13, 16, 18, 20, 21, 24, 26, 27, 30, 32, 33, 35, 36, 38, 40–43, 45–47, 50, 52–55, 58–68, 70, 71, 74, 76, 77 |
| PARTIAL | 20 | 08, 12, 15, 19, 22, 23, 28, 31, 37, 39, 44, 48, 49, 51, 56, 57, 69, 72, 73, 75 |
| RESEARCH | 1 | 17 |
| BLOCKED | 0 | — |
| FAILED | 0 | — |
| **Total** | **80** | |

## 2. Test results (actual, this mission)

- Baseline (2026-12-29, pre-change): `cargo test --all-targets` **789 passed**;
  lab crate **66 passed**; website tests all pass; `cargo fmt --check` clean.
- Fixes added 3 tests (`missing_bare_variant_is_named_alone`,
  `vm_integer_overflow_uses_the_interpreter_code`,
  `float_exponent_literals`) and strengthened 2 existing assertions.
- Final full run recorded in the session evidence: main suite re-run after
  all fixes (see git history for this mission's commits); count = 792
  (789 + 3 new). Lab suite 66 passed (smoke test retargeted in the prior
  cleanup commit, unchanged here).

## 3. Performance comparisons (release, median of 7, 2026-12-29)

| Workload | Interpreter | VM (slot locals) |
| --- | ---: | ---: |
| empty | 37.5 ms | 39.6 ms |
| loop_1m | 306.2 ms | 123.9 ms |
| calls_100k | 128.0 ms | 89.9 ms |
| fib_25 | 176.7 ms | 177.7 ms |
| structs_100k / foreach_100k | 113.3 / 64.3 ms | unsupported (E0400) |

` turch check` on 10,000 statements: 47.5 ms. Absolute values vary between
sessions (same-session ratios are the reliable signal): the VM is
2.5× faster on loops, ~1.4× on calls, at parity on fib_25. No optimization
was introduced by this mission; numbers re-measured for Phases 20/29/76.

## 4. Architectural improvements made by this mission

None structural — deliberately. Correctness fixes only:

- Checker: exhaustive-match missing-variant list now correct (F-8001).
- VM: integer overflow reports E0302 like the interpreter (F-8002),
  removing the last documented diagnostic-code divergence on executed code.
- Lexer: float exponent literals with finite-range validation (F-8003).

## 5. Remaining known defects

F-8004 (chained calls unparseable), F-8005 (module exports parse-level
rejection), F-8006 (no editor integration), F-8007 (no `turch new`),
F-8008 (no CPU/time bound), F-8009 (locale-dependent OS error strings),
F-8010 (`elapsed_millis` API shape). See FINDINGS for dispositions.

## 6. Unsupported and experimental features

- VM: scalar subset only; collections/structs/closures/Result/modules
  rejected with E0400. Interpreter remains the semantic reference.
- Native (IR→C→gcc) and WASM backends: experimental scalar subsets.
- Package manager: local path/workspace/index/cache only; no network
  registry, no signature trust model.
- JSON: typed parsers only, no dynamic JSON value type.
- Memory: no GC; reference cycles leak by design.
- LSP: full-sync diagnostics; no editor extension ships in-repo.

## 7. Cross-platform verification status

GitHub CI (Windows + Ubuntu + host toolchains + lab) was green on the
`v0.2.0-beta` tag and master runs of 2026-12-28 under the identical
workflow; this mission's changes were verified on Windows locally with
the full suite. A post-mission push would re-run the same matrix.

## 8. Production-readiness assessment

**Not production-ready.** TURCH `0.2.0-beta` is a coherent, heavily tested
pre-release: 792 main + 66 lab tests, deterministic builds/listings,
validated VM bytecode, and honest documentation of limits. Blockers to a
1.0 claim remain structural, not incidental: no sandbox/resource bounds,
no memory management for cycles, VM/native/WASM are subsets, no package
registry or supply-chain trust model, no shipped editor integration, and
single-platform-developed test history beyond CI matrix coverage.

## 9. Recommended next engineering priorities

1. F-8008: wall-clock/instruction budget for `turch run` (opt-in flag
   first) — the largest safety gap for untrusted or long-running code.
2. F-8004: chained-call grammar (`make()()`) as a deliberate, spec-first
   language change with parity tests.
3. Phase 17: a real data-flow layer over the IR (constant propagation
   beyond folding, unreachable-branch elimination) with differential tests.
4. Phase 57/49: `turch new` scaffolding + a minimal editor configuration
   (LSP launch examples) in-repo.
5. Phase 51/56: registry protocol design with signature verification,
   reusing the existing local index/cache semantics.
6. Phase 69: re-measure polyglot bridge benchmarks and republish figures
   under `docs/`.
7. Phase 75: assert release-binary reproducibility in CI (hash compare
   across two clean builds) before claiming reproducible builds.
