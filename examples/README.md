# TURCH examples

Every program here runs with the current compiler. Outputs are the real output
of `turch run`.

| Example | Shows |
| --- | --- |
| `hello.turch` | The smallest program |
| `variables.turch` | Annotations, inference, reassignment, scope, shadowing |
| `functions.turch` | Parameters, return values, recursion |
| `conditions.turch` | `if` / `else if` / `else`, boolean logic |
| `loops.turch` | `for` ranges, `while`, `break`, `continue` |
| `fizzbuzz.turch` | Modulo and conditions |
| `structures.turch` | Structures, nesting, field assignment |
| `collections.turch` | Arrays, tuples, maps, indexing, assignment |
| `calculator.turch` | Functions over fixed operands |
| `enums.turch` | Payload enums, exhaustive `match`, guards |
| `errors.turch` | `Result`, `?`, matching, `error` context |
| `closures.turch` | Closures as values, `map_int`/`filter_int`/`fold_int` |
| `generics.turch` | Generic structure and functions, trait bound, dispatch |
| `wordcount.turch` | Command-line utility: `system.args()`, file I/O, string counting (`wordcount-sample.txt` is its input) |
| `json-report.turch` | JSON inspection: `keys`, `get` + `parse_*`, `array_length`, `stringify_pretty` |
| `stdlib.turch` | A tour of seven standard-library modules |
| `modules/main.turch` | Three files with `import` |

```sh
turch run examples/hello.turch
turch run examples/modules/main.turch
```

## Integrated project

`project/` is a multi-file package with a manifest, data files, modules, and
tests:

```sh
cd examples/project
turch run src/main.turch
turch test src/expense_test.turch
```

See `project/README.md` for the layout and known limitations.

## Multi-package example

`packages/` shows two local packages where `app` imports `helper` by name
through `turch.pkg` (`cd examples/packages/app && turch run main.turch`). See
`packages/README.md`.

## Notes

- `io.write_file` returns `Ok(0)` regardless of bytes written.
- A module function cannot call another module's function at runtime; keep
  modules independent.
- Program arguments after the file name are available through
  `system.args()`: `turch run examples/hello.turch one two`.
