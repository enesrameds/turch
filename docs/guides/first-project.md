# Your first project

A complete, verified walkthrough: two modules, a test file, and the everyday
commands. Everything below was run with the current compiler on 2026-12-18.

## 1. Install the compiler

From the TURCH repository:

```sh
cargo install --path .
turch version
```

```text
turch 0.1.0-beta
```

## 2. Create the project

```sh
mkdir journal
cd journal
```

Create four files in this directory. Imports are **sibling-file based**, so all
files live together.

`text.turch`:

```turch
import string

fn title(name: String) -> String {
    return string.upper(name)
}
```

`stats.turch`:

```turch
import collections

fn total(items: [Int]) -> Int {
    return collections.sum(items)
}

fn average(items: [Int]) -> Int {
    if collections.len(items) == 0 {
        return 0
    }
    return collections.sum(items) / collections.len(items)
}
```

`main.turch`:

```turch
import text
import stats

let items = [3, 5, 8]
print(text.title("turch journal"))
print(stats.total(items))
print(stats.average(items))
```

`journal_test.turch`:

```turch
import stats
import testing

fn test_total() -> Bool {
    testing.assert_eq(stats.total([1, 2, 3]), 6)
    return true
}

fn test_average() -> Bool {
    testing.assert_eq(stats.average([2, 4]), 3)
    testing.assert_eq(stats.average([]), 0)
    return true
}
```

## 3. Run it

```sh
turch run main.turch
```

```text
TURCH JOURNAL
16
5
```

## 4. Check and lint

```sh
turch check main.turch
```

```text
Checked main.turch: no issues found.
```

```sh
turch lint main.turch
```

```text
No lint warnings in main.turch.
```

## 5. Test it

```sh
turch test journal_test.turch
```

```text
PASS: test_total
PASS: test_average

2 passed, 0 failed
```

## 6. Format it

```sh
turch fmt main.turch
```

`fmt` rewrites the file in place with the AST formatter (normalized spacing,
indentation, and block layout; comments kept; LF line endings). It is
idempotent.

## What you practiced

- `import` of local modules and qualified calls (`stats.total`)
- standard-library modules (`string`, `collections`, `testing`)
- arrays and `for`-free collection helpers
- `Result`-free functions with early `return`
- `test_*() -> Bool` test functions and assertions

## A limitation you will hit

At runtime, a module function **cannot call another top-level function** - even
one declared in the same module. `stats.average` must inline
`collections.sum(items)` instead of calling `stats.total`. The static checker
accepts the call, but execution reports
`E0308 Undefined variable 'total' at runtime`. Keep module functions
self-contained, or orchestrate calls from the entry file.

## Next steps

- [Modules](modules.md) - resolution rules and this limitation in detail.
- [Testing](testing.md) - assertions and the runner.
- [Standard library](standard-library.md) - module navigation.
- [Troubleshooting](troubleshooting.md) - diagnostic codes.
