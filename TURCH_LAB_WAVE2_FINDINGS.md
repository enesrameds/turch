# TURCH Second-Wave Lab - Findings

Date: 2026-12-16. Independent lab findings for the continuous second-wave mission.
This file does not repeat resolved findings; it records new evidence and tracks
unresolved items from `TURCH_LAB_50_PHASE_FINDINGS.md`.

Status vocabulary: VERIFIED, SUSPECTED, NOT REPRODUCIBLE, BLOCKED, RESOLVED.

## New findings

### W2-001 - `string.keys` and `string.array_length` type-check but do not exist at runtime

- **Severity:** MEDIUM
- **Component:** Standard library / checker
- **Location:** `src/checker.rs` lines 303-315 (`string` signatures);
  `src/interpreter.rs` only implements `json.keys` at 1956 and
  `json.array_length` at 1973.
- **Reproduction:**
  ```turch
  import string
  print(string.keys("{\"a\":1}"))
  ```
  The checker accepts the program, then the interpreter reports
  `E0336: Unknown standard library function 'string.keys'`.
  `string.array_length("[1,2]")` behaves the same way.
- **Expected:** every checker-registered stdlib function has an interpreter
  implementation (or the signature is removed).
- **Observed:** two string signatures are advertised without a runtime arm.
- **Impact:** programs pass `turch check` and fail at run time; the stdlib
  table is also wrong for users and the LSP.
- **Recommended fix:** decide whether these are `json` helpers only. Remove the
  `string` signatures, or implement them consistently; add a contract test that
  every registered stdlib signature has a dispatch arm.
- **Owner:** Ecosystem Engineer (stdlib surface), with Core for the shared
  signature table.
- **Verification:** VERIFIED on 2026-12-16 through the real CLI.

### W2-002 - `turch deps --check` ignores dependencies added to the manifest

- **Severity:** MEDIUM
- **Component:** Package manager
- **Location:** `src/package.rs` `verify_lock` lines 205-233; `src/cli.rs`
  `deps_command` line 1322.
- **Reproduction:** create a project with dependency `one`, run `turch deps`
  (lock written), add `dependency two = "two"` to `turch.pkg`, then run
  `turch deps --check`.
- **Expected:** drift or a request to re-lock, because the manifest now has a
  dependency absent from the lock.
- **Observed:** `Dependencies are up to date.` and exit 0.
- **Impact:** CI can pass with a stale lock that does not describe the
  manifest; a later consumer of the lock will omit the new dependency.
- **Recommended fix:** re-resolve the manifest during `--check` and compare the
  resolved name/path set with the lock, not only the hashes of recorded
  entries. Add added/removed/renamed dependency cases.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED on 2026-12-16.

### W2-003 - `turch check --vm` silently ignores `--vm`

- **Severity:** LOW
- **Component:** CLI
- **Location:** `src/cli.rs` lines 72 and 106-116: `use_vm` is computed, but
  the `check_only` branch calls `check_file` without it.
- **Reproduction:** `turch check --vm file.turch` prints
  `Checked ...: no issues found.` and exits 0.
- **Expected:** either reject `--vm` for `check` (usage error) or perform a VM
  compile/validation.
- **Observed:** the flag is accepted and has no effect.
- **Impact:** a user can believe VM-only errors were checked when they were not.
- **Recommended fix:** reject unsupported flags explicitly, or wire `check`
  to `compile_vm` when `--vm` is present. Add a CLI test.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED on 2026-12-16.

### W2-004 - A UTF-8 BOM shifts diagnostic columns by one

- **Severity:** LOW
- **Component:** Diagnostics / lexer
- **Location:** lexer BOM skip at `src/lexer.rs` lines 10-15; column
  calculation at `src/diagnostics.rs` lines 133-152.
- **Reproduction:** the same first-line type error, with and without a BOM:
  ```text
  bom=False --> bom0.turch:1:14
  bom=True  --> bom1.turch:1:15
  ```
  The BOM is one scalar value in the column count and also appears in the
  rendered snippet.
- **Expected:** the BOM is an encoding marker, not a visible source column;
  both files report column 14 and the snippet does not contain the BOM.
- **Observed:** column 15 and a BOM-prefixed snippet.
- **Impact:** editor/compiler positions disagree for BOM-prefixed files, which
  are common on Windows.
- **Recommended fix:** strip the BOM before lexing or exclude it from column
  and snippet calculations; add a diagnostic-position regression test.
- **Owner:** Core Engineer.
- **Verification:** VERIFIED on 2026-12-16.

### W2-005 - `io.write_file` success shape is inconsistent with `io.read_file`

- **Severity:** LOW
- **Component:** Standard library
- **Location:** `src/interpreter.rs` lines 1468 (`io.write_file`) and 1476
  (`io.read_file`); `src/checker.rs` signatures.
- **Observed:** `io.write_file(path, text)` returns `Ok(0)` regardless of bytes
  written; `io.read_file(path)` returns `Ok(content)`.
- **Expected:** a meaningful success value (bytes written) or a uniform
  `Result[..., String]` shape.
- **Impact:** callers cannot use the value to verify a write; it is API noise.
- **Recommended fix:** return the byte count or a unit-like success value, and
  document it. This is an interface decision for the stdlib owner.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED `Ok(0)` behavior; the shape is a design judgement.

### W2-006 - The project example depends on CWD and exits 0 after printing an `Err`

- **Severity:** LOW
- **Component:** Examples / documentation
- **Location:** `examples/project/src/main.turch` lines 9 and 29-30 (CWD-relative
  `data/...` paths).
- **Reproduction:** from the repository root,
  `turch run examples/project/src/main.turch` prints
  `Err("... os error 3")` and exits 0. From `examples/project`, it prints the
  report and `Ok(0)`.
- **Expected:** the example either resolves data relative to its source/project
  or documents/requires the project directory. A failed top-level operation
  should not look like success.
- **Observed:** relative `io` paths are process-CWD-relative; an unhandled
  `Err` is a value, so the process exits 0.
- **Impact:** copy-pasted commands appear to succeed while doing nothing; the
  example's documented workflow is fragile.
- **Recommended fix:** document the required working directory prominently or
  make the example fail with a nonzero exit on `Err`; consider path helpers
  relative to the source file.
- **Owner:** Ecosystem Engineer (example), with Core for path semantics if
  changed.
- **Verification:** VERIFIED on 2026-12-16. Running from the project directory
  regenerated `data/summary.txt` with identical 27-byte content; this was a
  program side effect, recorded here for transparency.

### W2-007 - Ecosystem-reported cross-module runtime failure was not reproduced

- **Severity:** INFORMATIONAL
- **Component:** Modules / runtime
- **Reported by:** `TURCH_ECOSYSTEM_50_PHASE_REPORT.md` item 5
  ("cross-module calls inside a module: checker accepts, runtime E0308").
- **Attempt:** `nested.turch` defines `double`; `helper.turch` imports `nested`
  and calls `nested.double`; `main.turch` imports `helper` and calls
  `helper.quadruple`. The program ran and printed `20`.
- **Result:** NOT REPRODUCIBLE with a transitive helper module. The report does
  not include an exact file pair, so the original case may have been fixed or
  may involve a different shape.
- **Recommended follow-up:** Ecosystem should attach the exact source if the
  failure is still observed.

### W2-008 - New Core AST printer passes independent round-trip validation

- **Severity:** INFORMATIONAL
- **Component:** Compiler / tooling
- **Location:** `src/pretty.rs`, `pub fn print(&Program) -> String`; exposed at
  `turch::pretty::print`.
- **Verification:** lab test `lab/tests/pretty_roundtrip.rs` compiles 14
  construct-heavy programs, prints, re-compiles the printed source, prints
  again, and asserts idempotence. All pass. Core's own file has 6 unit tests
  (the 50-phase note said 5; a minor count drift).
- **Assessment:** RESOLVED for the validated corpus; this is a useful foundation
  for the ecosystem formatter.

## Carried-forward register (re-tested after Core's fixes)

| Prior ID | Issue | Current status | New evidence |
| --- | --- | --- | --- |
| LAB50-001 | VM `for` counter aliases the visible loop variable | **FIXED / verified** | Interpreter `0,1`; VM now also `0,1` |
| LAB50-002 | Debug CLI stack overflow before `E0303` | **FIXED / verified** | Debug CLI now reports `E0303` |
| LAB50-003 | Lockfile breaks on spaces in dependency paths | **FIXED / verified** | `package_regressions.rs` space-path lock round-trip passes |
| LAB50-004 | `turch.pkg` rejects UTF-8 BOM | **FIXED / verified** | `Manifest::parse` strips U+FEFF; regression passes |
| LAB50-005 | `math.lcm` misses 2^63 overflow | **FIXED / verified** | `lcm(MIN, 1)` now reports `E0302` |
| LAB50-006 | Limitation docs contradict implementation | VERIFIED open | `COMPILER_LIMITATIONS.md` still says no generics/REPL, etc. |
| LAB50-007 | Package graph not used by imports | **FIXED / verified** | `deps` + `run` on a temp package prints `42` |
| LAB50-008 | No CI / cross-platform verification | DEFERRED | Core reports it as Ecosystem-owned |
| LAB50-009 | Runtime-dependent tests silently skip | **MITIGATED** | `tests/toolchains.rs` reports missing runtimes; strict only with `TURCH_REQUIRE_TOOLCHAINS` |
| LAB50-010 | Int map iteration is lexicographic | **FIXED / verified** | `-1, 2, 10` |
| LAB50-011 | `turch help` omits commands | **FIXED / verified** | No supported command is missing |
| LAB50-012 | LSP unbounded `Content-Length` | **FIXED / verified by test** | 16 MiB cap in `src/lsp.rs`; oversized-header test exists |
| LAB50-013 | Non-Bool `test_*` silently ignored | **FIXED / verified** | `E0300: Test function 'test_bad' must return Bool` |
| LAB50-014 | Formatter normalizes CRLF | INFORMATIONAL | Behavior documented |
| LAB50-015 | IR-001 / IR-002 | RESOLVED | Both regression tests pass |
| LAB50-016 | VM not faster than interpreter | INFORMATIONAL | Re-measured earlier in the session |
| LAB50-017 | Suite health | INFORMATIONAL | 687 production tests passed at last run |

## Recommendation tracking

| Recommendation | Owner | State |
| --- | --- | --- |
| IR-001 assertion fix | Core | ACCEPTED / FIXED |
| IR-002 negative `json.at` | Ecosystem | ACCEPTED / FIXED |
| README stale status | Ecosystem | ACCEPTED / FIXED |
| `COMPILER_LIMITATIONS` refresh | Ecosystem | DEFERRED / still stale |
| VM loop-counter fix | Core | ACCEPTED / FIXED |
| Debug stack safety | Core | ACCEPTED / FIXED |
| Lockfile format | Ecosystem | OPEN |
| Manifest BOM | Ecosystem | OPEN |
| Help command list | Ecosystem | ACCEPTED / FIXED |
| LSP message cap | Ecosystem | ACCEPTED / FIXED |
| Package/import search path | Core + Ecosystem | ACCEPTED / FIXED in Core |
| CI matrix | Ecosystem / process | DEFERRED |
| Explicit runtime-test skips | Both | MITIGATED (strict env gate available) |
| Int map ordering | Core | ACCEPTED / FIXED |
| Non-Bool `test_*` diagnostic | Core | ACCEPTED / FIXED |

## New design question: associated functions called through an instance

- **Severity:** LOW / SUSPECTED design inconsistency (not a confirmed defect).
- **Observed:** `let s = S { n: 0 }; s.make()` is accepted, the receiver is
  ignored, and `S.make()` runs. This holds for inherent impls and for trait
  associated functions. Rust rejects it; Python permits class methods on
  instances.
- **Evidence:** lab test
  `lab/tests/core_live_traits.rs::associated_function_called_through_an_instance_is_currently_allowed`
  pins the current behavior (`print(s.make().n)` -> `1`).
- **Why suspected:** Core's own progress note says an associated function
  called as a method is `E0249`, which may describe only the `dyn Trait` path.
  No specification text was found that decides the concrete-instance case.
- **Recommended action:** document the rule, or reject the call for consistency
  with `dyn` and Rust. Owner: Core.

