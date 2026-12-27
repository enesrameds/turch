# TURCH Lab Findings

Independent findings from the Research, Quality & Performance lab. Each entry
records how it was reproduced and whether it is a product defect, a test
defect, or a documented limitation. Nothing here is a claim without a command
or a test behind it.

## F-001 - Python polyglot baseline was transiently red (not filed as a bug)

- **Observed:** first `cargo test --all-targets` run: 18 `py_*` tests failed
  with `NameError: name '__atexit' is not defined` at generated Python line 133.
- **Context:** `TURCH_ECOSYSTEM_PROGRESS.md` records that the Core Engineer was
  editing `src/polyglot/python.rs` at that time.
- **Re-measured:** `cargo test --test polyglot` -> 105 passed, 1 failed.
- **Conclusion:** transient state of concurrent work, not a reproducible
  product defect. No integration request. Baseline must be re-measured after
  concurrent edits settle.

## F-002 - Polyglot exception test asserts the wrong property (test defect)

- **Test:** `tests/polyglot.rs::py_turch_errors_are_catchable_exceptions`.
- **Observed:** expected `"True\nTrue"`, got `"False\nTrue"`.
- **Cause:** the generated exception class is `TurchError(RuntimeError)`.
  `type(error).__name__` is `"TurchError"`, which does not contain the
  substring `"RuntimeError"`. The exception *is* a `RuntimeError` subclass and
  the message assertion passes.
- **Verdict:** test assertion defect, not a product defect.
- **Correct assertion:** `isinstance(error, RuntimeError)` (or
  `issubclass(type(error), RuntimeError)`).
- **Owner:** Core Engineer (polyglot adapter and its test).

## F-003 - `json.at` accepts negative indices as index 0 (product defect)

- **Reproduction:**
  ```turch
  import json
  print(json.at("[10,20,30]", -1))
  ```
- **Actual:** `Ok(10)`.
- **Expected:** an out-of-bounds `Err`, matching the function's own contract
  (`Index {index} is out of bounds`) and array indexing (`E0320`).
- **Cause:** `src/interpreter.rs` uses `items.get(index.max(0) as usize)`,
  which clamps `-1` to `0`.
- **Verdict:** product defect in the standard library.
- **Owner:** Ecosystem Engineer.

## F-004 - Lab baseline and scope

- The lab is a separate crate (`lab/`) with a path dependency on the production
  library. It compiles against whatever state the other agents leave in `src/`,
  so it validates their changes without editing them.
- Lab reports: `TURCH_LAB_PROGRESS.md`, `TURCH_LAB_BENCHMARKS.md`,
  `TURCH_LAB_INTEGRATION_REQUESTS.md`, `TURCH_LAB_FINAL_REPORT.md`,
  `TURCH_MULTI_AGENT_INTEGRATION.md`.
