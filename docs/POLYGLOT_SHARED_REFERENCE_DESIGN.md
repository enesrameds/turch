# TURCH Shared Reference Design

Date: 2026-12-12
Status: design plus a limited, tested prototype for JavaScript/TypeScript and
Python. Copy semantics remain the default.
Protocol: `POLYGLOT_SHARED_REFERENCE_PROTOCOL.md`. Compatibility:
`POLYGLOT_SHARED_REFERENCE_COMPATIBILITY.md`. Evidence:
`POLYGLOT_SHARED_REFERENCE_TEST_REPORT.md`.

## 1. Problem

The JSON bridge copies values. Mutating a host object inside TURCH leaves the
original untouched, and object identity is lost. For some programs (large
objects, data processing, UI state) copying is both expensive and surprising.

## 2. Approaches considered

### A. Explicit remote object handles (chosen)

The host registers an object under an id and passes a handle
(`{"__ref": 1}`). TURCH holds a `HostRef` value. Field and index reads and
writes are forwarded to the host over the existing nested bridge protocol.

- Identity: preserved by id; two handles to the same object are equal.
- Mutation: immediate, both directions.
- Nested objects: reads return new handles for objects/arrays, so nesting is
  preserved.
- Arrays: index keys work the same way.
- Callbacks: independent; a callback can touch a referenced object.
- Lifetime: explicit registry in the host process, released at program exit.
- Errors: host exceptions become `E0337` diagnostics.
- Performance: one round trip per access (~0.6 ms measured), versus ~0.08 ms
  for a local copy read.
- Memory: one registry entry per registered object.
- Isolation: ids are per program registry.
- Failure recovery: unknown/expired ids are explicit errors.

### B. Host-owned references with proxy access

Conceptually the same as A; the difference is that the host wraps every object
automatically in a proxy. Rejected as the default because it changes the
meaning of every existing bridge value (breaking copy semantics) and needs a
proxy layer per host object. A's explicit `turchRef` / `turch_ref` wrapper
preserves backward compatibility.

### C. Copy-on-write with explicit synchronization

TURCH mutates a local copy; `sync(ref)` writes it back, `refresh(ref)` pulls
changes. Cheaper (no per-access round trip) but identity is not preserved, and
two writers silently lose updates. Rejected for the prototype; it is the
fallback if per-access cost proves unacceptable.

## 3. Recommendation

Approach A. It is the smallest design that makes identity and mutation real,
reuses the callback protocol, and leaves the existing copy path untouched. It
should remain an **explicit opt-in mode** (a handle created by the host), not a
change to the default value semantics.

Long term: keep it as a permanent, experimental feature and document the
per-access cost; do not migrate the value system to references.

## 4. Semantics of the prototype

- `turchRef(value)` (JS) / `turch_ref(value)` (Python) registers an object and
  returns a handle object.
- TURCH sees the handle as `HostRef`.
- `handle.field` reads; `handle.field = value` writes; `handle[index]` does the
  same for arrays/lists.
- Reading an object/array/function property returns a handle for it (same id
  for the same object), so nested identity holds.
- `==` on two handles compares ids.
- Exporting a handle back to the host yields the original object (JS `===`,
  Python `is`).
- Copy semantics are unchanged for values that were never registered.

## 5. Limits of the prototype

- One round trip per field read/write; TURCH loops over remote fields are slow.
- Handles cannot be called (only callbacks can), and a function read from an
  object becomes a callback without a bound `this`.
- No explicit release: the registry lives until the host program exits.
- No cross-process sharing; handles are per bridge session.
- No concurrent access; the bridge is single-threaded.
- A handle whose host object was dropped (host-side) is an explicit error.
