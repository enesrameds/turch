# TURCH 80-Phase Mission Findings

Severity: P1 = wrong behavior/diagnostic for valid-looking input ·
P2 = misleading diagnostic or missing parity · P3 = limitation/usability.

## F-8001 (P2, FIXED) — E0231 lists covered variants as missing

- Where: `src/checker.rs` match exhaustiveness (`seen` keys are
  `"{variant}:{fields:?}"`, missing-filter compared bare variant names).
- Symptom: `match e { A => ... }` on `enum E { A, B }` reported
  "missing `A`, `B`" instead of "missing `B`".
- Fix: filter compares `key.starts_with("{variant}:")`.
- Tests: `missing_variants_are_named` strengthened (asserts `Circle` not in
  message), new `missing_bare_variant_is_named_alone` in `tests/match.rs`.

## F-8002 (P2, FIXED) — VM integer overflow used E0401, interpreter E0302

- Where: `src/vm.rs` binary/unary overflow sites (5 + 1).
- Fix: `runtime_error("E0302", "Integer overflow")`, matching the
  interpreter exactly (division by zero already matched at E0301).
- Tests: new `vm_integer_overflow_uses_the_interpreter_code` (+*, -, unary,
  INT_MIN/-1, all with spans); `folding_never_hides_runtime_errors` updated.
- Docs: `docs/TURCH_VM_COMPATIBILITY.md` and
  `docs/TURCH_BYTECODE_SPECIFICATION.md` overflow rows corrected
  (previously documented E0401 as an intentional difference).

## F-8003 (P3, FIXED) — No float exponent literals

- `1e30` / `1.5e-3` were parse errors ("found identifier").
- Fix (`src/lexer.rs`): optional exponent part in `lex_number`, guarded by
  the existing tuple-index rule (`t.0` unaffected, ranges unaffected);
  malformed exponent → E0004. Out-of-range magnitudes keep the existing
  float-literal semantics (parse to infinity; `json.stringify` rejects
  non-finite values with E0336 — an initially-added finite check was
  reverted for breaking that established, tested behavior).
  Backward compatible: previously-error inputs only.
- Tests: `float_exponent_literals` in `tests/lexer.rs`.
- Docs: language specification literal list updated.

## F-8004 (P3, OPEN) — Immediate call of a call result is unparseable

- `make()()` → E0101 "Expected `)` after the call arguments, found `(`".
- Binding the result first works (`let f = make()` then `f()`), so closures
  themselves are sound; the call-postfix grammar does not chain.
- Disposition: documented limitation (Phase 23 PARTIAL). Grammar extension
  is a deliberate language change, not risked in a hardening mission whose
  mandate is correctness over surface area.

## F-8005 (P3, OPEN, documented) — Module structs/enums are not exported

- Spec states module structures/enums are not exported; construction via
  alias (`s.Point { ... }`) is rejected at parse level (E0101) rather than
  with a dedicated semantic diagnostic. Cross-module field typing is
  enforced for values created inside the defining module.
- Disposition: accepted limitation (Phase 08 PARTIAL); diagnostic quality
  could be improved with a dedicated E-code.

## F-8006 (P3, OPEN) — No editor integration shipped

- No `.vscode/`, grammar, snippets, or extension in repo. LSP must be
  launched manually per editor docs (Phase 49 PARTIAL).

## F-8007 (P3, OPEN) — No project scaffolding command

- `turch new` is an unknown command. `examples/project/` serves as the
  manual scaffold (Phase 57 PARTIAL).

## F-8008 (P2, DOCUMENTED) — No CPU/time resource bound

- `while true {}` runs until killed externally. Guards exist for call
  depth (32), nesting (32), parser recovery (20), and `string.repeat`
  (64 MiB result cap, probed). No wall-clock or instruction budget
  (Phase 72 PARTIAL). This is the documented no-sandbox model; do not run
  untrusted TURCH code.

## F-8009 (P3, OPEN) — OS error strings are locale-dependent

- `io.read_file` on a missing file returns `Err("<OS message> (os error 2)")`
  whose text follows the host locale (observed Turkish on the audit
  machine). Codes are stable; message text is not portable. Acceptable for
  stdlib `Err(String)` surface, noted for API design (Phase 35).

## F-8010 (P3, OPEN) — `time.elapsed_millis(start)` API shape

- Signature is `elapsed_millis(start: Int) -> Int` (millis since `start`,
  typically a previous `elapsed_millis(0)`-style stamp). Workable but
  undiscoverable; there is no monotonic-now primitive with a clearer name.
  Phase 39 PARTIAL.

## Negative results (checked, no defect)

- Parser: 200-deep nesting, unterminated constructs, stray tokens, BOM,
  semicolons — all clean diagnostics, no panics/hangs (exit 1, not 101).
- Scope: shadowing, forward references, block leakage, top-level capture —
  all conform to spec.
- Generics/traits: nested substitution, multi-bounds (E0256), associated
  types in impl signatures, `dyn` calls — conform.
- Modules: diamond loads once, alias conflict E0207, cycle E0240.
- VM: folding never hides overflow/div-zero; nested-loop break parity;
  `.tbc` output deterministic (SHA-256 equal across builds).
- Stdlib strings: Unicode codepoint semantics correct on all probes.
- REPL/LSP/doc/lint CLI probes behave as documented; polyglot JS/TS/Python
  sample programs all execute end-to-end (42).
