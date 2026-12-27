# TURCH Polyglot Compatibility Matrix

Date: 2026-12-12
Statuses: **IMPLEMENTED** (tested), **PARTIAL** (works with limits),
**UNSUPPORTED** (explicit error), **RESEARCH** (design only).

No row below claims more than what `tests/polyglot.rs`,
`tests/polyglot_fuzz.rs`, and the manual probes in
`POLYGLOT_STABILITY_AUDIT.md` verified under real Node.js, `tsc`, and Python.

## 1. Host languages

| Host | Scan | Check TURCH | Execute | Notes |
| --- | --- | --- | --- | --- |
| JavaScript (`.js`, `.mjs`, `.cjs`) | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | Node v22.23.5 |
| TypeScript (`.ts`, `.mts`, `.cts`) | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | `tsc --noEmit` then Node type stripping |
| TypeScript JSX (`.tsx`, `.jsx`) | IMPLEMENTED (scan) | IMPLEMENTED | UNSUPPORTED | JSX is not erasable syntax |
| Python (`.py`, `.pyw`) | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | Python 3.12.10 |
| Rust, C, C++, and 11 other presets | IMPLEMENTED (scan) | IMPLEMENTED (check) | RESEARCH | See `research/polyglot-rust-and-c.md` |

## 2. Feature matrix

Legend: JS = JavaScript adapter, TS = TypeScript adapter, PY = Python adapter.
`-` means the adapter does not exist.

| Feature | JS | TS | PY | Notes |
| --- | --- | --- | --- | --- |
| `@turch` / `@endturch` markers | yes | yes | yes | `#` wrapper in Python |
| Multiple blocks sharing state | yes | yes | yes | One TURCH session per host program |
| Empty blocks | yes | yes | yes | |
| BOM, CRLF, Unicode | yes | yes | yes | Columns are characters |
| Marker-like text in strings/comments | yes | yes | partial | Documented scanner blind spots remain |
| Mixed TURCH/host in one block (`--mixed`) | yes | yes | yes | Classification is deterministic; ambiguity is `E0508` |
| Host value used in TURCH | yes | yes | yes | By copy |
| TURCH binding visible after block | yes | yes | yes | `var` in JS/TS, `globals()` in Python |
| TURCH function callable from host | yes | yes | yes | Synchronous wrapper |
| Host function callable from TURCH | yes | yes | yes | Persistent bridge only; see `POLYGLOT_CALLBACK_COMPATIBILITY.md` |
| Callbacks / closures crossing | partial | partial | partial | Host callbacks into TURCH work; TURCH closures cannot return to the host |
| Arrays and objects | yes | yes | yes | Copies |
| Mutations visible in host | no | no | no | Copy semantics |
| Shared object identity | opt-in | opt-in | opt-in | `turchRef` / `turch_ref` handles; copy remains the default |
| `Result` export | yes | yes | yes | `{ok, value}` / `{ok, error}` |
| `null` import | no | no | no | TURCH has no null |
| Cyclic value | error | error | error | Clear message (JS); depth limit (TURCH side) |
| Deeply nested value | yes to 64 | yes to 64 | yes to 64 | JSON depth limit |
| Large values | yes | yes | yes | 100k array + 1 MB string verified in JS |
| TURCH error maps to host line | yes | yes | yes | |
| Host error maps to host line | yes | yes (tsc) | partial | Node source map in JS/TS; Python traceback alignment is best-effort |
| Async host code around blocks | yes | yes | yes | Host code untouched |
| Async TURCH | no | no | no | Bridge is synchronous |
| Async host callback | no | no | no | Rejected explicitly |

## 3. Type conversion

| TURCH | JavaScript | Python | Direction | Status (verified by `tests/polyglot_types.rs`) |
| --- | --- | --- | --- | --- |
| `Int` (i64) | `number` | `int` | both | Implemented; JS loses precision beyond 2^53 |
| `Float` | `number` | `float` | both | Integral floats keep `.0` in JSON |
| `Bool` | `boolean` | `bool` | both | Exact |
| `String` | `string` | `str` | both | UTF-8 |
| `Void` | `null` | `None` | TURCH -> host | |
| `[T]` | `Array` | `list` | both | Copy, index-only in TURCH |
| `(A, B)` | `Array` | `tuple` | TURCH -> host | Host arrays import as `[T]` |
| `Map[K, V]` | object | dict | TURCH -> host | Keys rendered as strings |
| struct | plain object | dict | both | Host object imports as `HostObject` struct |
| `Result` | `{ok, ...}` | `{ok, ...}` | TURCH -> host | |
| enum | `{enum, variant}` | `{enum, variant}` | TURCH -> host | |
| function | function wrapper | function wrapper | TURCH -> host | Return values cannot be functions |
| `null` | `null` | `None` | host -> TURCH | Unsupported (`E0400`) |

## 4. Scope rules

| Situation | JavaScript | Python |
| --- | --- | --- |
| TURCH binding exported | `var` at module scope, assigned after each segment | `globals()[name]` after each segment |
| Host value into TURCH | Any in-scope identifier named by the segment | `locals()` then `globals()` |
| Name collision | `E0509` before execution (heuristic scan) | `E0509` before execution (heuristic scan) |
| Shadowing | TURCH names win inside TURCH; host declaration of the same name is an error | Same |
| Reassignment | TURCH assignment updates the host binding | Same |
| Block inside a function | TURCH state is still file-global | TURCH state is file-global; a same-named local assignment can shadow |

## 5. Error reporting

| Error origin | File/line reported | Evidence |
| --- | --- | --- |
| TURCH parser/checker (`polyglot check`) | Host file and line | `turch_error_maps_back_to_the_host_line` |
| TURCH runtime inside a block | Host file and line | `js_turch_error_reports_host_line`, `py_turch_error_reports_host_line` |
| TURCH runtime inside a called function | Exact host line of the failing TURCH line | `js_call_error_maps_to_the_function_body_line` |
| JavaScript runtime | Original file via source map | `js_error_keeps_original_location` |
| TypeScript checker | Original file and line | `ts_type_error_is_reported_at_the_host_line` |
| Python runtime | Best effort (line-preserving generation) | Generated file shown when a block expands |
| Bridge / serialization | Host block line with a clear message | `js_cyclic_host_value_is_a_clear_error` |
| Marker syntax | Host file and line, `E0501`-`E0508` | Scanner tests |

## 6. Runtime requirements

| Adapter | Requirement |
| --- | --- |
| JavaScript | Node.js on `PATH` (tested with v22.23.5) |
| TypeScript | Node.js plus `tsc` (tested with 5.8.3) |
| Python | A spawnable interpreter via `PYTHON` or `python` (tested with 3.12.10) |
| All | The `turch` binary; `polyglot run` sets `TURCH_BIN` automatically |

## 7. Known limitations

See `POLYGLOT_REMAINING_LIMITATIONS.md`. The most important: values are JSON
copies, host functions cannot enter TURCH, TURCH runs synchronously, and each
TURCH segment spawns a bridge process.
