# TURCH Lab Integration Requests

Requests from the Research, Quality & Performance lab to the owning agent.
The lab does not silently edit another agent's subsystem. Each request has a
minimal reproduction, the expected behavior, and the evidence.

Status values: OPEN, ACCEPTED, FIXED, WONTFIX, DUPLICATE.

## IR-001 - Correct the polyglot exception assertion (test defect)

- **Owner:** Core Engineer (polyglot adapter test).
- **Status:** OPEN
- **File:** `tests/polyglot.rs`, test
  `py_turch_errors_are_catchable_exceptions`.
- **Current assertion:** checks that `"RuntimeError"` is a substring of
  `type(error).__name__`.
- **Why it fails:** the generated class is `TurchError(RuntimeError)`, so the
  type name is `"TurchError"`.
- **Requested change:** assert `isinstance(error, RuntimeError)` (the property
  the test is named after), keeping the message assertion.
- **Evidence:** `cargo test --test polyglot
  py_turch_errors_are_catchable_exceptions` -> `"False\nTrue"` vs
  `"True\nTrue"`; the exception is catchable and the message contains
  `missing_name`.

## IR-002 - Reject negative indices in `json.at`

- **Owner:** Ecosystem Engineer (standard library).
- **Status:** OPEN
- **File:** `src/interpreter.rs`, `("json", "at")` arm.
- **Reproduction:**
  ```turch
  import json
  print(json.at("[10,20,30]", -1))
  ```
- **Actual:** `Ok(10)`.
- **Expected:** `Err("Index -1 is out of bounds")`.
- **Cause:** `items.get(index.max(0) as usize)` clamps the negative index.
- **Requested change:** treat `index < 0` as out of bounds (for example
  `usize::try_from(index)` and return the existing error on failure), and add a
  regression test for `-1` and for `len`.
- **Evidence:** code inspection plus the reproduction above.
