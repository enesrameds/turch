# TURCH Overnight Read-Only Quality Audit

- **Auditor:** Research, Quality & Performance Engineer (independent lab)
- **Date:** 2026-12-15
- **Repository:** `C:\Users\User\Desktop\Projects\turch`
- **Scope:** test architecture, coverage, polyglot integration, consistency,
  regression quality, IR-001/IR-002 status, determinism, cross-platform risk
- **Safety:** No production source, existing test, manifest, or documentation
  file was modified during this audit. No destructive Git command was used.
  Findings were reproduced with commands, temporary files outside the
  repository, or existing tests.

## 1. Executive summary

The project is in good shape: **632 production test functions across 46 test
binaries**, all passing in the final complete run. During the audit one
JavaScript polyglot bridge test failed reproducibly; its owner fixed it before
the audit closed (`--no-fail-fast` rerun: 632/632). The audit found **one
HIGH-severity semantic divergence**: the VM's `for` loop uses the
user-visible loop variable as its counter, so assigning to that variable
inside the body silently changes how many iterations the VM runs while the
interpreter still runs the documented fresh-binding semantics.

Counts by classification (open at audit close):

| Classification | Count |
| --- | ---: |
| CRITICAL | 0 |
| HIGH | 1 |
| MEDIUM | 6 open, 1 resolved |
| LOW | 4 |
| INFORMATIONAL | 5 |

IR-001 and IR-002 are both **verified resolved** in the current tree.

## 2. Evidence base

Commands run (all read-only with respect to production files):

```text
cargo test --all-targets
cargo test --all-targets -- --list
cargo fmt --check
cargo clippy --all-targets
cargo test --manifest-path lab/Cargo.toml
cargo test --test polyglot
cargo test --test polyglot js_bridge_start_failure_is_clear -- --nocapture
cargo test --manifest-path lab/Cargo.toml --test known_defects -- --ignored
turch <cmd> on temporary files under %TEMP%
```

Environment: Windows 11 Home, i5-13400F (10 cores / 16 logical), ~32 GiB,
rustc/cargo 1.100.0, Node v22.23.5, Python 3.12.10, gcc 16.2.0.

### Final baseline

| Run | Result |
| --- | --- |
| `cargo fmt --check` | PASS (exit 0) |
| `cargo test --all-targets -- --list` | 632 tests across 46 binaries |
| `cargo test --all-targets --no-fail-fast` | **632 passed, 0 failed** (exit 0) |
| Test binaries | 46 fully green |
| Lab crate | 33 passed, 3 failed (A-12 expectation defects), 1 ignored (IR-002 regression; passes with `--ignored`) |

The JS bridge failure (`js_bridge_start_failure_is_clear`) was reproduced
alone during the audit, then fixed by its owner; the final complete rerun is
green. IR-001 and IR-002 fixes are also in the same tree.

## 3. Test architecture assessment

### 3.1 Inventory

| Area | Test files | Approx. test functions |
| --- | --- | ---: |
| Language / conformance | `language.rs`, `conformance.rs`, `integration_combinations.rs` | 32 |
| Frontend | `lexer.rs`, `parser.rs`, `frontend.rs`, `ast_invariants.rs`, `pipeline.rs` | 55 |
| Types / generics / traits | `types.rs`, `generics.rs`, `generic_bounds.rs`, `generic_structs.rs`, `generics_integration.rs`, `traits.rs`, `type_aliases.rs` | 113 |
| Matching / Option / Result | `match.rs`, `option.rs`, `errors.rs` | 45 |
| Collections / closures | `iteration.rs`, `closures.rs` | 31 |
| VM / backends | `vm.rs`, `vm_compat.rs`, `vm_validation.rs`, `vm_fuzz.rs`, `parity.rs`, `backend_capabilities.rs`, `backend_diff.rs`, `c_backend.rs` | 34 |
| Modules / stdlib / stress | `modules.rs`, `stdlib.rs`, `stress.rs`, `json.rs` | 42 |
| CLI / packaging / tooling | `cli.rs`, `cli_tools.rs`, `package.rs`, `lsp.rs`, `release.rs`, `docs.rs` | 48 |
| Polyglot | `polyglot.rs`, `polyglot_fuzz.rs`, `polyglot_types.rs`, `source_map.rs` | 120 |
| Memory prototype | `cycle_collector.rs` | 6 |
| Unit tests inside `src/` | 19 files | ~100 |

Strengths:

- Tests assert observable behavior and diagnostic codes, not private
  implementation details.
- Deterministic seeds and bounded fuzz loops (`vm_fuzz`, `polyglot_fuzz`).
- Backend claims are bound to real accept/reject behavior
  (`backend_capabilities.rs`) and real C/WASM execution when toolchains exist.
- Polyglot coverage is unusually broad (108 integration tests, plus fuzz,
  type mapping, and source maps).
- Temp directories are namespaced by process id and an atomic counter, so
  parallel test binaries do not collide.

### 3.2 Weaknesses and gaps

1. **Environment-dependent tests silently pass.** Missing Node, Python, tsc,
   or gcc causes an early `return`, not an ignored test or a failure. A CI
   machine without those runtimes reports success while executing fewer tests.
2. **No CI configuration.** There is no `.github/` workflow; the only verified
   platform is this Windows machine.
3. **LSP coverage is thin.** Three tests cover initialize, diagnostics, hover,
   definition, shutdown, and one unsupported method. Malformed framing, huge
   headers, negative positions, and didChange are not covered.
4. **REPL coverage is thin.** Unit tests only; no process-level multiline,
   EOF, or error-recovery scenario is pinned.
5. **No coverage measurement.** There is no coverage tool or report, so line
   and branch coverage are unknown; the assessment above is by test inventory
   and behavior, not instrumented coverage.
6. **Package-manager edge cases are missing.** Paths with spaces, BOM
   manifests, duplicate lock entries, and cross-machine lock portability are
   untested (two of these are confirmed defects, §5).
7. **VM parity corpus is finite.** The fixed corpus did not include mutation
   of the `for` loop variable, which is where the HIGH finding lives.
8. **The recursion-limit tests run on a 16 MiB test thread**, so they do not
   exercise the real CLI process stack where the debug build crashes (§5,
   A-02).

## 4. Coverage assessment by component

| Component | Assessment | Evidence / gap |
| --- | --- | --- |
| Lexer | STRONG | 12 integration + 8 unit + 22 frontend; random Unicode fuzz found no panic |
| Parser | STRONG | 15 integration + 8 unit + depth/error-recovery tests |
| Checker / types | STRONG | 113 generics/traits/aliases + 31 type tests |
| Interpreter | STRONG | conformance, language, integration combinations, stress |
| VM | MODERATE | 34 tests, scalar subset only; one silent divergence found |
| IR / C / WASM | MODERATE | IR 12 unit, C 8, WASM via backend diff; toolchain-dependent |
| Polyglot | STRONG but environment-dependent | 120 tests; skips without Node/Python/tsc |
| Stdlib | MODERATE | 14 stdlib + 42 JSON/module/stress; contract gaps remain |
| LSP | WEAK | 3 tests |
| REPL | WEAK | 3 unit tests |
| Package manager | MODERATE | 6 integration + 3 unit; edge cases untested |
| CLI | MODERATE | 22 tests; help output untested |
| Cross-platform | WEAK | No CI; Windows only |

## 5. Findings

Each finding states its location, observed behavior, evidence, impact,
recommendation, and owner. Owners follow `TURCH_ECOSYSTEM_PROGRESS.md`:
Core owns compiler/VM/interpreter/polyglot internals; Ecosystem owns stdlib,
CLI, tooling, packaging, and documentation.

---

### A-01 - HIGH - VM `for` loop aliases the user-visible loop variable

- **Location:** `src/vm.rs`, `Stmt::For` compilation (around lines 282-310);
  reference semantics in `src/interpreter.rs` lines 428-477.
- **Observed:** assigning to the loop variable changes the VM's iteration
  count, while the interpreter treats the variable as a fresh binding each
  iteration.
- **Minimal reproduction:**
  ```turch
  for i in 0..2 {
      print(i)
      i = 99
  }
  ```
  - interpreter: `0`, `1`
  - VM: `0`
- **Second reproduction:**
  ```turch
  for i in 0..4 {
      print(i)
      i = i + 1
  }
  ```
  - interpreter: `0 1 2 3`
  - VM: `0 2`
- **Evidence:** run through `target/debug/turch.exe run` and
  `run --vm`; both exit 0. The VM accepts the program and silently produces
  different output.
- **Specification:** `website/content/language-reference.html` lines 426-427
  state that the loop variable is a **fresh `Int` binding for each iteration**.
  `TURCH_VM_COMPATIBILITY.md` promises identical output for accepted programs.
- **Impact:** silent wrong results in a supported VM construct; the existing
  parity corpus misses it.
- **Recommended solution:** keep the loop counter in a hidden VM variable
  (like the existing `$vm_end_N`), bind the visible variable fresh each
  iteration, and add interpreter/VM parity cases for loop-variable assignment,
  increment, and `continue`.
- **Owner:** Core Engineer (VM).

---

### A-02 - MEDIUM - Debug CLI overflows the native stack before the 32-frame guard

- **Location:** `src/interpreter.rs` `MAX_CALL_DEPTH` (line 12) and call paths
  (lines 1794-1860); `src/cli.rs` `main` (line 17).
- **Observed:** unbounded recursion in a debug build crashes the process:
  ```turch
  fn down(n: Int) -> Int {
      return down(n + 1)
  }
  print(down(0))
  ```
  `target/debug/turch.exe run` exits with `-1073741571` (0xC00000FD) and
  `thread 'main' has overflowed its stack`. The release binary correctly reports
  `E0303: Maximum function call depth exceeded`.
- **Evidence:** both binaries run against the same temporary file; the debug
  failure is deterministic. Existing tests spawn a 16 MiB thread, which hides
  the default process stack.
- **Impact:** developer builds crash instead of producing the documented
  diagnostic; the "32-call safety boundary" is not actually enforced on the
  main thread. Release users are unaffected.
- **Recommended solution:** execute the interpreter on a dedicated thread with
  a known large stack (the CLI already owns process setup), or make the call
  depth adapt to the measured stack budget. Add a process-level test that runs
  the real debug binary.
- **Owner:** Core Engineer (interpreter/CLI).

---

### A-03 - MEDIUM - `turch.lock` cannot represent dependency paths containing spaces

- **Location:** `src/package.rs`, `lock_text` lines 180-191 and `verify_lock`
  lines 205-233.
- **Observed:** a dependency at `...\my dependency` is written unquoted:
  ```text
  package helper \\?\C:\...\my dependency c1f8e929d6bda9ee
  ```
  `turch deps --check` then fails with
  `Malformed hash in lock line: ...` and exit code 2.
- **Evidence:** reproduced in a temporary project with a dependency directory
  named `my dependency`; `turch deps` succeeded and wrote the lock, while
  `turch deps --check` failed.
- **Impact:** the package workflow breaks for any path with a space, including
  common Windows user-profile paths. The lock also embeds absolute canonical
  paths, which (by inspection, not tested across machines) makes it
  non-portable between machines.
- **Recommended solution:** use a structured or escaped lock format (JSON, or
  quote/escape the path), parse from both ends (`package`, name, hash, and the
  remainder as path), and add space-containing path and portability tests.
- **Owner:** Ecosystem Engineer (package manager).

---

### A-04 - MEDIUM - `turch.pkg` rejects a UTF-8 BOM

- **Location:** `src/package.rs`, `Manifest::parse` lines 33-64.
- **Observed:** a manifest beginning with the UTF-8 BOM fails with
  `Line 1: unknown key '﻿name'`.
- **Evidence:** reproduced by writing `name = app` with a BOM using
  PowerShell's default UTF-8 encoder. The TURCH lexer explicitly accepts a BOM;
  the manifest parser does not.
- **Impact:** manifests saved by common Windows editors cannot be loaded.
- **Recommended solution:** strip `\u{feff}` from the start of the manifest text
  (as the lexer does) and add a regression test.
- **Owner:** Ecosystem Engineer (package manager).

---

### A-05 - MEDIUM (RESOLVED) - JS bridge start failure reported a protocol mismatch

- **Location:** `src/polyglot/javascript.rs` worker spawn (lines 107-124) and
  handshake check (lines 843-857 before the fix); test `tests/polyglot.rs`
  lines 925-948.
- **Observed at audit time:** with `TURCH_BIN` pointing at a nonexistent
  executable, Node threw:
  `the TURCH bridge protocol is incompatible (expected 1, got undefined)`
  instead of the intended
  `cannot start the TURCH bridge (...); set TURCH_BIN ...`.
- **Evidence:** `cargo test --test polyglot js_bridge_start_failure_is_clear`
  failed during the audit; the generated module's handshake read `.protocol`
  before checking the failure object. The Python equivalent passed.
- **Impact:** misleading diagnosis for a common configuration error; a
  documented error contract was broken.
- **Fix observed:** the owner changed the handshake to check
  `if (!__handshake.ok)` first and surface its error, then test
  `__handshake.protocol !== 1` (`src/polyglot/javascript.rs` lines 850-868).
  The test now passes and the complete suite is green.
- **Owner:** Core Engineer (polyglot adapter).

---

### A-06 - MEDIUM - Documentation contradicts implemented behavior

- **Locations and contradictions:**
  - `COMPILER_LIMITATIONS.md:32` says "No generics and no user-defined
    traits"; generics and traits are implemented and tested.
  - `COMPILER_LIMITATIONS.md:42` says enums cannot carry payloads and there is
    no pattern matching; payloads, match, guards, and destructuring are
    implemented.
  - `COMPILER_LIMITATIONS.md:49` says there are no type aliases; they exist.
  - `COMPILER_LIMITATIONS.md:139` says VM runtime errors carry no source span;
    the VM now attaches spans from `Chunk::spans` (verified for `E0301` and
    `E0401`).
  - `COMPILER_LIMITATIONS.md:150` says there is no REPL, language server, or
    package manager; `turch repl`, `turch lsp`, and `turch deps` exist.
  - `README.md:172-173` says a REPL, an LSP, and a package manager are not
    implemented, while the same README's CLI table lists them.
  - `TURCH_VM_COMPATIBILITY.md:49` says VM division by zero is `E0401`; actual
    VM output is `E0301` with a span.
- **Evidence:** direct file reads plus CLI runs (`turch run --vm` on `1 / 0`
  and on overflow).
- **Impact:** users and other agents make planning decisions from stale
  statements; some limitations are documented as existing after being fixed.
- **Recommended solution:** regenerate the limitations page from the current
  backend matrix and CLI command list; add a documentation test that every
  implemented CLI command is mentioned and that VM error codes match a pinned
  table.
- **Owner:** Ecosystem Engineer (documentation), with Core Engineer for the VM
  error table.

---

### A-07 - MEDIUM - Runtime-dependent tests silently skip instead of reporting

- **Locations:** `tests/polyglot.rs` (`node_available` 444, `python_bin` 669,
  `tsc_available` 887, skip messages 461/706/903), `tests/backend_diff.rs`
  (gcc/node availability 64-70), `tests/c_backend.rs` (gcc skips 78-128).
- **Observed:** when a runtime is absent, tests `return` early and the harness
  records `ok`. There is no `#[ignore]` reason and no failure.
- **Impact:** a CI machine can report green with the C, WASM, JS, TS, or Python
  layers entirely untested.
- **Recommended solution:** mark such tests ignored with a reason, or gate them
  behind an explicit environment variable that CI sets, and run a matrix with
  the runtimes installed.
- **Owner:** Test infrastructure / both agents.

---

### A-08 - MEDIUM - No CI and no cross-platform verification

- **Location:** repository root (no `.github/`, no CI configuration).
- **Observed:** the only verified platform is Windows 11. Path handling,
  line endings, executable suffixes, and the Python discovery path are
  platform-sensitive.
- **Impact:** Linux/macOS regressions are invisible; platform behavior rests
  on code review, not execution.
- **Recommended solution:** add a CI matrix (Windows, Linux, macOS) running
  `cargo fmt --check`, `cargo check`, and `cargo test`; optionally install
  Node/Python/gcc for the integration layers.
- **Owner:** Ecosystem Engineer (developer workflow).

---

### A-09 - LOW - `turch help` omits eight supported commands

- **Location:** `src/cli.rs`, `print_help` lines 1349-1375.
- **Observed:** help lists `run`, `check`, `build`, `test`, `fmt`, `polyglot`,
  `version`, `help`. The dispatcher also supports `clean`, `native`,
  `backends`, `deps`, `repl`, `lint`, `lsp`, and `bridge`.
- **Impact:** discoverability; users cannot learn the commands from `--help`.
- **Recommended solution:** derive help from one command table and add a test
  that every dispatched command appears.
- **Owner:** Ecosystem Engineer (CLI).

---

### A-10 - LOW - LSP allocates an unbounded body from `Content-Length`

- **Location:** `src/lsp.rs`, `read_message` line 429:
  `let mut body = vec![0u8; length];`
- **Observed:** by code inspection, a malformed or hostile header can request
  an arbitrarily large allocation before any body is read.
- **Impact:** memory exhaustion from a buggy client; the LSP client is local
  and trusted, so severity is low.
- **Recommended solution:** cap message size (for example 16 MiB) and return a
  clear protocol error; add a malformed-header test.
- **Owner:** Ecosystem Engineer (LSP).

---

### A-11 - LOW - `turch test` silently ignores `test_*` functions with a non-Bool return

- **Location:** `src/cli.rs`, `test_command` lines 199-241.
- **Observed:** a file containing only
  `fn test_bad() -> Int { return 1 }` prints
  `No test_* functions found.` and exits 0.
- **Impact:** a malformed test is silently skipped; a green run can hide it.
- **Recommended solution:** report a diagnostic for `test_*` functions whose
  return type is not `Bool` (or document the filter explicitly and test it).
- **Owner:** Ecosystem Engineer (CLI).

---

### A-12 - LOW - Lab suite has three self-authored expectation defects

- **Location:** `lab/tests/stdlib_behavior.rs` lines 40, 56, 64 (created before
  the read-only audit rule; not edited during the audit).
- **Observed:** the product output is correct, the expectations are not:
  - `string.lower("İI")` is `i` + combining dot + `i` (correct Unicode), not
    `ii`.
  - collections render as `[2, 4, 6, 8]` with spaces.
  - `json.get/at` return `Result[String, String]`, so values print as
    `Ok("1")`, not `Ok(1)`.
- **Impact:** the lab suite is red on three tests even though no product defect
  exists. It must not be read as a TURCH failure.
- **Recommended solution:** correct those three assertions after the audit;
  the product behavior should not change.
- **Owner:** Lab.

---

### A-13 - INFORMATIONAL - IR-001 and IR-002 are resolved

- **IR-001:** `tests/polyglot.rs` now asserts
  `isinstance(error, RuntimeError)`; the test passes.
- **IR-002:** `src/interpreter.rs` now uses `usize::try_from(index)` and rejects
  negatives; `json.at("[10,20,30]", -1)` returns
  `Err("Index -1 is out of bounds")`. A regression test was added at
  `tests/stdlib.rs:266` (`json_at_rejects_negative_and_out_of_bounds_indices`).
- **Note:** `TURCH_LAB_INTEGRATION_REQUESTS.md` still says OPEN because this
  read-only audit did not edit non-audit files. It should be synchronized by its
  owner.

---

### A-14 - INFORMATIONAL - VM source spans now exist

The VM attaches spans from the failing instruction. Observed:

```text
error[E0301]: Division by zero
  --> main.turch:1:7
error[E0401]: VM integer overflow
  --> main.turch:1:7
```

Documentation claiming otherwise is stale (A-06).

---

### A-15 - INFORMATIONAL - Documented limitations that are not bugs

- Float literals have no exponent syntax; this is explicitly documented.
- The `i64::MIN` literal cannot be written directly; documented.
- Reference cycles leak under `Rc<RefCell<...>>`; documented.
- No sandbox, CPU, or memory limits; documented by design.
- The VM rejects composites, closures, enums, imports, and nested shadowing
  with `E0400`; bound to the capability matrix.

---

### A-16 - INFORMATIONAL - Fuzzing found no frontend panic

During this audit, 300 random Unicode files were run through `turch check`,
and 100 files each through `build`, `lint`, and `fmt` (400 more runs). Exit
codes were 0 or 1 as expected; **zero panics**. The lab's separate deterministic
fuzz suites (2,500 random/mutated inputs) also found no panic.

### A-17 - INFORMATIONAL - Clippy reports size/style warnings, no errors

`cargo clippy --all-targets` exits 0. The library generates 74 warnings,
dominated by 59 `result_large_err` warnings (the `Err` side is
`Vec<Diagnostic>` and `Diagnostic` is a large struct). Others are redundant
closures, identity maps, and needless borrows. These are not correctness bugs;
the large error type is a possible allocation/move cost worth measuring before
changing. No `unsafe` was reported.

## 6. IR tracking

| Request | Owner | Status | Evidence |
| --- | --- | --- | --- |
| IR-001 - polyglot exception assertion | Core | **RESOLVED** | `py_turch_errors_are_catchable_exceptions` passes with `isinstance` |
| IR-002 - negative `json.at` index | Ecosystem | **RESOLVED** | CLI returns `Err` for -1/-2; `tests/stdlib.rs:266` regression passes |

Open findings should be routed to their owners: A-01 and A-02 are Core,
A-03/A-04/A-06/A-08/A-09/A-10/A-11 are Ecosystem, and A-07 spans both.
A-05 was fixed by Core during the audit.

## 7. Polyglot integration coverage

- **Breadth:** 108 integration tests plus fuzz, type mapping, and source-map
  tests; real Node, tsc, and Python execution on this machine.
- **Boundary review:** no shell interpolation was found; generated code embeds
  strings through JSON encoding; bridge requests are depth-limited; artifacts
  overwrite predictable paths by design; untrusted code runs with user
  permissions by design (`POLYGLOT_SECURITY_BOUNDARIES.md`).
- **Issue found and resolved during the audit:** A-05, misleading JS bridge
  startup error (now covered by a passing test).
- **Coverage gap:** tests skip silently when runtimes are absent (A-07), and
  malformed LSP input is outside the polyglot suite.

## 8. Determinism and isolation

- Polyglot, module, package, generic, and audit tests use process-id plus
  atomic counter temp directories and clean up at the end.
- Fuzz tests use fixed seeds and bounded iteration counts.
- One package unit test uses only the process id, but no sibling test shares
  that directory.
- Environment-dependent skips are the main source of non-determinism in what
  is actually executed (A-07).

## 9. Cross-platform concerns

1. No CI matrix (A-08).
2. `turch.lock` embeds absolute canonical paths and cannot round-trip paths
   with spaces (A-03).
3. Python discovery hardcodes a Windows `Python312` path before falling back
   to `PATH`; on non-Windows it relies on `python`/`python3`.
4. Tests that hardcode `C:\nonexistent\turch.exe` are guarded by `cfg!(windows)`
   in the Python test; the JS test always uses the Windows-style path but Node
   treats it as a nonexistent path on any OS, so it still tests the intended
   failure.
5. Line-ending handling (CRLF) is exercised on Windows; Linux/macOS runs are
   unverified.

## 10. Prioritized recommendations

1. **Fix A-01** (VM loop counter) and add it to the parity corpus. This is the
   only silent semantic divergence found.
2. **Fix A-02** (debug stack overflow) by giving the interpreter a known stack.
3. **Fix A-03/A-04** (lockfile paths with spaces, manifest BOM).
4. **Refresh A-06 documentation** and add doc assertions.
5. **Add CI and stop silent skips** (A-07/A-08).
6. **Improve LSP/REPL/package edge-case tests** (A-09/A-10/A-11).

## 11. Audit limitations

- No instrumented coverage tool was available, so "coverage" means behavioral
  coverage by test inventory and executed probes, not line/branch percentages.
- Only Windows was executed; Linux/macOS findings are reasoned from code and
  are labeled as such.
- The LSP allocation finding (A-10) is code inspection, not an OOM experiment.
- Long-running, unbounded, or resource-exhaustion scenarios were not run to
  completion for safety; they are documented limitations.
- The lab suite's three expectation defects (A-12) were intentionally left
  unedited under the read-only rule.

## Appendix - Reproductions

```powershell
# A-01: VM loop-variable divergence
# file: loop.turch
for i in 0..2 {
    print(i)
    i = 99
}
.\target\debug\turch.exe run loop.turch      # 0, 1
.\target\debug\turch.exe run --vm loop.turch # 0

# A-02: debug recursion crash
# file: rec.turch
fn down(n: Int) -> Int {
    return down(n + 1)
}
print(down(0))
.\target\debug\turch.exe run rec.turch        # stack overflow (0xC00000FD)
.\target\release\turch.exe run rec.turch      # E0303

# A-05: JS bridge startup error (was failing, now fixed and passing)
cargo test --test polyglot js_bridge_start_failure_is_clear -- --nocapture

# IR-002: now fixed
# import json
# print(json.at("[10,20,30]", -1))  -> Err("Index -1 is out of bounds")
```
