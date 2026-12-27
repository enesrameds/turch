# Expense report (integrated example)

A small multi-file TURCH project used to demonstrate the language and the
tooling together. It reads JSON Lines expense records, formats money, prints a
report, and writes a summary file.

```text
project/
├── turch.pkg              package manifest
├── data/
│   ├── expenses.jsonl     sample input (one JSON object per line)
│   └── summary.txt        output written by the program
└── src/
    ├── main.turch         entry point
    ├── expense.turch      Expense structure, JSON parsing, total
    ├── money.turch        cents formatting and percentages
    └── expense_test.turch test_* functions
```

## Run

From this directory (`examples/project`):

```sh
turch run src/main.turch
turch test src/expense_test.turch
turch check src/main.turch
turch lint src/main.turch
```

Expected report:

```text
food: 12.50
travel: 43.00
food: 8.00
---
entries: 3
total: 63.50
wrote data/summary.txt
Ok(0)
```

The final `Ok(0)` is the value printed by `print(main())`; `main` returns
`Result[Int, String]`.

The program reads and writes relative to the current directory, so run it from
the project directory. The input file name is fixed in the source to keep the
example deterministic; `system.args()` is available if you adapt it to take a
path.

## What it demonstrates

- structures, modules, `Result` with `?`, `match` on `Result`, string and
  collection standard-library calls, file I/O, and `test_*` functions;
- one package manifest (`turch.pkg`) that `turch deps` can lock.

## Known limitations

- Cross-module *calls inside a module* fail at runtime in the current
  implementation (a module function calling another module's function), so the
  modules here are independent and the entry point orchestrates them.
- `io.write_file` returns `Ok(0)` even when bytes were written; the example does
  not rely on the payload.
