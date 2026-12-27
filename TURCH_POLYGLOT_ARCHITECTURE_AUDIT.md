# TURCH Polyglot Architecture Audit

Phase 61 of the 100-phase mission. Date: 2026-12-15.
Scope: bridge, adapters, shared references, and protocol, reviewed against the
code and the 103 polyglot integration tests.

## 1. Layers

```text
host source (.js/.ts/.py)
   │ markers + scanner          comment syntax per language, string/comment aware
   ▼
block extractor                 byte-exact host ranges, bridge directives
   │
   ▼
mixed analyzer                  TURCH vs host classification (E0508 when unsure)
   │
   ▼
adapter generator               JS/TS module or Python module + source map
   │
   ▼
bridge client  ───────────────▶  turch bridge process
   (persistent or one-shot)        Session: TURCH env + functions
   │  ◀── callback / ref_get / ref_set (nested)
   ▼
host runtime (Node / Python 3)   executes the generated program
```

Module sizes: `javascript.rs` 1138 lines, `extractor.rs` 701, `python.rs` 578,
`mixed.rs` 470, `json.rs` 379, `scanner.rs` 249, `markers.rs` 228, `common.rs`
188, `source_map.rs` 131, `bridge.rs` 68, `mod.rs` 35.

## 2. Value model

| Direction | Mechanism | Identity |
| --- | --- | --- |
| Host -> TURCH | JSON copy (objects become field-accessible structures) | none |
| TURCH -> host | JSON copy of top-level bindings | none |
| Host function -> TURCH | registered callback id, invoked through the bridge | by function object |
| Shared object | opt-in `turchRef`/`turch_ref` handle | by object identity |
| null/None | rejected | - |

## 3. Protocol

`POLYGLOT_BRIDGE_PROTOCOL.md`: line-delimited JSON.
Requests: `hello`, `code`, `call`, `shutdown`. Nested exchanges: `callback`,
`ref_get`, `ref_set`. Responses echo the id and carry `ok`, `output`,
`bindings`, `unconvertible`, or `errors`.
Modes: persistent (default) and one-shot (`--bridge oneshot`).

Strengths: strict ordering, one response per request, structured errors,
malformed input answered without killing the session, callback/reference
tokens checked, explicit shutdown/EOF.

## 4. Findings

| # | Finding | Severity | Status |
| --- | --- | --- | --- |
| P1 | `javascript.rs` and `python.rs` duplicate client logic (send loop, registries, error mapping); only declarations/JSON are shared in `common.rs`. | Medium | Open |
| P2 | Host-declaration collision scan is heuristic (brace-depth aware now, still not a JS/PY parser). | Low | Mitigated |
| P3 | No async callbacks; TURCH execution is synchronous inside the host. | Medium | Documented |
| P4 | TURCH errors surface as `Error` in JS but `SystemExit` in Python. | Low | Documented |
| P5 | Python traceback lines can shift when a block expands more lines than it consumed. | Low | Documented |
| P6 | Protocol version is only reported by `hello`; clients do not negotiate it. | Low | Open |
| P7 | Reference/callback registries live until the host exits (explicit release exists for references, not callbacks). | Low | Partially mitigated |
| P8 | TypeScript support relies on Node type stripping (erasable syntax only; TSX rejected). | Medium | Documented |
| P9 | Reentrant TURCH calls from a callback are rejected. | Low | Documented |
| P10 | No Rust/C adapter; Go is the recommended next host (`POLYGLOT_LANGUAGE_EXPANSION.md`). | Medium | Research |

## 5. Security posture

- Not a sandbox: host code and TURCH run with the user's permissions.
- No shell: `execFileSync`/`subprocess.run` with argument arrays.
- Generated strings are JSON-encoded; imports are identifiers only.
- Bridge JSON is depth-limited; value export is depth-limited (cycles reported).
- Trust model: `SECURITY_REVIEW.md`, `POLYGLOT_SECURITY_BOUNDARIES.md`.

## 6. Recommendations

1. Extract the shared client logic (P1) into `common.rs`-style templates when
   the next adapter (Go) is added - not as a risky refactor now.
2. Have the clients send `hello` once and check `protocol`/capabilities (P6).
3. Add an explicit `ref_release`/callback release at program end (P7).
4. Keep the honest limitations table (`POLYGLOT_REMAINING_LIMITATIONS.md`)
   current whenever behavior changes.

## 7. Verification

- 103 polyglot integration tests pass, exercising real Node, tsc, and Python.
- Full suite passes (see the progress file).
