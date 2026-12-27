# REPL guide

`turch repl` starts a persistent interactive session. Each snippet is parsed
and executed in the same scope, so variables and functions survive between
entries.

```sh
turch repl
```

## What works (verified)

```text
turch> let x = 10
turch> x + 5
15
turch> fn double(n: Int) -> Int { return n * 2 }
turch> double(x)
20
```

- A single expression statement echoes its value; statements print nothing.
- `print(...)` output appears immediately.
- Functions and structures declared in the session can be used later.
- Errors do not end the session.
- **Multi-line input**: a construct is collected until it parses. Pasting

  ```turch
  fn add(a: Int, b: Int) -> Int {
      return a + b
  }
  ```

  works; the continuation prompt is `...` in an interactive terminal. At end of
  input, an incomplete buffer is discarded with `Incomplete input discarded.`

## Commands

| Command | Effect |
| --- | --- |
| `:help` | Show the command list |
| `:env` | List the current bindings |
| `:reset` | Drop all session state |
| `:quit`, `:exit`, `:q` | Leave the REPL |

`Ctrl-D` (end of input) also exits.

## Limitations (verified)

- **No imports.** `import math` reports `E0400 Imports are not available inside
  a REPL session`, so the standard library cannot be used interactively yet.
- **No static checking.** Snippets go straight to the interpreter.
  `let x: Int = "not an int"` is accepted; the type error appears later as a
  runtime `E0315`.
- **No history, completion, `:load`, or `:type`.**
- The exit code is always `0`, even after errors.

## Practical tips

- Use `:env` to inspect what is currently bound.
- Use `:reset` when the session accumulates a confusing state.
- For anything involving the standard library, write a file and use
  `turch run` instead.

## Related

- [CLI usage](cli-usage.md)
- [Testing](testing.md)
- [Troubleshooting](troubleshooting.md)
