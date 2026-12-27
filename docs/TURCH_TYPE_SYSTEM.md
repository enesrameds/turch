# TURCH Type System

Phase 04 of the 30-phase mission. Date: 2026-12-13.
Status: describes the IMPLEMENTED checker (`src/checker.rs`, 1933 lines).
Evidence: `tests/types.rs` (23 regression tests), `tests/language.rs`,
`tests/modules.rs`.

## 1. Type forms

```text
Type := Int | Float | String | Bool | Void
      | [Type]                  array
      | (Type, Type, ...)       tuple (>= 1 element)
      | Map[Type, Type]         map (key: Int | String | Bool)
      | Result[Type, Type]
      | fn(Type, ...) -> Type
      | Name                    struct or enum declared in the program
```

Types are structural for collections and nominal for structures and enums.
There is no implicit conversion between `Int` and `Float`; `as` is explicit.

## 2. Inference

- `let x = expr` infers the type of the initializer.
- Annotations are checked against the initializer (`E0202`).
- Function parameters and return types are always explicit.
- Empty collections need an annotation (`let a: [Int] = []` has no element
  evidence otherwise).
- Inference is local: no inference flows across function boundaries.

## 3. Checking phases

The checker runs in two phases:

1. **Signatures.** Structures, enums, functions, and modules are collected;
   duplicate names (`E0200`/`E0220`), duplicate fields (`E0221`), and invalid
   module declarations are reported.
2. **Bodies and top-level statements.** Each function body is checked in its
   own scope; top-level statements in the file scope.

Conditions must be `Bool` (`E0215`). `break`/`continue` outside a loop are
`E0217`/`E0218`. Non-`Void` functions must return on every path (`E0213`),
including closures.

## 4. Scoping rules

- Block scopes nest; inner declarations may shadow outer ones.
- Function parameters share the function's outermost scope with body
  declarations.
- Top-level variables are visible to top-level statements only; named
  functions cannot read them.
- A local binding shadows a top-level function of the same name.
- `print`, `Ok`, and `Err` are reserved (`E0207`).
- Closures capture the defining scope: scalars by value, composites by shared
  reference.

## 5. Assignment and mutability

Bindings are mutable by default (`x = newValue`); the binding's type is fixed
(`E0206`). Structure fields and collection elements are mutable through
`Rc<RefCell<...>>`. There is no `const`/`mut` keyword.

## 6. Collections

| Type | Literal | Index key | Notes |
| --- | --- | --- | --- |
| `[T]` | `[a, b]` | `Int` | Fixed length |
| `(A, B)` | `(a, b)` | `Int` or `.0` | Fixed arity |
| `Map[K, V]` | `Map[k: v]` | `K` | `K` in `Int`, `String`, `Bool` |

Element types must be uniform (`E0202`); index keys are type-checked; runtime
bounds and missing keys are diagnostics (`E0320`, `E0326`), not panics.

## 7. Structures and enums

- Structures are nominal; construction checks every field exactly once
  (`E0224` unknown, `E0225` missing, `E0226` duplicate).
- Field access requires the field to exist.
- Enums have payload-free variants; `Enum.Variant` is checked (`E0235`).
- `match` checks exhaustiveness (`E0231`) and unreachable arms (`E0232`).

## 8. Result and `?`

`Ok(value)` / `Err(error)` construct `Result[T, E]`. `?` is only valid in a
function returning `Result` (`E0238` contextual, `E0237` type mismatch of the
propagated error).

## 9. Functions and closures

- Arity is checked at call sites (`E0204`); argument types must match.
- Return types are checked against `return` statements (`E0202`) and against
  the implicit end of the body (`E0213`).
- Function types `fn(A) -> R` participate in checking like any other type.
- Closures are checked as function bodies with their captured environment.

## 10. Modules

- `import name` resolves `name.turch` next to the importing file (or a
  standard-library module).
- Only top-level functions are exported, under the qualifier; unqualified calls
  are `E0203`.
- A module's structures and enums are not visible to the importing file.
- Imports are flat (`E0242`).

## 11. Diagnostic codes (type-related)

| Code | Meaning |
| --- | --- |
| `E0201` | Undefined variable |
| `E0202` | Type mismatch |
| `E0203` | Undefined function |
| `E0204` | Wrong argument count |
| `E0205` | Invalid parameter type (e.g. `Void`) |
| `E0206` | Assignment type mismatch |
| `E0207` | Reserved or duplicate name |
| `E0208` | Duplicate variable |
| `E0212` | `return` without a value in a value-returning function |
| `E0213` | Missing return path |
| `E0215` | Condition is not `Bool` |
| `E0217`/`E0218` | `break`/`continue` outside a loop |
| `E0220`/`E0221` | Duplicate structure / field |
| `E0224`/`E0225` | Unknown / missing structure field |
| `E0231`/`E0232` | Non-exhaustive / unreachable match |
| `E0235` | Unknown enum variant |
| `E0237`/`E0238` | `?` type / placement error |

## 12. Known gaps and limitations

- **Traits are static-dispatch contracts on structures.** `trait T { fn m(self) -> R }` plus `impl T for S { ... }`; calls resolve by the receiver's structure. No trait objects, no default bodies, no bounds.
- **Generics are limited to functions.** `fn identity[T](x: T) -> T` is checked
  by unification at call sites. Generic structures/enums, explicit type
  arguments, and generic function values are not supported. There are no
  traits.
- **No payload-carrying enums**, so `match` cannot bind values.
- **No nullability or optional type.**
- **No refinement or flow typing.**
- **No exhaustiveness for `if` chains**; `match` handles that.
- **Closures capture by sharing for composites**, so the checker does not
  model aliasing.
- **The VM performs no type checking**; it consumes a checked AST and rejects
  unsupported constructs (`E0400`).
- **Unreachable code after `return` is not diagnosed** (linter work, Phase 28).
- **Duplicate declaration across blocks** in a bridge session is a runtime
  overwrite; the strict checker reports it when the whole program is checked.

## 13. Planned direction

Generics with monomorphization, traits/contracts, payload enums with
destructuring, optional types, and a formal subtyping story are PLANNED. None
is implemented, and this document does not claim them.
