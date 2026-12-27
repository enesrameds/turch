# TURCH Type Soundness Report

Phase 05 of the integration marathon. Date: 2026-12-13.
Question: can a program pass the static checker and then fail at runtime with
a predictable *type* error?

## 1. Method

- 19 adversarial programs were checked and run: tuple index out of bounds,
  string/structure indexing, wrong closure signatures, closure arity, map
  iteration element types, enum payload types, struct field reassignment,
  map value indexing, field access on `Void`, boolean indices, `Result` match
  payloads, tuple field mismatch, closure capture types, unknown method fields,
  generic return mismatches, and heterogeneous function arrays.
- Every one was rejected by the checker with a specific code (`E0202`,
  `E0204`, `E0226`, `E0224`, `E0229`). None reached the runtime.
- A second round targeted module boundaries, where the checker cannot see
  declarations directly.

## 2. Defect found and fixed

**Module structure field types were not checked.**

```turch
// shapes.turch
struct Circle { radius: Int }
fn circle(r: Int) -> Circle { return Circle { radius: r } }

// main
import shapes
import string
let c = shapes.circle(2)
let s: String = c.radius      // accepted before the fix
print(string.length(s))      // runtime E0336
```

Before the fix, `check` reported no issues and `run` failed with
`E0336: string.length expects String argument 0`.

Cause: the field-access checker looked up the structure by its bare name; a
module's structures are not registered in the importing file, so the lookup
returned `None` without a diagnostic, and the annotation check was skipped.

Fix:

- Module structures are registered as `alias.Name` in the importing checker.
- Field access resolves a unique `*.Name` suffix when the bare name is absent.
- Unknown structures are now `E0226` instead of being silently ignored.
- Ambiguous structure names across modules are `E0226`.

After the fix:

```text
error[E0202]: Type mismatch for `s`: expected `String`, found `Int`
```

Regression test: `tests/types.rs::module_struct_fields_are_type_checked`
(good access passes; the bad annotation is rejected).

## 3. Audited areas with no defect

Type inference, function return types, generic substitution, enum payload
types, match exhaustiveness and payload binding, closure types and captures,
collection element types, numeric conversions, `Void` handling, tuple/structure
indexing, and `Result` matching all rejected their invalid programs before
execution.

Trait constraints are not a type-system feature yet (no bounds), so there was
nothing to audit there beyond method dispatch, which is checked.

## 4. Remaining known gaps

- `Ok(...)`/`Err(...)` are only allowed in a `Result`-returning function, even
  when an argument position expects a `Result`. This is a limitation, not an
  unsoundness (the checker rejects, it does not accept wrongly).
- The VM does not type-check; it consumes checked ASTs and rejects unsupported
  constructs.
- The bridge/REPL execute without the static checker by design (runtime
  diagnostics instead).
- Struct equality across different struct types is allowed and returns false;
  this is defined behavior, not an error.

## 5. Verification

Full suite after the fix: 404 passed, 0 failed, 0 ignored.
