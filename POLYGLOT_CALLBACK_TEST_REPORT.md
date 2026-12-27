# TURCH Host Callback Test Report

Date: 2026-12-12
Build: `0.1.0-beta`, current development snapshot
Machine: Windows 11, Intel i5-13400F, Rust 1.100.0, Node v22.23.5,
tsc 5.8.3, Python 3.12.10

Every row below was executed. Callbacks are invoked by the real host runtime
(Node.js or Python), not simulated.

## 1. Summary

| Suite | Tests | Result |
| --- | ---: | --- |
| Library unit tests | 71 | PASS |
| `tests/polyglot.rs` (integration, real Node and Python) | 77 | PASS |
| `tests/polyglot_fuzz.rs` | 4 | PASS |
| `tests/audit.rs` | 18 | PASS |
| `tests/cli.rs` | 9 | PASS |
| `tests/cli_tools.rs` | 4 | PASS |
| `tests/docs.rs` | 3 | PASS |
| `tests/language.rs` | 30 | PASS |
| `tests/modules.rs` | 4 | PASS |
| `tests/release.rs` | 3 | PASS |
| `tests/stdlib.rs` | 2 | PASS |
| `tests/vm.rs` | 4 | PASS |
| **Total** | **229** | **0 failed, 0 ignored** |

Commands:

```text
cargo fmt --check      clean
cargo check            clean, no warnings
cargo test             229 passed, 0 failed, 0 ignored
cargo build --release  succeeded
node website/build.mjs / test-demo.mjs   succeeded
```

## 2. Bridge callback tests (Rust, `tests/polyglot.rs`)

| Test | Requirement | Result |
| --- | --- | --- |
| `bridge_serves_host_callbacks_reentrantly` | Two callback invocations in one exec, arguments and results correct (21 -> 42, 43 -> 86), shutdown clean | PASS |
| `bridge_callback_failure_becomes_a_turch_error` | Host `ok:false` becomes `E0336` carrying the host message | PASS |
| `bridge_shutdown_request_exits_cleanly` | Shutdown response, process exits, later requests unread | PASS |

## 3. JavaScript / TypeScript callback tests

| Test | Requirement | Result |
| --- | --- | --- |
| `js_host_callback_is_invoked` | Simple, nested (`double(double(5))`), unicode, host scalar | PASS |
| `js_callback_closure_captures_host_state` | Closure over a host variable | PASS |
| `js_callback_exception_propagates` | `kaboom` reaches the host catch as `E0336` | PASS |
| `js_async_callback_is_rejected` | `async function` rejected with a clear message | PASS |
| `js_reentrant_callback_is_rejected` | TURCH call from a callback rejected explicitly | PASS |
| `ts_types_are_stripped_and_host_code_runs` | TypeScript callback signatures type-check (`tsc`) and run | PASS |
| `ts_type_error_is_reported_at_the_host_line` | Incompatible callback use gives TS2322 at the host line | PASS |

TypeScript check: an incompatible callback signature is a compile-time
TypeScript error. At runtime the callback is untyped JavaScript; the test
report does not claim runtime type safety from `tsc` alone.

## 4. Python callback tests

| Test | Requirement | Result |
| --- | --- | --- |
| `py_host_function_is_invoked_as_callback` | `helper`, nested `helper(helper(5))`, unicode | PASS |
| `py_callback_exception_propagates` | `ValueError("kaboom")` visible in the error | PASS |
| `py_async_callback_is_rejected` | `async def` rejected with a clear message | PASS |

## 5. Manual probes (recorded in the audit log)

```text
JS  double(21) -> 42, double(double(5)) -> 20, greet("dünya ✓") -> Hello dünya ✓
PY  double(21) -> 42, double(double(5)) -> 20, greet("dünya ✓") -> Hello dünya ✓
JS exception:  caught: jscb_err.js:13:13: TURCH error[E0336]: Host callback failed: kaboom
JS async:      Async host callback `later` is not supported
JS reentrant:  ... TURCH error[E0336]: Host callback failed: ... reentrant TURCH call ...
After failures, the next segment ran: after: 6
```

## 6. Bugs found and fixed during this phase

| Bug | Fix | Regression test |
| --- | --- | --- |
| The bridge held the stdin lock while executing, so a callback could never read its response | The request loop reads one line at a time through a shared `BufReader` | `bridge_serves_host_callbacks_reentrantly` |
| The Python client decoded bridge output with the locale encoding (cp1254), corrupting unicode returned from callbacks | `Popen(..., encoding="utf-8")` | `py_host_function_is_invoked_as_callback` |
| The TypeScript client failed to type-check `reply.ok = ...` on an inferred object literal | `Record<string, any>` annotation in TS mode only | `ts_types_are_stripped_and_host_code_runs` |
| A callback returning an unsupported value silently became `undefined` | Unsupported return values are `E0336` | `bridge_callback_failure_becomes_a_turch_error` (bridge level) |

## 7. Not tested because not implemented

- Async callbacks (rejected by design).
- Callbacks returned from TURCH to the host.
- Concurrent callback invocation.
- Callbacks with the one-shot bridge (rejected by design).
