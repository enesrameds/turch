# TURCH Language Specification

Phase 02 of the 30-phase mission. Date: 2026-12-13.
Status labels: **IMPLEMENTED** (in the current source tree and tested),
**EXPERIMENTAL** (works with documented limits), **PLANNED** (design only).

This document describes the language as the implementation behaves. It is not a
promise about the long-term design; section 14 lists the planned direction.

## 1. Lexical structure

- Source is UTF-8 text. One leading UTF-8 BOM is ignored. Invalid UTF-8 is
  rejected by the CLI before compilation.
- Whitespace is space, tab, CR, LF. The language is newline-insensitive.
- Identifiers start with a Unicode alphabetic character or `_` and continue
  with Unicode alphanumerics or `_` (`değişken`, `café`, `_x` are valid).
- Keywords: `let`, `if`, `else`, `for`, `in`, `while`, `break`, `continue`,
  `return`, `fn`, `struct`, `enum`, `match`, `import`, `as`, `true`, `false`.
- Comments: `// line` and `/* block */` (block comments nest).
- Semicolons are **not** part of the syntax (`E0105`).
- Literals: integer (`42`), float (`2.5`, `1e30`, `1.5e-3`; exponent part
  optional), string (`"text"`), boolean
  (`true`/`false`).
- String escapes: `\n`, `\r`, `\t`, `\\`, `\"`. No raw or multi-line strings.

## 2. Types (IMPLEMENTED)

| Type | Meaning |
| --- | --- |
| `Int` | signed 64-bit integer |
| `Float` | IEEE-754 binary64 |
| `String` | UTF-8 text |
| `Bool` | `true` / `false` |
| `Void` | no value |
| `[T]` | array (fixed length at runtime) |
| `(A, B, ...)` | tuple, fixed arity |
| `Map[K, V]` | typed map; key types `Int`, `String`, `Bool` |
| `Result[T, E]` | success or error |
| `fn(A, B) -> R` | function type |
| `Name` | struct or enum declared in the program |
| `Name.Variant` | enum variant value (not a type) |

There are no implicit conversions between numeric types (`E0214`).

## 3. Declarations

### 3.1 Variables

```turch
let count = 0
let name: String = "TURCH"
count = count + 1
```

- Annotation optional; type inferred from the initializer otherwise.
- Reassignment must keep the binding's type.
- `let` in the same scope with the same name is a duplicate (`E0208`).
- Inner scopes may shadow outer names.
- A local binding shadows a top-level function of the same name.
- `print`, `Ok`, and `Err` are reserved (`E0207`).

### 3.2 Functions

```turch
fn add(a: Int, b: Int) -> Int {
    return a + b
}
```

- Top level only; nested named functions are rejected (use closure
  expressions).
- Parameters and return type are always written.
- `Void` parameters are rejected.
- Functions may be called before their declaration (source order is not
  significant for declarations).
- Named functions cannot read top-level variables; values must be parameters.
- Call depth is limited to 32 (`E0303`), including recursion.

### 3.2.1 Generic functions

```turch
fn identity[T](value: T) -> T {
    return value
}

fn first[A, B](a: A, b: B) -> A {
    return a
}

print(identity(42))       // 42
print(identity("text"))   // text
```
- Type parameters are written in brackets after the function name.
- At each call site the checker unifies the argument types with the parameter
  types and substitutes the result into the return type.
- A type parameter that cannot be inferred from the arguments is `E0243`.
- Inside a generic function a type parameter is opaque: it can be moved,
  stored, compared with `==`, and passed on, but arithmetic or field access on
  it is a type error (`E0214`).
- Duplicate type parameter names are `E0209`.
- Generic functions cannot be used as values (only called directly); the
  function-value path does not instantiate type parameters.
- Explicit type arguments (`identity[Int](5)`) are not supported.
- Generic structures and enums are not implemented; `struct Box[T]` is a
  parser error.
- The interpreter and the VM both execute generic functions (types are erased
  at runtime).

### 3.2.2 Traits

```turch
trait Display {
    fn display(self) -> String
}

struct User {
    name: String,
}

impl Display for User {
    fn display(self) -> String {
        return self.name
    }
}

let user = User { name: "Enes" }
print(user.display())
```

- A trait declares method signatures whose first parameter is `self`.
- An `impl Trait for Struct` block provides the bodies; each trait can be
  implemented once per structure.
- Dispatch is static: `value.method(args)` resolves to the implementation of
  the receiver's structure.
- The implementation must provide every trait method (`E0244`), no extra
  methods (`E0245`), and matching signatures (`E0251`).
- Unknown trait `E0246`, unknown structure `E0247`, duplicate impl `E0248`,
  method on a non-structure `E0249`, unknown method `E0250`, duplicate trait or
  method `E0252`.
- `self` is a value of the implementing structure inside the method.
- Trait methods may take extra typed parameters but have no type parameters or
  generic constraints yet.
- No trait objects, no default method bodies, no operator overloading, no trait
  bounds on generic functions.
- The VM rejects method dispatch with `E0400`; the interpreter is the
  reference.

### 3.3 Structures

```turch
struct Point {
    x: Int,
    y: Int,
}

let p = Point { x: 1, y: 2 }
p.x = 3
```

- Nominal record types, declared at top level.
- Construction with the declared name or `struct Name { ... }`.
- Implicit structure literals require an uppercase name.
- Field access and field assignment; unknown fields are type errors.
- Structures are reference-counted (`Rc<RefCell<...>>`), so copies share the
  same fields.

### 3.4 Enums

```turch
enum Color {
    Red,
    Green,
}

let c = Color.Red
```

- Variants may carry payloads (`Circle(Int)`); patterns bind them and may nest, with `_` and `if` guards.
- `Enum.Variant` construction; `match` with variant and wildcard patterns.
- Exhaustiveness checking (`E0231`), unreachable patterns (`E0232`).

### 3.5 Imports

```turch
import math
import helper as h
```

See section 11.

## 4. Statements

| Statement | Syntax | Notes |
| --- | --- | --- |
| Let | `let name [: Type] = expr` | |
| Assignment | `name = expr`, `obj.field = expr`, `arr[i] = expr`, `map[k] = expr` | |
| If | `if cond { } else if cond { } else { }` | Braces mandatory; condition must be `Bool` |
| For | `for i in start..end { }` | Exclusive end, `Int` range only |
| While | `while cond { }` | |
| Break / Continue | `break`, `continue` | Innermost loop; errors outside a loop (`E0217`, `E0218`) |
| Return | `return expr` / `return` | Bare `return` is position-sensitive (known limitation) |
| Expression statement | call, assignment-like forms | |

A program is its top-level statements executed in order. There is no `main`
entry point: `fn main` is an ordinary function that is never called
automatically.

## 5. Expressions

Precedence from lowest to highest (implemented):

1. `||`
2. `&&`
3. `==`, `!=`
4. `<`, `<=`, `>`, `>=`
5. `+`, `-`
6. `*`, `/`, `%`
7. unary `-`, `!`
8. postfix `?`, call `f(...)`, index `[i]`, field `.name`, `as Type`
9. primary: literals, names, `(expr)`, arrays `[...]`, tuples `(...)`,
   maps `{ key: value }`, structure literals, enum variants, closures,
   `match`, `if` expressions? (only statements - `if` is a statement)

- `&&` and `||` short-circuit.
- `as` binds tighter than multiplication and can be chained.
- Indexing requires `Int` for arrays/tuples; maps accept `Int`, `String`, or
  `Bool` keys.
- `?` propagates `Err` from a `Result`-returning function.

## 6. Closures

```turch
let add = fn(x: Int) -> Int {
    return x + base
}
```

- Closure expressions are first-class values: stored, passed, returned.
- Capture is by value for scalars and by shared `Rc` for structures, arrays,
  tuples, and maps (mutations through the shared reference are visible).
- Nested named functions are rejected; closures are the supported form.
- A closure body is checked like a function body: it must return on every
  non-`Void` path (`E0213`) and cannot `break`/`continue` out of an enclosing
  loop (`E0217`/`E0218`).
- Function values can be compared? No equality is defined for functions.

## 7. Collections

```turch
let numbers = [1, 2, 3]
let pair = (1, "a")
let ages = { "ali": 30, "ayşe": 25 }   // Map[String, Int]
numbers[0] = 10
ages["ali"] = 31
```

- Arrays and tuples have fixed length; there is no push/pop/growth.
- Maps support keyed insertion and lookup and iterate their keys (`for key in map`).
- `for` iterates integer ranges and collections (arrays, uniform tuples, map keys).
- Unannotated empty collections cannot be inferred; annotate them.
- Runtime bounds and missing-key errors are diagnostics, not panics.

## 8. Result and error propagation

```turch
fn parse(value: Int) -> Result[Int, String] {
    if value < 0 {
        return Err("negative")
    }
    return Ok(value)
}

let x = parse(1)?
```

- `Ok(value)` and `Err(error)` constructors.
- `?` returns early on `Err`; it is only valid in a function returning
  `Result`.
- There are no exceptions in TURCH.

## 9. Numeric behavior

- `Int` arithmetic is checked: overflow reports `E0302`, division by zero
  `E0301`.
- Integer division truncates toward zero; `%` has the sign of the dividend.
- Float division by zero is an error in TURCH (`E0301`), unlike IEEE-754
  `inf`.
- Mixed `Int`/`Float` operations are type errors.
- The `i64` minimum literal cannot be written directly (tokenization
  magnitude); build it as `-9223372036854775807 - 1`.

## 10. Strings

- UTF-8; `+` concatenates; comparison is byte-wise UTF-8 (code point order).
- No indexing, slicing, or interpolation.
- `.length` etc. come from the `string` standard library module.
- `print` writes one argument followed by a newline.

## 11. Modules

```turch
import helper
import helper as h

print(helper.double(21))
print(h.double(2))
```

- `import name` loads `name.turch` from the importing file's directory.
- Standard-library names (`math`, `string`, `collections`, `io`, `time`,
  `system`) resolve to built-in modules.
- Only top-level functions of a module are exported, and only under the
  qualifier (`helper.double`); an unqualified call is `E0203`.
- Module bodies are checked but top-level statements are not executed.
- Imports are flat: a module containing its own imports is `E0242`.
- Circular imports `E0240`; missing modules `E0241`.
- Module structures and enums are not exported.

## 12. Standard library (IMPLEMENTED)

| Module | Members |
| --- | --- |
| `math` | `abs`, `sqrt`, `min`, `max`, `pow`, `clamp`, `sign`, `floor`, `ceil`, `round` |
| `string` | `length`, `upper`, `lower`, `contains`, `trim`, `starts_with`, `ends_with`, `replace`, `split`, `parse_int`, `index_of`, `repeat` |
| `collections` | `len`, `contains`, `reverse` |
| `io` | `read_file`, `write_file` (return `Result`) |
| `time` | `now` (Unix epoch milliseconds) |
| `system` | `platform`, `args` (always empty) |
| `path` | `join`, `file_name`, `parent`, `extension`, `exists` |
| `testing` | `assert`, `assert_eq`, `assert_eq_str` (failure is `E0338`) |
| `json` | `stringify`, `stringify_pretty`, `is_valid`, `get`, `at`, `keys`, `array_length`, `parse_int`, `parse_float`, `parse_bool`, `parse_string` |
| `error` | `context`, `message`, `cause`, `render` (structured `ErrorContext`) |
| `net` | `parse_url` (scheme, host, port, path), `format_url` (returns `Result`; the scheme must start with a letter and the port must be 1..=65535) - no sockets |

No networking, no stdin, no environment access. `json` is typed: there is no
dynamic JSON value type, so parsing returns typed `Result`s and `get`/`at`
return canonical JSON text.

The CLI additionally provides `run`, `check`, `build`, `test`, `fmt`,
`polyglot`, `clean`, `deps`, `lint`, `repl`, `lsp`, `version`, and `help`
(plus the internal `bridge`).

## 13. Evaluation order and runtime model

- Operands and call arguments are evaluated left to right.
- Values are owned Rust values; structures, arrays, tuples, maps, and closures
  are `Rc<RefCell<...>>` and shared. Cycles leak (no cycle collector).
- No garbage collector; no unsafe code in the implementation.
- No CPU or memory limits; not a sandbox.

## 14. Semantic consistency findings

| Finding | Resolution |
| --- | --- |
| Docs once said closures capture "by value" only | Corrected: scalars copied, composites shared by reference |
| Checker/interpreter/VM disagreed on local shadowing of functions | Local-first resolution in checker and interpreter; VM rejects with `E0400` |
| Module functions were callable unqualified | Qualified calls only (`E0203`) |
| Nested module imports were silently ignored | Explicit `E0242` |
| Interpreter reports `E0302` for overflow, VM `E0401` | Documented engine difference |
| Bare `return` is position-sensitive | Known limitation, unchanged |

## 15. Planned language design (not implemented)

- Traits and generic structures/enums (generic functions exist).
- Enum variants with payloads, destructuring, guards.
- Collection iteration, growth, and methods.
- Optional/nullable types.
- Automatic memory management.
- Nested modules and visibility.
- Property/async/concurrency models.
- Native and WebAssembly backends.

None of these is claimed by the current implementation.

## 16. VM differences

The experimental VM supports the scalar core only: literals, variables,
arithmetic, comparisons, short-circuit logic, conditions, loops,
`break`/`continue`, and named function calls. It rejects composites,
closures, enums, `Result`, imports, qualified calls, function values, and
nested-scope shadowing with `E0400` at compile time. The interpreter is the
semantic reference.
