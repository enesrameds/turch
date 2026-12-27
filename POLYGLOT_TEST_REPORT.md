# TURCH Polyglot Test Report

Date: 2026-12-10
Build: `0.1.0-beta`, current development snapshot
Machine: Windows 11, Intel i5-13400F, Rust 1.100.0

This report records what was actually executed. Nothing here is a claim about
features that were not run.

## 1. Summary

| Suite | Tests | Result |
| --- | ---: | --- |
| Library unit tests (incl. 30 polyglot-module tests and 6 JSON tests) | 71 | PASS |
| `tests/polyglot.rs` (integration) | 64 | PASS |
| `tests/polyglot_fuzz.rs` (deterministic fuzz) | 4 | PASS |
| `tests/audit.rs` | 18 | PASS |
| `tests/cli.rs` | 9 | PASS |
| `tests/cli_tools.rs` | 4 | PASS |
| `tests/docs.rs` | 3 | PASS |
| `tests/language.rs` | 30 | PASS |
| `tests/modules.rs` | 4 | PASS |
| `tests/release.rs` | 3 | PASS |
| `tests/stdlib.rs` | 2 | PASS |
| `tests/vm.rs` | 4 | PASS |
| **Total** | **216** | **0 failed, 0 ignored** |

Commands:

```text
cargo fmt --check      clean
cargo check            clean, no warnings
cargo test             216 passed, 0 failed, 0 ignored
cargo build --release  succeeded
node website/build.mjs       succeeded
node website/test-demo.mjs   all browser demo checks passed
```

No existing test was deleted, ignored, or weakened.

## 2. Scanner and extraction tests (`tests/polyglot.rs`)

| Test | Requirement covered | Result |
| --- | --- | --- |
| `extracts_a_basic_block` | Basic block, line ranges | PASS |
| `extracts_multiple_blocks_and_empty_blocks` | Multiple blocks, empty block | PASS |
| `blocks_share_one_scope` | Declarations in block 1 used by block 2 | PASS |
| `missing_terminator_is_e0501` | Missing closing marker | PASS |
| `unexpected_terminator_is_e0502` | Closing without opening | PASS |
| `nested_open_is_e0503` | Nested blocks rejected | PASS |
| `utf8_bom_is_preserved_in_offsets_but_ignored` | UTF-8 BOM | PASS |
| `unicode_content_round_trips` | Unicode content | PASS |
| `crlf_and_lf_are_both_accepted` | CRLF and LF | PASS |
| `marker_like_text_in_strings_is_not_a_marker` | JS strings and template literals | PASS |
| `marker_like_text_in_python_triple_quotes_is_not_a_marker` | Python triple quotes | PASS |
| `unrelated_comments_are_not_markers` | Comment text mentioning markers | PASS |
| `braces_and_multiline_expressions_are_preserved` | Nested braces, multiline expressions | PASS |
| `html_block_comment_markers` | `<!-- @turch -->` wrapper | PASS |
| `python_hash_markers_and_directives` | `#` wrapper, import/export | PASS |
| `duplicate_host_import_is_e0506` | Duplicate bridge names | PASS |
| `unsupported_host_import_type_is_e0507` | Composite import types rejected | PASS |
| `turch_error_maps_back_to_the_host_line` | Source mapping to host line 3 | PASS |
| `strict_mode_treats_a_block_as_pure_turch` | Strict mode still reports host syntax as TURCH errors | PASS |

## 2b. Mixed-syntax tests (Phase 3)

`turch polyglot check|scan --mixed` classifies each segment of a block as TURCH
or host. Host segments are preserved and excluded from the TURCH check.

| Test | Requirement covered | Result |
| --- | --- | --- |
| `mixed_mode_classifies_turch_and_host_segments` | Interleaved declarations, exact TURCH/HOST order | PASS |
| `mixed_mode_keeps_host_values_out_of_the_turch_check` | Host bindings are not checked as TURCH | PASS |
| `mixed_mode_multiline_host_callback` | Multi-line host callback stays one host node | PASS |
| `mixed_mode_ambiguous_segment_is_reported` | Ambiguity is `E0508`, not silent guessing | PASS |
| `mixed_mode_explicit_host_annotation` | `@host` override | PASS |
| `mixed_mode_does_not_hide_turch_errors` | A TURCH typo still reports `E0201` | PASS |
| `mixed_mode_duplicate_turch_declarations_are_rejected` | Duplicate declaration is `E0208` | PASS |
| `cli_mixed_scan_and_check` | CLI `--mixed` scan output and check exit code | PASS |
| `multiline_turch_expression_is_joined` (unit) | TURCH continuation lines are joined | PASS |
| `turch_and_host_segments_are_separated` (unit) | Basic classification | PASS |
| `host_keyword_wins_over_shared_let` (unit) | `const` is host even though `let` is shared | PASS |
| `turch_wins_when_syntax_parses` (unit) | Deterministic TURCH-first rule | PASS |
| `unbalanced_closing_delimiter_is_e0508` (unit) | Delimiter validation | PASS |

The ambiguous case is deliberate: `foo bar baz` is neither confident TURCH nor
confident host syntax, so it is reported instead of silently assigned.

## 2c. Bridge runtime tests (Phase 4)

The internal `turch bridge` process is driven over stdin/stdout with JSON lines.

| Test | Requirement covered | Result |
| --- | --- | --- |
| `bridge_executes_and_keeps_state` | State persists across requests; `print` output is captured | PASS |
| `bridge_injects_host_values` | Host JSON value used in TURCH | PASS |
| `bridge_calls_turch_functions` | TURCH function called from a later request | PASS |
| `bridge_reports_errors_with_location` | Error code and line/column in the snippet | PASS |
| `bridge_reports_unconvertible_values` | Function values are reported, not dropped | PASS |
| `bridge_rejects_null_host_values_and_bad_json` | Null rejected; malformed request does not kill the session | PASS |

JSON unit tests cover round-tripping, exact `i64` integers, float/integer
distinction, escapes, malformed input, and the nesting limit.

## 2d. JavaScript adapter tests (Phase 5)

`turch polyglot build|run` was exercised against the real Node.js runtime
(Node v22.23.5) on this machine. Each test spawns the CLI, which spawns Node,
which spawns `turch bridge` for each TURCH segment.

| Test | Requirement covered | Result |
| --- | --- | --- |
| `js_shared_scope_both_directions` | Host value read by TURCH, TURCH value read by host | PASS |
| `js_turch_declaration_visible_in_host_code` | Reverse direction (`let result = 42` -> `console.log(result)`) | PASS |
| `js_host_objects_and_arrays_cross_into_turch` | Objects, nested objects, arrays, field access | PASS |
| `js_turch_function_called_from_host` | TURCH `fn double` wrapped and called as `double(21)` | PASS |
| `js_multiple_blocks_share_state` | Three blocks sharing one TURCH session | PASS |
| `js_empty_block_is_allowed` | Empty block | PASS |
| `js_turch_error_reports_host_line` | `terr.js:4` for a TURCH error on host line 4 | PASS |
| `js_error_keeps_original_location` | Node source map: `jerr.js:5` for a JS ReferenceError | PASS |
| `js_host_turch_collision_is_e0509` | Duplicate host/TURCH name rejected before execution | PASS |
| `js_bom_crlf_and_marker_like_strings` | BOM, CRLF, `"// @turch"` and a template literal | PASS |
| `js_build_writes_the_module_and_source_map` | `.polyglot.mjs` and `.map` artifacts | PASS |

Observed output (manual end-to-end run of `polyglot/examples/` style programs):

```text
answer = 42
Hello Enes 18
turch!
```

and for errors:

```text
[terr_turch.js:4:11: TURCH error[E0308]: Undefined variable `missing_name` at runtime]
ReferenceError: doesNotExist is not defined
    at <anonymous> (...\jerr.js:5:1)
```

The JavaScript stack trace points at the original file, not the generated
module, because Node consumes the emitted source map.

### Performance (release binary, 7 runs, median)

| Case | Median |
| --- | ---: |
| `node baseline.js` (equivalent plain JS) | 210.6 ms |
| `turch polyglot run shared.js` (2 TURCH blocks) | 261.3 ms |
| `turch polyglot build shared.js` | 24.6 ms |

The overhead over plain Node is roughly one TURCH process spawn (~25 ms) per
TURCH segment; it is not hidden. A future persistent bridge would remove it.

## 2e. TypeScript and Python adapter tests (Phases 6-7)

TypeScript runs `tsc --noEmit` on the generated `.mts` and then Node executes it
with native type stripping. Python generates a `.py` module and runs it with the
interpreter from `PYTHON` (or `python` on PATH).

| Test | Requirement covered | Result |
| --- | --- | --- |
| `ts_types_are_stripped_and_host_code_runs` | Interfaces, annotations, mixed block, runtime output | PASS |
| `ts_type_error_is_reported_at_the_host_line` | `tsc` error remapped: `typeerr.ts:2`, `TS2322` | PASS |
| `tsx_is_rejected_with_a_clear_message` | Unsupported JSX fails with exit code 2 | PASS |
| `py_shared_scope_both_directions` | Python value into TURCH, TURCH value back (30, Hello Enes) | PASS |
| `py_turch_declaration_visible_in_host_code` | `let result = 42` -> `print(result)` | PASS |
| `py_turch_function_called_from_host` | `double(21)` from Python | PASS |
| `py_multiple_blocks_share_state` | Three blocks, one session | PASS |
| `py_turch_error_reports_host_line` | `terr.py:4` for a TURCH runtime error | PASS |
| `py_build_writes_the_module` | `.polyglot.py` artifact contains generated calls + host code | PASS |

Known adapter limits (documented, not hidden):

- TypeScript: type checking needs `tsc`; if it is missing the run continues with
  a note. TSX/JSX is rejected.
- Python: `python` must be spawnable from the CLI process or `PYTHON` must be
  set. On this machine the Windows Store alias is not spawnable from Rust, so
  tests use the real interpreter path.
- Both: values are JSON copies, host functions cannot cross, and each TURCH
  segment spawns a bridge process.

## 3. CLI tests (`tests/polyglot.rs`)

| Test | Result |
| --- | --- |
| `cli_scan_check_extract_and_languages` | PASS |
| `cli_reports_errors_with_exit_code_one` | PASS |
| `cli_usage_errors_exit_two` | PASS |
| `cli_language_can_be_forced_for_unknown_extensions` | PASS |

Exit-code convention verified: 0 success, 1 source error, 2 usage/IO error.

## 4. Manual end-to-end checks

Executed against `target/debug/turch.exe`:

```text
turch polyglot scan polyglot/examples/demo.js
  -> blocks 2, block 1 host lines 4-12, block 2 host lines 16-20

turch polyglot check polyglot/examples/demo.js
  -> Checked ...: no issues found. (exit 0)

turch polyglot extract polyglot/examples/demo.js
  -> struct Point { ... } let origin = ... let shifted = ... print(...)
```

Error-path probes:

| Input | Observed |
| --- | --- |
| Unterminated block | `E0501`, host line 2, exit 1 |
| `"// @turch"` inside a JS string | No block detected, exit 0 |
| Undefined TURCH variable in a block | `E0201` at the host line, exit 1 |
| Extra `@endturch` | `E0502`, host line 4, exit 1 |
| `# @import` in a Python block | Interface import at host column 11; check passes |
| `const s = "// @turch";` | Ignored |

## 5. Regression

The complete pre-existing TURCH suite was rerun after every change. All
earlier tests still pass (216 total). The 0.2 stability audit added
regression tests for every fixed defect plus a bounded deterministic fuzz suite
(`tests/polyglot_fuzz.rs`); the exact new count is 216 minus the 204 baseline.
The documentation site still builds and its browser demo still passes.

## 6. What was *not* tested because it is not implemented

- Mixed TURCH/host syntax inside one block.
- Passing real host values into TURCH or reading TURCH values from the host.
- Executing a JavaScript, TypeScript, Python, Rust, or C file with TURCH
  blocks.
- `turch polyglot build` and `turch polyglot run`.

There is no test for these features because there is no feature to test, and a
scanner-level test would not prove execution.
