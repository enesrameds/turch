# TURCH 50-Phase Independent Lab - Findings

Every finding includes an identifier, severity, component, location,
reproduction evidence, expected/observed behavior, impact, recommendation,
owner, and verification status.

Status vocabulary: VERIFIED, SUSPECTED, NOT REPRODUCIBLE, BLOCKED, RESOLVED.
"VERIFIED" means the behavior was reproduced or read directly from source;
potential impact that was not measured is called out separately.

## Summary

| ID | Severity | Component | Status |
| --- | --- | --- | --- |
| LAB50-001 | HIGH | VM | VERIFIED (open) |
| LAB50-002 | MEDIUM | Interpreter / CLI | VERIFIED (open) |
| LAB50-003 | MEDIUM | Package manager | VERIFIED (open) |
| LAB50-004 | MEDIUM | Package manager | VERIFIED (open) |
| LAB50-005 | MEDIUM | Standard library | VERIFIED (open) |
| LAB50-006 | MEDIUM | Documentation | VERIFIED (open) |
| LAB50-007 | MEDIUM | Package/import integration | VERIFIED (open) |
| LAB50-008 | MEDIUM | Test infrastructure | VERIFIED (open) |
| LAB50-009 | MEDIUM | Test infrastructure | VERIFIED (open) |
| LAB50-010 | LOW | Interpreter | VERIFIED (open) |
| LAB50-011 | LOW | CLI | VERIFIED (open) |
| LAB50-012 | LOW | LSP | SUSPECTED |
| LAB50-013 | LOW | CLI / test runner | VERIFIED (open) |
| LAB50-014 | INFORMATIONAL | Formatter | VERIFIED (behavior) |
| LAB50-015 | INFORMATIONAL | Integration | RESOLVED |
| LAB50-016 | INFORMATIONAL | Performance | VERIFIED (observation) |
| LAB50-017 | INFORMATIONAL | Test suite | VERIFIED |

No CRITICAL findings. No suspected issue is presented as confirmed.

---

## LAB50-001 - VM `for` loop uses the visible variable as its counter

- **Severity:** HIGH
- **Component:** Bytecode VM
- **Location:** `src/vm.rs`, `Stmt::For` compilation (lines 275-310); reference
  semantics in `src/interpreter.rs` lines 428-477.
- **Reproduction:**
  ```turch
  for i in 0..2 {
      print(i)
      i = 99
  }
  ```
  `turch run loop.turch` prints `0 1`; `turch run --vm loop.turch` prints `0`.
  A second case, `for i in 0..4 { print(i); i = i + 1 }`, gives interpreter
  `0 1 2 3` and VM `0 2`.
- **Expected:** the loop variable is a fresh `Int` binding per iteration
  (`website/content/language-reference.html` lines 426-427); assigning to it
  must not change the iteration sequence.
- **Observed:** the VM stores the counter in the same slot as the visible
  variable, so body assignment changes the counter.
- **Impact:** silent wrong output for a program the VM accepts. This violates
  the VM compatibility promise ("identical output") and is not caught by the
  fixed parity corpus.
- **Recommended fix:** keep the counter in a hidden VM variable (like
  `$vm_end_N`), bind a fresh visible variable each iteration, and add parity
  cases for assignment, increment, and `continue`.
- **Owner:** Core Engineer.
- **Verification:** VERIFIED on 2026-12-16. Lab regression tests are in
  `lab/tests/vm_divergence.rs` (two ignored until fixed).

## LAB50-002 - Debug CLI overflows the native stack before the 32-frame guard

- **Severity:** MEDIUM
- **Component:** Interpreter / CLI
- **Location:** `src/interpreter.rs` `MAX_CALL_DEPTH` (line 12), call paths
  (lines 1794-1860); `src/cli.rs` `main` (line 17).
- **Reproduction:**
  ```turch
  fn down(n: Int) -> Int {
      return down(n + 1)
  }
  print(down(0))
  ```
  The debug binary exits with `-1073741571` (`0xC00000FD`) and
  `thread 'main' has overflowed its stack`. The release binary reports
  `E0303: Maximum function call depth exceeded`.
- **Expected:** the documented 32-call limit produces `E0303` in every build.
- **Observed:** debug frames consume enough of the main-thread stack to crash
  before the limit is reached.
- **Impact:** development builds crash instead of diagnosing; the safety
  boundary is not actually enforced on the process stack. Release is safe.
- **Recommended fix:** run the interpreter on a dedicated large-stack thread,
  or make the depth limit adaptive to the measured stack budget. Add a
  process-level test using the real binary.
- **Owner:** Core Engineer.
- **Verification:** VERIFIED on 2026-12-16.

## LAB50-003 - Lockfile cannot represent dependency paths containing spaces

- **Severity:** MEDIUM
- **Component:** Package manager
- **Location:** `src/package.rs`, `lock_text` lines 180-191 and `verify_lock`
  lines 205-233.
- **Reproduction:** create a dependency directory named `my dependency`, run
  `turch deps`, then `turch deps --check`. The lock line is
  `package helper \\?\C:\...\my dependency <hash>` and the check fails with
  `Malformed hash in lock line`, exit 2.
- **Expected:** the lock round-trips any valid path.
- **Observed:** whitespace splitting treats the path as several fields.
- **Impact:** common Windows profile paths (`C:\Users\First Last\...`) break
  the package workflow. Absolute paths also make the lock machine-specific
  (inference from the format; not tested across machines).
- **Recommended fix:** structured/escaped lock format, or parse name and hash
  from the ends and keep the middle as the path. Add space-path tests.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED on 2026-12-16. Lab regression in
  `lab/tests/package_regressions.rs` (ignored until fixed).

## LAB50-004 - `turch.pkg` rejects a UTF-8 BOM

- **Severity:** MEDIUM
- **Component:** Package manager
- **Location:** `src/package.rs`, `Manifest::parse` lines 33-64.
- **Reproduction:** write `name = app` with a UTF-8 BOM and run `turch deps`.
- **Expected:** the manifest loads (the TURCH lexer already accepts a BOM).
- **Observed:** `Line 1: unknown key '﻿name'`, exit 1.
- **Impact:** manifests saved by common Windows editors are unusable.
- **Recommended fix:** strip `\u{feff}` before parsing; add a regression test.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED on 2026-12-16. Lab regression in
  `lab/tests/package_regressions.rs` (ignored until fixed).

## LAB50-005 - `math.lcm` misses overflow when the magnitude is 2^63

- **Severity:** MEDIUM
- **Component:** Standard library
- **Location:** `src/interpreter.rs`, `("math", "lcm")` lines 1412-1428.
- **Reproduction:**
  ```turch
  import math
  print(math.lcm(-9223372036854775807 - 1, 1))
  ```
- **Expected:** `E0302` integer overflow (the true lcm is 2^63, outside `Int`).
- **Observed:** `-9223372036854775808`; `math.lcm(MIN, MIN)` also returns
  `MIN`. `math.lcm(MIN, 3)` correctly reports `E0302`.
- **Cause:** the `u64` gcd is cast with `x as i64` before `checked_div`, so
  2^63 becomes `i64::MIN` and the overflow check is bypassed.
- **Impact:** a wrong numeric result in the checked-arithmetic model.
- **Recommended fix:** do the lcm magnitude in `u128` (or checked `u64`) and
  convert with `i64::try_from`, reporting `E0302` on failure.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED on 2026-12-16.

## LAB50-006 - Documentation contradicts implemented behavior

- **Severity:** MEDIUM
- **Component:** Documentation
- **Locations:**
  - `COMPILER_LIMITATIONS.md:32` - "No generics and no user-defined traits".
  - `COMPILER_LIMITATIONS.md:42` - enums cannot carry payloads / no match.
  - `COMPILER_LIMITATIONS.md:49` - no type aliases.
  - `COMPILER_LIMITATIONS.md:139` - VM runtime errors have no span.
  - `COMPILER_LIMITATIONS.md:150` - no REPL/LSP/package manager.
  - `COMPILER_LIMITATIONS.md:166` - `system.args` always empty (it now returns
    CLI arguments).
  - `TURCH_VM_COMPATIBILITY.md:49` - VM division by zero is `E0401` (actual:
    `E0301` with a span).
  - `TURCH_LANGUAGE_SPECIFICATION.md:257` - maps cannot be iterated (the
    interpreter iterates map keys).
- **Expected:** limitation documents describe the current tree.
- **Observed:** statements that were true for the original beta are stale
  after later implementation work.
- **Impact:** users and agents make wrong decisions; real limitations are
  hidden among fixed ones.
- **Recommended fix:** regenerate the limitations page from the backend/CLI
  matrices, correct the VM error table, and add a documentation assertion test.
- **Owner:** Ecosystem Engineer (docs); Core Engineer for VM error codes.
- **Verification:** VERIFIED by direct reads on 2026-12-16. `README.md` has
  already been corrected by its owner.

## LAB50-007 - Package resolution does not feed import resolution

- **Severity:** MEDIUM
- **Component:** Package/compiler integration
- **Location:** `src/lib.rs` `load_source` module lookup (lines 123-182);
  `src/package.rs` resolution; `turch deps` CLI.
- **Reproduction:** a temp project with `turch.pkg`
  `dependency helper = "helper"`, a resolved `helper/` package, and
  `main.turch: import helper`. `turch deps` succeeds; `turch run main.turch`
  fails with `E0241 Module 'helper' not found`, because the compiler only
  looks for `helper.turch` next to the source.
- **Expected:** either resolved dependencies are visible to `import`, or the
  disconnect is stated where `deps` is documented.
- **Observed:** the package graph is inert for compilation.
- **Impact:** the package manager cannot actually supply code to a program;
  users must copy dependency sources next to the entry file.
- **Recommended fix:** define a module search path derived from the resolved
  package graph/workspace and pass it to the loader; or explicitly scope
  `deps` to lock/verification only in the docs.
- **Owner:** Core Engineer (module loader) with Ecosystem Engineer (packages).
- **Verification:** VERIFIED on 2026-12-16.

## LAB50-008 - No CI and no cross-platform execution

- **Severity:** MEDIUM
- **Component:** Test infrastructure / process
- **Location:** repository root; no CI configuration.
- **Evidence:** only Windows 11 was executed; `cargo test` passed 681 tests
  there. Path handling, line endings, executable suffixes, and Python discovery
  are platform-sensitive.
- **Expected:** automated checks on at least Windows and one Unix-like system.
- **Observed:** manual Windows-only runs.
- **Impact:** Linux/macOS regressions are invisible; the MSRV (1.75 declared in
  `Cargo.toml`) is unverified on this toolchain.
- **Recommended fix:** a CI matrix running `cargo fmt --check`, `cargo check`,
  and `cargo test`, with optional Node/Python/gcc jobs.
- **Owner:** Ecosystem Engineer (developer workflow).
- **Verification:** VERIFIED absence; cross-platform behavior is BLOCKED.

## LAB50-009 - Runtime-dependent tests silently pass when toolchains are absent

- **Severity:** MEDIUM
- **Component:** Test infrastructure
- **Location:** `tests/polyglot.rs` (`node_available` line 444,
  `python_bin` 669, `tsc_available` 887), `tests/backend_diff.rs` (64-70),
  `tests/c_backend.rs` (78-128).
- **Evidence:** missing Node/Python/tsc/gcc causes an early `return`, which the
  harness records as `ok`, not ignored or failed.
- **Expected:** skipped layers are visible in the test result.
- **Observed:** a green run can execute no C, WASM, JS, TS, or Python tests.
- **Impact:** false confidence on machines without the runtimes.
- **Recommended fix:** use `#[ignore = "requires ..."]` or an explicit
  environment gate, and require the runtimes in CI.
- **Owner:** Core and Ecosystem test owners.
- **Verification:** VERIFIED by source inspection.

## LAB50-010 - Int map iteration is lexicographic, not numeric

- **Severity:** LOW
- **Component:** Interpreter
- **Location:** `src/interpreter.rs` lines 488-503 (sort key
  `format!("{value:?}")`).
- **Reproduction:**
  ```turch
  let m = Map[10: "a", 2: "b", -1: "c"]
  for k in m { print(k) }
  ```
  prints `-1, 10, 2`.
- **Expected:** deterministic natural key order (or an explicitly documented
  order). The code comment says "Sorted by key".
- **Observed:** string ordering of debug representations.
- **Impact:** surprising iteration order for Int keys; strings and bools look
  natural.
- **Recommended fix:** define `Ord` for `MapKey` and sort by it; add Int and
  Bool key tests.
- **Owner:** Core Engineer.
- **Verification:** VERIFIED on 2026-12-16.

## LAB50-011 - `turch help` omits supported commands

- **Severity:** LOW
- **Component:** CLI
- **Location:** `src/cli.rs`, `print_help` lines 1349-1375.
- **Reproduction:** `turch help`; the dispatcher also supports `clean`,
  `native`, `backends`, `deps`, `repl`, `lint`, `lsp`, and `bridge`.
- **Expected:** all commands are discoverable.
- **Observed:** eight are missing.
- **Impact:** discoverability/UX.
- **Recommended fix:** derive help from one command table and test that every
  dispatched command appears.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED on 2026-12-16.

## LAB50-012 - Unbounded LSP body allocation from `Content-Length`

- **Severity:** LOW
- **Component:** LSP
- **Location:** `src/lsp.rs` `read_message` line 429:
  `let mut body = vec![0u8; length];`.
- **Evidence:** source inspection. A huge header allocates before any body is
  read.
- **Expected:** a bounded protocol message size with a clear error.
- **Observed (code path):** allocation is proportional to the header value.
- **Impact:** memory exhaustion from a malformed or hostile local client.
  The OOM itself was NOT reproduced (unsafe/resource-intensive).
- **Recommended fix:** cap at a documented size (for example 16 MiB), reject
  larger messages, and test the malformed header.
- **Owner:** Ecosystem Engineer.
- **Verification:** SUSPECTED impact; code path VERIFIED.

## LAB50-013 - `turch test` silently ignores non-Bool `test_*` functions

- **Severity:** LOW
- **Component:** CLI / test runner
- **Location:** `src/cli.rs` `test_command` lines 199-241 (filter at 226-233).
- **Reproduction:** a file with only
  `fn test_bad() -> Int { return 1 }` prints `No test_* functions found.` and
  exits 0.
- **Expected:** a diagnostic for a malformed test, or an explicit documented
  filter.
- **Observed:** silent skip.
- **Impact:** a green run can hide a broken test.
- **Recommended fix:** diagnose `test_*` functions whose return type is not
  `Bool`, and test the filter.
- **Owner:** Ecosystem Engineer.
- **Verification:** VERIFIED on 2026-12-16.

## LAB50-014 - Formatter normalizes CRLF to LF

- **Severity:** INFORMATIONAL
- **Component:** Formatter
- **Location:** `src/cli.rs` / formatter output path.
- **Evidence:** a CRLF file with 3 `\r` bytes had 0 after `turch fmt`.
- **Assessment:** whitespace-only by the letter of the contract, and idempotent
  on the examples, but it rewrites line endings on Windows. Not a correctness
  defect; consider preserving the dominant line ending if that matters.

## LAB50-015 - IR-001 and IR-002 are resolved

- **Severity:** INFORMATIONAL
- **Component:** Integration
- **Evidence:**
  - IR-001: `tests/polyglot.rs` asserts `isinstance(error, RuntimeError)`; the
    test passes; `TURCH_CORE_INTEGRATION_REQUESTS.md` records FIXED.
  - IR-002: `json.at` rejects negative indices via `usize::try_from`;
    `tests/stdlib.rs::json_at_rejects_negative_and_out_of_bounds_indices`
    covers `0`, `2`, `-1`, `3`, `-100`, and a non-array; the lab regression
    passes.
- **Status:** RESOLVED.
- **Note:** older integration documents may still show OPEN; they are outside
  this lab's ownership and were not edited.

## LAB50-016 - Performance observation: the VM is not faster on current workloads

- **Severity:** INFORMATIONAL
- **Component:** Performance
- **Method:** `lab-bench` release build, one warm-up + 5 measured runs,
  in-process, medians; two runs on 2026-12-16.
- **Results (median ms, run 2 / run 1):**
  | Workload | Interpreter | VM |
  | --- | ---: | ---: |
  | `arith_1m` | 386 / 390 | 394 / 428 |
  | `calls_100k` | 110 / 111 | 121 / 167 |
  | `fib_25` | 198 / 195 | 290 / 335 |
- **Observation:** the VM is at best comparable and clearly slower on
  recursive calls in these runs. The older claim that the VM wins on calls is
  not reproduced on this build/machine.
- **Caveat:** machine variance exists; these are in-process medians, not a
  controlled cross-machine benchmark. The direction is consistent across two
  runs for `fib_25`.
- **Recommended follow-up:** profile the VM dispatch/call path only after the
  HIGH semantic divergence is fixed.

## LAB50-017 - Test suite health at final verification

- **Severity:** INFORMATIONAL
- **Component:** Test suite
- **Evidence (2026-12-16):**
  - `cargo test --all-targets --no-fail-fast`: **681 passed, 0 failed,
    0 ignored**.
  - Lab crate: **45 passed, 0 failed, 4 ignored** (2 VM divergence
    regressions, 2 package regressions).
  - `cargo fmt --check`: exit 0.
  - `cargo check`: exit 0.
  - Earlier Clippy run: exit 0 with 74 library warnings (mostly
    `result_large_err`); not correctness defects.
- **Assessment:** broad and healthy, with the coverage gaps listed in the
  report (CI, cross-platform, runtime-dependent skips, LSP edge cases,
  package edges).
