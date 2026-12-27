# Formatting and linting

## `turch fmt`

```sh
turch fmt program.turch
```

`fmt` rewrites the file in place using the compiler's AST printer
(`pretty::print_with_comments`). Verified on a deliberately messy file:

```turch
// keep me
fn  add( a:Int,b : Int)->Int{return a+b}
let   x=1+2
```

becomes

```turch
// keep me
fn add(a: Int, b: Int) -> Int {
    return a + b
}
let x = 1 + 2
```

It normalizes spacing, expands blocks onto their own lines, keeps four-space
indentation, and preserves comments. It is idempotent: formatting a formatted
file changes nothing.

### Limitations

- It requires a program that passes the checker (it formats the checked AST).
- Comments are preserved but may move: a trailing comment can become its own
  line before the next statement (verified with `let x = 1 // trailing x`).
- There is no `--check`, `--stdin`, or multi-file mode.
- Line endings in the output are LF.

## `turch lint`

```sh
turch lint program.turch
```

The linter runs on the checked AST and prints warnings with spans.

| Code | Rule |
| --- | --- |
| `W0001` | Unreachable statement after `return`, `break`, or `continue` |
| `W0002` | `if true` / `if false` - constant condition |
| `W0003` | Empty block |

Warnings never change the exit code: `lint` exits `0` even when it reports
warnings. A file that fails type checking exits `1` without linting.

The current rule set is deliberately small. Unused variables, shadowing, and
self-comparison are **not** reported yet.

## Recommended workflow

```sh
turch check program.turch
turch lint program.turch
turch fmt program.turch
turch test program.turch
```

Run `fmt` last so line numbers in earlier diagnostics match the file you were
reading, and keep a backup or version control before formatting (it rewrites
line endings).

## Related

- [Testing](testing.md)
- [Troubleshooting](troubleshooting.md)
- [Tooling and editors](tooling-and-editors.md)
