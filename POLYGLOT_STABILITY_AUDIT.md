# TURCH Polyglot Stability & Compatibility Audit

Date: 2026-12-12
Scope: polyglot subsystem, JavaScript/TypeScript/Python adapters, bridge
Verdict: stable for the documented subset. Six real defects were found and
fixed, each with a regression test. No architecture was rewritten.

## 1. Verified baseline (Phase A)

Environment: Windows 11, Intel i5-13400F, rustc/cargo 1.100.0, Node v22.23.5,
tsc 5.8.3, Python 3.12.10.

| Command | Result |
| --- | --- |
| `cargo fmt --check` | 0, clean |
| `cargo check` | 0, no warnings |
| `cargo test` | 0, 204 passed, 0 failed, 0 ignored (4.8 s) |
| `cargo test --test polyglot` | 0, 57 passed (2.9 s) |
| `cargo build --release` | 0 |
| `node website/build.mjs` | 0 |
| `node website/test-demo.mjs` | all checks passed |

The baseline claims in the project reports were accurate at the start of this
audit: 204 tests, 57 polyglot integration tests, real Node and Python
execution.

After the fixes below the suite is **216 passed, 0 failed, 0 ignored**
(`cargo test`, verified at the end of this audit).

## 2. Issues discovered and fixed

Every fix has a regression test; no test was weakened.

### F1 - Call error reported the wrong host line (HIGH, fixed)

A runtime error inside a TURCH function called from the host was mapped with
the first hoisted function's line, so a second function's error pointed at the
first function. The adapter now emits `__turchHoistedLines`, an exact
generated-line-to-host-line map, and `__turchFailure` uses it.

Before: `multifn.js:3`. After: `multifn.js:7` (the actual failing line).
Test: `js_call_error_maps_to_the_function_body_line`.

### F2 - Blank lines inside a block became `E0508` (HIGH, fixed)

Mixed-mode segmentation preserved line alignment only for non-blank lines. A
blank line inside a TURCH block was classified on its own and reported as
ambiguous. Blank lines now stay pending with the following statement.
Tests: `blank_lines_stay_with_the_following_statement`, plus the multi-function
JavaScript test.

### F3 - Cyclic host values produced a raw `TypeError` (MEDIUM, fixed)

`JSON.stringify` threw `Converting circular structure to JSON` with a stack in
generated code. The generated `__turchSend` now catches serialization failures
and throws `<file>:<line>: host value cannot be serialized as JSON (circular
reference?)`.
Test: `js_cyclic_host_value_is_a_clear_error`.

### F4 - Unconvertible TURCH return values became `undefined` (MEDIUM, fixed)

A TURCH function returning a closure produced `undefined` in JavaScript and
Python without explanation. Both adapters now raise an explicit error using the
bridge's `unconvertible` list: `TURCH function double returned a value that
cannot cross the bridge: function values cannot cross the bridge yet`.
Tests: `js_closure_export_is_rejected_explicitly`,
`py_closure_export_is_rejected_explicitly`.

### F5 - Integral floats lost their type (MEDIUM, fixed)

`Json::Float(29.0)` rendered as `29`, which parses back as an integer, so a
TURCH `Float` could arrive in Python as `int`. The JSON writer now emits `29.0`.
Test: `json::tests::floats_are_distinguished_from_integers`, plus the
round-trip fuzz test.

### F6 - Missing TURCH binary produced a raw `ENOENT` stack (LOW, fixed)

When `TURCH_BIN` points at a missing executable (for example running the
generated module manually), the host saw a `spawnSync ... ENOENT` dump. Both
adapters now report `cannot start the TURCH bridge (<path>); set TURCH_BIN to
the turch executable`.
Tests: `js_bridge_start_failure_is_clear`, `py_bridge_start_failure_is_clear`.

## 3. Regression tests added

| Test | Location |
| --- | --- |
| `js_call_error_maps_to_the_function_body_line` | `tests/polyglot.rs` |
| `js_cyclic_host_value_is_a_clear_error` | `tests/polyglot.rs` |
| `js_closure_export_is_rejected_explicitly` | `tests/polyglot.rs` |
| `py_closure_export_is_rejected_explicitly` | `tests/polyglot.rs` |
| `py_host_function_is_rejected_explicitly` | `tests/polyglot.rs` |
| `js_bridge_start_failure_is_clear` | `tests/polyglot.rs` |
| `py_bridge_start_failure_is_clear` | `tests/polyglot.rs` |
| `blank_lines_stay_with_the_following_statement` | `src/polyglot/mixed.rs` |
| `floats_are_distinguished_from_integers` | `src/polyglot/json.rs` |
| Deterministic fuzz suite (host scanning, JSON parser, JSON round trip) | `tests/polyglot_fuzz.rs` |

## 4. Verified behavior (Phases B-E)

- **Copies, not references.** A host object mutated inside TURCH was `2`
  inside TURCH and still `1` in JavaScript afterwards. No claim of shared
  identity is made anywhere.
- **Types.** Unicode strings exact; `0.1 + 0.2` gives the f64 value; booleans
  exact; empty array round-trips as `[]`; nested objects reachable with
  `a.b.c[2]`.
- **Integer limits.** `9007199254740993` is already `9007199254740992` in
  JavaScript; the bridge preserves what the host has. Ints beyond 2^53 are not
  exactly representable in JavaScript and this is documented.
- **Null.** Rejected with a mapped `E0400` ("TURCH has no null value").
- **Functions.** Host functions are rejected with a clear error; TURCH
  functions are callable from the host; repeated calls work; closures returned
  to the host are now an explicit error.
- **Depth.** A 60-level host object works; 70 levels is a mapped
  `E0400: JSON nesting exceeds 64 levels`.
- **Size.** A 100,000-element array and a 1 MB string transfer in about 73 ms
  of program time.
- **State.** TURCH variables persist across blocks and across host calls.
- **Errors.** TURCH runtime, TURCH checker (`check`), JavaScript, TypeScript,
  bridge JSON, and marker errors all reported with the original file and line;
  see `POLYGLOT_COMPATIBILITY_MATRIX.md`.

## 5. Resource lifecycle (Phase D)

- 20 repeated `polyglot run` executions produced identical output.
- No leftover `turch` or `node` processes after the runs.
- Each bridge call is a synchronous child process that exits before the host
  continues; no session survives the host process.
- Peak working set (sampled): about 11.4 MiB for the TURCH CLI process and
  31.6 MiB for Node. Child processes are not included in that sample.
- Build artifacts (`.polyglot.mjs`, `.map`, `.py`) persist next to the source by
  design.

## 6. Final validation

```text
cargo fmt --check      0
cargo check            0 (no warnings)
cargo test             216 passed, 0 failed, 0 ignored
cargo build --release  0
node website/build.mjs 0
node website/test-demo.mjs  all checks passed
```

## 7. Recommended next steps

1. A persistent bridge process per host program to remove the per-segment
   spawn cost (measured in `POLYGLOT_PERFORMANCE_REPORT.md`).
2. Host callbacks passed into TURCH as callable handles.
3. Shared mutable references, if a safe design exists; today the answer is
   explicitly no.
4. Rust/C adapters only after their research designs have prototypes.
5. Async TURCH execution, or an explicit statement that TURCH is synchronous
   inside the host.
