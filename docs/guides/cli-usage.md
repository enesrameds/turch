# CLI usage

The `turch` binary is both the compiler and the toolchain driver. This guide
covers the commands that exist in the current tree.

`turch help` lists every command; `turch <command>` with no arguments shows a
command's own usage.

## Compile and run

```sh
turch run program.turch          # tree-walking interpreter (reference)
turch run --vm program.turch     # experimental bytecode VM (scalar subset)
turch check program.turch        # lex, parse, type-check; no execution
turch build program.turch        # write program.tbc (readable bytecode listing)
```

`run` accepts exactly one source file plus optional program arguments, which
the program reads with `system.args()`. `check` accepts exactly one file and no
program arguments. Missing or extra files are usage errors (exit 2). `--vm` is
only meaningful for `run`; `check --vm` accepts and ignores it.

There is no standard input API and no way for a program to choose its exit
code. A program exits 0 unless an uncaught runtime diagnostic aborts it, so a
CLI utility cannot signal failure from TURCH code yet (recorded as a Core
request).

Known limitation: `--vm` is removed from the argument list wherever it appears,
even after `--`, so a program cannot receive a literal `--vm` argument.

Exit codes: `0` success, `1` source or runtime error, `2` CLI or I/O error.
Program output goes to stdout; diagnostics go to stderr.

## Tests, lint, format

```sh
turch test program.turch   # run test_*() -> Bool functions
turch lint program.turch   # static warnings (currently W0001)
turch fmt program.turch    # format in place
```

- `test` prints PASS/FAIL per test and a `N passed, M failed` summary; it exits
  1 if any test failed. All tests share one session, so an error stops the rest.
- `lint` warnings do not change the exit code.
- `fmt` rewrites the file through the AST printer (spacing, indentation, block
  layout; comments preserved; LF line endings). It needs a program that passes
  the checker.

## Interactive tools

```sh
turch repl   # persistent session; :help, :reset, :quit
turch lsp    # Language Server Protocol over stdin/stdout
turch debug program.turch --break 12
```

The REPL does not support `import` and does not type-check snippets; it does
collect multi-line constructs and provides `:env` to list bindings. The LSP
server implements initialize, document sync, diagnostics, hover, definition,
document symbols, and a keyword/identifier completion handler, plus shutdown
and exit.

## Documentation and packaging

```sh
turch doc program.turch      # Markdown API summary on stdout
turch deps                   # resolve turch.pkg, write turch.lock
turch deps --check           # verify lock hashes
turch add helper ../helper ^1.0   # add a dependency, refresh the lock
turch remove helper         # remove a dependency, refresh the lock
turch clean [dir]            # remove generated artifacts
```

## Host and backend commands

```sh
turch polyglot scan demo.js
turch polyglot check demo.js
turch polyglot extract demo.js --map
turch polyglot build demo.js
turch polyglot run demo.js
turch polyglot languages
turch backends
turch native program.turch -o program.exe
```

`native` is experimental, needs `gcc`, and supports only the scalar IR subset.
`polyglot run` needs Node.js for JavaScript/TypeScript and Python for `.py`
hosts.

## Version and help

```sh
turch version
turch --version
turch help
turch --help
```

Passing an extra argument to `help` or `version` is a usage error.

## Commands that do not exist

`new`, `init`, `add`, `update`, `install`, and `publish`. There is no project
scaffolder, registry client, or installer.

## Internal command

`bridge` keeps a TURCH session alive for generated polyglot host code. It is
not intended to be invoked manually.
