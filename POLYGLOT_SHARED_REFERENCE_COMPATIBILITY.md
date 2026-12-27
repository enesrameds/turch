# TURCH Shared Reference Compatibility

Date: 2026-12-12
Legend: IMPLEMENTED (tested) - UNSUPPORTED (explicit error) - PLANNED.

## 1. Modes

| Mode | How | Default |
| --- | --- | --- |
| Copy | Every host value is serialized into TURCH | YES |
| Reference | Host registers an object with `turchRef` / `turch_ref` | Opt-in per value |
| Reference in one-shot bridge | - | UNSUPPORTED (`E0337`) |

Copy and reference values can appear in the same program.

## 2. By host language

| Feature | JavaScript | TypeScript | Python | Rust / C |
| --- | --- | --- | --- | --- |
| Register object | `turchRef(obj)` | `turchRef(obj)` | `turch_ref(obj)` | RESEARCH |
| Read property from TURCH | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | |
| Write property from TURCH | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | |
| Read/write array element | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | |
| Host sees TURCH mutation | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | |
| TURCH sees host mutation | IMPLEMENTED (next read) | IMPLEMENTED | IMPLEMENTED (next read) | |
| Nested objects | IMPLEMENTED (auto handle) | IMPLEMENTED | IMPLEMENTED | |
| Repeated reads -> same id | IMPLEMENTED | IMPLEMENTED | IMPLEMENTED | |
| Handle equality | IMPLEMENTED (id) | IMPLEMENTED | IMPLEMENTED | |
| Handle exported to host | IMPLEMENTED (identity) | IMPLEMENTED | IMPLEMENTED | |
| Unknown/expired id | IMPLEMENTED (error) | IMPLEMENTED | IMPLEMENTED |
| TURCH error in host | thrown `Error` (catchable) | thrown `Error` | `TurchError(RuntimeError)` (catchable as `Exception`) |
| Cross-program handle | not resolvable (per-process registry) | same | same | |
| Method calls through a handle | PARTIAL (callback, no `this`) | PARTIAL | PARTIAL | |
| Explicit release | PLANNED | PLANNED | PLANNED | |
| Concurrent access | UNSUPPORTED | UNSUPPORTED | UNSUPPORTED | |

## 3. Supported values

| Host value | Reference support |
| --- | --- |
| Object / dict | IMPLEMENTED |
| Array / list | IMPLEMENTED |
| Nested object/array | IMPLEMENTED (auto-registered on read) |
| Function property | PARTIAL: becomes a callback; `this` is not bound |
| Number, string, bool | Copied (never referenced; they are immutable) |
| `null` / `None` | UNSUPPORTED into TURCH (no null type) |
| Class instance (Python) | IMPLEMENTED as attribute access; mutating `__dict__` keys works, exotic descriptors may raise |
| Map / Set | PARTIAL: read through methods, not indexed |

## 4. Mutation semantics

| Action | Result |
| --- | --- |
| `ref.field = v` | Host object changes immediately |
| Host changes the object | TURCH sees it on the next read of that field (verified in JS and Python) |
| Mutate a copied value | Host does not see it (unchanged default) |
| Two TURCH variables hold the same handle | Both see the same mutations |\n| Circular object (`a.parent = a`) | Reading the parent returns the same handle; no recursion (verified in JS) |\n| Unknown handle id | Explicit error (`unknown reference N`) in JS and Python |
| Handle `==` handle | True iff the same host object |

## 5. Lifetime

| Situation | Behavior |
| --- | --- |
| Program exit | Registry released with the process |
| Bridge shutdown | Handles unusable; further access errors |
| Host object garbage-collected | Not possible while registered (registry holds it) |
| Handle kept in a TURCH binding after exit | Nothing persists; the process is gone |
| Cross-program handle | Impossible: per-process registry |

## 6. Performance

| Operation | Approximate cost |
| --- | ---: |
| Register object | O(1) map insert |
| Field read/write | One bridge round trip (~0.6 ms measured on this machine) |
| Local copy read | ~0.08 ms |
| Large object transfer | Reference is O(1); copy is O(size) |

## 7. Known limitations

- No explicit `ref_release` yet; the registry lives for the whole program.
- Per-access round trip dominates loops over remote fields.
- No reference support in one-shot mode.
- Functions read from objects lose `this`.
- No async or concurrent access.
- No Rust/C adapter.
