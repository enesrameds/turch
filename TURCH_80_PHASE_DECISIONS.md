# TURCH 80-Phase Mission Decisions

1. **Status honesty over completion count.** Phases already implemented by
   prior missions are VERIFIED_EXISTING only after this mission's own probes
   or suite runs; documentation claims alone never suffice. Features with
   known limitations are PARTIAL even when the core works.

2. **Fix small, provable defects; do not expand the language by stealth.**
   Three defects were fixed (F-8001 diagnostics message, F-8002 VM overflow
   code parity, F-8003 float exponent literals). F-8003 extends the lexer
   only for inputs that were previously parse errors, so it cannot break
   any previously valid program. Grammar extensions with semantic risk
   (chained calls, F-8004) are deferred as documented PARTIAL items.

3. **Interpreter/VM parity is treated as a correctness requirement.**
   Where the VM intentionally supports only a scalar subset it rejects with
   E0400 before execution; where it does execute, diagnostic codes must
   match the interpreter (E0301 division, E0302 overflow). The previously
   documented E0401 overflow difference is removed, not preserved.

4. **Mission documents live at the repo root as named deliverables.**
   `TURCH_80_PHASE_PROGRESS/REPORT/DECISIONS/FINDINGS.md` are explicit
   exceptions to the post-cleanup internal-report gitignore patterns
   (negations placed after all ignore rules, verified with dummy files).

5. **No version, release, dependency, or history changes.** The mission
   mandate forbids publishing and destructive git operations; all work is
   additive commits on `master` (or uncommitted if so directed), tag
   `v0.2.0-beta` untouched.

6. **Benchmarks are comparative, not absolute.** Absolute times vary
   ±20% between sessions on the audit machine (e.g. loop_1m interpreter
   258–306 ms). Ratios and before/after pairs from the same session are
   the evidence; no benchmark was introduced or tuned for this mission.

7. **Polyglot scope frozen.** Per mandate, no new host languages. Existing
   JS/TS/Python adapters were verified, not extended (Phase 69 remains
   PARTIAL because bridge performance figures were not re-measured).

8. **Resource limits stay explicit and narrow.** Existing guards (call
   depth, nesting, repeat cap) are verified; no new sandbox or timeout
   mechanism was invented in this mission (F-8008 remains documented).
