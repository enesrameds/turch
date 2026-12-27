# TURCH Iterator Design

Phase 28 of the 30-phase mission. Date: 2026-12-13.
Status: DESIGN plus a working concrete cursor prototype. No generic iterator
protocol was added to the language.

## 1. Current state

`for value in collection` iterates arrays, uniform tuples, and map keys with
`break`/`continue` and a loop-scoped variable. There is no iterator value, no
`next()`, and no lazy pipeline (`map`/`filter`/`fold`).

## 2. Desired protocol

```turch
trait Iterator[T] {
    type Item
    fn next(self) -> Option[Item]
}
```

A `for` loop would call `next()` until `None`. A lazy pipeline would return a
new iterator instead of a collection.

## 3. What blocks the full protocol

| Requirement | Current support |
| --- | --- |
| Generic traits (`trait Iterator[T]`) | NO - trait methods have no type parameters |
| Trait objects (`dyn Iterator`) | NO |
| `impl` for a generic struct (`impl Iterator for BoxIter[T]`) | NO - the self type rejects a bare generic name (`E0254`) |
| Associated type used in a method body | PARTIAL - declared and bound, but `Self.Item` is not usable as a source type |
| Method calls on a type parameter | Only through bounds (`T: Iterator`), and the method must be in the trait |
| Closures that capture and are stored inside iterators | Closures cannot cross into struct fields as callables with captured state (function values are supported as fields but not with `next` mutation semantics across calls) |

## 4. Alternatives compared

| Option | Pros | Cons |
| --- | --- | --- |
| A. Keep `for` only | Zero risk, already works | No custom iteration, no laziness |
| B. Concrete cursor structs with `has_next`/`next` trait methods | Expressible today; teaches the protocol; mutable shared struct gives state | One struct per element type; manual `while` loop; no generic pipelines |
| C. Built-in `Iter[T]` type with intrinsic stdlib functions | Generic iteration without traits | New built-in type in checker/interpreter; stdlib has no generics; essentially a second protocol |
| D. Generic traits + trait objects + generic impls | Full protocol, Rust-like | Requires three large language features; months of work |

## 5. Recommendation

- Short term: **B** - concrete cursors, documented as the protocol-shaped
  subset (implemented and tested now).
- Medium term: **D** - finish `impl` for generic structures and `Self.Item` in
  method signatures, then add `Iterator[T]` as the first generic trait.
- `for` over custom iterators should then be sugar for the `Iterator` trait.
- C is rejected: it would duplicate the trait system and diverge from the
  language's direction.

## 6. Prototype (implemented)

```turch
trait Cursor {
    fn has_next(self) -> Bool
    fn next(self) -> Int
}

struct IntCursor {
    items: [Int],
    index: Int,
}

impl Cursor for IntCursor {
    fn has_next(self) -> Bool {
        return self.index < collections.len(self.items)
    }
    fn next(self) -> Int {
        let value = self.items[self.index]
        self.index = self.index + 1
        return value
    }
}

fn total(cursor: IntCursor) -> Int {
    let sum = 0
    while cursor.has_next() {
        sum = sum + cursor.next()
    }
    return sum
}
```

Because structures are shared through `Rc<RefCell<...>>`, `self.index = ...`
inside `next` persists across calls - a real cursor, not a copy.

Verified output: `true`, `1`, `2`, `9`. Test:
`tests/iteration.rs::a_concrete_cursor_protocol_works`.

## 7. Laziness prototype (implemented)

A pull-based lazy filter was built on the same cursor pattern:

```turch
struct Evens {
    items: [Int],
    index: Int,
    pending: Option[Int],
}
```

`has_next` advances the source only until it finds an even value and caches it
in `pending`; `next` returns the cache and clears it. Nothing is computed
before it is needed, and repeated `has_next` calls do not re-scan.

Verified output for `[1, 2, 3, 4, 5, 6]`: `2`, `4`, `6`.
Test: `tests/iteration.rs::a_lazy_filter_cursor_pulls_values_on_demand`.

A supporting checker improvement was needed: assignments now use the target
type as expected context (`holder.value = None`), which previously was
`E0237`. Test: `tests/option.rs::assignments_accept_the_target_type_as_context`.

## 8. Limitations of the prototype

- One cursor type per element type (no generics on `impl`).
- Manual `while` loop; no `for` integration.
- No laziness, no adapters (`map`, `filter`, `take`), no infinite iterators.
- `next()` cannot signal exhaustion with `Option` unless the caller checks
  `has_next` first (a documented contract).
