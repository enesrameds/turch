# TURCH Host Callback Compatibility

Date: 2026-12-12
Legend: IMPLEMENTED (tested), UNSUPPORTED (explicit error), PLANNED.

## 1. By host language

| Feature | JavaScript | TypeScript | Python | Rust / C |
| --- | --- | --- | --- | --- |
| Host function passed into TURCH | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | RESEARCH |
| TURCH invokes it | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | RESEARCH |
| Result returned to TURCH | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | RESEARCH |
| Multiple invocations | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | |
| Closures over host state | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | |
| Host exception propagation | IMPLEMENTED (`E0336`) | IMPLEMENTED | IMPLEMENTED (`E0336`) | |
| Async callback | UNSUPPORTED (explicit) | UNSUPPORTED | UNSUPPORTED (explicit) | |
| Callback in one-shot mode | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | |
| Nested TURCH call from callback | UNSUPPORTED (explicit) | UNSUPPORTED | UNSUPPORTED (implicit) | |
| Rust/C callbacks | RESEARCH | | | No adapter exists |

## 2. Argument and return types

Callbacks exchange the same JSON subset as ordinary bridge values:

| Type | In | Out | Notes |
| --- | --- | --- | --- |
| Int | yes | yes | JS loses precision beyond 2^53 |
| Float | yes | yes | |
| Bool | yes | yes | |
| String | yes | yes | Unicode verified (JS and Python) |
| Array | yes | yes | copies |
| Object / struct | yes | yes | copies |
| `null` / `None` | no | no | `E0336` (TURCH has no null) |
| TURCH closure as argument/return | no | no | `E0336`, never dropped silently |
| Promise / coroutine | no | no | Rejected at registration |

## 3. Semantics

| Aspect | Behavior |
| --- | --- |
| Execution | The original host function runs in the host process |
| Identity | One registration per distinct function object |
| Mutability | Arguments are copies; mutating them in the callback does not change TURCH values |
| Callback calling TURCH | Rejected (reentrancy not supported) |
| Callback calling other host code | Normal host behavior |
| Lifetime | Host process lifetime; no disk state |
| Session isolation | One registry per host program; verified by process separation |
| Timeout | The bridge wait is bounded (30 s in the JS client) |
| Error location | The TURCH call span is reported as the host line |

## 4. Runtime requirements

| Host | Requirement |
| --- | --- |
| JavaScript | Node.js with worker threads and `SharedArrayBuffer` (tested: v22.23.5) |
| TypeScript | Node.js plus `tsc` (tested: 5.8.3) |
| Python | A spawnable interpreter via `PYTHON` or `python` (tested: 3.12.10) |
| All | `turch` binary; `polyglot run` sets `TURCH_BIN` |

## 5. Known limitations

- Host callbacks require the persistent bridge; `--bridge oneshot` rejects them.
- Callbacks run synchronously; a slow callback blocks the TURCH program.
- No async callbacks, no callbacks returned from TURCH, no concurrent calls.
- Values are copies; no shared object identity between the callback and TURCH.
- The callback registry is bounded per program but never explicitly released
  before program exit.
