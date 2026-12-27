# TURCH Polyglot Remaining Limitations

Date: 2026-12-12
Status of the subsystem: JavaScript, TypeScript, and Python adapters work for
the documented subset. Everything below is either accepted by design or not
implemented. None of it is hidden behind a success message.

## 1. Value model

- **Values are copies by default.** A TURCH mutation of a host object is not
  visible in the host afterwards unless the host registered it with
  `turchRef`/`turch_ref`. Verified: an unregistered host object mutated in
  TURCH stayed unchanged in JavaScript.
- **Shared references are opt-in and limited.** Handles provide real identity
  and mutation, but each access is a bridge round trip, there is no explicit
  release, and functions read from objects lose `this`. See
  `POLYGLOT_SHARED_REFERENCE_COMPATIBILITY.md`.
- **Integers beyond 2^53 lose precision in JavaScript.** The bridge keeps
  `i64` exact internally, but a JavaScript host cannot represent every `i64`.
- **`null` cannot cross into TURCH.** TURCH has no null type; the bridge
  reports an explicit error.
- **Maps export as objects with stringified keys.** Tuple identity is lost
  (exported as arrays). Enum values export as tags, not host enums.
- **Reference cycles leak in TURCH** (no cycle collector). Cyclic host values
  are rejected with a clear error.
- **Export depth is limited to 64** to protect the stack.

## 2. Functions and callbacks

- **Host callbacks are supported only through the persistent bridge.** A host
  function can be called from TURCH, but async callbacks, callbacks returned
  from TURCH, and reentrant TURCH calls from a callback are not supported. See
  `POLYGLOT_CALLBACK_COMPATIBILITY.md`.
- **TURCH functions are wrappers that spawn a bridge process per call.** They
  are callable from the host, but they are not host closures: each call
  re-sends the TURCH state.
- **Function values cannot be returned from TURCH to the host.** They are
  reported as unconvertible (explicit error).
- **No reentrancy across the boundary.** TURCH cannot call back into the host.
- **TURCH execution is synchronous** inside host code; an async host function
  blocks while a TURCH segment runs.
- **Call depth is limited to 32** in TURCH.

## 3. Shared scope

- TURCH bindings are exported after each segment, but only top-level `let`
  bindings. Locals inside TURCH functions and blocks do not leak to the host.
- In Python, exports go to module globals. If the host function assigns the
  same name locally, Python's own scoping rules apply.
- The host-declaration collision scan is heuristic (keywords, `def`, `class`,
  simple assignment). A declaration it misses can be shadowed by a TURCH name.
  The result is deterministic but not error-proof.
- A host identifier named inside a TURCH segment is injected by name. If it is
  not in scope, TURCH reports it as undefined.

## 4. Error mapping

- TURCH errors inside blocks and called functions map to exact host lines.
- JavaScript stack traces map through the emitted source map
  (`--enable-source-maps`).
- TypeScript diagnostics are remapped line by line; the column is unchanged
  because host lines are copied verbatim.
- Python tracebacks keep their original line numbers only when each block
  generates no more lines than it consumed; otherwise the CLI prints a note
  and later lines may shift.
- Errors inside the generated helper functions point at generated code.

## 5. Language and syntax

- Scanning is not integration: 16 presets scan, but only JavaScript,
  TypeScript, and Python execute.
- Mixed classification is deterministic but TURCH-first: a host statement that
  is also valid TURCH is treated as TURCH unless annotated with `@host`.
- Host syntax is validated only for balanced delimiters; no host parser runs
  inside the TURCH binary.
- Marker lines must contain the directive alone (plus an optional `{`).
- The scanner does not model heredocs, raw strings, or nested block comments;
  marker-like text inside those may be misdetected.
- TSX/JSX is rejected.
- TypeScript runtime support depends on Node type stripping: only erasable
  syntax (no enums, namespaces, or parameter properties at runtime).

## 6. Modules

- Imports are flat: a module cannot import another module.
- Only top-level functions are exported from modules, under the qualifier.
- No package manager, search paths, or remote modules.

## 7. Tooling and platforms

- `polyglot run` needs Node.js (JS/TS) or a spawnable Python interpreter.
- On Windows the Microsoft Store `python` alias is not spawnable from a Rust
  process; set `PYTHON` to a real interpreter.
- Rust and C/C++ adapters do not exist; only design research
  (`research/polyglot-rust-and-c.md`).
- No editor/LSP integration for polyglot files.

## 8. Resource limits

- No CPU, wall-clock, or memory limit. A program can loop or allocate until
  killed.
- One bridge process per TURCH segment (measured at roughly 25 ms each).
- The bridge response is capped at 64 MB.

## 9. What would change these limits

A persistent bridge process, a host-callback channel, and a reference-counted
shared-value protocol would lift several limits at once. Each is a design
project, not a small patch. Until then, the documented subset is what the
implementation does, and the tests prove exactly that subset.
