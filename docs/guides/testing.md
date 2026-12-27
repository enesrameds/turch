# Testing guide

TURCH tests are ordinary functions named `test_*` that return `Bool`.

```turch
fn test_add() -> Bool {
    return 1 + 1 == 2
}

fn test_bad() -> Bool {
    return 2 + 2 == 5
}
```

```sh
turch test program.turch
```

```text
PASS: test_add
FAIL: test_bad
1 passed, 1 failed
```

The command exits `1` when a test fails, `0` when all pass.

## Assertions

The `testing` module turns a failed condition into an `E0338` diagnostic:

```turch
import testing

fn test_values() -> Bool {
    testing.assert(3 > 2)
    testing.assert_eq(4, 2 + 2)
    testing.assert_eq_str("ab", "a" + "b")
    return true
}
```

- `assert(Bool)`.
- `assert_eq(Int, Int)` - integers only.
- `assert_eq_str(String, String)` - strings only.

A failing assertion aborts the test run with a diagnostic pointing at the
assertion, so prefer assertions for checks that should stop immediately.

## Matching `Result` inside tests

`?` is only allowed in `let`, assignment, or `return` values, and a test returns
`Bool`, so unwrap with `match`:

```turch
import string

fn test_parse() -> Bool {
    let parsed = string.parse_int("42")
    return match parsed {
        Ok(value) => value == 42,
        Err(_) => false,
    }
}
```

## Rules and limits

- Only top-level `test_*` functions returning `Bool` in the given file run.
  A test must take no parameters; the runner calls it with no arguments, and a
  parameterized test is rejected with `E0300`. Tests in imported modules are
  not discovered.
- All tests share one session and one program run. Top-level state is shared,
  and a runtime error in one test stops the remaining tests.
- There is no filter, listing, timeout, or per-test isolation yet.
- Test files that import modules must live in the same directory as those
  modules (imports are sibling-file based).

## A verified example

`examples/project/src/expense_test.turch` contains five tests covering JSON
parsing, a failure path, a total, and money formatting:

```sh
cd examples/project
turch test src/expense_test.turch
```

```text
PASS: test_parse_valid
PASS: test_parse_missing_field
PASS: test_parse_bad_amount
PASS: test_total
PASS: test_money_format
5 passed, 0 failed
```

## Related

- [Project structure](project-structure.md)
- [Formatting and linting](formatting-and-linting.md)
- [Troubleshooting](troubleshooting.md)
