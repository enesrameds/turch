# Module organization

TURCH modules are plain `.turch` files. An `import` binds a file (or a
standard-library module) to an alias used as a qualifier.

```turch
import geometry
import strings as text

print(geometry.distance(1, 2))
print(text.shout("hello"))
```

## Resolution rules (verified)

1. `import name` looks for `name.turch` **next to the importing file**.
2. If `name` is a standard-library module (`math`, `string`, `collections`,
   `io`, `time`, `system`, `path`, `testing`, `json`, `error`, `net`), the
   standard library wins - even if a local `name.turch` exists.
3. A missing module is `E0241`.
4. A cycle (`a` imports `b`, `b` imports `a`) is `E0240`.
5. Two imports with the same alias are `E0207`; use `as` to rename.

Module names are single identifiers: `import foo.bar` and `import ../shared`
are not supported.

## What a module exports

- Top-level **functions** are callable through the alias:
  `geometry.area(...)`.
- **Structures and enums** declared in a module are *not* visible to the
  importing file. You cannot write `geometry.Point { ... }` or annotate a
  variable with the module's structure type. Functions in the module can still
  accept and return those types; the caller just lets inference handle them.
- Top-level statements in a module are checked but not executed.

## Transitive imports

Imports are transitive and flattened:

```turch
// c.turch
fn from_c() -> Int { return 3 }

// b.turch
import c
fn from_b() -> Int { return 2 }

// a.turch
import b
print(b.from_b())
print(c.from_c())   // works: c was flattened in through b
```

Duplicate aliases across the tree are rejected rather than silently merged.

## Known limitation: module functions cannot call other top-level functions

A function declared in a module cannot call another top-level function at
runtime - not a function from another module, and **not another function in its
own module**:

```turch
// stats.turch
fn total(items: [Int]) -> Int { return collections.sum(items) }
fn average(items: [Int]) -> Int {
    return total(items) / collections.len(items)   // E0308 at runtime
}
```

The runtime scope of the call is the caller's, not the module's. Verified: the
checker accepts it, then execution reports
`E0308 Undefined variable 'total' at runtime`. Inline the helper body (or
duplicate the small expression), or orchestrate the calls from the entry file
(see `examples/modules/` and `docs/guides/first-project.md`).

## Layout advice

- Keep modules and their tests in the same directory.
- Use one entry file that imports the modules it needs.
- Avoid naming a local module after a standard-library module.
- Prefer small modules with functions over shared mutable top-level state.

## Related

- [Project structure](project-structure.md)
- [Standard library](standard-library.md)
- [Troubleshooting](troubleshooting.md)
