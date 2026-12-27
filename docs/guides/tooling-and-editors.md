# Tooling and editors

Beyond `run`/`check`/`test`, the current tree ships a language server, a
debugger, a documentation generator, and backend inspection. This guide states
what each does today and what it does not.

## Language server: `turch lsp`

`turch lsp` speaks JSON-RPC with `Content-Length` framing over stdin/stdout.

Implemented requests and notifications (from `src/lsp.rs` and
`tests/lsp.rs`):

- `initialize` (advertises full document sync, hover, definition)
- `initialized`
- `textDocument/didOpen`, `textDocument/didChange`
- `textDocument/publishDiagnostics` (pushed by the server)
- `textDocument/hover`
- `textDocument/definition`
- `textDocument/documentSymbol` (top-level functions, structures, enums,
  traits, and `let` variables)
- `textDocument/completion` (keywords plus identifiers already in the document;
  advertised with `.` as the trigger character)
- `shutdown`, `exit`, `$/cancelRequest`

Both `documentSymbol` and `completion` are advertised in the `initialize`
capabilities.

Not implemented: formatting, rename, references, code actions, workspace
folders, incremental sync, and `didClose`.

Known limitations:

- Diagnostics resolve imports from the **server's working directory**, not the
  document URI. Start the server from the project directory.
- `didChange` reads `textDocument.text` instead of the standard
  `contentChanges` array, so editors that send incremental changes do not
  update the document.
- `didClose` is ignored, so a closed document keeps answering requests.
- Hover and definition are textual heuristics: they ignore scope and shadowing
  (a function declaration such as `fn f(` is not found by go-to-definition).
- Completion ignores the cursor context: it offers the same list inside string
  literals and comments.
- Module checker diagnostics lose their line and column information.

There is no editor extension in this repository. Configure your editor's
generic LSP client to launch `turch lsp` for `.turch` files.

## Editor setup

- **Command:** `turch lsp` (put the binary on your `PATH`, or use an absolute
  path in the client configuration).
- **Working directory:** start the server in the project root. Diagnostics for
  `import` currently resolve relative to this directory, not the document.
- **File type:** `.turch`; use `turch` as the language id.
- **Capabilities the server advertises:** full document sync, hover,
  definition, document symbols, and completion with `.` as the trigger.
- **Not provided:** formatting, rename, references, code actions, and syntax
  highlighting (no grammar file ships with the repository).

Minimal client configuration shape (generic; substitute your editor's keys):

```text
command = turch
args    = [lsp]
root    = the project directory
```

Editor-specific configuration snippets are not shipped or tested; the server
side is the part verified here.

## Debugger: `turch debug`

```sh
turch debug program.turch
turch debug program.turch --break 12   # or -b 12
```

The interactive commands implemented in `src/debug.rs` are:

| Command | Effect |
| --- | --- |
| `c`, `continue` | Run until the next breakpoint or the end |
| `s`, `step`, `n`, `next` | Execute one step |
| `bt`, `stack` | Show the call stack |
| `p <expr>`, `print <expr>` | Evaluate an expression |
| `b <line>`, `break <line>` | Add a breakpoint |
| `q`, `quit` | Leave the debugger |

The command set below has been exercised against the debugger (continue,
step, break, stack, print, and quit).

It starts paused at the first top-level statement, before reaching any
breakpoint. A verified session (piped commands, breakpoint on line 2):

```text
$ "c\nbt\np a\np b\nc\nq" | turch debug program.turch --break 2
paused at program.turch:4
(dbg) paused at program.turch:2
(dbg) call depth: 1
(dbg) a = 2
(dbg) b = 3
(dbg)
```

`c` continued from the initial pause to the breakpoint, `bt` showed the call
stack depth, `p a`/`p b` printed the parameter values, the next `c` finished the
call (printing `5` to stdout), and `q` exited with code 0.

A breakpoint outside the file is accepted silently: `--break 999` in a 4-line
file produces no warning and the program simply runs to completion.

## Documentation generator: `turch doc`

```sh
turch doc program.turch
```

Prints a Markdown summary of the checked file's functions, structures, enums,
and traits:

```text
# TURCH API
## Functions

### `fn parse_positive(text: String) -> Result[Int, String]`

_No documentation._
```

Doc comments (`///`) on top-level declarations are included for functions,
structures, enums, traits, and aliases. Only declarations in the given file are
documented - imported modules are not included, so run it on each file. Current
limits (verified with the 2026-12-18 build): methods from <code>impl</code>
blocks are not listed. Structure type parameters, generic bounds
(<code>[T: Show]</code>), and field/variant doc comments are rendered. Output
goes to stdout; redirect it to a file to keep it.

## Backend matrix: `turch backends`

Prints a table of engines (interpreter, vm, ir, c, wasm, polyglot-js,
polyglot-python) and which language features each supports. The interpreter is
the only complete engine; the VM is a tested scalar subset; IR/C/WASM are
research prototypes.

## Native builds: `turch native`

```sh
turch native program.turch -o program.exe
```

Experimental pipeline: checked AST -> IR -> C -> `gcc` -> executable. It needs
`gcc` and only supports the scalar IR subset; unsupported programs fail with a
clear message. Do not treat the output as production-ready.

## Embedded TURCH: `turch polyglot`

```sh
turch polyglot scan demo.js
turch polyglot check demo.js
turch polyglot extract demo.js --map
turch polyglot build demo.js
turch polyglot run demo.js
turch polyglot languages
```

Host adapters exist for JavaScript, TypeScript, and Python; other presets are
scanning-only. `run` needs Node.js or Python installed.

## Related

- [CLI usage](cli-usage.md)
- [Formatting and linting](formatting-and-linting.md)
- [Troubleshooting](troubleshooting.md)
