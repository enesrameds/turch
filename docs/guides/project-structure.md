# Project structure

TURCH projects are directories of `.turch` files plus an optional manifest.
There is no required layout and no project scaffolder yet, so this guide
describes the layouts that work with the current tools.

## Minimal single-file program

```text
hello/
└── main.turch
```

```turch
print("Hello, TURCH!")
```

```sh
turch run main.turch
turch check main.turch
```

## Multi-file program

Imports resolve to `<name>.turch` **next to the importing file** (or to a
standard-library module). Keep modules in the same directory as the entry file.

```text
calculator/
├── main.turch
├── parser.turch
└── display.turch
```

```turch
// main.turch
import parser
import display

let value = parser.parse("42")
print(display.render(value))
```

```sh
turch run main.turch
```

An import alias must be unique. A cycle is `E0240`, a missing file `E0241`.

## Package layout

A `turch.pkg` manifest enables `turch deps`:

```text
expense_report/
├── turch.pkg
├── data/
│   └── expenses.jsonl
└── src/
    ├── main.turch
    ├── expense.turch
    ├── money.turch
    └── expense_test.turch
```

```text
name = expense_report
version = 0.1.0
```

```sh
turch deps          # resolve local dependencies, write turch.lock
turch deps --check  # verify recorded hashes
```

The manifest supports `name`, `version`, `dependency <name> = <path> [constraint]`,
and `member <name> = <path>` entries. A workspace root lists its members with
`member`; `turch deps` resolves all of them into one lock file, and the version
constraints declared by the root and by every member are all checked against
each resolved package (a conflict fails with the package name and version).
Version constraints (`^`, `~`, `=`, `>=`, `>`, `<=`, `<`) are checked against the
dependency's manifest version. `turch add <name> <path> [constraint]` and
`turch remove <name>` edit the manifest and refresh the lock.

A dependency is importable by name: with `dependency helper = ../helper`, a
source file in the package can write `import helper` and the compiler looks for
`<helper>/helper.turch` (the package name must match the module name).

## Tests

Test functions are ordinary functions named `test_*` that return `Bool`.

```turch
// src/expense_test.turch
import expense
import testing

fn test_total() -> Bool {
    let first = expense.parse_expense("{\"category\":\"a\",\"amount\":100}")
    return match first {
        Ok(entry) => entry.amount == 100,
        Err(_) => false,
    }
}

fn test_format() -> Bool {
    testing.assert_eq_str("12.50", "12.50")
    return true
}
```

```sh
turch test src/expense_test.turch
```

Because test files import modules, put them in the same directory as the
modules they test.

## A complete, verified example

`examples/project/` in the TURCH repository is a working project with modules,
a manifest, data files, and tests. Run it from its directory:

```sh
cd examples/project
turch run src/main.turch
turch test src/expense_test.turch
```

`examples/packages/` is a two-package example: `app` declares
`dependency helper = ../helper ^1.0` and imports `helper` by name. Run it from
`examples/packages/app` with `turch run main.turch`.

## What does not exist yet

- No `turch new` or `turch init` scaffolder.
- No workspace-level commands beyond `turch deps` on a workspace root
  (`member <name> = <path>` entries share one lock file).
- No build output directory (`turch build` writes `<file>.tbc` next to the
  source).
- No registry or package downloader.

## Related

- [Modules](modules.md) - how imports resolve.
- [Testing](testing.md) - test functions and assertions.
- [CLI usage](cli-usage.md) - commands for running and checking.
- [Tooling and editors](tooling-and-editors.md) - LSP, debugger, docs, backends.
