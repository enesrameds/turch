# Advanced tutorial: generics and traits

A guided version of `examples/generics.turch`, verified with the current
compiler (output shown at the end).

## 1. A generic structure

```turch
struct Box[T] {
    value: T,
}
```

`T` is a type parameter. `Box[Int]` and `Box[String]` are distinct types.
Construction infers the parameters from the field values:

```turch
let numbers = Box { value: 41 }
```

## 2. A generic function

```turch
fn unwrap[T](box: Box[T]) -> T {
    return box.value
}

print(unwrap(numbers) + 1)   // 42
```

The checker unifies `Box[T]` with `Box[Int]` at the call site. Type
parameters are never inferred across function boundaries - each call is solved
on its own.

## 3. A trait and two implementations

```turch
trait Show {
    fn show(self) -> String
}

struct Label {
    text: String,
}

struct Count {
    n: Int,
}

impl Show for Label {
    fn show(self) -> String {
        return "label(" + self.text + ")"
    }
}

impl Show for Count {
    fn show(self) -> String {
        return "count(" + self.n as String + ")"
    }
}
```

A trait declares method signatures that take `self` as the first parameter.
Each `impl Trait for Type` block provides them. Dispatch is static: the
concrete receiver type selects the implementation.

## 4. Bounded generics

```turch
fn render[T: Show](value: T) -> String {
    return value.show()
}

print(render(Label { text: "a" }))   // label(a)
print(render(Count { n: 3 }))        // count(3)
```

The bound `T: Show` allows `value.show()` inside the body and requires the
argument type to implement `Show` at every call site. Multiple bounds use
`T: Show + Other`.

## 5. Verified output

```text
42
label(hi)
label(a)
count(3)
```

## 6. What is not supported

- Explicit type arguments at a call site: `unwrap[Int](numbers)` is rejected.
- Using an unbounded parameter as a method receiver (`value.show()` without
  `T: Show`) is rejected.
- Generic function values do not instantiate their type parameters.

## Related

- [Language reference](../index.html) - open the site and search "Generics".
- [Standard library](standard-library.md)
- [Testing](testing.md)
